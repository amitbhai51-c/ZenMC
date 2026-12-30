use super::*;
use std::{
    collections::VecDeque,
    process::{Child, Stdio},
    sync::mpsc::*,
};
pub fn machine() -> (u32, usize) {
    let n = thread::available_parallelism()
        .map(|c| c.get())
        .unwrap_or(1)
        .min(64);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of_val(&m) as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            return (((m.ullTotalPhys + 536870912) >> 30).max(1) as u32, n);
        }
    }
    (8, n)
}
pub fn hidden(p: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
fn measure_process(p: &Child) -> (u64, u64) {
    unsafe {
        use windows_sys::Win32::{
            Foundation::FILETIME,
            System::{ProcessStatus::*, Threading::GetProcessTimes},
        };
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let n = std::mem::size_of_val(&m) as u32;
        GetProcessMemoryInfo(p.as_raw_handle(), &mut m, n);
        let mut times = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        let [ref mut a, ref mut b, ref mut c, ref mut d] = times;
        GetProcessTimes(p.as_raw_handle(), a, b, c, d);
        let value = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        (m.WorkingSetSize as u64, value(times[2]) + value(times[3]))
    }
}
#[cfg(not(windows))]
fn measure_process(_: &Child) -> (u64, u64) {
    (0, 0)
}
#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
#[cfg(windows)]
fn constrain(p: &Child, c: &Config) -> Result<Job> {
    unsafe {
        use windows_sys::Win32::System::{JobObjects::*, Threading::*};
        let h = p.as_raw_handle();
        let (mut mask, mut sys) = (0, 0);
        ensure!(
            GetProcessAffinityMask(h, &mut mask, &mut sys) != 0,
            "Cannot inspect CPU affinity"
        );
        let mut cpu = 0usize;
        for i in 0..usize::BITS {
            let b = 1usize << i;
            if mask & b != 0 && cpu.count_ones() < c.cores as u32 {
                cpu |= b
            }
        }
        ensure!(
            cpu != 0 && SetProcessAffinityMask(h, cpu) != 0,
            "CPU allocation failed"
        );
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        ensure!(!handle.is_null(), "Cannot create process job");
        let job = Job(handle);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if !c.java_needed() {
            info.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_PROCESS_MEMORY;
            info.ProcessMemoryLimit = (c.ram as usize) << 30;
        }
        ensure!(
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as _,
                std::mem::size_of_val(&info) as u32
            ) != 0
                && AssignProcessToJobObject(handle, h) != 0,
            "Windows could not apply server limits"
        );
        Ok(job)
    }
}
#[cfg(not(windows))]
fn constrain(_: &Child, _: &Config) -> Result<()> {
    Ok(())
}

pub fn parse_tps(s: &str) -> Option<f32> {
    let s = s.to_lowercase();
    let idx = s.rfind("tps")?;
    let suffix = &s[idx + 3..];
    let data = if let Some((_, q)) = suffix.rsplit_once(':') {
        q
    } else if let Some((_, q)) = suffix.split_once('=') {
        q
    } else {
        return None;
    };
    let n = data
        .trim_start_matches(|c: char| c.is_whitespace() || c == '*')
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?
        .parse::<f32>()
        .ok()?;
    (n >= 0.0 && n <= 1000.).then_some(n)
}
pub fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut iter = s.chars();
    while let Some(c) = iter.next() {
        match c {
            '\u{1b}' => {
                if iter.next() == Some('[') {
                    for a in iter.by_ref() {
                        if ('@'..='~').contains(&a) {
                            break;
                        }
                    }
                }
            }
            '§' => {
                iter.next();
            }
            _ if !c.is_control() || c == '\t' => out.push(c),
            _ => (),
        }
    }
    out
}
#[derive(Default)]
pub struct Live {
    pub busy: String,
    pub progress: f32,
    pub problem: String,
    pub note: String,
    pub output: VecDeque<String>,
    pub tx: Option<Sender<Action>>,
    pub rss: u64,
    pub cpu: f32,
    pub tps: Option<(f32, Instant)>,
    pub started: Option<Instant>,
    pub disk: u64,
    pub scanning: bool,
    pub restart: bool,
    pub last_disk: Option<Instant>,
    pub history: VecDeque<(f32, f32)>,
    pub reload: bool,
}
pub type Shared = Arc<Mutex<Live>>;
impl Live {
    pub fn line(&mut self, line: String) {
        if let Some(v) = parse_tps(&line) {
            self.tps = Some((v, Instant::now()))
        }
        if self.output.len() >= 1200 {
            self.output.pop_front();
        }
        self.output.push_back(line)
    }
    pub fn idle(&self) -> bool {
        self.busy.is_empty() && self.tx.is_none()
    }
}
pub enum Action {
    Input(String),
    Stop(bool),
    Kill,
}
fn pipe(mut r: impl Read + Send + 'static, live: Shared) {
    thread::spawn(move || {
        let mut buf = [0; 8192];
        let mut line = vec![];
        while let Ok(n) = r.read(&mut buf) {
            if n == 0 {
                break;
            }
            for &b in &buf[..n] {
                if b == b'\n' || line.len() >= 8192 {
                    let s = clean(&String::from_utf8_lossy(&line));
                    if !s.is_empty() {
                        live.lock().unwrap().line(s)
                    }
                    line.clear()
                } else {
                    line.push(b)
                }
            }
        }
        if !line.is_empty() {
            live.lock()
                .unwrap()
                .line(clean(&String::from_utf8_lossy(&line)))
        }
    });
}
fn run(root: &Path, base: &Path, c: &Config, live: Shared, rx: Receiver<Action>) -> Result<()> {
    let dir = base.join("files");
    let path = dir.join(safe(&c.entry)?);
    ensure!(path.is_file(), "Server executable missing. Check Files.");
    if let Some(h) = c.pins.get(&c.entry) {
        ensure!(
            sha(&path)? == *h,
            "Server software changed. Restore the original file or import it in a new server."
        )
    }
    let mut cmd = if c.java_needed() {
        let java = java_path(root, c.java);
        ensure!(java.exists(), "Install Java {} in Runtimes first", c.java);
        let mut cmd = hidden(&java);
        cmd.args([
            "-Xms256M",
            &format!("-Xmx{}G", c.ram),
            &format!("-XX:ActiveProcessorCount={}", c.cores),
            "-Dfile.encoding=UTF-8",
            "-Dterminal.jline=false",
            "-Dterminal.ansi=false",
        ]);
        if c.entry.ends_with("win_args.txt") {
            cmd.arg(format!("@{}", c.entry));
        } else {
            cmd.arg("-jar").arg(&c.entry);
        }
        if c.props() && !matches!(c.kind.as_str(), "SpongeVanilla") {
            cmd.arg("nogui");
        }
        cmd
    } else {
        hidden(&path)
    };
    cmd.args(c.args.split_whitespace());
    let mut p = cmd
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Server launch failed")?;
    let _job = match constrain(&p, c) {
        Ok(j) => j,
        Err(e) => {
            let _ = p.kill();
            let _ = p.wait();
            return Err(e);
        }
    };
    let mut input = p.stdin.take().unwrap();
    pipe(p.stdout.take().unwrap(), live.clone());
    pipe(p.stderr.take().unwrap(), live.clone());
    {
        let mut l = live.lock().unwrap();
        l.started = Some(Instant::now());
        l.busy.clear();
        l.line(format!("ZenMC  •  Started process {}", p.id()));
    }
    activity(base, "Server process started");
    let mut t = Instant::now();
    let mut last = measure_process(&p).1;
    let mut schedule = t;
    let mut tps = t;
    let mut stopping = false;
    loop {
        if let Some(status) = p.try_wait()? {
            activity(base, &format!("Server exited • {status}"));
            ensure!(
                status.success() || stopping,
                "Server exited with {status}. Check the console and logs."
            );
            return Ok(());
        }
        let mut send = |s: &str| {
            let _ = writeln!(input, "{}", s.trim().trim_start_matches('/'));
            let _ = input.flush();
        };
        match rx.recv_timeout(Duration::from_millis(350)) {
            Ok(Action::Input(s)) => {
                if !s.trim().is_empty() {
                    send(&s);
                    live.lock().unwrap().line(format!("> {s}"));
                }
            }
            Ok(Action::Stop(restart)) => {
                stopping = true;
                let s = match c.kind.as_str() {
                    "Velocity" => "shutdown",
                    "BungeeCord" | "Waterfall" | "Travertine" => "end",
                    _ => "stop",
                };
                send(s);
                let mut l = live.lock().unwrap();
                l.restart = restart;
                l.busy = "Stopping".into();
                l.line("ZenMC  •  Waiting for shutdown".into());
            }
            Ok(Action::Kill) | Err(RecvTimeoutError::Disconnected) => {
                stopping = true;
                live.lock().unwrap().restart = false;
                let _ = p.kill();
            }
            _ => {}
        }
        if !stopping
            && c.planner
            && c.every > 0
            && schedule.elapsed().as_secs() >= c.every as u64 * 60
        {
            send(&c.task);
            activity(base, "Scheduled command sent");
            schedule = Instant::now();
        }
        if !stopping && c.poll && tps.elapsed().as_secs() >= 15 {
            send("tps");
            tps = Instant::now()
        }
        if t.elapsed().as_secs_f32() >= 1.5 {
            let (rss, cpu) = measure_process(&p);
            let percent = (cpu.saturating_sub(last) as f32
                / 100000.0
                / t.elapsed().as_secs_f32()
                / c.cores.max(1) as f32)
                .min(100.);
            last = cpu;
            t = Instant::now();
            let mut l = live.lock().unwrap();
            l.rss = rss;
            l.cpu = percent;
            if l.history.len() >= 90 {
                l.history.pop_front();
            }
            l.history.push_back((
                percent,
                rss as f32 / (c.ram.max(1) as f32 * 1073741824.) * 100.,
            ));
        }
    }
}
pub fn start(root: PathBuf, base: PathBuf, c: Config, live: Shared, ctx: egui::Context) {
    let (tx, rx) = channel();
    {
        let mut l = live.lock().unwrap();
        if !l.idle() {
            return;
        }
        l.busy = "Launching".into();
        l.tx = Some(tx);
        l.restart = false;
        l.problem.clear();
        l.note.clear();
        l.history.clear();
    }
    thread::spawn(move || {
        let result = run(&root, &base, &c, live.clone(), rx);
        let mut l = live.lock().unwrap();
        l.tx = None;
        l.started = None;
        l.busy.clear();
        l.tps = None;
        l.rss = 0;
        l.cpu = 0.;
        if let Err(e) = result {
            l.problem = format!("{e:#}");
            l.restart = false;
            l.line(format!("ZenMC  •  {e:#}"));
        } else {
            l.line("ZenMC  •  Process stopped".into());
        }
        drop(l);
        ctx.request_repaint();
    });
}

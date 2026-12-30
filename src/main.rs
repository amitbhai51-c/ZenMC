#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{anyhow, bail, ensure, Context as _, Result};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
mod catalog;
mod process;
mod store;
use catalog::*;
use process::*;
use store::*;
mod art;
#[cfg(windows)]
mod windows_setup;
use art::*;
mod pages;
use egui::{
    vec2, Align2, Color32, CursorIcon, FontId, Frame, Pos2, Rect, RichText, Sense, Stroke, Ui,
};
use std::sync::mpsc;
struct Server {
    base: PathBuf,
    c: Config,
    live: Shared,
}
#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Choose,
    Specs,
    Server,
    Java,
    Scan,
}
struct App {
    root: PathBuf,
    logo: egui::TextureHandle,
    sky: egui::TextureHandle,
    servers: Vec<Server>,
    page: Page,
    current: usize,
    tab: usize,
    group: usize,
    draft: Config,
    edit: Config,
    local: bool,
    versions: Vec<String>,
    ver_error: String,
    feed: Option<mpsc::Receiver<Result<Vec<String>>>>,
    scan: Shared,
    runtime: Shared,
    query: String,
    command: String,
    player: String,
    confirm: String,
    backups: Vec<(String, u64)>,
    events: String,
    filter: String,
    status: String,
    closing: bool,
    hardware: (u32, usize),
}
fn read_profile(d: &Path) -> Result<Config> {
    let mut c: Config = serde_json::from_slice(&fs::read(d.join("profile.json"))?)?;
    c.net(d);
    Ok(c)
}
fn report(l: &Shared, s: String, f: f32) {
    let mut a = l.lock().unwrap();
    a.busy = s;
    a.progress = f;
}
fn explorer(dir: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer.exe").arg(dir).spawn();
    }
    #[cfg(not(windows))]
    let _ = dir;
}
fn browse_file() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Controls::Dialogs::*;
        let mut file = vec![0u16; 32768];
        let mut dialog: OPENFILENAMEW = std::mem::zeroed();
        let filter: Vec<u16> = "Server files\0*.jar;*.exe\0\0".encode_utf16().collect();
        dialog.lStructSize = std::mem::size_of_val(&dialog) as u32;
        dialog.lpstrFile = file.as_mut_ptr();
        dialog.nMaxFile = file.len() as u32;
        dialog.lpstrFilter = filter.as_ptr();
        dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut dialog) != 0 {
            return Some(String::from_utf16_lossy(
                &file[..file.iter().position(|c| *c == 0).unwrap_or(0)],
            ));
        }
    }
    None
}
fn job(
    ctx: &egui::Context,
    live: Shared,
    label: &str,
    run: impl FnOnce(&Shared) -> Result<String> + Send + 'static,
) {
    {
        let mut l = live.lock().unwrap();
        if !l.idle() {
            return;
        }
        l.problem.clear();
        l.note.clear();
        l.busy = label.into();
        l.progress = 0.;
    }
    let ctx = ctx.clone();
    thread::spawn(move || {
        let result = run(&live);
        let mut l = live.lock().unwrap();
        l.busy.clear();
        l.progress = 0.;
        match result {
            Ok(msg) => {
                l.note = msg;
                l.reload = true
            }
            Err(e) => l.problem = format!("{e:#}"),
        }
        drop(l);
        ctx.request_repaint();
    });
}
impl App {
    fn new(ctx: &egui::Context, root: PathBuf) -> Self {
        theme(ctx);
        let mut servers = vec![];
        let mut status = String::new();
        let _ = fs::create_dir_all(root.join("servers"));
        if let Ok(list) = fs::read_dir(root.join("servers")) {
            for d in list.flatten() {
                let base = d.path();
                if !base.is_dir() {
                    continue;
                }
                match read_profile(&base) {
                    Ok(c) => servers.push(Server {
                        base,
                        c,
                        live: Shared::default(),
                    }),
                    Err(e) => status = format!("Cannot load {} • {e}", base.display()),
                }
            }
        }
        servers.sort_by_key(|s| s.c.name.to_lowercase());
        let mut a = Self {
            root,
            logo: logo(ctx),
            sky: landscape(ctx),
            page: Page::Home,
            servers,
            current: 0,
            tab: 0,
            group: 0,
            draft: Config::defaults(),
            edit: Config::default(),
            local: false,
            versions: vec![],
            ver_error: String::new(),
            feed: None,
            scan: Shared::default(),
            runtime: Shared::default(),
            query: String::new(),
            command: String::new(),
            player: String::new(),
            confirm: String::new(),
            backups: vec![],
            events: String::new(),
            filter: String::new(),
            status,
            closing: false,
            hardware: machine(),
        };
        a.scan_files(ctx);
        a
    }
    fn scan_files(&mut self, ctx: &egui::Context) {
        let root = self.root.clone();
        let list = self
            .servers
            .iter()
            .map(|s| (s.base.clone(), s.c.clone(), s.live.clone()))
            .collect::<Vec<_>>();
        job(ctx, self.scan.clone(), "Checking files", move |l| {
            let mut issues = vec![];
            let mut n = 0u64;
            let t = Instant::now();
            let exe = std::env::current_exe()?;
            let sum = sha(&exe)?;
            n += 1;
            if let Ok(expected) = fs::read_to_string(exe.with_extension("sha256")) {
                if expected.trim() != sum {
                    issues.push("ZenMC has changed. Run the installer again.".to_string())
                }
            } else if exe.parent().is_some_and(|d| d.ends_with("Programs/ZenMC")) {
                issues.push("Application checksum missing. Reinstall ZenMC.".into())
            }
            for v in JAVA_VERSIONS {
                if root.join(format!("java/{v}")).exists() {
                    report(l, format!("Checking Java {v}"), 0.);
                    match verify_java(&root, v) {
                        Ok(count) => n += count,
                        Err(e) => issues.push(format!("Java {v} • {e:#}")),
                    }
                }
            }
            for (base, c, live) in list {
                if !c.ready {
                    continue;
                }
                report(l, format!("Checking {}", c.name), 0.);
                match verify(&base, &c) {
                    Ok((count, disk)) => {
                        n += count;
                        let mut s = live.lock().unwrap();
                        s.disk = disk;
                        s.last_disk = Some(Instant::now());
                    }
                    Err(e) => {
                        issues.push(format!("{} • {e:#}", c.name));
                        live.lock().unwrap().problem = format!("{e:#}");
                    }
                }
                if c.java_needed() && !java_path(&root, c.java).is_file() {
                    issues.push(format!("{} needs Java {}", c.name, c.java))
                }
            }
            ensure!(issues.is_empty(), "{}", issues.join("\n"));
            Ok(format!(
                "{n} files checked in {:.2} s",
                t.elapsed().as_secs_f32()
            ))
        });
    }
    fn load_versions(&mut self, ctx: &egui::Context) {
        self.draft.version.clear();
        self.versions.clear();
        self.ver_error.clear();
        self.feed = None;
        if self.local {
            return;
        }
        let k = self.draft.kind.clone();
        let (tx, rx) = mpsc::channel();
        self.feed = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(versions(&k));
            ctx.request_repaint();
        });
    }
    fn begin(&mut self, ctx: &egui::Context) {
        self.page = Page::Choose;
        self.group = 0;
        self.draft = Config::defaults();
        self.local = false;
        while self.servers.iter().any(|s| s.c.port == self.draft.port) {
            if self.draft.port == 65535 {
                break;
            }
            self.draft.port += 1;
        }
        self.load_versions(ctx)
    }
    fn install(&self, i: usize, ctx: &egui::Context) {
        let s = &self.servers[i];
        let base = s.base.clone();
        let c = s.c.clone();
        let root = self.root.clone();
        job(ctx, s.live.clone(), "Preparing installation", move |l| {
            provision(&root, &base, c, &|s, f| report(l, s, f))?;
            Ok("Ready to start".into())
        })
    }
    fn create(&mut self, ctx: &egui::Context) -> Result<()> {
        let base = self.root.join(format!("servers/{}", stamp()));
        fs::create_dir(&base)?;
        fs::create_dir(base.join("files"))?;
        fs::create_dir(base.join("backups"))?;
        let mut c = self.draft.clone();
        c.name = c.name.trim().to_string();
        if !self.local {
            c.local.clear()
        }
        c.poll = matches!(
            c.kind.as_str(),
            "Paper" | "Purpur" | "Leaf" | "Leaves" | "DivineMC" | "Pufferfish" | "Canvas"
        );
        c.save(&base)?;
        self.servers.push(Server {
            base,
            c,
            live: Shared::default(),
        });
        self.install(self.servers.len() - 1, ctx);
        self.page = Page::Home;
        self.query.clear();
        self.status.clear();
        Ok(())
    }
    fn select(&mut self, i: usize) {
        self.current = i;
        let s = &mut self.servers[i];
        s.c.net(&s.base);
        self.page = Page::Server;
        self.tab = 0;
        self.edit = self.servers[i].c.clone();
        self.command.clear();
        self.filter.clear();
        self.player.clear();
        self.confirm.clear();
        self.refresh_files();
    }
    fn refresh_files(&mut self) {
        let s = &self.servers[self.current];
        self.backups.clear();
        if let Ok(list) = fs::read_dir(s.base.join("backups")) {
            for f in list.flatten() {
                let n = f.file_name().to_string_lossy().into_owned();
                if n.ends_with(".zip") {
                    self.backups
                        .push((n, f.metadata().map(|m| m.len()).unwrap_or_default()))
                }
            }
        }
        self.backups.sort_by(|a, b| b.0.cmp(&a.0));
        self.events = fs::read_to_string(s.base.join("activity.log")).unwrap_or_default();
    }
    fn tick(&mut self, ctx: &egui::Context) {
        if let Some(Ok(r)) = self.feed.as_ref().map(|rx| rx.try_recv()) {
            self.feed = None;
            match r {
                Ok(rows) => self.versions = rows,
                Err(e) => self.ver_error = format!("{e:#}"),
            }
        }
        let mut occupied = false;
        let mut refresh = false;
        for (i, s) in self.servers.iter_mut().enumerate() {
            let mut l = s.live.lock().unwrap();
            if l.reload {
                l.reload = false;
                if let Ok(c) = read_profile(&s.base) {
                    s.c = c;
                    if i == self.current && self.page == Page::Server {
                        self.edit = s.c.clone();
                        refresh = true
                    }
                }
            }
            if l.restart && l.idle() && !self.closing {
                l.restart = false;
                drop(l);
                start(
                    self.root.clone(),
                    s.base.clone(),
                    s.c.clone(),
                    s.live.clone(),
                    ctx.clone(),
                );
                occupied = true;
                continue;
            }
            if !l.idle() {
                occupied = true
            }
        }
        if refresh {
            self.refresh_files()
        }
        occupied |= !self.runtime.lock().unwrap().idle();
        if ctx.input(|i| i.viewport().close_requested()) && occupied {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = true;
            for s in &self.servers {
                let mut l = s.live.lock().unwrap();
                l.restart = false;
                if let Some(tx) = &l.tx {
                    let _ = tx.send(Action::Stop(false));
                }
            }
        }
        if self.closing && !occupied {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
        }
        if occupied || !self.scan.lock().unwrap().idle() {
            ctx.request_repaint_after(Duration::from_millis(
                if self.page == Page::Server && self.tab == 0 {
                    300
                } else {
                    850
                },
            ))
        }
    }
    fn view(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top")
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(7, 10, 12))
                    .inner_margin(egui::Margin::symmetric(32, 13))
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    picture(ui, self.logo.id(), 40.);
                    ui.label(title("ZenMC", 22.));
                    ui.add_space(24.);
                    if chip(
                        ui,
                        "Servers",
                        matches!(
                            self.page,
                            Page::Home | Page::Server | Page::Choose | Page::Specs
                        ),
                    ) {
                        self.page = Page::Home;
                    }
                    if chip(ui, "Java runtimes", self.page == Page::Java) {
                        self.page = Page::Java
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let l = self.scan.lock().unwrap();
                        let (t, color) = if !l.busy.is_empty() {
                            ("Checking files", AMBER)
                        } else if !l.problem.is_empty() || !self.status.is_empty() {
                            ("Review scan", RED)
                        } else {
                            ("Files checked", TEAL)
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(t).size(13.).color(color))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            self.page = Page::Scan
                        }
                        let (r, _) = ui.allocate_exact_size(vec2(7., 7.), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.4, color);
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(34, 23)),
            )
            .show(ctx, |ui| {
                if self.closing {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            AMBER,
                            "Waiting for active jobs and servers before closing…",
                        );
                        if button(ui, "Keep open", false) {
                            self.closing = false;
                        }
                    });
                }
                if !self.status.is_empty() {
                    ui.colored_label(RED, &self.status);
                }
                egui::ScrollArea::vertical()
                    .id_salt(("page", self.page as u8, self.tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let max = ui.available_width().min(1280.);
                        ui.horizontal_top(|ui| {
                            let gap = ((ui.available_width() - max) * 0.5).max(0.);
                            if gap > 10. {
                                ui.add_space(gap - 10.)
                            }
                            ui.vertical(|ui| {
                                ui.set_width(max);
                                match self.page {
                                    Page::Home => self.home(ui),
                                    Page::Choose => self.choose(ui),
                                    Page::Specs => self.specs(ui),
                                    Page::Java => self.java_ui(ui),
                                    Page::Scan => self.scan_ui(ui),
                                    Page::Server => self.detail(ui),
                                }
                            });
                        });
                    });
            });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        self.view(ctx)
    }
}
fn main() -> eframe::Result {
    #[cfg(windows)]
    if windows_setup::uninstall() {
        return Ok(());
    }
    let root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("ZenMC");
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{
            Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
            System::Threading::CreateMutexW,
            UI::WindowsAndMessaging::*,
        };
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let handle = CreateMutexW(std::ptr::null(), 0, w("Local\\ZenMC.Desktop.v1").as_ptr());
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            MessageBoxW(
                std::ptr::null_mut(),
                w("ZenMC is already open.").as_ptr(),
                w("ZenMC").as_ptr(),
                MB_OK,
            );
            return Ok(());
        }
    }
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ZenMC")
            .with_inner_size([1120., 760.])
            .with_min_inner_size([850., 570.])
            .with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native(
        "ZenMC",
        opt,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, root)))),
    )
}
#[cfg(test)]
mod tests;

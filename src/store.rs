use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use zip::{write::FileOptions, ZipArchive, ZipWriter};

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub name: String,
    pub kind: String,
    pub version: String,
    pub java: u8,
    pub ram: u32,
    pub cores: usize,
    pub host: String,
    pub port: u16,
    pub local: String,
    pub entry: String,
    pub args: String,
    pub ready: bool,
    pub eula: bool,
    pub pins: BTreeMap<String, String>,
    pub every: u32,
    pub task: String,
    pub planner: bool,
    pub poll: bool,
}
impl Config {
    pub fn java_needed(&self) -> bool {
        !matches!(self.kind.as_str(), "Pumpkin" | "Cuberite")
    }
    pub fn props(&self) -> bool {
        !matches!(
            self.kind.as_str(),
            "Velocity"
                | "BungeeCord"
                | "Waterfall"
                | "Travertine"
                | "GeyserMC"
                | "Cuberite"
                | "Pumpkin"
                | "Minestom"
                | "Cleanstone"
                | "Glowstone"
        )
    }
    pub fn defaults() -> Self {
        let (g, n) = machine();
        Self {
            kind: "Paper".into(),
            ram: g.saturating_sub(1).clamp(1, 4),
            cores: n.clamp(1, 4),
            java: 21,
            host: "127.0.0.1".into(),
            port: 25565,
            every: 30,
            task: "save-all".into(),
            ..Self::default()
        }
    }
    pub fn save(&self, base: &Path) -> Result<()> {
        atomic(
            &base.join("profile.json"),
            &serde_json::to_vec_pretty(self)?,
        )
    }
    pub fn net(&mut self, base: &Path) {
        if !self.props() {
            return;
        }
        if let Ok(b) = fs::read(base.join("files/server.properties")) {
            for line in String::from_utf8_lossy(&b).lines() {
                if let Some((k, v)) = line.trim().split_once('=') {
                    match k.trim() {
                        "server-ip" => {
                            self.host = if v.trim().is_empty() {
                                "0.0.0.0".into()
                            } else {
                                v.trim().into()
                            }
                        }
                        "server-port" => {
                            if let Ok(v) = v.trim().parse() {
                                self.port = v
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    pub fn set_net(&self, base: &Path) -> Result<()> {
        if !self.props() {
            return Ok(());
        }
        ensure!(
            self.port > 0 && matches!(self.host.as_str(), "127.0.0.1" | "0.0.0.0" | "localhost"),
            "Choose localhost or all interfaces and a port from 1 to 65535"
        );
        let p = base.join("files/server.properties");
        let prev = if p.exists() { fs::read(&p)? } else { vec![] };
        let mut out = vec![];
        for line in prev.split_inclusive(|b| *b == b'\n') {
            let t = String::from_utf8_lossy(line);
            if !matches!(
                t.split('=').next().unwrap_or("").trim(),
                "server-ip" | "server-port"
            ) {
                out.extend(line)
            }
        }
        if !out.is_empty() && out.last() != Some(&b'\n') {
            out.push(b'\n')
        }
        out.extend(format!("server-ip={}\r\nserver-port={}\r\n", self.host, self.port).as_bytes());
        atomic(&p, &out)
    }
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!("{}.partial", stamp()));
    let mut file = File::options().create_new(true).write(true).open(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path).with_context(|| format!("Cannot save {}", path.display()))?;
    Ok(())
}
pub fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
pub fn sha(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    let mut f = File::open(p)?;
    let mut b = vec![0; 256 * 1024];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n])
    }
    Ok(format!("{:x}", h.finalize()))
}
pub fn safe(s: &str) -> Result<PathBuf> {
    let p = PathBuf::from(s);
    ensure!(
        !s.split(['/', '\\']).any(|part| part.ends_with([' ', '.'])),
        "Unsafe path component"
    );
    ensure!(
        !s.is_empty()
            && !s.contains(':')
            && !s.contains('\0')
            && p.components()
                .all(|c| matches!(c, std::path::Component::Normal(_))),
        "Invalid relative path"
    );
    Ok(p)
}
fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 1024 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
pub fn walk(p: &Path, f: &mut dyn FnMut(&Path, u64) -> Result<()>) -> Result<()> {
    let m = fs::symlink_metadata(p).with_context(|| format!("Cannot inspect {}", p.display()))?;
    ensure!(!linked(&m), "Skipped link or junction at {}", p.display());
    if m.is_dir() {
        for e in fs::read_dir(p)? {
            walk(&e?.path(), f)?
        }
    } else if m.is_file() {
        f(p, m.len())?
    }
    Ok(())
}
pub fn measure(p: &Path) -> Result<u64> {
    let mut n = 0;
    walk(p, &mut |_, len| {
        n += len;
        Ok(())
    })?;
    Ok(n)
}
pub fn verify(base: &Path, c: &Config) -> Result<(u64, u64)> {
    let dir = base.join("files");
    let (mut n, mut bytes) = (0, 0);
    let mut buf = vec![0; 256 * 1024];
    if c.ready {
        ensure!(
            dir.join(safe(&c.entry)?).is_file(),
            "Missing launch file • {}",
            c.entry
        )
    }
    walk(&dir, &mut |p, size| {
        let key = relative(&dir, p)?;
        if let Some(hash) = c.pins.get(&key) {
            ensure!(sha(p)? == *hash, "Changed or corrupt file • {key}")
        } else {
            let mut r = File::open(p)?;
            let mut count = 0;
            loop {
                let got = r.read(&mut buf)?;
                if got == 0 {
                    break;
                }
                count += got as u64;
            }
            ensure!(count == size, "File changed during scan • {key}");
            if key.to_ascii_lowercase().ends_with(".jar") {
                ZipArchive::new(r).with_context(|| format!("Unreadable JAR • {key}"))?;
            }
        }
        n += 1;
        bytes += size;
        Ok(())
    })?;
    for key in c.pins.keys() {
        ensure!(dir.join(safe(key)?).is_file(), "Missing file • {key}")
    }
    Ok((n, bytes))
}
pub fn relative(root: &Path, p: &Path) -> Result<String> {
    Ok(p.strip_prefix(root)?
        .to_str()
        .context("File name is not Unicode")?
        .replace('\\', "/"))
}
pub fn unpack(path: &Path, out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    let mut zip = ZipArchive::new(File::open(path)?)?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name().replace('\\', "/");
        let path = out.join(safe(&name)?);
        ensure!(
            f.unix_mode().unwrap_or(0) & 0o170000 != 0o120000,
            "Archive contains a link"
        );
        if f.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        total = total.checked_add(f.size()).context("Archive too large")?;
        ensure!(total <= 1024 * 1024 * 1024 * 1024, "Archive too large");
        fs::create_dir_all(path.parent().unwrap())?;
        let mut w = File::options().create_new(true).write(true).open(&path)?;
        std::io::copy(&mut f, &mut w)?;
    }
    Ok(())
}
pub fn backup(base: &Path) -> Result<String> {
    let d = base.join("backups");
    fs::create_dir_all(&d)?;
    let name = format!("snapshot-{}.zip", stamp());
    let tmp = d.join(format!("{name}.part"));
    let src = base.join("files");
    let mut z = ZipWriter::new(File::create(&tmp)?);
    walk(&src, &mut |p, len| {
        z.start_file(
            relative(&src, p)?,
            FileOptions::default()
                .large_file(len >= 0xffff_ffff)
                .compression_level(Some(1)),
        )?;
        std::io::copy(&mut File::open(p)?, &mut z)?;
        Ok(())
    })?;
    z.finish()?.sync_all()?;
    drop(z);
    fs::rename(tmp, d.join(&name))?;
    Ok(name)
}
pub fn restore(base: &Path, name: &str, c: &Config) -> Result<()> {
    let tmp = base.join(format!("restore-{}", stamp()));
    fs::create_dir(&tmp)?;
    unpack(&base.join("backups").join(safe(name)?), &tmp.join("files"))?;
    verify(&tmp, c)?;
    let src = base.join("files");
    let prev = base.join(format!("previous-{}", stamp()));
    fs::rename(&src, &prev)?;
    if let Err(e) = fs::rename(tmp.join("files"), &src) {
        fs::rename(&prev, &src)?;
        return Err(e.into());
    }
    let _ = fs::remove_dir(tmp);
    Ok(())
}
pub fn activity(base: &Path, s: &str) {
    if let Ok(mut f) = File::options()
        .create(true)
        .append(true)
        .open(base.join("activity.log"))
    {
        let _ = writeln!(
            f,
            "{}  {}",
            date(stamp() as u64 / 1000),
            s.replace('\n', " ")
        );
    }
}
pub fn date(t: u64) -> String {
    let z = (t / 86400) as i64 + 719468;
    let era = z / 146097;
    let d = z % 146097;
    let y = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let j = d - (365 * y + y / 4 - y / 100);
    let a = (5 * j + 2) / 153;
    let day = j - (153 * a + 2) / 5 + 1;
    let m = if a < 10 { a + 3 } else { a - 9 };
    format!(
        "{:04}-{:02}-{:02}  {:02}:{:02}:{:02} UTC",
        y + era * 400 + (m <= 2) as i64,
        m,
        day,
        t / 3600 % 24,
        t / 60 % 60,
        t % 60
    )
}

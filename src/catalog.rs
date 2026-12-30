use super::*;
use serde_json::Value as V;
use sha2::{Digest, Sha256, Sha512};
use std::sync::OnceLock;
pub const GROUPS: &[(&str, &[&str])] = &[
    (
        "Plugins",
        &[
            "Paper",
            "Purpur",
            "Pufferfish",
            "Folia",
            "Leaves",
            "Canvas",
            "DivineMC",
            "Leaf",
        ],
    ),
    (
        "Mod loaders",
        &[
            "Forge",
            "NeoForge",
            "Fabric",
            "Quilt",
            "SpongeVanilla",
            "SpongeForge",
        ],
    ),
    (
        "Hybrids",
        &[
            "Mohist",
            "Arclight",
            "Cardboard",
            "Magma",
            "Kettle",
            "LavaBukkit",
            "Lava",
        ],
    ),
    (
        "Proxies & cross-play",
        &[
            "Velocity",
            "BungeeCord",
            "Waterfall",
            "Travertine",
            "GeyserMC",
        ],
    ),
    (
        "Custom servers",
        &["Glowstone", "Cleanstone", "Cuberite", "Minestom", "Pumpkin"],
    ),
];
pub const JAVA_VERSIONS: [u8; 7] = [21, 22, 23, 24, 25, 17, 8];
pub fn manual(k: &str) -> bool {
    matches!(k, "Minestom" | "LavaBukkit" | "Lava" | "Travertine")
}
const ARC: &str = "https://files.hypoglycemia.icu/v1/files/arclight/minecraft";
const FORGE: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEO: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const CAN: &str = "https://jenkins.canvasmc.io/job/Canvas";
const PF: &str = "https://ci.pufferfish.host";
const MOH: &str = "https://api.mohistmc.com/project/mohist";
const DV: &str = "https://api.bxteam.org/v2/projects/divinemc";
const LV: &str = "https://api.leavesmc.org/v2/projects/leaves";
const GEY: &str = "https://download.geysermc.org/v2/projects/geyser";
const MOD: &str = "https://api.modrinth.com/v2/project";
const FAB: &str = "https://meta.fabricmc.net/v2/versions";
const QUILT: &str = "https://meta.quiltmc.org/v3/versions";
const PUR: &str = "https://api.purpurmc.org/v2/purpur";
const PAPER: &str = "https://fill.papermc.io/v3/projects";
fn sponge(k: &str) -> String {
    format!(
        "https://dl-api.spongepowered.org/v2/groups/org.spongepowered/artifacts/{}/versions",
        k.to_lowercase()
    )
}
fn github(k: &str) -> String {
    format!(
        "https://api.github.com/repos/{}/releases",
        match k {
            "Kettle" => "KettleFoundation/Kettle",
            "Cleanstone" => "CleanstoneMC/Cleanstone",
            "Magma" => "magmafoundation/Magma-Forge",
            "Pumpkin" => "Pumpkin-MC/Pumpkin",
            "Leaf" => "Winds-Studio/Leaf",
            "BungeeCord" => "SpigotMC/BungeeCord",
            _ => "GlowstoneMC/Glowstone",
        }
    )
}
fn agent() -> &'static ureq::Agent {
    static AG: OnceLock<ureq::Agent> = OnceLock::new();
    AG.get_or_init(|| {
        ureq::AgentBuilder::new()
            .user_agent("ZenMC/0.1.0 (Minecraft desktop manager; https://zendevelopment.in)")
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(55))
            .https_only(true)
            .build()
    })
}
fn request(url: &str) -> Result<ureq::Response> {
    ensure!(url.starts_with("https://"), "HTTPS required");
    Ok(agent().get(url).call().map_err(|e| anyhow!("{e}"))?)
}
fn json(url: &str) -> Result<V> {
    Ok(serde_json::from_reader(
        request(url)?.into_reader().take(24 * 1024 * 1024),
    )?)
}
fn arr(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn txt(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn numeric(s: &str) -> Vec<u32> {
    s.split(['.', '-', '+'])
        .map_while(|x| x.parse().ok())
        .collect()
}
fn ordered(mut vs: Vec<String>) -> Result<Vec<String>> {
    vs.retain(|v| {
        !v.is_empty()
            && v.len() <= 100
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_+/".contains(c))
    });
    vs.sort_by_cached_key(|v| std::cmp::Reverse(numeric(v.trim_start_matches("ver-"))));
    vs.dedup();
    ensure!(
        !vs.is_empty(),
        "No releases returned. Retry or use a local build."
    );
    Ok(vs)
}
fn gh_asset<'a>(k: &str, row: &'a V) -> Option<&'a V> {
    arr(&row["assets"]).iter().find(|a| {
        let n = txt(&a["name"]).to_lowercase();
        if k == "Kettle" {
            n.ends_with("-universal.jar")
                && arr(&row["assets"])
                    .iter()
                    .any(|f| f["name"] == "libraries.zip")
        } else if k == "Pumpkin" {
            n == "pumpkin-x64-windows.exe"
        } else {
            n.ends_with(".jar") && !n.contains("sources") && !n.contains("javadoc")
        }
    })
}
pub fn recommended(k: &str, version: &str) -> u8 {
    let v = version.trim_start_matches("ver-");
    if matches!(k, "Kettle" | "Magma" | "Cleanstone" | "LavaBukkit" | "Lava") {
        8
    } else if matches!(k, "Velocity" | "Canvas") || v.starts_with("26.") {
        25
    } else if v.starts_with("1.") && numeric(v) < vec![1, 17] {
        8
    } else if v.starts_with("1.") && numeric(v) < vec![1, 20, 5] {
        17
    } else {
        21
    }
}
pub fn versions(k: &str) -> Result<Vec<String>> {
    let s = k.to_lowercase();
    let vs = match k {
        "Paper" | "Folia" | "Velocity" | "Waterfall" => json(&format!("{PAPER}/{s}"))?["versions"]
            .as_object()
            .context("Missing versions")?
            .values()
            .flat_map(arr)
            .map(|v| txt(v).to_owned())
            .filter(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.') || k == "Velocity")
            .collect(),
        "Purpur" | "Leaves" | "DivineMC" | "GeyserMC" => arr(&json(match k {
            "Purpur" => PUR,
            "Leaves" => LV,
            "DivineMC" => DV,
            _ => GEY,
        })?["versions"])
        .iter()
        .map(|x| txt(x).into())
        .collect(),
        "Cleanstone" | "Kettle" | "Magma" | "Pumpkin" | "Leaf" | "Glowstone" | "BungeeCord" => {
            arr(&json(&github(k))?)
                .iter()
                .filter(|r| gh_asset(k, r).is_some())
                .map(|r| txt(&r["tag_name"]).to_owned())
                .collect()
        }
        "Canvas" => vec![
            json(&format!("{CAN}/lastSuccessfulBuild/api/json"))?["number"]
                .as_u64()
                .context("Missing build number")?
                .to_string(),
        ],
        "Cuberite" => vec!["Latest".into()],
        "Pufferfish" => arr(&json(&format!("{PF}/api/json"))?["jobs"])
            .iter()
            .filter_map(|r| {
                txt(&r["name"])
                    .strip_prefix("Pufferfish-1.")
                    .map(|x| format!("1.{x}"))
            })
            .collect(),
        "Forge" => json(FORGE)?["promos"]
            .as_object()
            .context("Missing Forge releases")?
            .keys()
            .filter_map(|v| v.strip_suffix("-latest"))
            .filter(|v| numeric(v) >= vec![1, 18])
            .map(String::from)
            .collect(),
        "NeoForge" => request(&format!("{NEO}/maven-metadata.xml"))?
            .into_string()?
            .split("<version>")
            .skip(1)
            .filter_map(|t| t.split_once("</version>").map(|x| x.0.to_owned()))
            .collect(),
        "Quilt" | "Fabric" => arr(&json(&format!(
            "{}/game",
            if k == "Fabric" { FAB } else { QUILT }
        ))?)
        .iter()
        .filter(|r| r["stable"] == true)
        .map(|r| txt(&r["version"]).into())
        .collect(),
        "SpongeVanilla" | "SpongeForge" => json(&format!("{}?limit=150", sponge(k)))?["artifacts"]
            .as_object()
            .context("Missing Sponge versions")?
            .keys()
            .rev()
            .cloned()
            .collect(),
        "Mohist" => arr(&json(&format!("{MOH}/versions"))?)
            .iter()
            .map(|x| txt(&x["name"]).into())
            .collect(),
        "Arclight" => arr(&json(ARC)?["files"])
            .iter()
            .map(|x| txt(&x["name"]).into())
            .collect(),
        "Cardboard" => arr(&json(&format!("{MOD}/cardboard/version"))?)
            .iter()
            .flat_map(|r| arr(&r["game_versions"]))
            .map(|x| txt(x).into())
            .collect(),
        _ => bail!("This project requires a runnable local build."),
    };
    ordered(vs)
}
pub type Report<'a> = &'a dyn Fn(String, f32);
fn download(url: &str, hash: &str, p: &Path, report: Report) -> Result<()> {
    let response = request(url)?;
    let total = response
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let tmp = p.with_extension("part");
    let mut w = File::create(&tmp)?;
    let mut r = response.into_reader();
    let mut buf = vec![0; 128 * 1024];
    let mut n = 0u64;
    let mut h = Sha256::new();
    let mut h5 = Sha512::new();
    let mut last = Instant::now();
    loop {
        let got = r.read(&mut buf)?;
        if got == 0 {
            break;
        }
        n += got as u64;
        ensure!(n <= 1_500_000_000, "Unexpected download size");
        let data = &buf[..got];
        w.write_all(data)?;
        if hash.len() == 128 {
            h5.update(data)
        } else {
            h.update(data)
        }
        if last.elapsed().as_millis() >= 200 {
            let pct = if total == 0 {
                0.0
            } else {
                n as f32 / total as f32
            };
            report(
                format!(
                    "{}   •   {:.1} MB",
                    p.file_name().unwrap().to_string_lossy(),
                    n as f64 / 1e6
                ),
                pct,
            );
            last = Instant::now()
        }
    }
    ensure!(n > 0 && (total == 0 || total == n), "Incomplete download");
    let actual = if hash.len() == 128 {
        format!("{:x}", h5.finalize())
    } else {
        format!("{:x}", h.finalize())
    };
    ensure!(
        hash.is_empty() || actual.eq_ignore_ascii_case(hash),
        "Checksum mismatch. Download discarded."
    );
    w.sync_all()?;
    drop(w);
    fs::rename(tmp, p)?;
    Ok(())
}
pub fn java_path(root: &Path, v: u8) -> PathBuf {
    root.join(format!("java/{v}/bin/java.exe"))
}
pub fn verify_java(root: &Path, v: u8) -> Result<u64> {
    let dir = root.join(format!("java/{v}"));
    let hashes: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&fs::read(dir.join("checks.json"))?)?;
    ensure!(
        hashes.contains_key("bin/java.exe"),
        "Java executable missing"
    );
    for (k, h) in &hashes {
        ensure!(
            sha(&dir.join(safe(k)?))? == *h,
            "Java {v} failed verification • {k}"
        )
    }
    Ok(hashes.len() as u64)
}
pub fn java(root: &Path, v: u8, report: Report, force: bool) -> Result<PathBuf> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    ensure!(JAVA_VERSIONS.contains(&v), "Unsupported Java version");
    let exe = java_path(root, v);
    if !force && exe.is_file() && verify_java(root, v).is_ok() {
        return Ok(exe);
    }
    let parent = root.join("java");
    fs::create_dir_all(&parent)?;
    report(format!("Finding Temurin {v}"), 0.0);
    let mut pkg = V::Null;
    for ty in ["jre", "jdk"] {
        let url=format!("https://api.adoptium.net/v3/assets/latest/{v}/hotspot?architecture=x64&image_type={ty}&os=windows&vendor=eclipse");
        if let Ok(j) = json(&url) {
            pkg = j[0]["binary"]["package"].clone();
            if !pkg.is_null() {
                break;
            }
        }
    }
    ensure!(
        txt(&pkg["checksum"]).len() == 64,
        "Temurin {v} Windows x64 unavailable. Retry later."
    );
    let archive = parent.join(format!("java-{v}.zip"));
    download(txt(&pkg["link"]), txt(&pkg["checksum"]), &archive, report)?;
    report(format!("Checking Java {v}"), 0.0);
    let tmp = parent.join(format!("stage-{}", stamp()));
    unpack(&archive, &tmp)?;
    let dir = fs::read_dir(&tmp)?
        .filter_map(|r| r.ok().map(|e| e.path()))
        .find(|p| p.join("bin/java.exe").is_file())
        .context("No Java executable found")?;
    let mut hashes = std::collections::BTreeMap::new();
    walk(&dir, &mut |p, _| {
        hashes.insert(relative(&dir, p)?, sha(p)?);
        Ok(())
    })?;
    atomic(&dir.join("checks.json"), &serde_json::to_vec(&hashes)?)?;
    let dest = parent.join(v.to_string());
    let prev = parent.join(format!("old-{v}-{}", stamp()));
    if dest.exists() {
        fs::rename(&dest, &prev)?
    }
    if let Err(e) = fs::rename(&dir, &dest) {
        let _ = fs::rename(&prev, &dest);
        return Err(e.into());
    }
    let _ = fs::remove_dir_all(prev);
    let _ = fs::remove_dir(tmp);
    let _ = fs::remove_file(archive);
    Ok(exe)
}
fn direct(k: &str, v: &str) -> Result<(String, String)> {
    let s = k.to_lowercase();
    let plain = |url: String| Ok((url, String::new()));
    match k {
        "Paper" | "Velocity" | "Folia" | "Waterfall" => {
            let rows = json(&format!("{PAPER}/{s}/versions/{v}/builds"))?;
            let r = arr(&rows)
                .iter()
                .find(|r| r["channel"] == "STABLE")
                .or_else(|| arr(&rows).first())
                .context("No builds found")?;
            let a = &r["downloads"]["server:default"];
            Ok((txt(&a["url"]).into(), txt(&a["checksums"]["sha256"]).into()))
        }
        "Purpur" => plain(format!("{PUR}/{v}/latest/download")),
        "Leaves" => {
            let rows = json(&format!("{LV}/versions/{v}/builds"))?;
            let r = arr(&rows["builds"])
                .iter()
                .max_by_key(|r| r["build"].as_u64())
                .context("No builds found")?;
            let a = &r["downloads"]["application"];
            Ok((
                format!(
                    "{LV}/versions/{v}/builds/{}/downloads/{}",
                    r["build"],
                    txt(&a["name"])
                ),
                txt(&a["sha256"]).into(),
            ))
        }
        "DivineMC" => {
            let a = &json(&format!("{DV}/versions/{v}/builds/latest"))?["downloads"]["application"];
            Ok((txt(&a["url"]).into(), txt(&a["sha256"]).into()))
        }
        "Canvas" | "Pufferfish" => {
            let url = if k == "Canvas" {
                format!("{CAN}/{v}")
            } else {
                format!("{PF}/job/Pufferfish-{v}/lastSuccessfulBuild")
            };
            let rows = json(&format!("{url}/api/json"))?;
            let a = arr(&rows["artifacts"])
                .iter()
                .map(|a| txt(&a["relativePath"]))
                .find(|s| s.ends_with(".jar") && !s.contains("sources") && !s.contains("javadoc"))
                .context("Missing Jenkins artifact")?;
            plain(format!("{url}/artifact/{a}"))
        }
        "Cleanstone" | "Kettle" | "Magma" | "Pumpkin" | "Leaf" | "BungeeCord" | "Glowstone" => {
            let rel = json(&github(k))?;
            let a = arr(&rel)
                .iter()
                .find(|r| r["tag_name"] == v)
                .and_then(|r| gh_asset(k, r))
                .context("This release is no longer listed. Refresh versions.")?;
            Ok((
                txt(&a["browser_download_url"]).into(),
                txt(&a["digest"])
                    .strip_prefix("sha256:")
                    .unwrap_or("")
                    .into(),
            ))
        }
        "GeyserMC" => {
            let j = json(&format!("{GEY}/versions/{v}/builds/latest"))?;
            Ok((
                format!(
                    "{GEY}/versions/{v}/builds/{}/downloads/standalone",
                    j["build"]
                ),
                txt(&j["downloads"]["standalone"]["sha256"]).into(),
            ))
        }
        "Fabric" | "Cardboard" => {
            let loader = json(&format!("{FAB}/loader/{v}"))?;
            let install = json(&format!("{FAB}/installer"))?;
            let l = txt(&loader[0]["loader"]["version"]);
            let i = txt(&install[0]["version"]);
            ensure!(!l.is_empty() && !i.is_empty(), "No Fabric loader found");
            plain(format!("{FAB}/loader/{v}/{l}/{i}/server/jar"))
        }
        "Quilt" => {
            let j = json(&format!("{QUILT}/installer"))?;
            Ok((
                txt(&j[0]["url"]).into(),
                txt(&j[0]["hashes"]["sha256"]).into(),
            ))
        }
        "Forge" => {
            let promo = json(FORGE)?;
            let build = txt(&promo["promos"][format!("{v}-latest")]);
            ensure!(!build.is_empty(), "Unknown Forge build");
            plain(forge_url(v, build))
        }
        "NeoForge" => plain(format!("{NEO}/{v}/neoforge-{v}-installer.jar")),
        "Mohist" => {
            let j = json(&format!("{MOH}/{v}/builds"))?;
            let a = arr(&j)
                .iter()
                .max_by_key(|a| a["id"].as_u64())
                .context("Missing Mohist build")?;
            Ok((
                format!("{MOH}/{v}/builds/{}/download", a["id"]),
                txt(&a["file_sha256"]).into(),
            ))
        }
        "Arclight" => {
            for branch in ["latest-stable", "latest-snapshot"] {
                let url = format!("{ARC}/{v}/{branch}");
                if let Ok(j) = json(&url) {
                    for loader in ["neoforge", "forge", "fabric"] {
                        if arr(&j["files"]).iter().any(|f| f["name"] == loader) {
                            return plain(format!("{url}/{loader}"));
                        }
                    }
                }
            }
            bail!("No compatible Arclight build")
        }
        "SpongeForge" | "SpongeVanilla" => {
            let j = json(&format!("{}/{v}", sponge(k)))?;
            let file = arr(&j["assets"])
                .iter()
                .find(|a| a["classifier"] == "universal" && a["extension"] == "jar")
                .context("Missing universal jar")?;
            plain(txt(&file["downloadUrl"]).into())
        }
        "Cuberite" => plain("https://download.cuberite.org/windows-x86_64/Cuberite.zip".into()),
        _ => bail!("Select a local runnable JAR"),
    }
}
fn forge_url(v: &str, b: &str) -> String {
    format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{v}-{b}/forge-{v}-{b}-installer.jar")
}

fn add_mod(dir: &Path, id: &str, v: &str, seen: &mut Vec<String>, report: Report) -> Result<()> {
    ensure!(
        id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "Invalid dependency ID"
    );
    if seen.iter().any(|s| s == id) {
        return Ok(());
    }
    ensure!(seen.len() < 20, "Too many mod dependencies");
    seen.push(id.into());
    let j = json(&format!(
        "{MOD}/{id}/version?loaders=%5B%22fabric%22%5D&game_versions=%5B%22{v}%22%5D"
    ))?;
    let a = arr(&j)
        .iter()
        .find(|r| arr(&r["game_versions"]).iter().any(|g| g == v))
        .context("Missing compatible Fabric mod")?;
    let f = arr(&a["files"])
        .iter()
        .find(|x| x["primary"] == true)
        .context("Mod file missing")?;
    let hash = txt(&f["hashes"]["sha512"]);
    ensure!(hash.len() == 128, "Missing mod checksum");
    download(txt(&f["url"]), hash, &dir.join(format!("{id}.jar")), report)?;
    for d in arr(&a["dependencies"])
        .iter()
        .filter(|d| d["dependency_type"] == "required")
    {
        add_mod(dir, txt(&d["project_id"]), v, seen, report)?
    }
    Ok(())
}
pub fn provision(root: &Path, base: &Path, mut c: Config, report: Report) -> Result<Config> {
    let k = c.kind.as_str();
    let v = &c.version;
    let stage = base.join(format!("staging-{}", stamp()));
    fs::create_dir(&stage)?;
    struct Stage(PathBuf);
    impl Drop for Stage {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Stage(stage.clone());
    let dir = stage.join("files");
    fs::create_dir(&dir)?;
    let jvm = if c.java_needed() {
        java(root, c.java, report, false)?
    } else {
        PathBuf::new()
    };
    report(format!("Resolving {k} {v}"), 0.);
    let jar = dir.join("server.jar");
    let installer = stage.join("installer.jar");
    c.entry = "server.jar".into();
    if !c.local.is_empty() {
        if !c.java_needed() {
            c.entry = "server.exe".into()
        }
        if c.java_needed() && c.local.starts_with("https://") {
            download(&c.local, "", &jar, report)?;
        } else {
            fs::copy(&c.local, dir.join(&c.entry)).context("Cannot read local server file")?;
        }
    } else {
        ensure!(
            v.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ".-+_/".contains(ch))
                && !v.contains(".."),
            "Invalid build identifier"
        );
        let (url, hash) = direct(k, v)?;
        match k {
            "Pumpkin" => {
                c.entry = "server.exe".into();
                download(&url, &hash, &dir.join(&c.entry), report)?
            }
            "Cuberite" => {
                let zip = stage.join("cuberite.zip");
                download(&url, &hash, &zip, report)?;
                unpack(&zip, &dir)?;
                if dir.join("Server/Cuberite.exe").is_file() {
                    for e in fs::read_dir(dir.join("Server"))? {
                        let e = e?;
                        fs::rename(e.path(), dir.join(e.file_name()))?
                    }
                }
                c.entry = "Cuberite.exe".into()
            }
            "Forge" | "NeoForge" | "SpongeForge" | "Quilt" => {
                if k == "SpongeForge" {
                    fs::create_dir_all(dir.join("mods"))?;
                    download(&url, &hash, &dir.join("mods/spongeforge.jar"), report)?;
                    let mut parts = v.split('-');
                    let mc = parts.next().context("Missing MC version")?;
                    let build = parts.next().context("Missing Forge version")?;
                    download(&forge_url(mc, build), "", &installer, report)?
                } else {
                    download(&url, &hash, &installer, report)?
                }
                zip::ZipArchive::new(File::open(&installer)?)?;
                report(format!("Installing {k} libraries"), 0.);
                let log = File::create(base.join("installer.log"))?;
                let mut cmd = hidden(&jvm);
                cmd.arg("-jar")
                    .arg(&installer)
                    .stdout(log.try_clone()?)
                    .stderr(log);
                if k == "Quilt" {
                    cmd.current_dir(&stage)
                        .args(["install", "server", v, "--download-server"]);
                } else {
                    cmd.current_dir(&dir).arg("--installServer");
                }
                ensure!(
                    cmd.status()?.success(),
                    "Installer failed. See installer.log in the profile folder."
                );
                if k == "Quilt" {
                    for e in fs::read_dir(stage.join("server"))? {
                        let e = e?;
                        fs::rename(e.path(), dir.join(e.file_name()))?
                    }
                    c.entry = "quilt-server-launch.jar".into()
                } else {
                    c.entry.clear();
                    walk(&dir.join("libraries"), &mut |p, _| {
                        if p.ends_with("win_args.txt") {
                            c.entry = relative(&dir, p)?
                        }
                        Ok(())
                    })?;
                }
            }
            _ => {
                download(&url, &hash, &jar, report)?;
                if k == "Kettle" {
                    let rel = json(&github(k))?;
                    let assets = &arr(&rel)
                        .iter()
                        .find(|r| r["tag_name"] == *v)
                        .context("Kettle release missing")?["assets"];
                    let lib = arr(assets)
                        .iter()
                        .find(|f| f["name"] == "libraries.zip")
                        .context("Kettle libraries unavailable")?;
                    let target = stage.join("libraries.zip");
                    download(
                        txt(&lib["browser_download_url"]),
                        txt(&lib["digest"]).strip_prefix("sha256:").unwrap_or(""),
                        &target,
                        report,
                    )?;
                    unpack(&target, &dir)?;
                }
                if k == "Cardboard" {
                    fs::create_dir_all(dir.join("mods"))?;
                    add_mod(&dir.join("mods"), "cardboard", v, &mut vec![], report)?;
                }
            }
        }
    }
    report("Verifying installation".into(), 0.95);
    let launch = dir.join(safe(&c.entry)?);
    ensure!(launch.is_file(), "No runnable server found");
    if !c.java_needed() {
        let mut magic = [0; 2];
        File::open(&launch)?.read_exact(&mut magic)?;
        ensure!(magic == *b"MZ", "Invalid Windows binary")
    } else if c.entry.ends_with(".jar") {
        let mut z = zip::ZipArchive::new(File::open(&launch)?)?;
        let mut s = String::new();
        z.by_name("META-INF/MANIFEST.MF")?
            .take(1024 * 1024)
            .read_to_string(&mut s)?;
        ensure!(
            s.to_lowercase().contains("main-class:"),
            "This JAR is a library. Choose a runnable server JAR."
        )
    }
    c.pins.clear();
    walk(&dir, &mut |p, _| {
        if p == launch || p.extension().is_some_and(|e| e == "jar") {
            c.pins.insert(relative(&dir, p)?, sha(p)?);
        }
        Ok(())
    })?;
    c.set_net(&stage)?;
    if c.eula && c.props() {
        atomic(&dir.join("eula.txt"), b"eula=true\r\n")?
    }
    let target = base.join("files");
    if target.exists() {
        ensure!(
            fs::read_dir(&target)?.next().is_none(),
            "Existing server files were preserved. Create a separate profile to install."
        );
        fs::remove_dir(&target)?
    }
    fs::rename(dir, &target)?;
    c.local.clear();
    c.ready = true;
    c.save(base)?;
    activity(base, "Installation completed");
    Ok(c)
}

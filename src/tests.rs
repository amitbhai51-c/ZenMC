use super::*;
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "zenmc-test-{}-{:?}-{}",
            std::process::id(),
            thread::current().id(),
            stamp()
        ));
        fs::create_dir_all(path.join("files")).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn properties_round_trip() -> Result<()> {
    let dir = Temp::new();
    let p = dir.0.join("files/server.properties");
    fs::write(
        &p,
        b"# world\r\nmotd=hello\r\nserver-ip=\nserver-port=25441\n",
    )?;
    let mut c = Config::defaults();
    c.net(&dir.0);
    assert_eq!(c.port, 25441);
    assert_eq!(c.host, "0.0.0.0");
    c.host = "127.0.0.1".into();
    c.port = 25565;
    c.set_net(&dir.0)?;
    c.save(&dir.0)?;
    assert_eq!(read_profile(&dir.0)?.host, "127.0.0.1");
    assert_eq!(
        fs::read_to_string(p)?,
        "# world\r\nmotd=hello\r\nserver-ip=127.0.0.1\r\nserver-port=25565\r\n"
    );
    Ok(())
}
#[test]
fn full_backup_corrupt_detect_restore() -> Result<()> {
    let dir = Temp::new();
    let p = dir.0.join("files");
    fs::create_dir(p.join("world"))?;
    fs::write(p.join("world/level.dat"), b"level")?;
    fs::write(p.join("app.bin"), b"good")?;
    let mut c = Config::defaults();
    c.entry = "app.bin".into();
    c.ready = true;
    c.pins.insert(c.entry.clone(), sha(&p.join("app.bin"))?);
    let name = backup(&dir.0)?;
    fs::write(p.join("app.bin"), b"bad")?;
    assert!(verify(&dir.0, &c).is_err());
    restore(&dir.0, &name, &c)?;
    assert_eq!(verify(&dir.0, &c)?, (2, 9));
    assert_eq!(fs::read(p.join("world/level.dat"))?, b"level");
    assert!(fs::read_dir(&dir.0)?
        .flatten()
        .any(|f| f.file_name().to_string_lossy().starts_with("previous-")));
    Ok(())
}
#[test]
fn malformed_archive() -> Result<()> {
    let dir = Temp::new();
    let p = dir.0.join("bad.zip");
    let mut z = zip::ZipWriter::new(File::create(&p)?);
    z.start_file("../outside.txt", zip::write::FileOptions::default())?;
    z.write_all(b"x")?;
    z.finish()?;
    assert!(unpack(&p, &dir.0.join("files")).is_err());
    assert!(!dir.0.join("outside.txt").exists());
    assert!(safe("C:/test").is_err());
    Ok(())
}
#[test]
fn tps_lines() {
    assert_eq!(
        parse_tps(&clean(
            "\u{1b}[m[12:40:11 INFO]: TPS from last 1m, 5m, 15m: §a*20.0, 19.99, 19.99"
        )),
        Some(20.)
    );
    assert_eq!(parse_tps("Player joined the game"), None);
    assert_eq!(parse_tps("[main] TPS: 18.35"), Some(18.35));
}
#[test]
fn catalog_coverage() {
    let types = GROUPS
        .iter()
        .flat_map(|(_, a)| a.iter().copied())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(types.len(), 31);
    assert_eq!(types.iter().filter(|k| !manual(k)).count(), 27);
}
#[test]
fn local_server_install() -> Result<()> {
    let d = Temp::new();
    let c = Config {
        kind: "Pumpkin".into(),
        version: "test".into(),
        local: d.0.join("custom.exe").display().to_string(),
        ..Config::defaults()
    };
    fs::write(&c.local, b"MZtest")?;
    let c = provision(&d.0, &d.0, c, &|_, _| {})?;
    assert_eq!(c.entry, "server.exe");
    assert!(c.ready);
    verify(&d.0, &c)?;
    Ok(())
}
#[cfg(unix)]
#[test]
fn process_console_stop() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let d = Temp::new();
    let c = Config {
        kind: "Pumpkin".into(),
        entry: "test".into(),
        ready: true,
        ..Config::defaults()
    };
    let p = d.0.join("files/test");
    fs::write(&p,b"#!/bin/sh\nwhile read line; do if [ \"$line\" = stop ]; then exit 0; fi; echo \"Got $line\"; done\n")?;
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755))?;
    let l = Shared::default();
    start(
        d.0.clone(),
        d.0.clone(),
        c,
        l.clone(),
        egui::Context::default(),
    );
    let tx = l.lock().unwrap().tx.clone().unwrap();
    tx.send(Action::Input("list".into())).unwrap();
    for _ in 0..100 {
        if l.lock().unwrap().output.iter().any(|s| s == "Got list") {
            break;
        }
        thread::sleep(Duration::from_millis(20))
    }
    assert!(l.lock().unwrap().output.iter().any(|s| s == "Got list"));
    tx.send(Action::Stop(false)).unwrap();
    for _ in 0..100 {
        if l.lock().unwrap().idle() {
            break;
        }
        thread::sleep(Duration::from_millis(20))
    }
    let a = l.lock().unwrap();
    assert!(a.idle());
    assert_eq!(a.problem, "");
    Ok(())
}
#[test]
fn render_pages() -> Result<()> {
    let d = Temp::new();
    let ctx = egui::Context::default();
    let mut a = App::new(&ctx, d.0.clone());
    let mut textures = std::collections::HashMap::new();
    for page in [
        "home",
        "cards",
        "choose",
        "specs",
        "console",
        "utilization",
        "network",
        "java",
        "scan",
    ] {
        match page {
            "cards" => {
                let mut c = Config::defaults();
                c.name = "Demo server".into();
                c.version = "1.21.11".into();
                c.ready = true;
                c.eula = true;
                a.servers.push(Server {
                    c: c.clone(),
                    live: Shared::default(),
                    base: d.0.clone(),
                });
                a.draft = c;
            }
            "choose" => {
                a.draft.name = "Survival".into();
                a.page = Page::Choose;
                a.versions = vec!["1.21.11".into()];
            }
            "specs" => a.page = Page::Specs,
            "console" => a.select(0),
            "utilization" => a.tab = 1,
            "network" => a.tab = 3,
            "java" => a.page = Page::Java,
            "scan" => a.page = Page::Scan,
            _ => {}
        }
        for pass in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120., 760.))),
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| a.view(ctx));
            assert!(!out.shapes.is_empty());
            if let Ok(path) = std::env::var("ZENMC_RENDER") {
                for (id, delta) in out.textures_delta.set {
                    let [w, h] = delta.image.size();
                    let pix = match &delta.image {
                        egui::ImageData::Color(col) => col.pixels.clone(),
                        egui::ImageData::Font(f) => f.srgba_pixels(None).collect::<Vec<_>>(),
                    };
                    if let Some([x, y]) = delta.pos {
                        let (stride, target): &mut (usize, Vec<Color32>) =
                            textures.get_mut(&id).unwrap();
                        for row in 0..h {
                            let i = (row + y) * (*stride) + x;
                            target[i..i + w].copy_from_slice(&pix[row * w..(row + 1) * w]);
                        }
                    } else {
                        textures.insert(id, (w, pix));
                    }
                }
                if pass == 2 {
                    let mut img = image::RgbImage::new(1120, 760);
                    for prim in ctx.tessellate(out.shapes, out.pixels_per_point) {
                        let egui::epaint::Primitive::Mesh(mesh) = prim.primitive else {
                            continue;
                        };
                        let (w, tex) = &textures[&mesh.texture_id];
                        let th = tex.len() / w;
                        for tri in mesh.indices.chunks_exact(3) {
                            let v = |i: usize| mesh.vertices[tri[i] as usize];
                            let (a, b, c) = (v(0), v(1), v(2));
                            let area = Rect::from_two_pos(a.pos, b.pos)
                                .union(Rect::from_min_max(c.pos, c.pos))
                                .intersect(prim.clip_rect);
                            let e = b.pos - a.pos;
                            let f = c.pos - a.pos;
                            let det = e.x * f.y - e.y * f.x;
                            if det.abs() < 1e-6 {
                                continue;
                            }
                            for y in area.min.y.max(0.) as u32..area.max.y.ceil().min(760.) as u32 {
                                for x in
                                    area.min.x.max(0.) as u32..area.max.x.ceil().min(1120.) as u32
                                {
                                    let g = Pos2::new(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                                    let i = (g.x * f.y - g.y * f.x) / det;
                                    let j = (g.y * e.x - g.x * e.y) / det;
                                    let k = 1. - i - j;
                                    if i < 0. || j < 0. || k < 0. {
                                        continue;
                                    }
                                    let uv = a.uv.to_vec2() * k
                                        + b.uv.to_vec2() * i
                                        + c.uv.to_vec2() * j;
                                    let val = tex[((uv.y * th as f32) as usize).min(th - 1) * w
                                        + ((uv.x * *w as f32) as usize).min(*w - 1)]
                                    .to_array();
                                    let src = |n: usize| {
                                        val[n] as f32 / 255.
                                            * (a.color[n] as f32 * k
                                                + b.color[n] as f32 * i
                                                + c.color[n] as f32 * j)
                                    };
                                    let p = img.get_pixel_mut(x, y);
                                    for n in 0..3 {
                                        p[n] = (src(n) + (1. - src(3) / 255.) * p[n] as f32) as u8;
                                    }
                                }
                            }
                        }
                    }
                    img.save(format!("{path}/{page}.png"))?;
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "Requires a Windows Temurin ZIP and a Paper JAR in ZENMC_FIXTURES"]
fn paper_java_integration() -> Result<()> {
    let fixtures = PathBuf::from(std::env::var_os("ZENMC_FIXTURES").context("Missing test files")?);
    let tmp = Temp::new();
    let base = tmp.0.join("server-1");
    fs::create_dir_all(&base)?;
    let tmp_java = tmp.0.join("unpacked");
    unpack(&fixtures.join("jre21.zip"), &tmp_java)?;
    let tree = fs::read_dir(&tmp_java)?
        .next()
        .context("Empty archive")??
        .path();
    let java_dir = tmp.0.join("java/21");
    fs::create_dir(tmp.0.join("java"))?;
    fs::rename(tree, &java_dir)?;
    let mut sums = std::collections::BTreeMap::new();
    walk(&java_dir, &mut |p, _| {
        sums.insert(relative(&java_dir, p)?, sha(p)?);
        Ok(())
    })?;
    assert!(sums.len() > 100);
    atomic(&java_dir.join("checks.json"), &serde_json::to_vec(&sums)?)?;
    let mut c = Config::defaults();
    c.name = "Paper QA".into();
    c.version = "1.21.11".into();
    c.local = fixtures.join("paper.jar").display().to_string();
    let c = provision(&tmp.0, &base, c, &|_, _| {})?;
    assert_eq!(read_profile(&base)?.name, "Paper QA");
    assert_eq!(c.entry, "server.jar");
    assert!(verify(&base, &c)?.1 > 50_000_000);
    assert!(!base.join("files/eula.txt").exists());
    fs::write(java_path(&tmp.0, 21), b"broken")?;
    assert!(verify_java(&tmp.0, 21).is_err());
    Ok(())
}
#[test]
fn runtime_defaults() {
    assert_eq!(recommended("Paper", "26.4.1"), 25);
    assert_eq!(recommended("Fabric", "1.21.11"), 21);
    assert_eq!(recommended("Kettle", "legacy"), 8);
    assert_eq!(recommended("Forge", "1.20.1"), 17);
}

use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/zen.ico");
    println!("cargo:rerun-if-changed=assets/zen.manifest");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let output = if target.ends_with("gnu") {
        dir.join("app.o")
    } else {
        dir.join("app.res")
    };
    let mut cmd = if target.ends_with("gnu") {
        let mut c = Command::new(if cfg!(windows) {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        });
        c.args(["-i", "app.rc", "-O", "coff", "-o"]);
        c
    } else {
        let mut c = Command::new("rc.exe");
        c.arg("/fo");
        c
    };
    cmd.arg(&output);
    if !target.ends_with("gnu") {
        cmd.arg("app.rc");
    }
    assert!(cmd
        .current_dir("assets")
        .status()
        .expect("Windows resource compiler missing")
        .success());
    println!("cargo:rustc-link-arg-bins={}", output.display());
}

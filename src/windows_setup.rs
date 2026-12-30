#![allow(unused_imports)]
use anyhow::{Context, Result};
use std::{fs, path::PathBuf, process::Command};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::{Com::*, Registry::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
fn home(name: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os(name).context("Windows profile unavailable")?,
    ))
}
pub fn program() -> Result<PathBuf> {
    Ok(home("LOCALAPPDATA")?.join("Programs/ZenMC"))
}
fn link() -> Result<PathBuf> {
    Ok(home("APPDATA")?.join("Microsoft/Windows/Start Menu/Programs/ZenMC.lnk"))
}
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ZenMC";
#[cfg(feature = "installer")]
pub fn install(payload: &[u8]) -> Result<()> {
    use sha2::{Digest, Sha256};
    let dir = program()?;
    fs::create_dir_all(&dir)?;
    let path = dir.join("ZenMC.exe");
    let stage = dir.join("ZenMC.new");
    fs::write(&stage, payload)?;
    let hash = Sha256::digest(payload);
    anyhow::ensure!(
        Sha256::digest(fs::read(&stage)?) == hash,
        "Installer file check failed"
    );
    fs::rename(stage, &path).context("Close ZenMC before installing an update")?;
    fs::write(path.with_extension("sha256"), format!("{hash:x}"))?;
    fs::write(dir.join("Inter-OFL.txt"), include_str!("../assets/OFL.txt"))?;
    fs::write(
        dir.join("THIRD-PARTY.txt"),
        include_str!("../THIRD-PARTY.txt"),
    )?;
    fs::write(dir.join("README.md"), include_str!("../README.md"))?;
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shortcut.SetPath(&HSTRING::from(path.as_path()))?;
        shortcut.SetWorkingDirectory(&HSTRING::from(dir.as_path()))?;
        shortcut.SetIconLocation(&HSTRING::from(path.as_path()), 0)?;
        let persist: IPersistFile = shortcut.cast()?;
        let lnk = link()?;
        fs::create_dir_all(lnk.parent().unwrap())?;
        persist.Save(&HSTRING::from(lnk.as_path()), true)?;
        drop(persist);
        drop(shortcut);
        if init.is_ok() {
            CoUninitialize()
        }
        let mut key = HKEY::default();
        RegCreateKeyW(HKEY_CURRENT_USER, &HSTRING::from(KEY), &mut key).ok()?;
        for (name, value) in [
            ("DisplayName", "ZenMC".to_owned()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
            ("DisplayIcon", path.display().to_string()),
            (
                "UninstallString",
                format!("\"{}\" --uninstall", path.display()),
            ),
        ] {
            let b = value
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>();
            RegSetValueExW(key, &HSTRING::from(name), 0, REG_SZ, Some(&b)).ok()?;
        }
        RegCloseKey(key).ok()?;
    }
    Command::new(path).current_dir(dir).spawn()?;
    Ok(())
}
pub fn uninstall() -> bool {
    let Some(arg) = std::env::args().nth(1) else {
        return false;
    };
    if arg != "--uninstall" && arg != "--remove" {
        return false;
    }
    let result = (|| -> Result<()> {
        let dir = program()?;
        let exe = dir.join("ZenMC.exe");
        let myself = std::env::current_exe()?;
        if arg == "--uninstall" {
            if unsafe {
                MessageBoxW(None,&HSTRING::from("Remove ZenMC? Servers, backups and Java will be kept in your local ZenMC data folder."),&HSTRING::from("Uninstall ZenMC"),MB_YESNO|MB_ICONQUESTION)
            } != IDYES
            {
                return Ok(());
            }
            let helper =
                std::env::temp_dir().join(format!("ZenMC-Remove-{}.exe", std::process::id()));
            fs::copy(&myself, &helper)?;
            Command::new(&helper).arg("--remove").spawn()?;
            return Ok(());
        }
        for _ in 0..40 {
            if !exe.exists() || fs::remove_file(&exe).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        anyhow::ensure!(!exe.exists(), "Close ZenMC and try again.");
        let _ = fs::remove_file(link()?);
        let _ = fs::remove_file(exe.with_extension("sha256"));
        let _ = fs::remove_file(dir.join("Inter-OFL.txt"));
        let _ = fs::remove_file(dir.join("THIRD-PARTY.txt"));
        let _ = fs::remove_file(dir.join("README.md"));
        let _ = fs::remove_dir(&dir);
        unsafe {
            RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(KEY)).ok()?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(e.to_string()),
                &HSTRING::from("ZenMC"),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    true
}

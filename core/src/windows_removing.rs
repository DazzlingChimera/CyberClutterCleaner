//! Removing old browsers with their own uninstallers, and what they saved if the person asks for that.
use crate::facts::Read;
use crate::oldbrowsers::{self, Base, How, OldBrowser, Program, Start};
use crate::windows_common::*;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use winreg::enums::*;

pub fn installed() -> Read<Vec<OldBrowser>> {
    let mut all = vec![];
    for (root, flags) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, 0)] {
        for (_, k) in subkeys(root as isize, UNINSTALL, flags)? {
            let text = |name| k.get_value::<String, _>(name).unwrap_or_default();
            all.push(Program { name: text("DisplayName"), uninstall: text("UninstallString") });
        }
    }
    let store: Vec<String> = subkeys(HKEY_CURRENT_USER as isize, STORE_APPS, 0)?.into_iter().map(|(n, _)| n).collect();
    Ok(oldbrowsers::find(&all, &store))
}

fn here(id: &str) -> Read<Option<OldBrowser>> { Ok(installed()?.into_iter().find(|b| b.id == id)) }

/// Start the browser's own uninstaller, as the person and not as an administrator. It asks Windows for permission
/// itself if it needs to. Answers with `true` once the browser is gone, or `false` when it has a window to follow.
pub fn remove(id: &str) -> Read<bool> {
    if !crate::setup_system::has_firefox()? { return Err("Set up Firefox first, so you still have a browser.".into()); }
    let Some(b) = here(id)? else { return Ok(true) };
    if !matches!(b.how, How::Quiet | How::Window) { return Err(format!("{} can only be removed in Windows' Settings.", b.name)); }
    let odd = || format!("We couldn't find the uninstaller for {}. Remove it in Windows' Settings, under Installed apps.", b.name);
    let mut command = match oldbrowsers::start(&b).ok_or_else(odd)? {
        Start::Msi(args) => { let mut c = Command::new(system_folder()?.join("msiexec.exe")); c.raw_arg(args); c }
        Start::Program { file, rest } => {
            let file = PathBuf::from(file);
            if !file.is_absolute() || !file.is_file() { return Err(odd()); }
            let mut c = Command::new(file);
            c.raw_arg(rest);
            c
        }
    };
    // Not from our own folder, and not from the browser's, which is about to go.
    let mut running = command.current_dir(system_folder()?).spawn().map_err(|e| format!("{} couldn't be removed ({e}).", b.name))?;
    if b.how == How::Window { return Ok(false); }
    let until = Instant::now() + Duration::from_secs(5 * 60);
    while running.try_wait().map_err(say)?.is_none() {
        if Instant::now() > until { return Err(format!("Removing {} is taking too long. Restart the computer, then look again.", b.name)); }
        std::thread::sleep(Duration::from_millis(300));
    }
    // It can finish a moment after its first part closes.
    for _ in 0..30 {
        if here(id)?.is_none() { return Ok(true); }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(format!("{} is still here. If you chose No when Windows asked, press the button again and choose Yes.", b.name))
}

/// The folder with what a browser saved, and the name it gets while it's being deleted.
fn folders(id: &str) -> Read<Option<(PathBuf, PathBuf)>> {
    let Some((base, inside)) = oldbrowsers::saved(id) else { return Ok(None) };
    let name = match base { Base::Local => "LOCALAPPDATA", Base::Roaming => "APPDATA" };
    let base = PathBuf::from(std::env::var_os(name).ok_or(format!("{name} is not set"))?);
    if !base.is_absolute() { return Err(format!("{name} is not a folder")); }
    let folder = base.join(inside);
    let mut going = folder.clone().into_os_string();
    going.push(" (deleting)");
    Ok(Some((folder, going.into())))
}

/// Whether passwords, history and so on from this browser are still on the computer.
pub fn left_behind(id: &str) -> Read<bool> {
    // Every browser built on Chromium keeps this file, so its folder is what we think it is.
    Ok(folders(id)?.is_some_and(|(folder, going)| folder.join("Local State").is_file() || going.is_dir()))
}

/// Delete what a removed browser saved, for good. Refuses while the browser is still installed.
pub fn delete_left_behind(id: &str) -> Read<()> {
    if here(id)?.is_some() { return Err("Remove the browser first.".into()); }
    let Some((folder, going)) = folders(id)? else { return Err("We don't know where this browser kept its things.".into()) };
    let stuck = |e: std::io::Error| format!("Some of it is still in use, so it couldn't all be deleted. Restart the computer, then try again. Reason: {e}");
    if going.is_dir() { std::fs::remove_dir_all(&going).map_err(stuck)?; }
    if !folder.join("Local State").is_file() { return Ok(()); }
    // Renaming fails if anything is in use, before a single file is gone.
    std::fs::rename(&folder, &going).map_err(stuck)?;
    std::fs::remove_dir_all(&going).map_err(stuck)
}

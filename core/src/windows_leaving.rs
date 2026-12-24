//! Removing the app from the computer.
use crate::facts::Read;
use crate::windows_common::*;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;

const NO_WINDOW: u32 = 0x0800_0000;
const FIXED_DRIVE: u32 = 3;

/// Whether the program is on this computer's own drive. A copy on a USB stick is probably meant for the next person too.
pub fn can_remove() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let Some(std::path::Component::Prefix(drive)) = me.components().next() else { return false };
    let root = HSTRING::from(format!(r"{}\", drive.as_os_str().to_string_lossy()));
    unsafe { GetDriveTypeW(&root) == FIXED_DRIVE }
}

/// Windows can't delete a program while it runs. This leaves a small command waiting for it to close, which
/// deletes the program and `scratch`, then ends by itself. It gives up after about a minute.
pub fn remove_after_closing(scratch: &Path) -> Read<()> {
    let system = system_folder()?;
    // The names travel as settings, so no letter in them can be taken for a command.
    const WAIT: &str = r#"for /l %i in (1,1,60) do (ping.exe -n 2 127.0.0.1 >nul & (if defined CCC_EXE del /f /q "!CCC_EXE!") & rd /s /q "!CCC_SCRATCH!" & if not exist "!CCC_SCRATCH!" if not exist "!CCC_EXE!" exit)"#;
    let mut wait = Command::new(system.join("cmd.exe"));
    wait.raw_arg(format!("/d /v:on /c \"{WAIT}\"")).current_dir(&system).env("CCC_SCRATCH", scratch).env_remove("CCC_EXE").creation_flags(NO_WINDOW);
    if can_remove() { wait.env("CCC_EXE", std::env::current_exe().map_err(say)?); }
    wait.spawn().map(|_| ()).map_err(|e| format!("The app couldn't remove itself ({e}). Close it, then delete it yourself."))
}

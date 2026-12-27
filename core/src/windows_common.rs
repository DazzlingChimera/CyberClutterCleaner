//! Small pieces shared by the part that reads Windows and the part that changes it.
use crate::facts::Read;
use std::path::PathBuf;
use windows::core::{GUID, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use winreg::enums::*;
use winreg::RegKey;

pub fn say<E: std::fmt::Display>(e: E) -> String { e.to_string().trim().to_string() }

pub fn missing(e: &std::io::Error) -> bool { e.kind() == std::io::ErrorKind::NotFound }

pub const STORE_APPS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// Names of the keys under `path`. A missing key is an empty list; a blocked one is an error.
pub fn subkeys(root: isize, path: &str, flags: u32) -> Read<Vec<(String, RegKey)>> {
    let key = match RegKey::predef(root as _).open_subkey_with_flags(path, KEY_READ | flags) {
        Ok(k) => k,
        Err(e) if missing(&e) => return Ok(vec![]),
        Err(e) => return Err(say(e)),
    };
    let mut out = vec![];
    for name in key.enum_keys() {
        let name = name.map_err(say)?;
        match key.open_subkey_with_flags(&name, KEY_READ | flags) {
            Ok(k) => out.push((name, k)),
            Err(e) if missing(&e) => {} // removed while we were looking
            Err(e) => return Err(say(e)),
        }
    }
    Ok(out)
}

pub const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

pub fn programs() -> Read<Vec<String>> {
    let mut out = vec![];
    for (root, flags) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, 0)] {
        for (_, k) in subkeys(root as isize, UNINSTALL, flags)? {
            if let Ok(name) = k.get_value::<String, _>("DisplayName") { out.push(name); }
        }
    }
    out.extend(subkeys(HKEY_CURRENT_USER as isize, STORE_APPS, 0)?.into_iter().map(|(n, _)| n));
    Ok(out)
}

pub fn running() -> Read<Vec<String>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(say)?;
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut out = vec![];
        let first = Process32FirstW(snap, &mut e);
        let mut more = first.is_ok();
        while more {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push(String::from_utf16_lossy(&e.szExeFile[..len]));
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
        first.map_err(say)?;
        Ok(out)
    }
}

pub fn known_folder(id: &GUID) -> Read<PathBuf> {
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(say)?;
        let text = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        text.map(PathBuf::from).map_err(say)
    }
}

/// Windows' own folder, asked from Windows and not from settings another program could change.
pub fn system_folder() -> Read<PathBuf> {
    let mut buffer = [0u16; 260];
    match unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize {
        n if n > 0 && n < buffer.len() => Ok(String::from_utf16_lossy(&buffer[..n]).into()),
        _ => Err("Windows' folder wasn't found".into()),
    }
}

//! Setting up Firefox on Windows. The only file that changes anything on the computer.
use crate::browsers;
use crate::facts::Read;
use crate::firefox::*;
use crate::undo::{Raw, Store, POLICY};
use crate::windows_common::*;
use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{w, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const NO_WINDOW: u32 = 0x0800_0000;

/// One half of the registry: the whole computer's, or this person's.
struct Registry(RegKey);

fn whole_computer() -> Registry { Registry(RegKey::predef(HKEY_LOCAL_MACHINE)) }
fn this_person() -> Registry { Registry(RegKey::predef(HKEY_CURRENT_USER)) }

fn kind(n: u32) -> Read<RegType> {
    [REG_NONE, REG_SZ, REG_EXPAND_SZ, REG_BINARY, REG_DWORD, REG_DWORD_BIG_ENDIAN, REG_LINK, REG_MULTI_SZ, REG_QWORD]
        .into_iter().find(|t| t.clone() as u32 == n).ok_or("unknown kind of setting".into())
}

impl Registry {
    fn open(&self, key: &str, access: u32) -> Read<Option<RegKey>> {
        match self.0.open_subkey_with_flags(key, access | KEY_WOW64_64KEY) {
            Ok(k) => Ok(Some(k)),
            Err(e) if missing(&e) => Ok(None),
            Err(e) => Err(say(e)),
        }
    }
}

impl Store for Registry {
    fn get(&self, key: &str, name: &str) -> Read<Option<Raw>> {
        let Some(k) = self.open(key, KEY_READ)? else { return Ok(None) };
        match k.get_raw_value(name) {
            Ok(v) => Ok(Some(Raw { kind: v.vtype as u32, bytes: v.bytes.into_owned() })),
            Err(e) if missing(&e) => Ok(None),
            Err(e) => Err(say(e)),
        }
    }
    fn names(&self, key: &str) -> Read<Option<Vec<String>>> {
        let Some(k) = self.open(key, KEY_READ)? else { return Ok(None) };
        let mut all = vec![];
        for n in k.enum_keys() { all.push(n.map_err(say)?); }
        for v in k.enum_values() { all.push(v.map_err(say)?.0); }
        Ok(Some(all))
    }
    fn create(&mut self, key: &str) -> Read<()> {
        self.0.create_subkey_with_flags(key, KEY_WRITE | KEY_WOW64_64KEY).map(|_| ()).map_err(say)
    }
    fn set(&mut self, key: &str, name: &str, value: &Raw) -> Read<()> {
        let k = self.open(key, KEY_WRITE)?.ok_or("the place for this setting is gone")?;
        k.set_raw_value(name, &RegValue { bytes: (&value.bytes[..]).into(), vtype: kind(value.kind)? }).map_err(say)
    }
    fn delete(&mut self, key: &str, name: &str) -> Read<()> {
        let Some(k) = self.open(key, KEY_WRITE)? else { return Ok(()) };
        match k.delete_value(name) {
            Err(e) if !missing(&e) => Err(say(e)),
            _ => Ok(()),
        }
    }
    fn delete_empty_key(&mut self, key: &str) -> Read<()> {
        // Windows deletes a key together with its values, so look first.
        if self.names(key)?.is_none_or(|n| !n.is_empty()) { return Ok(()); }
        self.0.delete_subkey_with_flags(key, KEY_WOW64_64KEY).map_err(say)
    }
}

const STORE_FIREFOX: &str = "Mozilla.Firefox_n80bbvh6b1yt2";

fn folder(name: &str) -> Read<PathBuf> { std::env::var_os(name).map(PathBuf::from).ok_or(format!("{name} is not set")) }

/// Where Firefox is, and its main version number.
fn find_firefox() -> Read<Option<(PathBuf, u32)>> {
    let mut places: Vec<PathBuf> = vec![];
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let k = Registry(RegKey::predef(root)).open(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\firefox.exe", KEY_READ)?;
        if let Some(path) = k.and_then(|k| k.get_value::<String, _>("").ok()) { places.push(path.trim_matches('"').into()); }
    }
    for base in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Ok(base) = folder(base) { places.push(base.join(r"Mozilla Firefox\firefox.exe")); }
    }
    for exe in places {
        if !exe.is_file() { continue; }
        let ini = std::fs::read_to_string(exe.with_file_name("application.ini")).map_err(say)?;
        let version = ini.lines().find_map(|l| l.strip_prefix("Version=")).and_then(main_version).ok_or("no version number")?;
        return Ok(Some((exe, version)));
    }
    // The Microsoft Store's copy hides its folder, but has its version in its name.
    for (name, _) in subkeys(HKEY_CURRENT_USER as isize, STORE_APPS, 0)? {
        if let Some(rest) = name.strip_prefix("Mozilla.Firefox_") {
            let version = main_version(rest).ok_or("no version number")?;
            return Ok(Some((folder("LOCALAPPDATA")?.join(r"Microsoft\WindowsApps\firefox.exe"), version)));
        }
    }
    Ok(None)
}

fn main_version(text: &str) -> Option<u32> { text.split('.').next()?.trim().parse().ok() }

fn firefox_roots() -> Read<[PathBuf; 2]> {
    Ok([folder("APPDATA")?.join(r"Mozilla\Firefox"),
        folder("LOCALAPPDATA")?.join(format!(r"Packages\{STORE_FIREFOX}\LocalCache\Roaming\Mozilla\Firefox"))])
}

fn choices() -> Read<browsers::Profiles> {
    let mut all = browsers::Profiles::default();
    for root in firefox_roots()? {
        let one = browsers::firefox_choices(&root)?;
        all.addons.extend(one.addons);
        all.own.extend(one.own);
    }
    Ok(all)
}

/// Names of Firefox rules kept somewhere other than where we write.
fn rules_elsewhere(exe: Option<&Path>) -> Read<BTreeSet<String>> {
    let mut all: BTreeSet<String> = this_person().names(POLICY)?.unwrap_or_default().into_iter().collect();
    let Some(exe) = exe else { return Ok(all) };
    match std::fs::read_to_string(exe.with_file_name("distribution").join("policies.json")) {
        Ok(text) => {
            let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "unreadable rules file")?;
            all.extend(v["policies"].as_object().ok_or("unreadable rules file")?.keys().cloned());
            Ok(all)
        }
        Err(e) if missing(&e) => Ok(all),
        Err(e) => Err(say(e)),
    }
}

fn firefox_running() -> Read<bool> { Ok(running()?.iter().any(|p| p.eq_ignore_ascii_case("firefox.exe"))) }

fn look() -> Look {
    let found = find_firefox();
    let elsewhere = found.clone().and_then(|f| rules_elsewhere(f.as_ref().map(|f| f.0.as_path())));
    let store = whole_computer();
    Look {
        version: found.map(|f| f.map(|f| f.1)),
        running: firefox_running(),
        profiles: choices(),
        ours: ours(&store),
        taken: ITEMS.iter().map(|i| (*i, elsewhere.clone().and_then(|e| taken(*i, &store, &e)))).collect(),
        programs: programs(),
    }
}

pub fn setup() -> Setup { describe(&look()) }

/// Switch these on. Windows asks the person for permission first.
pub fn turn_on(items: Vec<Item>) -> Read<()> {
    let now = setup();
    if !matches!(now.firefox, FirefoxState::Ready | FirefoxState::Missing) { return Err(now.problem); }
    // Look again, in case something changed since the screen was drawn.
    let items: Vec<Item> = items.into_iter().filter(|i| now.offers.iter().any(|o| o.item == *i && o.state == State::Ready)).collect();
    if items.is_empty() { return Err("There was nothing to change.".into()); }
    as_admin(&Job::SetUp { install: now.firefox == FirefoxState::Missing, items })
}

/// Undo these. Firefox has to be closed if an add-on goes away.
pub fn turn_off(items: Vec<Item>) -> Read<()> {
    let have = ours(&whole_computer())?;
    let items: Vec<Item> = items.into_iter().filter(|i| have.iter().any(|h| h == i.name())).collect();
    if items.is_empty() { return Err("There was nothing to undo.".into()); }
    if firefox_running()? { return Err("Firefox is open. Close all its windows, then press the button again.".into()); }
    let result = as_admin(&Job::Undo(items.clone()));
    let still = ours(&whole_computer())?;
    for id in items.iter().filter(|i| !still.iter().any(|s| s == i.name())).filter_map(|i| i.addon_id()) {
        for root in firefox_roots()? {
            browsers::remove_policy_addon(&root, id).map_err(|e| format!(
                "The settings are undone, but an add-on couldn't be removed ({e}). In Firefox, click the puzzle piece, then Manage extensions, to remove it."))?;
        }
    }
    result
}

/// Open Firefox, at one of our own addresses if given.
pub fn open_firefox(address: Option<&str>) -> Read<()> {
    let (exe, _) = find_firefox()?.ok_or("Firefox isn't installed.")?;
    let mut firefox = Command::new(exe);
    // In a window of its own, because Firefox's first welcome page swallows addresses sent to its window.
    if let Some(address) = address { firefox.args(["-new-window", address]); }
    firefox.spawn().map(|_| ()).map_err(|e| format!("Firefox couldn't be opened ({e})."))
}

fn as_admin(job: &Job) -> Read<()> {
    let me = HSTRING::from(std::env::current_exe().map_err(say)?.as_os_str());
    let args = HSTRING::from(job.to_args());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"), lpFile: PCWSTR(me.as_ptr()), lpParameters: PCWSTR(args.as_ptr()),
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return Err("Nothing was changed, because Windows wasn't given permission.".into());
        }
        // Long enough for a slow download.
        let finished = WaitForSingleObject(info.hProcess, 30 * 60 * 1000) == WAIT_OBJECT_0;
        let mut code = 0;
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        if !finished { return Err("This is taking too long. Restart the computer, then open this app again to see what was changed.".into()); }
        read.map_err(say)?;
        match Outcome::from_code(code) {
            Some(Outcome::Done) => Ok(()),
            Some(o) => Err(o.message().into()),
            None => Err("The part that makes changes stopped early. The list shows what's on.".into()),
        }
    }
}

/// What runs with administrator rights. It draws nothing and answers with a number.
pub fn admin(args: &[String]) -> u32 {
    let Some(job) = Job::from_args(args) else { return Outcome::Refused as u32 };
    if let Job::SetUp { install: true, .. } = &job {
        if let Err(o) = install() { return o as u32; }
    }
    change(&mut whole_computer(), &job) as u32
}

fn known_folder(id: &GUID) -> Read<PathBuf> {
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(say)?;
        let text = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        text.map(PathBuf::from).map_err(say)
    }
}

/// Windows' own folder, asked from Windows and not from settings another program could change.
fn system_folder() -> Read<PathBuf> {
    let mut buffer = [0u16; 260];
    match unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize {
        n if n > 0 && n < buffer.len() => Ok(String::from_utf16_lossy(&buffer[..n]).into()),
        _ => Err("Windows' folder wasn't found".into()),
    }
}

fn install() -> Result<(), Outcome> {
    // Only administrators can write in Program Files, so nobody can swap the file before it runs.
    let folder = known_folder(&FOLDERID_ProgramFiles).map_err(|_| Outcome::NoInstall)?.join("CyberClutterCleaner setup");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).map_err(|_| Outcome::NoInstall)?;
    let result = download_and_run(&folder.join("Firefox Setup.exe"));
    let _ = std::fs::remove_dir_all(&folder);
    result
}

fn download_and_run(file: &Path) -> Result<(), Outcome> {
    let system = system_folder().map_err(|_| Outcome::NoDownload)?;
    let chip: String = whole_computer().open(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", KEY_READ).ok().flatten()
        .and_then(|k| k.get_value("PROCESSOR_ARCHITECTURE").ok()).unwrap_or_default();
    let os = if chip.eq_ignore_ascii_case("ARM64") { "win64-aarch64" } else { "win64" };
    // The app is in English, so Firefox is too. Its language can be changed in its settings.
    let address = format!("https://download.mozilla.org/?product=firefox-latest-ssl&os={os}&lang=en-US");
    let got = Command::new(system.join("curl.exe"))
        .args(["--disable", "--silent", "--fail", "--location", "--proto", "=https", "--retry", "2", "--connect-timeout", "30",
            "--speed-limit", "1000", "--speed-time", "60", "--output"])
        .arg(file).arg(address).creation_flags(NO_WINDOW).status();
    if !got.is_ok_and(|s| s.success()) { return Err(Outcome::NoDownload); }
    if signer(file).as_deref() != Ok("Mozilla Corporation") { return Err(Outcome::NotMozilla); }
    let done = Command::new(file).arg("/S").creation_flags(NO_WINDOW).status();
    if done.is_ok_and(|s| s.success()) && matches!(find_firefox(), Ok(Some(_))) { Ok(()) } else { Err(Outcome::NoInstall) }
}

/// Who signed this file, if Windows trusts the signature.
pub fn signer(file: &Path) -> Read<String> {
    let path = HSTRING::from(file.as_os_str());
    unsafe {
        let mut what = WINTRUST_FILE_INFO {
            cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(path.as_ptr()), ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut what },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let answer = WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _);
        let name = if answer == 0 { signer_name(data.hWVTStateData) } else { Err(format!("signature not trusted ({answer:#x})")) };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _);
        name
    }
}

unsafe fn signer_name(state: HANDLE) -> Read<String> {
    let none = || "no signer".to_string();
    let data = WTHelperProvDataFromStateData(state);
    if data.is_null() { return Err(none()); }
    let signer = WTHelperGetProvSignerFromChain(data, 0, false, 0);
    if signer.is_null() { return Err(none()); }
    let cert = WTHelperGetProvCertFromChain(signer, 0);
    if cert.is_null() || (*cert).pCert.is_null() { return Err(none()); }
    let mut name = [0u16; 256];
    let n = CertGetNameStringW((*cert).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name)) as usize;
    Ok(String::from_utf16_lossy(&name[..n.saturating_sub(1)]))
}

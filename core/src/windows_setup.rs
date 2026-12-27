//! Setting up Firefox, turning down Windows' tracking and turning on the firewall. The only file that changes settings on the computer.
use crate::browsers;
use crate::facts::Read;
use crate::firefox::*;
use crate::quiet::{self, Quiet};
use crate::undo::{Raw, Store, PEOPLE, POLICY};
use crate::windows_common::*;
use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WindowsFirewall::*;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

const NO_WINDOW: u32 = 0x0800_0000;

/// One half of the registry: the whole computer's, or this person's. Keys that start with `PEOPLE` lead to
/// everyone's own settings from either one.
struct Registry(RegKey);

/// The root a key is under, and the rest of the key.
fn split<'a>(root: &RegKey, key: &'a str) -> (RegKey, &'a str) {
    match key.strip_prefix(PEOPLE) {
        Some(rest) => (RegKey::predef(HKEY_USERS), rest.trim_start_matches('\\')),
        None => (RegKey::predef(root.raw_handle()), key),
    }
}

fn whole_computer() -> Registry { Registry(RegKey::predef(HKEY_LOCAL_MACHINE)) }
fn this_person() -> Registry { Registry(RegKey::predef(HKEY_CURRENT_USER)) }

fn kind(n: u32) -> Read<RegType> {
    [REG_NONE, REG_SZ, REG_EXPAND_SZ, REG_BINARY, REG_DWORD, REG_DWORD_BIG_ENDIAN, REG_LINK, REG_MULTI_SZ, REG_QWORD]
        .into_iter().find(|t| t.clone() as u32 == n).ok_or("unknown kind of setting".into())
}

impl Registry {
    fn open(&self, key: &str, access: u32) -> Read<Option<RegKey>> {
        let (root, key) = split(&self.0, key);
        match root.open_subkey_with_flags(key, access | KEY_WOW64_64KEY) {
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
        let (root, key) = split(&self.0, key);
        root.create_subkey_with_flags(key, KEY_WRITE | KEY_WOW64_64KEY).map(|_| ()).map_err(say)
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
        let (root, key) = split(&self.0, key);
        root.delete_subkey_with_flags(key, KEY_WOW64_64KEY).map_err(say)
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
    as_admin(&Job::SetUp { install: now.firefox == FirefoxState::Missing, items }.to_args())
}

/// Undo these. Firefox has to be closed if an add-on goes away.
pub fn turn_off(items: Vec<Item>) -> Read<()> {
    let have = ours(&whole_computer())?;
    let items: Vec<Item> = items.into_iter().filter(|i| have.iter().any(|h| h == i.name())).collect();
    if items.is_empty() { return Err("There was nothing to undo.".into()); }
    undo_as_admin(&items, &Job::Undo(items.clone()).to_args())
}

/// Undo with Firefox closed, then take away the add-ons among `items`.
fn undo_as_admin(items: &[Item], args: &str) -> Read<()> {
    if firefox_running()? { return Err("Firefox is open. Close all its windows, then press the button again.".into()); }
    let result = as_admin(args);
    let still = ours(&whole_computer())?;
    for id in items.iter().filter(|i| !still.iter().any(|s| s == i.name())).filter_map(|i| i.addon_id()) {
        for root in firefox_roots()? {
            browsers::remove_policy_addon(&root, id).map_err(|e| format!(
                "The settings are undone, but an add-on couldn't be removed ({e}). In Firefox, click the puzzle piece, then Manage extensions, to remove it."))?;
        }
    }
    result
}

pub fn has_firefox() -> Read<bool> { Ok(find_firefox()?.is_some()) }

/// Open Firefox, at one of our own addresses if given.
pub fn open_firefox(address: Option<&str>) -> Read<()> {
    let (exe, _) = find_firefox()?.ok_or("Firefox isn't installed.")?;
    let mut firefox = Command::new(exe);
    // In a window of its own, because Firefox's first welcome page swallows addresses sent to its window.
    if let Some(address) = address { firefox.args(["-new-window", address]); }
    firefox.spawn().map(|_| ()).map_err(|e| format!("Firefox couldn't be opened ({e})."))
}

/// The number Windows knows this person's account by.
fn my_sid() -> Read<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(say)?;
        // Room for the longest possible answer, lined up the way Windows wants it.
        let mut buffer = [0u64; 32];
        let mut size = 0;
        let got = GetTokenInformation(token, TokenUser, Some(buffer.as_mut_ptr() as _), std::mem::size_of_val(&buffer) as u32, &mut size);
        let _ = CloseHandle(token);
        got.map_err(say)?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*(buffer.as_ptr() as *const TOKEN_USER)).User.Sid, &mut text).map_err(say)?;
        let sid = text.to_string().map_err(say);
        let _ = LocalFree(Some(HLOCAL(text.0 as _)));
        sid
    }
}

pub fn quiet() -> Quiet { quiet::describe(&whole_computer(), &crate::system::os(), &my_sid()) }

/// Turn these down. Windows asks the person for permission first.
pub fn turn_down(items: Vec<quiet::Item>) -> Read<()> {
    let now = quiet();
    let items: Vec<_> = items.into_iter().filter(|i| now.offers.iter().any(|o| o.item == *i && o.state == State::Ready)).collect();
    if items.is_empty() { return Err("There was nothing to change.".into()); }
    as_admin(&quiet::Job::TurnDown { items, sid: my_sid()? }.to_args())
}

pub fn put_back(items: Vec<quiet::Item>) -> Read<()> {
    if items.is_empty() { return Err("There was nothing to undo.".into()); }
    as_admin(&quiet::Job::PutBack { items, sid: my_sid()? }.to_args())
}

/// Everything this app ever changed for this person or the whole computer.
pub fn put_everything_back() -> Read<()> {
    let sid = my_sid()?;
    let names = quiet::undoable(&whole_computer(), &sid)?;
    if names.is_empty() { return Err("There was nothing to undo.".into()); }
    let firefox: Vec<Item> = names.iter().filter_map(|n| Item::from_name(n)).collect();
    let args = quiet::Job::PutEverythingBack { sid }.to_args();
    if firefox.is_empty() { as_admin(&args) } else { undo_as_admin(&firefox, &args) }
}

pub fn switched_on() -> Read<Vec<&'static str>> { quiet::switched_on(&whole_computer(), &my_sid()?) }

/// Turn on Windows' firewall for every kind of network. Undo doesn't turn it off again.
pub fn turn_on_firewall() -> Read<()> { as_admin(&quiet::Job::Firewall.to_args()) }

fn firewall_on() -> Read<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(say)?;
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).map_err(say)?;
        for profile in [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC] {
            policy.put_FirewallEnabled(profile, VARIANT_TRUE).map_err(say)?;
            // A workplace's rule can win without saying so.
            if !policy.get_FirewallEnabled(profile).map_err(say)?.as_bool() { return Err("something else keeps it off".into()); }
        }
    }
    Ok(())
}

fn as_admin(args: &str) -> Read<()> {
    let me = HSTRING::from(std::env::current_exe().map_err(say)?.as_os_str());
    let args = HSTRING::from(args);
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
    match quiet::Job::from_args(args) {
        Some(quiet::Job::Firewall) => return if firewall_on().is_ok() { Outcome::Done } else { Outcome::FirewallOff } as u32,
        Some(job) => return crate::system::os().map_or(Outcome::NotChanged, |os| quiet::change(&mut whole_computer(), &job, &os)) as u32,
        None => {}
    }
    let Some(job) = Job::from_args(args) else { return Outcome::Refused as u32 };
    if let Job::SetUp { install: true, .. } = &job {
        if let Err(o) = install() { return o as u32; }
    }
    change(&mut whole_computer(), &job) as u32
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

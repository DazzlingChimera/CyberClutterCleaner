//! Reads facts from Windows as a normal user. Everything here only reads.
use crate::browsers;
use crate::dates::{from_fix_date, from_ole, Day};
use crate::facts::*;
use crate::windows_common::*;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{s, w, BSTR, HSTRING};
use windows::Win32::NetworkManagement::WindowsFirewall::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::UpdateAgent::*;
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
use windows::Win32::UI::Shell::*;
use windows::Win32::Foundation::PROPERTYKEY;
use winreg::enums::*;
use winreg::RegKey;

/// Run one check on its own thread, so a stuck or crashing check can't take the others down.
fn start<T: Send + 'static>(check: fn() -> Read<T>) -> mpsc::Receiver<Read<T>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let result = std::panic::catch_unwind(check).unwrap_or_else(|_| Err("the check crashed".into()));
        let _ = tx.send(result);
    });
    rx
}

pub fn read() -> Facts {
    let (os, updates, encryption, browser) = (start(os), start(updates), start(encryption), start(default_browser));
    let (antivirus, firewall) = (start(|| security(4)), start(firewall));
    let (asks, firefox, ext) = (start(asks_before_changes), start(firefox_installed), start(extensions));
    let (programs, running) = (start(programs), start(running));
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    fn get<T>(rx: mpsc::Receiver<Read<T>>, deadline: std::time::Instant) -> Read<T> {
        rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .unwrap_or_else(|_| Err("took too long".into()))
    }
    Facts {
        os: get(os, deadline), updates: get(updates, deadline), antivirus: get(antivirus, deadline),
        firewall: get(firewall, deadline), encryption: get(encryption, deadline),
        asks_before_changes: get(asks, deadline), default_browser: get(browser, deadline),
        firefox_installed: get(firefox, deadline), extensions: get(ext, deadline),
        programs: get(programs, deadline), running: get(running, deadline),
    }
}

pub fn os() -> Read<Os> {
    let k = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ | KEY_WOW64_64KEY).map_err(say)?;
    let build: String = k.get_value("CurrentBuildNumber").map_err(say)?;
    Ok(Os { build: build.parse().map_err(say)?, edition: k.get_value("EditionID").map_err(say)? })
}

/// Updates that arrive daily or don't close Windows security holes.
const NOT_WINDOWS_FIXES: [&str; 6] = [
    "KB2267602", // Defender definitions
    "KB4052623", // Defender program
    "KB5007651", // Windows Security app
    "KB890830",  // Malicious Software Removal Tool
    "KB5001716", // Windows Update's own reminders
    ".NET",      // can succeed while the main Windows update keeps failing
];

fn updates() -> Read<Updates> {
    unsafe {
        let info: ISystemInformation = CoCreateInstance(&SystemInformation, None, CLSCTX_INPROC_SERVER).map_err(say)?;
        let restart_needed = info.RebootRequired().map_err(say)?.as_bool();
        let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER).map_err(say)?;
        let search = session.CreateUpdateSearcher().map_err(say)?;
        let count = search.GetTotalHistoryCount().map_err(say)?;
        let mut last: Option<Day> = None;
        if count > 0 {
            let history = search.QueryHistory(0, count.min(1000)).map_err(say)?;
            for i in 0..history.Count().map_err(say)? {
                let e = history.get_Item(i).map_err(say)?;
                let ok = matches!(e.ResultCode(), Ok(r) if r == orcSucceeded) && matches!(e.Operation(), Ok(o) if o == uoInstallation);
                let title: BSTR = e.Title().unwrap_or_default();
                let title = String::from_utf16_lossy(&title);
                if ok && title.contains("KB") && !NOT_WINDOWS_FIXES.iter().any(|k| title.contains(k)) {
                    last = last.max(e.Date().ok().map(from_ole));
                }
            }
        }
        // The history is empty after a big Windows upgrade, so ask the list of installed fixes instead.
        if last.is_none() { last = newest_fix()?; }
        Ok(Updates { last_installed: last, restart_needed })
    }
}

#[derive(serde::Deserialize)]
struct Fix {
    #[serde(rename = "Description")]
    description: Option<String>,
    #[serde(rename = "InstalledOn")]
    installed_on: Option<String>,
}

fn newest_fix() -> Read<Option<Day>> {
    let look = || -> Read<Option<Day>> {
        let wmi = wmi::WMIConnection::new().map_err(say)?;
        let fixes: Vec<Fix> = wmi.raw_query("SELECT Description, InstalledOn FROM Win32_QuickFixEngineering").map_err(say)?;
        Ok(fixes.iter()
            .filter(|f| f.description.as_deref() == Some("Security Update"))
            .filter_map(|f| from_fix_date(f.installed_on.as_deref()?))
            .max())
    };
    // On its own thread, because this part of Windows wants a different setup.
    std::thread::spawn(look).join().unwrap_or_else(|_| Err("the check crashed".into()))
}

/// Looked up while running: Windows Server has no wscapi.dll, and the program wouldn't start without it.
/// The windows crate's own version hides the "service isn't running" answer.
type HealthCall = unsafe extern "system" fn(u32, *mut i32) -> i32;

fn security(provider: u32) -> Read<Health> {
    let ask: HealthCall = unsafe {
        let lib = LoadLibraryExW(w!("wscapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(say)?;
        let f = GetProcAddress(lib, s!("WscGetSecurityProviderHealth")).ok_or("Windows Security isn't available")?;
        std::mem::transmute::<unsafe extern "system" fn() -> isize, HealthCall>(f)
    };
    let mut health = -1;
    match unsafe { ask(provider, &mut health) } {
        0 => match health {
            0 => Ok(Health::Good),
            1 => Ok(Health::NotMonitored),
            2 => Ok(Health::Bad),
            3 => Ok(Health::Snoozed),
            n => Err(format!("unexpected answer {n}")),
        },
        1 => Err("Windows Security service isn't running".into()),
        e => Err(format!("error {e:#x}")),
    }
}

/// Windows' own firewall, or another one that Windows Security vouches for.
fn firewall() -> Read<Health> {
    let mut all_on = true;
    unsafe {
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).map_err(say)?;
        for profile in [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC] {
            all_on &= policy.get_FirewallEnabled(profile).map_err(say)?.as_bool();
        }
    }
    if all_on || security(1) == Ok(Health::Good) { Ok(Health::Good) } else { Ok(Health::Bad) }
}

/// The value File Explorer uses for its padlock icon. The official BitLocker calls need admin rights.
fn encryption() -> Read<Encryption> {
    padlock().or_else(|why| {
        // Windows hides the padlock from some standard accounts. This says how the computer started.
        let k = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Control\BitLockerStatus", KEY_READ).map_err(|_| why.clone())?;
        match k.get_value::<u32, _>("BootStatus") {
            Ok(0) => Ok(Encryption::Off),
            // It could have been paused or turned off since, so don't promise.
            Ok(_) => Err("It was on when the computer started, but Windows won't say more to this account".into()),
            Err(_) => Err(why),
        }
    })
}

fn padlock() -> Read<Encryption> {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
    unsafe {
        let mut key = PROPERTYKEY::default();
        PSGetPropertyKeyFromName(w!("System.Volume.BitLockerProtection"), &mut key).map_err(say)?;
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(drive), None).map_err(say)?;
        match item.GetInt32(&key).map_err(say)? {
            0 => Ok(Encryption::NotAvailable),
            1 => Ok(Encryption::On),
            2 => Ok(Encryption::Off),
            3 => Ok(Encryption::InProgress),
            4 | 5 => Ok(Encryption::Paused),
            8 => Ok(Encryption::NotFinished),
            n => Err(format!("BitLocker state {n}")),
        }
    }
}

fn asks_before_changes() -> Read<bool> {
    let k = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", KEY_READ | KEY_WOW64_64KEY).map_err(say)?;
    let on: u32 = k.get_value("EnableLUA").map_err(say)?;
    let prompt: u32 = k.get_value("ConsentPromptBehaviorAdmin").map_err(say)?;
    Ok(on == 1 && prompt != 0)
}

fn default_browser() -> Read<Browser> {
    unsafe {
        let reg: IApplicationAssociationRegistration =
            CoCreateInstance(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER).map_err(say)?;
        let p = reg.QueryCurrentDefault(w!("https"), AT_URLPROTOCOL, AL_EFFECTIVE).map_err(say)?;
        let id = p.to_string().map_err(say);
        CoTaskMemFree(Some(p.0 as _));
        let mut id = id?.to_lowercase();
        if id.starts_with("appx") {
            // Browsers from the Microsoft Store hide behind a generated name.
            id = store_app(&id)?;
        }
        Ok(if id.starts_with("firefox") || id.starts_with("mozilla.firefox") { Browser::Firefox }
           else if id.starts_with("chromehtml") { Browser::Chrome }
           else if id.starts_with("msedge") { Browser::Edge }
           else { Browser::Other })
    }
}

/// The real name of a Microsoft Store app, such as "mozilla.firefox_...!app".
fn store_app(id: &str) -> Read<String> {
    let k = RegKey::predef(HKEY_CLASSES_ROOT).open_subkey_with_flags(format!(r"{id}\Application"), KEY_READ).map_err(say)?;
    k.get_value::<String, _>("AppUserModelID").map(|n| n.to_lowercase()).map_err(say)
}

fn firefox_installed() -> Read<bool> {
    let mut found = false;
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        found |= subkeys(root as isize, r"SOFTWARE\Clients\StartMenuInternet", KEY_WOW64_64KEY)?
            .iter().any(|(n, _)| n.to_lowercase().starts_with("firefox"));
    }
    found |= subkeys(HKEY_CURRENT_USER as isize, STORE_APPS, 0)?.iter().any(|(n, _)| n.starts_with("Mozilla.Firefox"));
    Ok(found)
}

/// Folders of the browsers built on Chromium that are still installed. A removed one can leave its folder behind,
/// and an add-on or website in there can't do anything any more. Without the list, every folder counts.
fn chromium_folders() -> Read<Vec<(PathBuf, &'static str)>> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or("LOCALAPPDATA is not set")?;
    let programs = programs().ok();
    Ok([("Google Chrome", r"Google\Chrome\User Data", "Chrome"), ("Microsoft Edge", r"Microsoft\Edge\User Data", "Edge"),
        ("Brave", r"BraveSoftware\Brave-Browser\User Data", "Brave")].into_iter()
        .filter(|(program, _, _)| programs.as_ref().is_none_or(|all| all.iter().any(|p| p.starts_with(program))))
        .map(|(_, folder, name)| (local.join(folder), name)).collect())
}

fn extensions() -> Read<Vec<Extension>> {
    let dir = |name: &str| std::env::var_os(name).map(PathBuf::from).ok_or(format!("{name} is not set"));
    let mut all = vec![];
    for (folder, browser) in chromium_folders()? { all.extend(browsers::chromium(&folder, browser)?); }
    all.extend(browsers::firefox(&dir("APPDATA")?.join(r"Mozilla\Firefox\Profiles"))?);
    all.extend(browsers::firefox(&dir("LOCALAPPDATA")?.join(
        r"Packages\Mozilla.Firefox_n80bbvh6b1yt2\LocalCache\Roaming\Mozilla\Firefox\Profiles"))?);
    Ok(all)
}

/// Websites that may send notifications, and the browser each belongs to.
pub fn alert_sites() -> Read<Vec<(String, &'static str)>> {
    let mut all = vec![];
    for (folder, browser) in chromium_folders()? {
        all.extend(browsers::alert_sites(&folder)?.into_iter().map(|site| (site, browser)));
    }
    Ok(all)
}

/// Open one of our listed pages.
pub fn open(page: crate::Page) -> Read<()> {
    use crate::Page::*;
    use crate::setup_system::open_firefox;
    match page {
        Firefox => return open_firefox(None),
        // The same page Firefox's own settings button opens.
        FirefoxImport => return open_firefox(Some("about:preferences#general-migrate")),
        BlockedTest => return open_firefox(Some("http://isitblocked.org/")),
        FirefoxPasswords => return open_firefox(Some("about:logins")),
        // They ignore the addresses of their own settings pages when started this way, so the steps say where to click.
        Chrome => return open_browser("chrome.exe", "Chrome"),
        Edge => return open_browser("msedge.exe", "Edge"),
        _ => {}
    }
    let account = match page {
        BitwardenSignup => Some("https://bitwarden.com/go/start-free/"),
        BitwardenTwoStep => Some("https://vault.bitwarden.com/#/settings/security/two-factor"),
        BitwardenImport => Some("https://vault.bitwarden.com/#/tools/import"),
        GoogleDevices => Some("https://myaccount.google.com/device-activity"),
        GooglePhone => Some("https://myaccount.google.com/signinoptions/rescuephone"),
        GoogleEmail => Some("https://myaccount.google.com/recovery/email"),
        GmailForwarding => Some("https://mail.google.com/mail/u/0/#settings/fwdandpop"),
        GmailFilters => Some("https://mail.google.com/mail/u/0/#settings/filters"),
        GoogleApps => Some("https://myaccount.google.com/permissions"),
        GooglePassword => Some("https://myaccount.google.com/signinoptions/password"),
        GoogleTwoStep => Some("https://myaccount.google.com/signinoptions/twosv"),
        MicrosoftActivity => Some("https://account.microsoft.com/security"),
        MicrosoftDevices => Some("https://account.microsoft.com/devices"),
        MicrosoftSignIn => Some("https://account.live.com/proofs/manage"),
        OutlookForwarding => Some("https://outlook.live.com/mail/options/mail/forwarding"),
        OutlookRules => Some("https://outlook.live.com/mail/options/mail/rules"),
        MicrosoftApps => Some("https://account.microsoft.com/privacy/app-access"),
        MicrosoftPassword => Some("https://account.live.com/password/Change"),
        Apple => Some("https://account.apple.com/"),
        // Welcome messages at least a year old. Gmail reads the search from the address.
        GmailWelcome => Some("https://mail.google.com/mail/u/0/#search/older_than%3A1y+subject%3A(welcome+OR+%22verify+your%22+OR+%22confirm+your%22+OR+%22activate+your%22)"),
        GoogleLinked => Some("https://myaccount.google.com/linkedapps"),
        OutlookMail => Some("https://outlook.live.com/mail/0/"),
        _ => None,
    };
    // In Firefox if it's there, because that's where Bitwarden's button is.
    if let Some(address) = account { if open_firefox(Some(address)).is_ok() { return Ok(()); } }
    // Full paths, so a planted file with the same name next to our program can't run instead.
    let system = |file: &str| {
        std::env::var("SystemRoot").map(|r| format!(r"{r}\System32\{file}")).map_err(say)
    };
    let (what, with) = match page {
        Updates => ("ms-settings:windowsupdate".to_string(), ""),
        Security => ("windowsdefender:".to_string(), ""),
        // Not ms-settings:deviceencryption: when a computer lacks that page, Settings just stays where it was.
        Privacy => ("ms-settings:privacy".to_string(), ""),
        Bitlocker => (system("control.exe")?, "/name Microsoft.BitLockerDriveEncryption"),
        Prompts => (system("UserAccountControlSettings.exe")?, ""),
        Programs => ("ms-settings:appsfeatures".to_string(), ""),
        Browsers => ("ms-settings:defaultapps".to_string(), ""),
        RecoveryKeys => ("https://account.microsoft.com/devices/recoverykey".to_string(), ""),
        WindowsDownload => ("https://www.microsoft.com/software-download/windows11".to_string(), ""),
        FirefoxDownload => ("https://www.mozilla.org/firefox/new/".to_string(), ""),
        Bitwarden => ("https://bitwarden.com/".to_string(), ""),
        BitwardenDownload => ("https://bitwarden.com/download/".to_string(), ""),
        OnedriveSite => ("https://onedrive.live.com/".to_string(), ""),
        Location => ("ms-settings:privacy-location".to_string(), ""),
        Taskbar => ("ms-settings:taskbar".to_string(), ""),
        Clipboard => ("ms-settings:clipboard".to_string(), ""),
        _ => (account.ok_or("not a Windows page")?.to_string(), ""),
    };
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), &HSTRING::from(with), None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err("Windows couldn't open that page.".into()) }
}

fn open_browser(file: &str, name: &str) -> Read<()> {
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let key = RegKey::predef(root).open_subkey_with_flags(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{file}"), KEY_READ);
        let Some(exe) = key.ok().and_then(|k| k.get_value::<String, _>("").ok()) else { continue };
        let exe = PathBuf::from(exe.trim_matches('"'));
        if exe.is_file() {
            return std::process::Command::new(exe).arg("--new-window").spawn().map(|_| ()).map_err(|e| format!("{name} couldn't be opened ({e})."));
        }
    }
    Err(format!("We couldn't find {name} on this computer."))
}

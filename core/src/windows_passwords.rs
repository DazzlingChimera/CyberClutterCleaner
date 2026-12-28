//! What the password move needs from Windows: choosing a file, the Recycle Bin, the desktop, and
//! the only three kinds of question the app asks over the internet.
use crate::facts::Read;
use crate::passwords::{self, Copy};
use crate::windows_common::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;

fn web() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent("CyberClutterCleaner")
        .http_status_as_error(false)
        // Windows' own certificates, so it works wherever the browser does.
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .build().into())
}

/// Known leaks for the first five characters of a password's fingerprint.
pub fn ask_leaks(start: &str) -> Read<String> {
    if start.len() != 5 || !start.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("not a fingerprint".into()); }
    let mut r = web().get(format!("https://api.pwnedpasswords.com/range/{start}"))
        // Hides from the network how long the real answer is.
        .header("Add-Padding", "true").call().map_err(say)?;
    if r.status() != 200 { return Err(format!("the leak list answered {}", r.status())); }
    r.body_mut().read_to_string().map_err(say)
}

/// Which known leaks an email address was in, from XposedOrNot. It's free and needs no account.
/// https://xposedornot.com/api_doc
pub fn ask_forgotten(address: &str) -> Read<String> {
    let mut r = web().get("https://api.xposedornot.com/v1/breach-analytics").query("email", address).call()
        .map_err(|e| format!("We couldn't reach the leak list. Check that you're online. ({e})"))?;
    match r.status().as_u16() {
        // An address in over 200 leaks gets about 165 KB.
        200 => r.body_mut().with_config().limit(5 * 1024 * 1024).read_to_string().map_err(say),
        429 => Err("The leak list is busy. Wait an hour, then try again.".into()),
        other => Err(format!("The leak list isn't working right now (it answered {other}). Try again later.")),
    }
}

/// Whether a site has the standard change-password address. Some sites say yes to every address,
/// so one that can't exist is asked for too. https://www.w3.org/TR/change-password-url/
pub fn has_change_page(host: &str) -> bool {
    let ok = |page: &str| web().get(format!("https://{host}/.well-known/{page}")).call().is_ok_and(|r| r.status().is_success());
    ok("change-password") && !ok("resource-that-should-not-exist-whose-status-code-should-not-be-200")
}

pub fn onedrive() -> Vec<PathBuf> {
    ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect()
}

/// Password files in the Recycle Bin of the drive this file is on. Other people's bins can't be opened.
pub fn bins(file: &Path) -> Vec<Copy> {
    let Some(std::path::Component::Prefix(drive)) = file.components().next() else { return vec![] };
    let bin = PathBuf::from(format!(r"{}\$Recycle.Bin", drive.as_os_str().to_string_lossy()));
    std::fs::read_dir(bin).into_iter().flatten().flatten().flat_map(|e| passwords::in_bin(&e.path())).collect()
}

pub fn desktop() -> Read<PathBuf> { known_folder(&FOLDERID_Desktop) }

/// A page from `closing`. In Firefox if it's there, because that's where Bitwarden's button is.
pub fn open_link(address: &str) -> Read<()> {
    if !address.starts_with("https://") { return Err("That isn't a secure address.".into()); }
    if crate::setup_system::open_firefox(Some(address)).is_ok() { return Ok(()); }
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(address), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err("Windows couldn't open that page.".into()) }
}

pub fn open_file(path: &Path) -> Read<()> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(path.as_os_str()), None, None, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err("Windows couldn't open the page. It's on your desktop, so open it from there.".into()) }
}

/// Windows' own window for choosing a file. `None` when the person changes their mind.
pub fn pick(owner: isize) -> Read<Option<PathBuf>> {
    // This window needs a thread of its own, set up the way Windows wants it.
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok().map_err(say)?;
        let path = pick_here(HWND(owner as _));
        CoUninitialize();
        path
    }).join().map_err(|_| "The window for choosing a file stopped.".to_string())?
}

unsafe fn pick_here(owner: HWND) -> Read<Option<PathBuf>> {
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(say)?;
    d.SetTitle(w!("Choose the password file")).map_err(say)?;
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Password files"), pszSpec: w!("*.csv") }]).map_err(say)?;
    // The file must not show up in Windows' list of recent files.
    d.SetOptions(d.GetOptions().map_err(say)? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_DONTADDTORECENT).map_err(say)?;
    if let Ok(downloads) = known_folder(&FOLDERID_Downloads) {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(downloads.as_os_str()), None) { let _ = d.SetFolder(&item); }
    }
    if let Err(e) = d.Show(Some(owner)) {
        // "Cancelled" is how it says the person closed it.
        return if e.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult() { Ok(None) } else { Err(say(e)) };
    }
    let name = d.GetResult().and_then(|i| i.GetDisplayName(SIGDN_FILESYSPATH)).map_err(say)?;
    let path = name.to_string().map_err(say);
    CoTaskMemFree(Some(name.0 as _));
    path.map(|p| Some(PathBuf::from(p)))
}

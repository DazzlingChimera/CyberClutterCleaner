//! Browsers built on Chromium, which Firefox replaces: which ones are here and how each is removed.
//!
//! Every one is removed by its own uninstaller, and never by deleting its program files. What it saved, such as
//! passwords and bookmarks, stays on the computer until the person says otherwise.
use serde::Serialize;

/// One line from Windows' list of installed programs.
#[derive(Clone, Debug, PartialEq)]
pub struct Program { pub name: String, pub uninstall: String }

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Its uninstaller can work without questions.
    Quiet,
    /// Its uninstaller has a window of its own, which the person follows.
    Window,
    /// Only Windows' own Settings can remove it.
    Settings,
    /// Edge. Windows decides by country whether it can be removed at all.
    Edge,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OldBrowser {
    /// As Windows lists it. The screens use this to say which one they mean.
    pub id: String,
    /// What people call it.
    pub name: String,
    pub how: How,
    #[serde(skip)]
    pub uninstall: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base { Local, Roaming }

/// Start of the name in Windows' list, what people call it, and where it keeps what it saved.
const KNOWN: [(&str, &str, Base, &str); 12] = [
    // Longer names first, because the first match counts.
    ("Google Chrome Beta", "Chrome Beta", Base::Local, r"Google\Chrome Beta\User Data"),
    ("Google Chrome Dev", "Chrome Dev", Base::Local, r"Google\Chrome Dev\User Data"),
    ("Google Chrome Canary", "Chrome Canary", Base::Local, r"Google\Chrome SxS\User Data"),
    ("Google Chrome", "Chrome", Base::Local, r"Google\Chrome\User Data"),
    ("Brave", "Brave", Base::Local, r"BraveSoftware\Brave-Browser\User Data"),
    ("Vivaldi", "Vivaldi", Base::Local, r"Vivaldi\User Data"),
    ("Chromium", "Chromium", Base::Local, r"Chromium\User Data"),
    ("Opera GX", "Opera GX", Base::Roaming, r"Opera Software\Opera GX Stable"),
    ("Opera Stable", "Opera", Base::Roaming, r"Opera Software\Opera Stable"),
    ("Avast Secure Browser", "Avast Secure Browser", Base::Local, r"AVAST Software\Browser\User Data"),
    ("AVG Secure Browser", "AVG Secure Browser", Base::Local, r"AVG\Browser\User Data"),
    ("Yandex", "Yandex Browser", Base::Local, r"Yandex\YandexBrowser\User Data"),
];

/// The uninstaller that comes with Chromium, which most browsers built on it keep.
fn chromium_installer(command: &str) -> bool {
    let c = command.to_lowercase();
    c.contains(r"\installer\setup.exe") && c.contains("--uninstall")
}

/// Windows and many programs, this one included, draw their windows with these. They must never go.
fn part_of_windows(p: &Program) -> bool {
    let all = format!("{} {}", p.name, p.uninstall).to_lowercase();
    ["webview", "msedge", "edgeupdate", r"\microsoft\edge", "microsoft edge"].iter().any(|w| all.contains(w))
}

fn known(name: &str) -> Option<&'static (&'static str, &'static str, Base, &'static str)> {
    // "Brave" and "Brave 1.2" match, "Bravely Default" doesn't.
    KNOWN.iter().find(|k| name.strip_prefix(k.0).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')))
}

fn describe(p: &Program) -> Option<OldBrowser> {
    let make = |name: &str, how| Some(OldBrowser { id: p.name.clone(), name: name.into(), how, uninstall: p.uninstall.clone() });
    if p.name == "Microsoft Edge" { return make("Edge", How::Edge); }
    if part_of_windows(p) || p.uninstall.trim().is_empty() { return None; }
    let quiet = chromium_installer(&p.uninstall) || msi(&p.uninstall).is_some();
    match known(&p.name) {
        Some(k) => make(k.1, if quiet { How::Quiet } else { How::Window }),
        // One we've never heard of, but with Chromium's own uninstaller.
        None if chromium_installer(&p.uninstall) => make(&p.name, How::Quiet),
        None => None,
    }
}

/// `store` holds the full names of apps from the Microsoft Store and others packed the same way.
pub fn find(programs: &[Program], store: &[String]) -> Vec<OldBrowser> {
    let mut all: Vec<OldBrowser> = programs.iter().filter_map(describe).collect();
    if store.iter().any(|s| s.starts_with("TheBrowserCompany.Arc_")) {
        all.push(OldBrowser { id: "Arc".into(), name: "Arc".into(), how: How::Settings, uninstall: String::new() });
    }
    // Edge last, because it may have to stay.
    all.sort_by_key(|b| (b.how == How::Edge, b.id.clone()));
    all.dedup_by(|a, b| a.id == b.id);
    all
}

/// Where this browser keeps what it saved, if we know.
pub fn saved(id: &str) -> Option<(Base, &'static str)> { known(id).map(|k| (k.2, k.3)) }

/// The product number in a command such as `MsiExec.exe /X{...}`.
fn msi(command: &str) -> Option<&str> {
    let start = command.get(..7)?.eq_ignore_ascii_case("msiexec");
    let id = command.get(command.find('{')?..command.rfind('}')? + 1)?;
    (start && id.len() == 38 && id.as_bytes()[1..37].iter().all(|b| b.is_ascii_hexdigit() || *b == b'-')).then_some(id)
}

/// The program to start and what to tell it.
#[derive(Debug, PartialEq)]
pub enum Start { Msi(String), Program { file: String, rest: String } }

pub fn start(b: &OldBrowser) -> Option<Start> {
    let command = b.uninstall.trim();
    if let Some(id) = msi(command) { return Some(Start::Msi(format!("/x {id} /passive /norestart"))); }
    let (file, rest) = match command.strip_prefix('"') {
        Some(c) => c.split_once('"')?,
        None => command.split_at(command.to_lowercase().find(".exe")? + 4),
    };
    let mut rest = rest.trim().to_string();
    // Works without questions, and keeps what the browser saved. Deleting that needs a further word we never add.
    if b.how == How::Quiet && !rest.contains("--force-uninstall") { rest.push_str(" --force-uninstall"); }
    Some(Start::Program { file: file.into(), rest })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, uninstall: &str) -> Program { Program { name: name.into(), uninstall: uninstall.into() } }
    const CHROME: &str = r#""C:\Program Files\Google\Chrome\Application\150.0.1.2\Installer\setup.exe" --uninstall --channel=stable --system-level --verbose-logging"#;

    #[test]
    fn chromium_browsers_are_found_and_the_rest_is_left_alone() {
        let found = find(&[
            p("Microsoft Edge", r#""C:\Program Files (x86)\Microsoft\Edge\Application\1\Installer\setup.exe" --uninstall --msedge --system-level"#),
            p("Microsoft Edge WebView2 Runtime", r#""C:\Program Files (x86)\Microsoft\EdgeWebView\Application\1\Installer\setup.exe" --uninstall --msedgewebview --system-level"#),
            p("Microsoft Edge Update", ""),
            p("Google Chrome", CHROME),
            p("Opera Stable 130.0", r#""C:\Users\sam\AppData\Local\Programs\Opera\opera.exe" /uninstall"#),
            p("Comet", r#""C:\Users\sam\AppData\Local\Perplexity\Comet\Application\1\Installer\setup.exe" --uninstall"#),
            p("Bravely Default", r"C:\Games\remove.exe"),
            p("Mozilla Firefox (x64 en-US)", r#""C:\Program Files\Mozilla Firefox\uninstall\helper.exe""#),
            p("Chrome Remote Desktop Host", "MsiExec.exe /I{01234567-89AB-CDEF-0123-456789ABCDEF}"),
            // A web page kept as an app has Chrome's name in its command, but isn't a browser.
            p("YouTube", r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --profile-directory=Default --uninstall-app-id=abc"#),
        ], &["TheBrowserCompany.Arc_1.2_x64__ttt1ap7aakyb4".into()]);
        let got: Vec<_> = found.iter().map(|b| (b.name.as_str(), b.how)).collect();
        assert_eq!(got, [("Arc", How::Settings), ("Comet", How::Quiet), ("Chrome", How::Quiet), ("Opera", How::Window), ("Edge", How::Edge)]);
    }

    #[test]
    fn nothing_saved_is_deleted_by_the_uninstaller() {
        let run = |name: &str, command: &str| start(&find(&[p(name, command)], &[])[0]);
        let Some(Start::Program { file, rest }) = run("Google Chrome", CHROME) else { panic!() };
        assert!(file.ends_with(r"\Installer\setup.exe") && rest.starts_with("--uninstall") && rest.ends_with(" --force-uninstall"));
        assert!(!rest.contains("delete-profile"));
        assert_eq!(run("Google Chrome", "MsiExec.exe /X{01234567-89AB-CDEF-0123-456789ABCDEF}"),
            Some(Start::Msi("/x {01234567-89AB-CDEF-0123-456789ABCDEF} /passive /norestart".into())));
        assert_eq!(run("Opera Stable 130", r"C:\Opera\Launcher.exe /uninstall"),
            Some(Start::Program { file: r"C:\Opera\Launcher.exe".into(), rest: "/uninstall".into() }));
        assert_eq!(run("Vivaldi", "nothing useful"), None);
        for odd in ["MsiExec.exe }{", "MsiExec.exe /X{calc}", "é", "\""] { let _ = run("Vivaldi", odd); }
    }

    #[test]
    fn saved_data_is_only_looked_for_in_listed_places() {
        assert_eq!(saved("Google Chrome"), Some((Base::Local, r"Google\Chrome\User Data")));
        assert_eq!(saved("Google Chrome Beta").unwrap().1, r"Google\Chrome Beta\User Data");
        assert_eq!(saved("Opera GX Stable 120").unwrap().0, Base::Roaming);
        assert_eq!(saved(r"..\..\Documents"), None);
        assert_eq!(saved("Microsoft Edge"), None);
    }
}

//! What each fact means for the person. No Windows calls here, so every rule can be tested anywhere.
use crate::dates::{day, Day};
use crate::facts::*;
use crate::steps::{self, Step};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status { Good, Attention, Unknown }

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub id: &'static str,
    pub status: Status,
    pub title: String,
    /// One sentence: why it matters.
    pub why: String,
    /// One sentence: what happens if it is skipped. Empty when nothing needs doing.
    pub if_skipped: String,
    pub items: Vec<String>,
    /// What to do about it, one short step at a time.
    pub steps: Vec<Step>,
    /// Technical reason, shown under "details" when a check could not run.
    pub detail: String,
}

fn finding(id: &'static str, status: Status, title: &str, why: &str, if_skipped: &str) -> Finding {
    Finding { id, status, title: title.into(), why: why.into(), if_skipped: if_skipped.into(), items: vec![], steps: vec![], detail: String::new() }
}

fn unknown(id: &'static str, what: &str, detail: &str) -> Finding {
    Finding { detail: detail.into(), ..finding(id, Status::Unknown, &format!("We couldn't check {what}"),
        "This doesn't mean something is wrong, only that we can't tell.", "") }
}

use Status::*;

/// Windows 11 builds, with the last day of updates for Home and Pro, then for Enterprise and Education.
/// From Microsoft's Windows 11 release information page, read on 22 December 2026.
const WINDOWS_11: [(u32, Day, Day); 4] = [
    (26100, day(2026, 10, 13), day(2027, 10, 12)),
    (26200, day(2027, 10, 12), day(2028, 10, 10)),
    (26300, day(2028, 10, 10), day(2029, 10, 9)),
    (28000, day(2028, 3, 14), day(2029, 3, 13)),
];
const WINDOWS_10_LAST: u32 = 19045;
const WINDOWS_10_END: Day = day(2027, 10, 12);

fn windows_version(f: &Facts, today: Day) -> Finding {
    let id = "windows-version";
    let os = match &f.os { Ok(o) => o, Err(e) => return unknown(id, "your version of Windows", e) };
    // Special editions have their own dates, so don't guess.
    if os.edition.starts_with("Server") || os.edition.contains("EnterpriseS") {
        return unknown(id, "how long this version of Windows is supported", &os.edition);
    }
    let name = match os.build {
        19045 => " 10 22H2", 22000 => " 11 21H2", 22621 => " 11 22H2", 22631 => " 11 23H2", 26100 => " 11 24H2",
        26200 => " 11 25H2", 26300 => " 11 26H2", 28000 => " 11 26H1", _ => "",
    };
    let name = match (name, os.edition.as_str()) {
        ("", _) => String::new(),
        (n, e) if e.starts_with("Core") => format!(" (Windows{n} Home)"),
        (n, e) if e.starts_with("Professional") => format!(" (Windows{n} Pro)"),
        (n, _) => format!(" (Windows{n})"),
    };
    let old = || finding(id, Attention, &format!("Your version of Windows no longer gets security updates{name}"),
        "Microsoft has stopped fixing security holes in it.",
        "New holes stay open, and attackers look for computers like this.");
    if os.build < 22000 {
        if os.build < WINDOWS_10_LAST || today > WINDOWS_10_END { return old(); }
        return finding(id, Attention, "You have Windows 10, which needs signing up for security updates",
            "Microsoft only sends security updates to Windows 10 computers that are enrolled, and only until October 12, 2027.",
            "If it isn't enrolled, new security holes stay open.");
    }
    if os.build < WINDOWS_11[0].0 { return old(); }
    let Some(&(_, home, work)) = WINDOWS_11.iter().find(|r| r.0 == os.build) else {
        return unknown(id, "whether this version of Windows is supported", &format!("build {}", os.build));
    };
    let business = os.edition.starts_with("Enterprise") || os.edition.starts_with("Education");
    let consumer = os.edition.starts_with("Core") || os.edition.starts_with("Professional");
    if !consumer && !business {
        return unknown(id, "how long this version of Windows is supported", &os.edition);
    }
    if today > if consumer { home } else { work } { return old(); }
    finding(id, Good, &format!("Your version of Windows still gets security updates{name}"), "Microsoft is still fixing it.", "")
}

fn updates(f: &Facts, today: Day) -> Finding {
    let id = "updates";
    let skipped = "Known security holes stay open until the updates are in.";
    let u = match &f.updates { Ok(u) => u, Err(e) => return unknown(id, "Windows updates", e) };
    if u.restart_needed {
        return finding(id, Attention, "Windows needs a restart to finish updating",
            "Updates only protect you once the restart is done.", skipped);
    }
    match u.last_installed {
        None => unknown(id, "when Windows was last updated", "no update history"),
        // A date in the future means the clock or the history is wrong.
        Some(d) if d > today + 1 => unknown(id, "when Windows was last updated", "date in the future"),
        // Security updates come monthly, so 45 days leaves room for a late one.
        Some(d) if today - d <= 45 => finding(id, Good, "Windows has been updated recently",
            "Updates close the holes attackers use.", ""),
        Some(d) => finding(id, Attention, &format!("Windows hasn't been updated for {} days", today - d),
            "Microsoft sends security fixes every month.", skipped),
    }
}

fn health(id: &'static str, r: &Read<Health>, name: &str, bad: &str, why: &str, skipped: &str) -> Finding {
    match r {
        Err(e) => unknown(id, &format!("your {name}"), e),
        Ok(Health::Good) => finding(id, Good, &format!("Your {name} is on"), why, ""),
        Ok(Health::NotMonitored) => unknown(id, &format!("your {name}"), "not monitored by Windows"),
        Ok(Health::Snoozed) => finding(id, Attention, &format!("Your {name} is paused"), why, skipped),
        Ok(Health::Bad) => finding(id, Attention, &format!("Your {name} is {bad}"), why, skipped),
    }
}

fn encryption(f: &Facts) -> Finding {
    let id = "encryption";
    let why = "If the computer is lost or stolen, encryption keeps a stranger from reading your files.";
    match &f.encryption {
        Err(e) => unknown(id, "whether your files are encrypted", e),
        Ok(Encryption::On) => finding(id, Good, "Your files are encrypted", why, ""),
        Ok(Encryption::InProgress) => finding(id, Attention, "Windows hasn't finished encrypting your files", why,
            "Leave the computer on and plugged in until it finishes. Files aren't fully protected before then."),
        Ok(Encryption::Paused) => finding(id, Attention, "Encryption is paused or being turned off", why,
            "Anyone who takes the computer could read what's on it until it's back on."),
        Ok(Encryption::NotFinished) => finding(id, Attention, "Encryption isn't finished being set up", why,
            "Windows is waiting for you to sign in with a Microsoft account, which is where it saves your recovery key."),
        Ok(Encryption::Off) => finding(id, Attention, "Your files aren't encrypted", why,
            "Anyone who takes the computer could read what's on it."),
        Ok(Encryption::NotAvailable) => unknown(id, "whether your files can be encrypted", "Windows says this drive can't be"),
    }
}

fn asks_first(f: &Facts) -> Finding {
    let id = "asks-first";
    let why = "The \"Do you want to allow this?\" box stops programs from quietly changing your computer.";
    match &f.asks_before_changes {
        Err(e) => unknown(id, "whether Windows asks before big changes", e),
        Ok(true) => finding(id, Good, "Windows asks before programs make big changes", why, ""),
        Ok(false) => finding(id, Attention, "Windows doesn't ask before programs make big changes", why,
            "A bad download could take over the computer without you seeing anything."),
    }
}

fn browser(f: &Facts) -> Finding {
    let id = "browser";
    let why = "Firefox lets us add a strong ad and scam blocker that Chrome no longer allows.";
    let skipped = "You'll keep seeing more ads, including fake ones made by scammers.";
    match (&f.default_browser, &f.firefox_installed) {
        (Err(e), _) => unknown(id, "which browser you use", e),
        (Ok(Browser::Firefox), _) => finding(id, Good, "You already use Firefox", why, ""),
        (Ok(_), Ok(true)) => finding(id, Attention, "You have Firefox, but links open in another browser", why, skipped),
        (Ok(b), Ok(false)) => {
            let name = match b { Browser::Chrome => "Chrome", Browser::Edge => "Edge", _ => "another browser" };
            finding(id, Attention, &format!("You use {name}"), why, skipped)
        }
        (Ok(_), Err(e)) => unknown(id, "whether Firefox is installed", e),
    }
}

/// Chrome, Edge and Firefox IDs of password managers, with the name to show.
const PASSWORD_MANAGERS: [(&str, &str); 24] = [
    ("nngceckbapebfimnlniiiahkandclblb", "Bitwarden"),
    ("jbkfoedolllekgbhcbcoahefnbanhhlh", "Bitwarden"),
    ("{446900e4-71c2-419f-a6a7-df9c091e268b}", "Bitwarden"),
    ("aeblfdkhhhdcdjpifhhbdiojplfjncoa", "1Password"),
    ("dppgmdbiimibapkepcbdbmkaabgiofem", "1Password"),
    ("{d634138d-c276-4fc8-924b-40a0ea21d284}", "1Password"),
    ("hdokiejnpimakedhajhdlcegeplioahd", "LastPass"),
    ("bbcinlkgjjkejfdpemiealijmmooekmp", "LastPass"),
    ("support@lastpass.com", "LastPass"),
    ("ghmbeldphafepmbegfdlkpapadhbakde", "Proton Pass"),
    ("78272b6fa58f4a1abaac99321d503a20@proton.me", "Proton Pass"),
    ("fdjamakpfbbddfjaooikfcpapjohcfmg", "Dashlane"),
    ("gehmmocbbkpblljhkekmfhjpfbkclbph", "Dashlane"),
    ("jetpack-extension@dashlane.com", "Dashlane"),
    ("oboonakemofpalcgghocfoadofidjkkk", "KeePassXC"),
    ("keepassxc-browser@keepassxc.org", "KeePassXC"),
    ("bfogiafebfohielmmehodmfbbebbbpei", "Keeper"),
    ("lfochlioelphaglamdcakfjemolpichk", "Keeper"),
    ("mpfckamfocjknfipmpjdkkebpnieooca", "Keeper"),
    ("KeeperFFStoreExtension@KeeperSecurityInc", "Keeper"),
    ("eiaeiblijfjekdanodkjadfinkhbfgcd", "NordPass"),
    ("nordpassStandalone@nordsecurity.com", "NordPass"),
    ("rf-firefox@siber.com", "RoboForm"),
    ("password-manager-firefox-extension@apple.com", "iCloud Passwords"),
];
/// How the name starts in the installed-programs list, with the name to show.
const PASSWORD_PROGRAMS: [(&str, &str); 12] = [
    ("Bitwarden", "Bitwarden"),
    ("8bitSolutionsLLC.bitwardendesktop", "Bitwarden"),
    ("1Password", "1Password"),
    ("LastPass", "LastPass"),
    ("Proton Pass", "Proton Pass"),
    ("Dashlane", "Dashlane"),
    ("KeePassXC", "KeePassXC"),
    ("KeePass Password Safe", "KeePass"),
    ("Keeper Password Manager", "Keeper"),
    ("NordPass", "NordPass"),
    ("RoboForm", "RoboForm"),
    ("Enpass", "Enpass"),
];

/// Well-known blockers and privacy add-ons, which need to see every page to do their job.
/// Matched by ID, never by name, because anyone can name an add-on "uBlock Origin".
const TRUSTED_BLOCKERS: [&str; 17] = [
    "cjpalhdlnbpafiamejdnhcphjbkeiagm", // uBlock Origin, Chrome
    "odfafepnkmbhccpbejgmiehpchacaeak", // uBlock Origin, Edge
    "uBlock0@raymondhill.net",
    "ddkjiahejlhfcafbddmgiahcphecmpfh", // uBlock Origin Lite, Chrome
    "uBOLiteRedux@raymondhill.net",
    "pkehgijcmpdhfbdbbnkijodmdjhbjlgp", // Privacy Badger, Chrome
    "mkejgcgkdlddbggjhhflekkondicpnop", // Privacy Badger, Edge
    "jid1-MnnxcxisBPnSXQ@jetpack",      // Privacy Badger, Firefox
    "bkdgflcldnnnapblkhphbgpggdiikppg", // DuckDuckGo, Chrome
    "caoacbimdbbljakfhgikoodekdnlcgpk", // DuckDuckGo, Edge
    "jid1-ZAdIEUB7XOzOJw@jetpack",      // DuckDuckGo, Firefox
    "@contain-facebook",                // Facebook Container, by Mozilla
    "@testpilot-containers",            // Multi-Account Containers, by Mozilla
    "CanvasBlocker@kkapsner.de",
    "firefox@ghostery.com",
    "adguardadblocker@adguard.com",
    "{242af0bb-db11-4734-b7a0-61cb8a9b20fb}", // Malwarebytes, Firefox
];

/// Password managers among these add-on IDs and installed programs.
pub fn password_manager_names(ids: &[&str], programs: &[String]) -> Vec<&'static str> {
    let mut names: Vec<&str> = PASSWORD_MANAGERS.iter().filter(|(i, _)| ids.contains(i)).map(|(_, n)| *n)
        .chain(PASSWORD_PROGRAMS.iter().filter(|(n, _)| programs.iter().any(|p| starts_with(p, n))).map(|(_, n)| *n)).collect();
    names.sort();
    names.dedup();
    names
}

fn password_manager(f: &Facts) -> Finding {
    let id = "password-manager";
    let ids: Vec<&str> = f.extensions.iter().flatten().map(|e| e.id.as_str()).collect();
    let names = password_manager_names(&ids, f.programs.as_deref().unwrap_or_default());
    let why = "It remembers a different strong password for every site, so one leak can't open your other accounts.";
    if !names.is_empty() {
        return finding(id, Good, &format!("You have a password manager ({})", names.join(", ")), why, "");
    }
    if let Some(e) = f.extensions.as_ref().err().or(f.programs.as_ref().err()) {
        return unknown(id, "whether you have a password manager", e);
    }
    finding(id, Attention, "We didn't find a password manager", why,
        "If you reuse a password, one leaked website can give away the rest.")
}

fn extensions(f: &Facts) -> Finding {
    let id = "extensions";
    let why = "Browser add-ons that can see every page can also see what you type, including at your bank.";
    let list = match &f.extensions { Ok(l) => l, Err(e) => return unknown(id, "your browser add-ons", e) };
    // The same add-on in two browsers is one thing to think about.
    let mut by_name: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for e in list {
        let known = TRUSTED_BLOCKERS.contains(&e.id.as_str()) || PASSWORD_MANAGERS.iter().any(|(i, _)| *i == e.id);
        if e.sees_everything && !known {
            let browsers = by_name.entry(&e.name).or_default();
            if !browsers.contains(&e.browser) { browsers.push(e.browser); }
        }
    }
    let items: Vec<String> = by_name.iter().map(|(name, b)| format!("{name} (in {})", b.join(" and "))).collect();
    match items.len() {
        0 => finding(id, Good, "No unfamiliar add-ons in Chrome, Edge, Brave or Firefox", why, ""),
        n => Finding { items, ..finding(id, Attention,
            &if n == 1 { "1 browser add-on can see every page you visit".to_string() } else { format!("{n} browser add-ons can see every page you visit") },
            why, "Keep the ones you know and use. Remove any you don't remember adding.") },
    }
}

/// Name to look for in installed programs, start of the running file's name, and name to show.
const REMOTE_CONTROL: [(&str, &str, &str); 16] = [
    ("AnyDesk", "anydesk", "AnyDesk"),
    ("TeamViewer", "teamviewer", "TeamViewer"),
    ("RustDesk", "rustdesk", "RustDesk"),
    ("UltraViewer", "ultraviewer", "UltraViewer"),
    ("ScreenConnect", "screenconnect", "ScreenConnect"),
    ("ConnectWise Control", "connectwisecontrol", "ScreenConnect"),
    ("Supremo", "supremo", "Supremo"),
    ("LogMeIn", "logmein", "LogMeIn"),
    ("GoToAssist", "gotoassist", "GoToAssist"),
    ("Splashtop", "srserver", "Splashtop"),
    ("AweSun", "awesun", "AweSun"),
    ("Zoho Assist", "zohomeeting", "Zoho Assist"),
    ("DWAgent", "dwagent", "DWAgent"),
    ("Remote Utilities", "rutserv", "Remote Utilities"),
    ("Chrome Remote Desktop", "remoting_host", "Chrome Remote Desktop"),
    ("Ammyy", "aa_v3", "Ammyy Admin"),
];

fn starts_with(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|t| t.eq_ignore_ascii_case(start))
}

fn remote_control(f: &Facts) -> Finding {
    let id = "remote-control";
    let why = "Phone scammers often talk people into installing these so they can control the computer.";
    let mut items: Vec<String> = REMOTE_CONTROL.iter().filter(|(program, file, _)| {
        f.programs.as_ref().is_ok_and(|l| l.iter().any(|p| starts_with(p, program)))
            || f.running.as_ref().is_ok_and(|l| l.iter().any(|p| starts_with(p, file)))
    }).map(|t| t.2.to_string()).collect();
    items.sort();
    items.dedup();
    if !items.is_empty() {
        return Finding { items, ..finding(id, Attention, "This computer has remote-control software", why,
            "If you or someone you trust set this up, it's fine to keep. If not, remove it and ask for help.") };
    }
    // Only a complete look can say that nothing was found.
    if let Some(e) = f.programs.as_ref().err().or(f.running.as_ref().err()) {
        return unknown(id, "for remote-control programs", e);
    }
    finding(id, Good, "We didn't find any common remote-control programs", why, "")
}

/// Websites that may send notifications, with the browser they belong to.
pub fn alerts(sites: &Read<Vec<(String, &'static str)>>) -> Finding {
    let id = "alerts";
    let why = "Alerts from websites pop up in the corner of the screen. Scammers use them for fake virus warnings.";
    let mut x = match sites {
        Err(e) => unknown(id, "which websites can send you alerts", e),
        Ok(s) if s.is_empty() => finding(id, Good, "No website can send you alerts through Chrome, Edge or Brave", why, ""),
        Ok(s) => Finding { items: s.iter().map(|(site, browser)| format!("{site} (in {browser})")).collect(), ..finding(id, Attention,
            &if s.len() == 1 { "1 website can send you alerts".to_string() } else { format!("{} websites can send you alerts", s.len()) },
            why, "They keep coming even after you move to Firefox.") },
    };
    x.steps = steps::for_alerts(sites);
    x
}

/// Findings in the order they should be dealt with.
pub fn evaluate(f: &Facts, today: Day) -> Vec<Finding> {
    let mut all = vec![
        remote_control(f),
        health("antivirus", &f.antivirus, "virus protection", "off or out of date", "It stops most harmful downloads before they run.",
            "A bad download could run without anything stopping it."),
        // A waiting restart may be the new version, so it comes first.
        updates(f, today),
        windows_version(f, today),
        password_manager(f),
        browser(f),
        extensions(f),
        health("firewall", &f.firewall, "firewall", "off", "It blocks strangers on the same network from connecting to your computer.",
            "Other devices could reach this computer, especially on public Wi-Fi."),
        encryption(f),
        asks_first(f),
    ];
    for x in &mut all { x.steps = steps::for_finding(x, f); }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Day = day(2026, 12, 23);

    fn healthy() -> Facts {
        Facts {
            os: Ok(Os { build: 26200, edition: "Core".into() }),
            updates: Ok(Updates { last_installed: Some(TODAY - 10), restart_needed: false }),
            antivirus: Ok(Health::Good), firewall: Ok(Health::Good), encryption: Ok(Encryption::On),
            asks_before_changes: Ok(true), default_browser: Ok(Browser::Firefox), firefox_installed: Ok(true),
            extensions: Ok(vec![]), programs: Ok(vec!["Bitwarden".into()]), running: Ok(vec!["explorer.exe".into()]),
        }
    }
    fn get(f: &Facts, id: &str) -> Finding { evaluate(f, TODAY).into_iter().find(|x| x.id == id).unwrap() }
    fn status(f: &Facts, id: &str) -> Status { get(f, id).status }

    #[test]
    fn healthy_computer_is_all_good() {
        for x in evaluate(&healthy(), TODAY) { assert_eq!(x.status, Good, "{}", x.id); }
    }

    #[test]
    fn a_failed_read_is_never_good() {
        for x in evaluate(&Facts::unreadable("blocked"), TODAY) {
            assert_eq!(x.status, Unknown, "{}", x.id);
            assert_eq!(x.detail, "blocked");
        }
    }

    /// Break one read at a time: something must say so, and nothing may become more reassuring.
    #[test]
    fn each_single_failure_shows() {
        let no = || "blocked".to_string();
        let broken: Vec<(&str, Facts)> = vec![
            ("windows-version", Facts { os: Err(no()), ..healthy() }),
            ("updates", Facts { updates: Err(no()), ..healthy() }),
            ("antivirus", Facts { antivirus: Err(no()), ..healthy() }),
            ("firewall", Facts { firewall: Err(no()), ..healthy() }),
            ("encryption", Facts { encryption: Err(no()), ..healthy() }),
            ("asks-first", Facts { asks_before_changes: Err(no()), ..healthy() }),
            ("browser", Facts { default_browser: Err(no()), ..healthy() }),
            ("extensions", Facts { extensions: Err(no()), ..healthy() }),
            ("remote-control", Facts { programs: Err(no()), ..healthy() }),
            ("remote-control", Facts { running: Err(no()), ..healthy() }),
            ("password-manager", Facts { programs: Err(no()), ..healthy() }),
        ];
        for (id, f) in broken { assert_eq!(status(&f, id), Unknown, "{id}"); }
    }

    #[test]
    fn everything_to_sort_out_says_what_to_do() {
        let e = Extension { id: "a".into(), name: "A".into(), browser: "Chrome", sees_everything: true };
        let bad = Facts {
            os: Ok(Os { build: 26100, edition: "Core".into() }), updates: Ok(Updates { last_installed: Some(0), restart_needed: true }),
            antivirus: Ok(Health::Bad), firewall: Ok(Health::Bad), encryption: Ok(Encryption::Off),
            asks_before_changes: Ok(false), default_browser: Ok(Browser::Chrome), firefox_installed: Ok(false),
            extensions: Ok(vec![e]), programs: Ok(vec!["AnyDesk".into()]), running: Ok(vec![]),
        };
        for x in evaluate(&bad, TODAY) {
            assert_eq!(x.status, Attention, "{}", x.id);
            assert!(!x.steps.is_empty(), "{}", x.id);
        }
        for x in evaluate(&Facts::unreadable("blocked"), TODAY) { assert!(!x.steps.is_empty(), "{}", x.id); }
        for x in evaluate(&healthy(), TODAY) { assert!(x.steps.is_empty(), "{}", x.id); }
    }

    #[test]
    fn encryption_steps_fit_the_edition() {
        let first = |edition: &str| get(&Facts { encryption: Ok(Encryption::Off), os: Ok(Os { build: 26200, edition: edition.into() }), ..healthy() },
            "encryption").steps[0].page;
        assert_eq!(first("Core"), Some(steps::Page::Privacy));
        assert_eq!(first("Professional"), Some(steps::Page::Bitlocker));
    }

    #[test]
    fn only_listed_pages_can_be_opened() {
        assert!(serde_json::from_str::<steps::Page>("\"updates\"").is_ok());
        assert!(serde_json::from_str::<steps::Page>("\"calc.exe\"").is_err());
    }

    #[test]
    fn windows_versions() {
        let v = |build, edition: &str| status(&Facts { os: Ok(Os { build, edition: edition.into() }), ..healthy() }, "windows-version");
        assert_eq!(v(26100, "Core"), Attention);
        assert_eq!(v(26100, "Professional"), Attention);
        assert_eq!(v(26100, "Enterprise"), Good);
        assert_eq!(v(26300, "Core"), Good);
        assert_eq!(v(22631, "Core"), Attention);
        assert_eq!(v(19045, "Core"), Attention);
        assert_eq!(v(19044, "EnterpriseS"), Unknown);
        assert_eq!(v(26100, "ServerDatacenter"), Unknown);
        assert_eq!(v(29999, "Core"), Unknown);
    }

    #[test]
    fn update_age() {
        let v = |last_installed, restart_needed| status(&Facts { updates: Ok(Updates { last_installed, restart_needed }), ..healthy() }, "updates");
        assert_eq!(v(Some(TODAY - 45), false), Good);
        assert_eq!(v(Some(TODAY - 46), false), Attention);
        assert_eq!(v(Some(TODAY), true), Attention);
        assert_eq!(v(None, false), Unknown);
        assert_eq!(v(Some(TODAY + 30), false), Unknown);
    }

    #[test]
    fn only_finished_encryption_is_good() {
        for e in [Encryption::Off, Encryption::InProgress, Encryption::Paused, Encryption::NotFinished, Encryption::NotAvailable] {
            assert_ne!(status(&Facts { encryption: Ok(e), ..healthy() }, "encryption"), Good, "{e:?}");
        }
    }

    #[test]
    fn password_managers() {
        let f = Facts { programs: Ok(vec!["KeePassXC".into()]), ..healthy() };
        assert_eq!(get(&f, "password-manager").title, "You have a password manager (KeePassXC)");
        let f = Facts { programs: Ok(vec!["Notepad".into()]), ..healthy() };
        assert_eq!(status(&f, "password-manager"), Attention);
        let e = Extension { id: "nngceckbapebfimnlniiiahkandclblb".into(), name: "Bitwarden".into(), browser: "Chrome", sees_everything: true };
        let f = Facts { extensions: Ok(vec![e]), ..f };
        assert_eq!(status(&f, "password-manager"), Good);
        assert_eq!(status(&f, "extensions"), Good);
    }

    #[test]
    fn trusted_blockers_are_not_listed_but_lookalikes_are() {
        let e = |id: &str, name: &str, browser| Extension { id: id.into(), name: name.into(), browser, sees_everything: true };
        let f = Facts { extensions: Ok(vec![
            e("odfafepnkmbhccpbejgmiehpchacaeak", "uBlock Origin", "Edge"),
            e("@contain-facebook", "Facebook Container", "Firefox"),
            e("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "uBlock Origin", "Chrome"),
            e("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "Dark Mode", "Chrome"),
            e("cccccccccccccccccccccccccccccccc", "Dark Mode", "Edge"),
        ]), ..healthy() };
        let x = get(&f, "extensions");
        assert_eq!(x.items, ["Dark Mode (in Chrome and Edge)", "uBlock Origin (in Chrome)"]);
        assert!(x.title.starts_with("2 "));
    }

    #[test]
    fn alerts_name_the_site_and_give_steps_for_its_browser() {
        let x = alerts(&Ok(vec![("prize.example".into(), "Edge")]));
        assert!(x.status == Attention && x.items == ["prize.example (in Edge)"] && x.steps[0].page == Some(steps::Page::Edge));
        assert!(x.steps.iter().all(|s| s.page != Some(steps::Page::Chrome)));
        assert_eq!(alerts(&Ok(vec![])).status, Good);
        let x = alerts(&Err("blocked".into()));
        assert!(x.status == Unknown && x.detail == "blocked" && !x.steps.is_empty());
    }

    #[test]
    fn remote_control_found_while_only_running() {
        let f = Facts { running: Ok(vec!["AnyDesk (1).exe".into()]), ..healthy() };
        assert_eq!(get(&f, "remote-control").items, ["AnyDesk"]);
    }

    #[test]
    fn having_firefox_is_not_the_same_as_using_it() {
        let f = Facts { default_browser: Ok(Browser::Edge), ..healthy() };
        assert_eq!(status(&f, "browser"), Attention);
    }
}

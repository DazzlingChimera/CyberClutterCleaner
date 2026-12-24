//! Making Firefox safer: what we offer, what is already there, and how each part is switched on.
//!
//! Everything goes through Firefox's own settings for administrators ("policies"), so nothing
//! inside Firefox is altered and taking the setting away brings back what was there before.
use crate::browsers::Profiles;
use crate::facts::Read;
use crate::rules::password_manager_names;
use crate::steps::{Page, Step};
use crate::undo::{Edit, Raw, Record, Store, POLICY};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::BTreeSet;

/// Older versions don't understand all of these settings. Firefox updates itself, so few people have one.
pub const OLDEST: u32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Item { Scams, Ublock, Notifications, Bitwarden, Https }

pub const ITEMS: [Item; 5] = [Item::Scams, Item::Ublock, Item::Notifications, Item::Bitwarden, Item::Https];

/// Names that only work on a home network, such as the page for setting up a Wi-Fi router.
/// Quad9 can't know them, so Firefox asks the network instead.
const HOME_NAMES: [&str; 9] = [
    "lan", "home", "home.arpa", "internal", "fritz.box", "routerlogin.net", "tplinkwifi.net", "router.asus.com", "orbilogin.com",
];

fn addon(id: &'static str) -> Vec<Edit> {
    vec![Edit::Entry { list: "ExtensionSettings", id, to: json!({
        // Firefox adds it by itself, and the person can still switch it off.
        "installation_mode": "normal_installed",
        "install_url": format!("https://addons.mozilla.org/firefox/downloads/latest/{id}/latest.xpi"),
    }) }]
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Scams => "scams", Item::Ublock => "ublock", Item::Notifications => "notifications",
            Item::Bitwarden => "bitwarden", Item::Https => "https",
        }
    }
    pub fn from_name(name: &str) -> Option<Item> { ITEMS.into_iter().find(|i| i.name() == name) }

    pub fn addon_id(self) -> Option<&'static str> {
        match self {
            Item::Ublock => Some("uBlock0@raymondhill.net"),
            Item::Bitwarden => Some("{446900e4-71c2-419f-a6a7-df9c091e268b}"),
            _ => None,
        }
    }

    pub fn edits(self) -> Vec<Edit> {
        let value = |key, name: &str, to| Edit::Value { key, name: name.into(), to };
        match self {
            Item::Ublock | Item::Bitwarden => self.addon_id().map(addon).unwrap_or_default(),
            Item::Notifications => vec![value(r"Permissions\Notifications", "BlockNewRequests", Raw::number(1))],
            Item::Https => vec![value("", "HttpsOnlyMode", Raw::text("enabled"))],
            Item::Scams => {
                let mut all = vec![
                    value("DNSOverHTTPS", "Enabled", Raw::number(1)),
                    value("DNSOverHTTPS", "ProviderURL", Raw::text("https://dns.quad9.net/dns-query")),
                    // With this on, Firefox asks the ordinary address book when Quad9 says "no such site",
                    // so a blocked site would open anyway.
                    value("DNSOverHTTPS", "Fallback", Raw::number(0)),
                    // Hotel Wi-Fi blocks Quad9 until you sign in. uBlock Origin holds up the sign-in page
                    // while it waits for an answer, for over a minute at Firefox's usual 30 seconds per try.
                    // https://bugzilla.mozilla.org/show_bug.cgi?id=2095141
                    Edit::Entry { list: "Preferences", id: "network.trr.request_timeout_mode_trronly_ms",
                        to: json!({ "Value": 3000, "Status": "default", "Type": "number" }) },
                ];
                for (i, name) in HOME_NAMES.iter().enumerate() {
                    all.push(value(r"DNSOverHTTPS\ExcludedDomains", &(i + 1).to_string(), Raw::text(name)));
                }
                all
            }
        }
    }

    /// The Firefox settings that show the person already made their own choice.
    fn own_choice(self) -> &'static [&'static str] {
        match self {
            Item::Scams => &["network.trr.mode", "network.trr.uri"],
            Item::Notifications => &["permissions.default.desktop-notification"],
            Item::Https => &["dom.security.https_only_mode"],
            _ => &[],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Item::Scams => "Block known scam sites",
            Item::Ublock => "Block ads and fake download buttons",
            Item::Notifications => "Stop websites asking to send you notifications",
            Item::Bitwarden => "Add the Bitwarden password manager",
            Item::Https => "Ask before opening sites without a secure connection",
        }
    }
    fn why(self) -> &'static str {
        match self {
            Item::Scams => "Firefox will look up websites through Quad9, a free non-profit service that refuses to open sites known for scams and viruses. It won't catch brand new ones.",
            Item::Ublock => "Adds uBlock Origin, a free ad blocker. It also hides many of the fake \"your PC is infected\" pop-ups. It can see the pages you visit, which is how it blocks things.",
            Item::Notifications => "Those pop-ups in the corner of the screen are often fake virus warnings. Sites you already allowed can still send them.",
            Item::Bitwarden => "It remembers a different strong password for every site. This only adds the button to Firefox. You make your free account later.",
            Item::Https => "Firefox already uses a secure connection when a site has one. This adds a full-page warning when a site doesn't, which also appears on some hotel and café Wi-Fi sign-in pages.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Can be switched on.
    Ready,
    /// Switched on by this app, and can be undone.
    Ours,
    /// Already there, or already decided by the person. Left alone.
    Already,
    /// Set by a workplace, a school or another program. Left alone.
    Managed,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    pub item: Item,
    pub title: &'static str,
    pub why: &'static str,
    pub state: State,
    /// Whether the box starts ticked.
    pub ticked: bool,
    pub note: String,
}

/// Everything the first Firefox screen shows.
#[derive(Clone, Debug, Serialize)]
pub struct Setup {
    pub firefox: FirefoxState,
    pub running: bool,
    pub offers: Vec<Offer>,
    /// Shown when nothing can be set up at all.
    pub problem: String,
    pub next: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FirefoxState { Missing, TooOld, Ready, Unknown }

/// What was read from the computer. Each part can fail on its own.
pub struct Look {
    /// The main version number, or `None` when Firefox isn't installed.
    pub version: Read<Option<u32>>,
    pub running: Read<bool>,
    pub profiles: Read<Profiles>,
    pub ours: Read<Vec<String>>,
    /// For each item, whether someone else already set it.
    pub taken: Vec<(Item, Read<bool>)>,
    pub programs: Read<Vec<String>>,
}

/// Whether someone else already set what this item needs. `elsewhere` holds the names of Firefox rules
/// kept in other places, which ours would replace as a whole.
pub fn taken(item: Item, store: &dyn Store, elsewhere: &BTreeSet<String>) -> Read<bool> {
    let filled = |key: String| store.names(&key).map(|n| n.is_some_and(|n| !n.is_empty()));
    for edit in item.edits() {
        match edit {
            Edit::Setting { key, name, .. } => if store.get(&key, name)?.is_some() { return Ok(true); },
            Edit::Value { key: "", name, .. } => {
                if elsewhere.contains(&name) || store.get(POLICY, &name)?.is_some() { return Ok(true); }
            }
            Edit::Value { key, .. } => {
                let top = key.split('\\').next().unwrap_or(key);
                if elsewhere.contains(top) || store.get(POLICY, top)?.is_some() || filled(format!(r"{POLICY}\{key}"))? { return Ok(true); }
            }
            Edit::Entry { list, id, .. } => {
                if elsewhere.contains(list) || filled(format!(r"{POLICY}\{list}"))? { return Ok(true); }
                if let Some(raw) = store.get(POLICY, list)? {
                    let all = raw.as_object()?;
                    // A workplace can forbid all add-ons except its own.
                    if all.contains_key(id) || all.get("*").is_some_and(|x| x["installation_mode"] == Json::from("blocked")) { return Ok(true); }
                }
            }
        }
    }
    Ok(false)
}

/// Other ad blockers. Two at once can break pages.
const OTHER_BLOCKERS: [(&str, &str); 5] = [
    ("adguardadblocker@adguard.com", "AdGuard"),
    ("uBOLiteRedux@raymondhill.net", "uBlock Origin Lite"),
    ("firefox@ghostery.com", "Ghostery"),
    ("{d10d0bf8-f5b5-c8b4-a8b2-2b9879e08c5d}", "Adblock Plus"),
    ("jid1-NIfFY2CA8fy1tg@jetpack", "AdBlock"),
];

fn offer(item: Item, look: &Look) -> Offer {
    let make = |state, ticked, note: &str| Offer { item, title: item.title(), why: item.why(), state, ticked, note: note.into() };
    let unknown = |why: &str| make(State::Unknown, false, &format!("We couldn't check this, so we won't change it. Reason: {why}"));

    let ours = match &look.ours { Ok(o) => o.iter().any(|o| o == item.name()), Err(e) => return unknown(e) };
    let profiles = match &look.profiles { Ok(p) => p, Err(e) => return unknown(e) };
    let chosen = item.own_choice().iter().any(|p| profiles.own.contains_key(*p));
    if ours {
        let note = if chosen { "Firefox now uses a different choice, made in its own settings." } else { "" };
        return make(State::Ours, false, note);
    }
    match look.taken.iter().find(|(i, _)| *i == item).map(|(_, r)| r) {
        Some(Ok(false)) => {}
        Some(Ok(true)) => return make(State::Managed, false, "A workplace, a school or another program already decides this, so we'll leave it."),
        Some(Err(e)) => return unknown(e),
        None => return unknown("not looked at"),
    }
    if let Some(id) = item.addon_id() {
        if let Some(a) = profiles.addons.iter().find(|a| a.extension.id == id) {
            return make(State::Already, false, if a.active { "You already have it." } else { "You have it, but it's turned off. We'll leave it that way." });
        }
    }
    if chosen {
        return make(State::Already, false, "You already made your own choice for this in Firefox, so we'll leave it.");
    }
    let has = |id: &str| profiles.addons.iter().any(|a| a.active && a.extension.id == id);
    match item {
        Item::Ublock => match OTHER_BLOCKERS.iter().find(|(id, _)| has(id)) {
            Some((_, name)) => make(State::Ready, false, &format!("You already have {name}. Two ad blockers can break pages, so choose one.")),
            None => make(State::Ready, true, ""),
        },
        Item::Bitwarden => {
            let ids: Vec<&str> = profiles.addons.iter().filter(|a| a.active).map(|a| a.extension.id.as_str()).collect();
            let programs = look.programs.as_deref().unwrap_or_default();
            let names = password_manager_names(&ids, programs);
            let others: Vec<&str> = names.into_iter().filter(|n| *n != "Bitwarden").collect();
            if others.is_empty() { make(State::Ready, true, "") }
            else { make(State::Ready, false, &format!("You already have {}. Two password managers get in each other's way, so choose one.", others.join(" and "))) }
        }
        Item::Https => make(State::Ready, false, ""),
        _ => make(State::Ready, true, ""),
    }
}

pub fn describe(look: &Look) -> Setup {
    let (firefox, problem) = match &look.version {
        Ok(None) => (FirefoxState::Missing, String::new()),
        Ok(Some(v)) if *v < OLDEST => (FirefoxState::TooOld,
            "Your Firefox is too old for this. Open Firefox, click the three lines at the top right, then Help and About Firefox. Let it update, then come back.".into()),
        Ok(Some(_)) => (FirefoxState::Ready, String::new()),
        Err(e) => (FirefoxState::Unknown, format!("We couldn't check your copy of Firefox, so we won't change it. Reason: {e}")),
    };
    let offers: Vec<Offer> = ITEMS.iter().map(|i| offer(*i, look)).collect();
    let next = next_steps(&offers);
    Setup { firefox, running: look.running == Ok(true), offers, problem, next }
}

fn next_steps(offers: &[Offer]) -> Vec<Step> {
    let ours = |item| offers.iter().any(|o| o.item == item && o.state == State::Ours);
    let go = |page, text: &str| Step { text: text.into(), page: Some(page) };
    let mut steps = vec![
        go(Page::Firefox, "If Firefox is open, close all its windows first. Then open it, and go through its short welcome if it shows one. Add-ons can take a minute to appear."),
        go(Page::FirefoxImport, "Bring over your bookmarks from Chrome or Edge. In the window that opens, choose your old browser. If it offers passwords, leave them out for now."),
        go(Page::Browsers, "Make Firefox the browser that opens your links. In Default apps, choose Firefox, then press Set default."),
    ];
    if ours(Item::Scams) {
        steps.push(go(Page::BlockedTest, "Try the scam-site block. This opens a harmless test address. You should see \"We're having trouble finding that site\"."));
        steps.push(Step { page: None, text: "If you ever see that page on another site, check the address for spelling mistakes. Don't press \"Always continue for this site\" unless you're sure it's real.".into() });
    }
    steps.push(Step { page: None, text: "Firefox may say \"Your browser is being managed by your organization\". That's this app's settings. Nobody is watching you.".into() });
    steps
}

/// What the part with administrator rights may be asked to do. Anything else is refused.
#[derive(Clone, Debug, PartialEq)]
pub enum Job { SetUp { install: bool, items: Vec<Item> }, Undo(Vec<Item>) }

impl Job {
    pub fn to_args(&self) -> String {
        let list = |items: &[Item]| items.iter().map(|i| i.name()).collect::<Vec<_>>().join(",");
        match self {
            Job::SetUp { install: true, items } => format!("--admin install {}", list(items)),
            Job::SetUp { install: false, items } => format!("--admin setup {}", list(items)),
            Job::Undo(items) => format!("--admin undo {}", list(items)),
        }
    }
    /// `args` is everything after the program's name.
    pub fn from_args(args: &[String]) -> Option<Job> {
        let [first, what, items] = args else { return None };
        if first != "--admin" { return None; }
        let items: Vec<Item> = items.split(',').map(Item::from_name).collect::<Option<_>>()?;
        match what.as_str() {
            "install" => Some(Job::SetUp { install: true, items }),
            "setup" => Some(Job::SetUp { install: false, items }),
            "undo" => Some(Job::Undo(items)),
            _ => None,
        }
    }
}

/// How the part with administrator rights went. It can only answer with a number.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u32)]
pub enum Outcome { Done = 0, Refused = 10, NoDownload = 11, NotMozilla = 12, NoInstall = 13, NotChanged = 14, SomeLeft = 15, NotUndone = 16, FirewallOff = 17 }

impl Outcome {
    pub fn from_code(code: u32) -> Option<Outcome> {
        use Outcome::*;
        [Done, Refused, NoDownload, NotMozilla, NoInstall, NotChanged, SomeLeft, NotUndone, FirewallOff].into_iter().find(|o| *o as u32 == code)
    }
    pub fn message(self) -> &'static str {
        match self {
            Outcome::Done => "",
            Outcome::Refused => "The app asked for something it isn't allowed to do. Nothing was changed.",
            Outcome::NoDownload => "Firefox couldn't be downloaded. Check that you're online, then try again. Nothing was changed.",
            Outcome::NotMozilla => "The Firefox download wasn't signed by Mozilla, so we didn't open it. Nothing was changed.",
            Outcome::NoInstall => "Firefox couldn't be installed. None of its settings were changed.",
            Outcome::NotChanged => "Some settings couldn't be changed. The list shows which ones are on.",
            Outcome::SomeLeft => "Undone, except for settings that something else has changed since. We left those alone.",
            Outcome::NotUndone => "Something couldn't be undone. The list shows what's still on. Try again.",
            Outcome::FirewallOff => "The firewall couldn't be turned on. If this computer belongs to a workplace, ask them. Otherwise use the steps instead.",
        }
    }
}

/// Change the settings. Needs administrator rights.
pub fn change(store: &mut dyn Store, job: &Job) -> Outcome {
    match job {
        Job::SetUp { items, .. } => {
            let mut all_ok = true;
            for item in items { all_ok &= crate::undo::apply(store, item.name(), &item.edits()).is_ok(); }
            if all_ok { Outcome::Done } else { Outcome::NotChanged }
        }
        Job::Undo(items) => {
            let names: Vec<String> = items.iter().map(|i| i.name().to_string()).collect();
            match crate::undo::undo(store, &names) {
                Ok(left) if left.is_empty() => Outcome::Done,
                Ok(_) => Outcome::SomeLeft,
                Err(_) => Outcome::NotUndone,
            }
        }
    }
}

pub fn ours(store: &dyn Store) -> Read<Vec<String>> { Record::load(store).map(|r| r.items()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browsers::Addon;
    use crate::facts::Extension;
    use crate::undo::tests::Memory;

    fn addon(id: &str, active: bool) -> Addon {
        Addon { extension: Extension { id: id.into(), name: "x".into(), browser: "Firefox", sees_everything: true }, active, from_policy: false }
    }
    fn look() -> Look {
        Look { version: Ok(Some(162)), running: Ok(false), profiles: Ok(Profiles::default()), ours: Ok(vec![]),
            taken: ITEMS.iter().map(|i| (*i, Ok(false))).collect(), programs: Ok(vec![]) }
    }
    fn get(l: &Look, item: Item) -> Offer { describe(l).offers.into_iter().find(|o| o.item == item).unwrap() }

    #[test]
    fn a_fresh_computer_gets_everything_except_the_warning_page() {
        let ticked: Vec<Item> = describe(&look()).offers.iter().filter(|o| o.ticked).map(|o| o.item).collect();
        assert_eq!(ticked, [Item::Scams, Item::Ublock, Item::Notifications, Item::Bitwarden]);
    }

    #[test]
    fn what_someone_already_has_is_left_alone() {
        let mut l = look();
        l.profiles = Ok(Profiles {
            addons: vec![addon("uBlock0@raymondhill.net", false), addon("jetpack-extension@dashlane.com", true)],
            own: [("network.trr.mode".to_string(), "5".to_string())].into(),
        });
        assert_eq!(get(&l, Item::Ublock).state, State::Already);
        assert_eq!(get(&l, Item::Scams).state, State::Already);
        let b = get(&l, Item::Bitwarden);
        assert!(b.state == State::Ready && !b.ticked && b.note.contains("Dashlane"));
        l.programs = Ok(vec!["1Password 8".into()]);
        assert!(get(&l, Item::Bitwarden).note.contains("1Password and Dashlane"));
    }

    #[test]
    fn unreadable_never_looks_ready() {
        let mut l = look();
        l.profiles = Err("blocked".into());
        l.version = Err("blocked".into());
        let s = describe(&l);
        assert!(s.offers.iter().all(|o| o.state == State::Unknown && !o.ticked));
        assert!(s.firefox == FirefoxState::Unknown && s.problem.contains("blocked"));
        l = look();
        l.ours = Err("damaged".into());
        assert!(describe(&l).offers.iter().all(|o| o.state == State::Unknown));
        l = look();
        l.version = Ok(Some(115));
        assert_eq!(describe(&l).firefox, FirefoxState::TooOld);
    }

    #[test]
    fn workplace_rules_are_noticed_wherever_they_are() {
        let none = BTreeSet::new();
        let mut m = Memory::default();
        for i in ITEMS { assert_eq!(taken(i, &m, &none), Ok(false)); }
        for (rule, item) in [("DNSOverHTTPS", Item::Scams), ("Preferences", Item::Scams), ("Permissions", Item::Notifications),
            ("ExtensionSettings", Item::Ublock), ("HttpsOnlyMode", Item::Https)] {
            assert_eq!(taken(item, &m, &[rule.to_string()].into()), Ok(true), "{rule}");
        }
        m.create(&format!(r"{POLICY}\DNSOverHTTPS")).unwrap();
        assert_eq!(taken(Item::Scams, &m, &none), Ok(false), "an empty key says nothing");
        m.set(&format!(r"{POLICY}\DNSOverHTTPS"), "Enabled", &Raw::number(0)).unwrap();
        assert_eq!(taken(Item::Scams, &m, &none), Ok(true));
        m.set(POLICY, "ExtensionSettings", &Raw::json(&json!({"other@x": {}}))).unwrap();
        assert_eq!(taken(Item::Ublock, &m, &none), Ok(false));
        m.set(POLICY, "ExtensionSettings", &Raw::json(&json!({"*": {"installation_mode": "blocked"}}))).unwrap();
        assert_eq!(taken(Item::Ublock, &m, &none), Ok(true));
        m.set(POLICY, "ExtensionSettings", &Raw::text("{oops")).unwrap();
        assert!(taken(Item::Ublock, &m, &none).is_err());
    }

    #[test]
    fn everything_on_then_everything_undone() {
        let mut m = Memory::default();
        m.create(r"SOFTWARE\Policies").unwrap();
        let before = m.keys.clone();
        assert_eq!(change(&mut m, &Job::SetUp { install: false, items: ITEMS.to_vec() }), Outcome::Done);
        assert_eq!(ours(&m).unwrap().len(), ITEMS.len());
        assert_eq!(change(&mut m, &Job::Undo(ITEMS.to_vec())), Outcome::Done);
        assert_eq!(m.keys, before);
    }

    #[test]
    fn the_admin_part_only_takes_listed_jobs() {
        for job in [Job::SetUp { install: true, items: ITEMS.to_vec() }, Job::Undo(vec![Item::Https])] {
            let args: Vec<String> = job.to_args().split(' ').map(String::from).collect();
            assert_eq!(Job::from_args(&args), Some(job));
        }
        for bad in ["--admin", "--admin setup", "--admin setup calc.exe", "--admin run scams", "--admin undo scams extra", "setup scams x", "--admin setup scams,"] {
            assert_eq!(Job::from_args(&bad.split(' ').map(String::from).collect::<Vec<_>>()), None, "{bad}");
        }
    }
}

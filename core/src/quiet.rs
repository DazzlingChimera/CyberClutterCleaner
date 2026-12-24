//! Turning down what Windows collects: what we offer, what's already off, and the setting behind each part.
//!
//! Where Windows has an ordinary switch for something, that switch is used, so the person can change it back in
//! Settings. Rules for administrators are only used where there's no switch, or it's in a place we can't rely on.
use crate::facts::{Os, Read};
use crate::firefox::{self, Outcome, State};
use crate::steps::{Page, Step};
use crate::undo::{self, Edit, Raw, Record, Store, PEOPLE};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Item { Ads, Diagnostics, Offers, Suggestions, Activity, Typing, Search, Edge, Speech, Clipboard, Widgets }

pub const ITEMS: [Item; 11] = [Item::Ads, Item::Diagnostics, Item::Offers, Item::Suggestions, Item::Activity, Item::Typing, Item::Search, Item::Edge,
    Item::Speech, Item::Clipboard, Item::Widgets];

/// One value. `person` ones belong to an account, the others to the whole computer.
struct Place { person: bool, key: &'static str, name: &'static str, to: u32 }
const fn person(key: &'static str, name: &'static str, to: u32) -> Place { Place { person: true, key, name, to } }
const fn computer(key: &'static str, name: &'static str, to: u32) -> Place { Place { person: false, key, name, to } }

// https://learn.microsoft.com/windows/privacy/manage-connections-from-windows-operating-system-components-to-microsoft-services
const ADS: &[Place] = &[person(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0)];
const SPEECH: &[Place] = &[person(r"Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", 0)];
/// 1 is "required only". Home and Pro treat 0 the same.
const DIAGNOSTICS: &[Place] = &[computer(r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 1)];
const OFFERS: &[Place] = &[person(r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0)];
const CONTENT: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const SUGGESTIONS: &[Place] = &[
    person(CONTENT, "SubscribedContent-338393Enabled", 0),
    person(CONTENT, "SubscribedContent-353694Enabled", 0),
    person(CONTENT, "SubscribedContent-353696Enabled", 0),
];
const SYSTEM: &str = r"SOFTWARE\Policies\Microsoft\Windows\System";
const ACTIVITY: &[Place] = &[computer(SYSTEM, "EnableActivityFeed", 0), computer(SYSTEM, "PublishUserActivities", 0), computer(SYSTEM, "UploadUserActivities", 0)];
const CLIPBOARD: &[Place] = &[computer(SYSTEM, "AllowCrossDeviceClipboard", 0)];
const TYPING: &[Place] = &[
    person(r"Software\Microsoft\Personalization\Settings", "AcceptedPrivacyPolicy", 0),
    person(r"Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1),
    person(r"Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1),
    person(r"Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", 0),
];
const SEARCH: &[Place] = &[person(r"Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1)];
/// 1 is "required only" here too. Microsoft advises against 0.
const EDGE: &[Place] = &[computer(r"SOFTWARE\Policies\Microsoft\Edge", "DiagnosticData", 1)];
const WIDGETS_11: &[Place] = &[computer(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", 0)];
const WIDGETS_10: &[Place] = &[computer(r"SOFTWARE\Policies\Microsoft\Windows\Windows Feeds", "EnableFeeds", 0)];
const ALL: [&[Place]; 12] = [ADS, SPEECH, DIAGNOSTICS, OFFERS, SUGGESTIONS, ACTIVITY, CLIPBOARD, TYPING, SEARCH, EDGE, WIDGETS_11, WIDGETS_10];

/// An ordinary account's number, such as S-1-5-21-1-2-3-1001. Never a built-in one like the system's.
pub fn is_account(sid: &str) -> bool {
    let rest = sid.strip_prefix("S-1-5-21-").or_else(|| sid.strip_prefix("S-1-12-1-"));
    sid.len() < 100 && rest.is_some_and(|r| r.split('-').count() == 4 && r.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
}

/// Whether this is one of the places above.
pub fn is_place(key: &str) -> bool {
    let (is_person, inside) = match key.strip_prefix(PEOPLE).and_then(|k| k.strip_prefix('\\')).and_then(|k| k.split_once('\\')) {
        Some((sid, inside)) if is_account(sid) => (true, inside),
        Some(_) => return false,
        None => (false, key),
    };
    ALL.iter().any(|l| l.iter().any(|p| p.person == is_person && p.key == inside))
}

/// Rules can come from a workplace, so an existing one is never replaced.
pub fn is_rule(key: &str) -> bool { key.contains(r"\Policies\") }

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Ads => "ads", Item::Diagnostics => "diagnostics", Item::Offers => "offers", Item::Suggestions => "suggestions",
            Item::Activity => "activity", Item::Typing => "typing", Item::Search => "search", Item::Edge => "edge",
            Item::Speech => "speech", Item::Clipboard => "clipboard", Item::Widgets => "widgets",
        }
    }
    pub fn from_name(name: &str) -> Option<Item> { ITEMS.into_iter().find(|i| i.name() == name) }

    fn places(self, os: &Os) -> &'static [Place] {
        match self {
            Item::Ads => ADS, Item::Diagnostics => DIAGNOSTICS, Item::Offers => OFFERS, Item::Suggestions => SUGGESTIONS,
            Item::Activity => ACTIVITY, Item::Typing => TYPING, Item::Search => SEARCH, Item::Edge => EDGE,
            Item::Speech => SPEECH, Item::Clipboard => CLIPBOARD,
            Item::Widgets => if os.build >= 22000 { WIDGETS_11 } else { WIDGETS_10 },
        }
    }

    /// Microsoft doesn't list Home for these two rules, so there the person uses Settings instead.
    fn works_on(self, os: &Os) -> bool { !(os.edition.starts_with("Core") && matches!(self, Item::Activity | Item::Clipboard)) }

    /// What it's called in the undo record. Two people on one computer can each have their own.
    fn record_name(self, sid: &str) -> String {
        let one = |l: &[Place]| l[0].person;
        let own = match self {
            Item::Ads => one(ADS), Item::Offers => one(OFFERS), Item::Suggestions => one(SUGGESTIONS), Item::Typing => one(TYPING),
            Item::Search => one(SEARCH), Item::Speech => one(SPEECH), _ => false,
        };
        if own { format!("{}@{sid}", self.name()) } else { self.name().into() }
    }

    fn edits(self, os: &Os, sid: &str) -> Vec<Edit> {
        self.places(os).iter().map(|p| Edit::Setting {
            key: if p.person { format!(r"{PEOPLE}\{sid}\{}", p.key) } else { p.key.into() }, name: p.name, to: Raw::number(p.to),
        }).collect()
    }

    /// Whether the box starts ticked. Someone may be using the others.
    fn for_everyone(self) -> bool { !matches!(self, Item::Speech | Item::Clipboard | Item::Widgets) }

    fn title(self) -> &'static str {
        match self {
            Item::Ads => "Your advertising number",
            Item::Diagnostics => "Extra reports about how you use Windows",
            Item::Offers => "Offers based on what you do",
            Item::Suggestions => "Suggestions inside Settings",
            Item::Activity => "The history of what you open",
            Item::Typing => "Learning from what you type",
            Item::Search => "Web results in the Start menu",
            Item::Edge => "Extra reports from the Edge browser",
            Item::Speech => "Online voice typing",
            Item::Clipboard => "Sharing what you copy between devices",
            Item::Widgets => "The news and weather panel",
        }
    }
    fn why(self) -> &'static str {
        match self {
            Item::Ads => "Apps use this number to recognize you and show ads picked for you. You'll still see ads.",
            Item::Diagnostics => "Windows still sends the basic reports it needs for updates.",
            Item::Offers => "Microsoft uses reports from this computer to choose tips and ads for you.",
            Item::Suggestions => "Settings shows suggestions that are often ads for Microsoft's own products.",
            Item::Activity => "Windows keeps a list of the apps and files you use.",
            Item::Typing => "Windows builds a personal word list from your typing and handwriting. Turning this off can delete that list, and undoing won't bring it back.",
            Item::Search => "What you type in Start is sent to Bing. Turn this off to search only this computer. File Explorer's search also stops suggesting your earlier searches.",
            Item::Edge => "Edge can report the sites you visit. It still sends the basics it needs to work, even if you use Firefox.",
            Item::Speech => "Keep this if you talk to the computer instead of typing. Voice typing sends your voice to Microsoft.",
            Item::Clipboard => "Keep this if you copy on one device and paste on another.",
            Item::Widgets => "Keep this if you like the panel that opens from the taskbar.",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    pub item: Item,
    pub title: &'static str,
    pub why: &'static str,
    pub state: State,
    pub ticked: bool,
    pub note: &'static str,
    /// Turned off for everyone, or asked about because some people use it.
    pub for_everyone: bool,
}

/// Everything the screen shows.
#[derive(Clone, Debug, Serialize)]
pub struct Quiet {
    pub offers: Vec<Offer>,
    /// What people have to do in Windows' own settings.
    pub by_hand: Vec<Step>,
    pub problem: String,
}

fn state(item: Item, store: &dyn Store, record: &Record, os: &Os, sid: &str) -> Read<(State, &'static str)> {
    let mut all_off = true;
    let mut rule = false;
    for e in item.edits(os, sid) {
        let Edit::Setting { key, name, to } = e else { continue };
        let now = store.get(&key, name)?;
        all_off &= now.as_ref() == Some(&to);
        rule |= is_rule(&key) && now.is_some();
    }
    let ours = record.items().contains(&item.record_name(sid));
    Ok(match (ours, all_off) {
        (true, true) => (State::Ours, ""),
        (false, true) => (State::Already, "This is already turned down."),
        (_, false) if rule => (State::Managed, "A workplace, a school or another program already decides this, so we'll leave it."),
        (true, false) => (State::Ready, "This was switched back on since the last time. Windows updates sometimes do that."),
        (false, false) => (State::Ready, ""),
    })
}

pub fn describe(store: &dyn Store, os: &Read<Os>, sid: &Read<String>) -> Quiet {
    let read = || -> Read<Vec<Offer>> {
        let (os, sid) = (os.as_ref().map_err(String::clone)?, sid.as_ref().map_err(String::clone)?);
        let record = Record::load(store)?;
        Ok(ITEMS.into_iter().filter(|i| i.works_on(os)).map(|item| {
            let (state, note) = state(item, store, &record, os, sid).unwrap_or((State::Unknown, "We couldn't check this, so we won't change it."));
            Offer { item, title: item.title(), why: item.why(), state, ticked: state == State::Ready && item.for_everyone(), note, for_everyone: item.for_everyone() }
        }).collect())
    };
    let go = |page, text: &str| Step { text: text.into(), page: Some(page) };
    let mut by_hand = vec![];
    if os.as_ref().is_ok_and(|o| !Item::Activity.works_on(o)) {
        by_hand.push(go(Page::ActivityHistory, "Open Activity history and turn off everything there. You can also clear the history, but that can't be undone."));
        by_hand.push(go(Page::Clipboard, "Open Clipboard. Unless you copy on one device and paste on another, turn off sharing across devices."));
    }
    by_hand.push(go(Page::Location, "Open Location and turn it off for apps that don't need to know where you are. Leave it on if you use Find my device."));
    match read() {
        Ok(offers) => Quiet { offers, by_hand, problem: String::new() },
        Err(e) => Quiet { offers: vec![], by_hand, problem: format!("We couldn't check these settings, so we won't change them. Reason: {e}") },
    }
}

/// What the part with administrator rights may be asked to do, besides setting up Firefox. `sid` says whose settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Job { TurnDown { items: Vec<Item>, sid: String }, PutBack { items: Vec<Item>, sid: String }, PutEverythingBack { sid: String }, Firewall }

impl Job {
    pub fn to_args(&self) -> String {
        let list = |items: &[Item]| items.iter().map(|i| i.name()).collect::<Vec<_>>().join(",");
        match self {
            Job::TurnDown { items, sid } => format!("--admin turn-down {} {sid}", list(items)),
            Job::PutBack { items, sid } => format!("--admin put-back {} {sid}", list(items)),
            Job::PutEverythingBack { sid } => format!("--admin put-everything-back {sid}"),
            Job::Firewall => "--admin firewall".into(),
        }
    }
    /// `args` is everything after the program's name.
    pub fn from_args(args: &[String]) -> Option<Job> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let items = |list: &str| list.split(',').map(Item::from_name).collect::<Option<Vec<_>>>();
        match args.as_slice() {
            ["--admin", "firewall"] => Some(Job::Firewall),
            ["--admin", "put-everything-back", sid] if is_account(sid) => Some(Job::PutEverythingBack { sid: sid.to_string() }),
            ["--admin", "turn-down", list, sid] if is_account(sid) => Some(Job::TurnDown { items: items(list)?, sid: sid.to_string() }),
            ["--admin", "put-back", list, sid] if is_account(sid) => Some(Job::PutBack { items: items(list)?, sid: sid.to_string() }),
            _ => None,
        }
    }
}

/// Names in the undo record that this person can put back: the computer's, and their own.
pub fn undoable(store: &dyn Store, sid: &str) -> Read<Vec<String>> {
    Ok(Record::load(store)?.items().into_iter().filter(|i| i.split_once('@').is_none_or(|(_, whose)| whose == sid)).collect())
}

/// Titles of what this app has switched on, for the last screen.
pub fn switched_on(store: &dyn Store, sid: &str) -> Read<Vec<&'static str>> {
    let names = undoable(store, sid)?;
    Ok(names.iter().filter_map(|n| {
        let name = n.split('@').next().unwrap_or(n);
        firefox::Item::from_name(name).map(firefox::Item::title).or_else(|| Item::from_name(name).map(Item::title))
    }).collect())
}

fn put_back(store: &mut dyn Store, names: &[String]) -> Outcome {
    match undo::undo(store, names) {
        Ok(left) if left.is_empty() => Outcome::Done,
        Ok(_) => Outcome::SomeLeft,
        Err(_) => Outcome::NotUndone,
    }
}

/// Change the settings. Needs administrator rights. The firewall isn't kept here.
pub fn change(store: &mut dyn Store, job: &Job, os: &Os) -> Outcome {
    match job {
        Job::TurnDown { items, sid } => {
            // Someone who isn't signed in has no place for settings, and making one would confuse Windows.
            if !matches!(store.names(&format!(r"{PEOPLE}\{sid}")), Ok(Some(_))) { return Outcome::NotChanged; }
            let mut all_ok = true;
            for item in items.iter().filter(|i| i.works_on(os)) { all_ok &= undo::apply(store, &item.record_name(sid), &item.edits(os, sid)).is_ok(); }
            if all_ok { Outcome::Done } else { Outcome::NotChanged }
        }
        Job::PutBack { items, sid } => put_back(store, &items.iter().map(|i| i.record_name(sid)).collect::<Vec<_>>()),
        Job::PutEverythingBack { sid } => match undoable(store, sid) { Ok(names) => put_back(store, &names), Err(_) => Outcome::NotUndone },
        Job::Firewall => Outcome::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::undo::tests::Memory;

    const SAM: &str = "S-1-5-21-1-2-3-1001";
    const ALEX: &str = "S-1-5-21-1-2-3-1002";
    fn os(build: u32, edition: &str) -> Os { Os { build, edition: edition.into() } }
    fn pro() -> Os { os(26200, "Professional") }
    fn ads(sid: &str) -> String { format!(r"{PEOPLE}\{sid}\{}", ADS[0].key) }

    fn start() -> Memory {
        let mut m = Memory::default();
        m.create(r"SOFTWARE\Policies\Microsoft").unwrap();
        for sid in [SAM, ALEX] {
            m.create(&ads(sid)).unwrap();
            m.set(&ads(sid), "Enabled", &Raw::number(1)).unwrap();
        }
        m
    }
    fn get(m: &Memory, item: Item, os: Os) -> Offer {
        describe(m, &Ok(os), &Ok(SAM.into())).offers.into_iter().find(|o| o.item == item).unwrap()
    }
    fn down(items: &[Item], sid: &str) -> Job { Job::TurnDown { items: items.to_vec(), sid: sid.into() } }

    #[test]
    fn everything_down_then_everything_back() {
        for os in [pro(), os(26200, "Core"), os(19045, "Core")] {
            let mut m = start();
            let before = m.keys.clone();
            assert_eq!(change(&mut m, &down(&ITEMS, SAM), &os), Outcome::Done);
            assert_eq!(m.get(&ads(SAM), "Enabled").unwrap(), Some(Raw::number(0)));
            assert_eq!(m.get(&ads(ALEX), "Enabled").unwrap(), Some(Raw::number(1)), "someone else's settings");
            let q = describe(&m, &Ok(os.clone()), &Ok(SAM.into()));
            assert!(q.offers.iter().all(|o| o.state == State::Ours));
            assert_eq!(change(&mut m, &Job::PutBack { items: ITEMS.to_vec(), sid: SAM.into() }, &os), Outcome::Done);
            assert_eq!(m.keys, before);
        }
    }

    #[test]
    fn everything_back_includes_firefox_but_not_other_people() {
        let mut m = start();
        let before = m.keys.clone();
        change(&mut m, &down(&[Item::Ads, Item::Edge], SAM), &pro());
        change(&mut m, &down(&[Item::Ads], ALEX), &pro());
        firefox::change(&mut m, &firefox::Job::SetUp { install: false, items: firefox::ITEMS.to_vec() });
        assert_eq!(switched_on(&m, SAM).unwrap().len(), 2 + firefox::ITEMS.len());
        assert_eq!(change(&mut m, &Job::PutEverythingBack { sid: SAM.into() }, &pro()), Outcome::Done);
        assert_eq!(Record::load(&m).unwrap().items(), [format!("ads@{ALEX}")]);
        assert_eq!(change(&mut m, &Job::PutEverythingBack { sid: ALEX.into() }, &pro()), Outcome::Done);
        assert_eq!(m.keys, before);
    }

    #[test]
    fn rules_from_a_workplace_stay() {
        let mut m = start();
        m.create(DIAGNOSTICS[0].key).unwrap();
        m.set(DIAGNOSTICS[0].key, "AllowTelemetry", &Raw::number(3)).unwrap();
        let before = m.keys.clone();
        assert_eq!(get(&m, Item::Diagnostics, pro()).state, State::Managed);
        assert_eq!(change(&mut m, &down(&[Item::Diagnostics], SAM), &pro()), Outcome::NotChanged);
        assert_eq!(m.keys, before);
    }

    #[test]
    fn a_setting_windows_switched_back_on_is_offered_again() {
        let mut m = start();
        let before = m.keys.clone();
        change(&mut m, &down(&[Item::Ads], SAM), &pro());
        m.set(&ads(SAM), "Enabled", &Raw::number(1)).unwrap();
        let o = get(&m, Item::Ads, pro());
        assert!(o.state == State::Ready && o.ticked && !o.note.is_empty());
        assert_eq!(change(&mut m, &down(&[Item::Ads], SAM), &pro()), Outcome::Done);
        assert_eq!(get(&m, Item::Ads, pro()).state, State::Ours);
        change(&mut m, &Job::PutEverythingBack { sid: SAM.into() }, &pro());
        assert_eq!(m.keys, before);
        // Already off before we came: nothing to do, and nothing to undo.
        m.set(&ads(SAM), "Enabled", &Raw::number(0)).unwrap();
        assert_eq!(get(&m, Item::Ads, pro()).state, State::Already);
    }

    #[test]
    fn home_gets_steps_where_a_rule_may_not_work() {
        let m = start();
        let home = describe(&m, &Ok(os(26200, "Core")), &Ok(SAM.into()));
        assert!(!home.offers.iter().any(|o| matches!(o.item, Item::Activity | Item::Clipboard)));
        assert!(home.by_hand.iter().any(|s| s.page == Some(Page::ActivityHistory)));
        assert!(!describe(&m, &Ok(pro()), &Ok(SAM.into())).by_hand.iter().any(|s| s.page == Some(Page::ActivityHistory)));
        let ticked: Vec<Item> = home.offers.iter().filter(|o| o.ticked).map(|o| o.item).collect();
        assert_eq!(ticked, [Item::Ads, Item::Diagnostics, Item::Offers, Item::Suggestions, Item::Typing, Item::Search, Item::Edge]);
        let broken = describe(&m, &Err("blocked".into()), &Ok(SAM.into()));
        assert!(broken.offers.is_empty() && broken.problem.contains("blocked"));
    }

    #[test]
    fn only_the_listed_places_can_be_changed_or_undone() {
        assert!(is_place(EDGE[0].key) && is_place(&ads(SAM)) && is_rule(EDGE[0].key) && !is_rule(&ads(SAM)));
        for bad in [r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", ADS[0].key, &format!(r"{PEOPLE}\{SAM}\Software\Microsoft\Windows\CurrentVersion\Run"),
            &format!(r"{PEOPLE}\S-1-5-18\{}", ADS[0].key), &format!(r"{PEOPLE}\{SAM}\{}", EDGE[0].key)] {
            assert!(!is_place(bad), "{bad}");
        }
        let mut m = start();
        assert_eq!(change(&mut m, &down(&[Item::Ads], "S-1-5-21-9-9-9-9"), &pro()), Outcome::NotChanged, "nobody by that number is signed in");
    }

    #[test]
    fn the_admin_part_only_takes_listed_jobs() {
        let split = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let sid = SAM.to_string();
        for job in [down(&ITEMS, SAM), Job::PutBack { items: vec![Item::Ads], sid: sid.clone() }, Job::PutEverythingBack { sid }, Job::Firewall] {
            assert_eq!(Job::from_args(&split(&job.to_args())), Some(job.clone()));
            assert_eq!(firefox::Job::from_args(&split(&job.to_args())), None);
        }
        for bad in ["--admin firewall off", "--admin turn-down ads", "--admin turn-down ads S-1-5-18", "--admin turn-down calc S-1-5-21-1-2-3-1001",
            r"--admin turn-down ads S-1-5-21-1-2-3-1\..", "--admin put-everything-back S-1-5-21-1-2-3-", "--admin put-everything-back"] {
            assert_eq!(Job::from_args(&split(bad)), None, "{bad}");
        }
    }
}

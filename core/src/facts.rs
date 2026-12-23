use crate::dates::Day;
use serde::Serialize;

/// `Err` holds a short technical reason. It must never be read as "all fine".
pub type Read<T> = Result<T, String>;

#[derive(Clone, Debug, Serialize)]
pub struct Os {
    pub build: u32,
    pub edition: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Updates {
    /// Newest successful update that was not just a virus-definition update.
    pub last_installed: Option<Day>,
    pub restart_needed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Health { Good, Bad, Snoozed, NotMonitored }

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Encryption {
    On,
    Off,
    InProgress,
    /// Being turned off, or on hold, so the files aren't protected.
    Paused,
    /// Windows prepared it but is waiting for a Microsoft account sign-in.
    NotFinished,
    NotAvailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Browser { Firefox, Chrome, Edge, Other }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub browser: &'static str,
    /// Can read and change every website.
    pub sees_everything: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Facts {
    pub os: Read<Os>,
    pub updates: Read<Updates>,
    pub antivirus: Read<Health>,
    pub firewall: Read<Health>,
    pub encryption: Read<Encryption>,
    pub asks_before_changes: Read<bool>,
    pub default_browser: Read<Browser>,
    pub firefox_installed: Read<bool>,
    pub extensions: Read<Vec<Extension>>,
    /// Names from the installed-programs list.
    pub programs: Read<Vec<String>>,
    /// File names of running programs. Catches tools that run without being installed.
    pub running: Read<Vec<String>>,
}

impl Facts {
    pub fn unreadable(why: &str) -> Facts {
        fn no<T>(why: &str) -> Read<T> { Err(why.to_string()) }
        Facts {
            os: no(why), updates: no(why), antivirus: no(why), firewall: no(why), encryption: no(why),
            asks_before_changes: no(why), default_browser: no(why), firefox_installed: no(why),
            extensions: no(why), programs: no(why), running: no(why),
        }
    }
}

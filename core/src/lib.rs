//! The quick check: reads facts about the computer, then turns them into plain-English findings.
//!
//! `facts` says what each operating system must be able to answer, `rules` decides what the
//! answers mean. `firefox` does the same for the Firefox setup, and `undo` makes sure every
//! change can be put back. `quiet` does the same for Windows' own tracking settings. `passwords` reads an exported password file, `moving` looks after that
//! file until it's deleted, `oldbrowsers` knows how each old browser is removed, `closing` knows where each account is closed, and `todo` and `card` write the pages people keep.
//!
//! Only `system` (reads), `setup_system` (changes), `passwords_system`, `removing_system` and `leaving_system` differ per operating
//! system. A Mac version adds one file for each, with the same functions.
pub mod browsers;
pub mod card;
pub mod closing;
pub mod dates;
pub mod facts;
pub mod firefox;
pub mod moving;
pub mod oldbrowsers;
pub mod passwords;
pub mod quiet;
pub mod rules;
pub mod steps;
pub mod todo;
pub mod undo;

#[cfg(windows)]
#[path = "windows.rs"]
pub mod system;
#[cfg(not(windows))]
#[path = "unsupported.rs"]
pub mod system;

#[cfg(windows)]
mod windows_common;
#[cfg(windows)]
#[path = "windows_setup.rs"]
pub mod setup_system;
#[cfg(not(windows))]
#[path = "unsupported_setup.rs"]
pub mod setup_system;

#[cfg(windows)]
#[path = "windows_passwords.rs"]
pub mod passwords_system;
#[cfg(not(windows))]
#[path = "unsupported_passwords.rs"]
pub mod passwords_system;

#[cfg(windows)]
#[path = "windows_leaving.rs"]
pub mod leaving_system;
#[cfg(not(windows))]
#[path = "unsupported_leaving.rs"]
pub mod leaving_system;

#[cfg(windows)]
#[path = "windows_removing.rs"]
pub mod removing_system;
#[cfg(not(windows))]
#[path = "unsupported_removing.rs"]
pub mod removing_system;

pub use facts::Facts;
pub use rules::{evaluate, Finding, Status};
pub use steps::{Page, Step};

/// Run every check. Nothing on the computer is changed.
pub fn quick_check() -> Vec<Finding> {
    evaluate(&system::read(), dates::today())
}

/// The parts about the computer itself, and the websites that can send alerts. Changes nothing either.
pub fn computer_check() -> Vec<Finding> {
    let mut all = quick_check();
    all.retain(|x| !matches!(x.id, "password-manager" | "browser"));
    // Right after remote-control programs, which always come first.
    all.insert(1, rules::alerts(&system::alert_sites()));
    all
}

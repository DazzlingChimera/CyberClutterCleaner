//! The quick check: reads facts about the computer, then turns them into plain-English findings.
//!
//! `facts` says what each operating system must be able to answer, `rules` decides what the
//! answers mean. `firefox` does the same for the Firefox setup, and `undo` makes sure every
//! change can be put back. `passwords` reads an exported password file, `moving` looks after that
//! file until it's deleted, and `todo` writes the to-do page.
//!
//! Only `system` (reads), `setup_system` (changes) and `passwords_system` differ per operating system. A Mac version
//! adds one file for each, with the same functions.
pub mod browsers;
pub mod dates;
pub mod facts;
pub mod firefox;
pub mod moving;
pub mod passwords;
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

pub use facts::Facts;
pub use rules::{evaluate, Finding, Status};
pub use steps::{Page, Step};

/// Run every check. Nothing on the computer is changed.
pub fn quick_check() -> Vec<Finding> {
    evaluate(&system::read(), dates::today())
}

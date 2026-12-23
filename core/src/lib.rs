//! The quick check: reads facts about the computer, then turns them into plain-English findings.
//!
//! `facts` says what each operating system must be able to answer, `rules` decides what the
//! answers mean. Only `system` differs per operating system, so a Mac version adds one file
//! with the same two functions: `read` and `open`.
pub mod browsers;
pub mod dates;
pub mod facts;
pub mod rules;
pub mod steps;

#[cfg(windows)]
#[path = "windows.rs"]
pub mod system;
#[cfg(not(windows))]
#[path = "unsupported.rs"]
pub mod system;

pub use facts::Facts;
pub use rules::{evaluate, Finding, Status};
pub use steps::{Page, Step};

/// Run every check. Nothing on the computer is changed.
pub fn quick_check() -> Vec<Finding> {
    evaluate(&system::read(), dates::today())
}

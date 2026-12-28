//! Stands in for systems we don't support yet.
use crate::facts::Read;
use crate::passwords::Copy;
use std::path::{Path, PathBuf};

const WHY: &str = "This system isn't supported yet.";

pub fn ask_leaks(_: &str) -> Read<String> { Err(WHY.into()) }
pub fn ask_forgotten(_: &str) -> Read<String> { Err(WHY.into()) }
pub fn open_link(_: &str) -> Read<()> { Err(WHY.into()) }
pub fn has_change_page(_: &str) -> bool { false }
pub fn onedrive() -> Vec<PathBuf> { vec![] }
pub fn bins(_: &Path) -> Vec<Copy> { vec![] }
pub fn desktop() -> Read<PathBuf> { Err(WHY.into()) }
pub fn open_file(_: &Path) -> Read<()> { Err(WHY.into()) }
pub fn pick(_: isize) -> Read<Option<PathBuf>> { Err(WHY.into()) }

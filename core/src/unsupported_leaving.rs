//! Stands in for systems we don't support yet.
use crate::facts::Read;
use std::path::Path;

pub fn can_remove() -> bool { false }
pub fn remove_after_closing(_: &Path) -> Read<()> { Err("This system isn't supported yet.".into()) }

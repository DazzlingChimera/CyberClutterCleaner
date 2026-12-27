//! Stands in for systems we don't support yet.
use crate::facts::Read;
use crate::oldbrowsers::OldBrowser;

const WHY: &str = "This system isn't supported yet.";

pub fn installed() -> Read<Vec<OldBrowser>> { Err(WHY.into()) }
pub fn remove(_: &str) -> Read<bool> { Err(WHY.into()) }
pub fn left_behind(_: &str) -> Read<bool> { Err(WHY.into()) }
pub fn delete_left_behind(_: &str) -> Read<()> { Err(WHY.into()) }

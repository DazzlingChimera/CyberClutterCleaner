//! Stands in for systems we don't support yet, so everything says "couldn't check".
use crate::facts::{Facts, Read};

const WHY: &str = "This system isn't supported yet.";

pub fn read() -> Facts { Facts::unreadable(WHY) }

pub fn alert_sites() -> Read<Vec<(String, &'static str)>> { Err(WHY.into()) }

pub fn open(_: crate::Page) -> Read<()> { Err(WHY.into()) }

//! Stands in for systems we don't support yet, so nothing is ever changed there.
use crate::facts::Read;
use crate::firefox::*;

const WHY: &str = "This system isn't supported yet.";
fn no<T>() -> Read<T> { Err(WHY.into()) }

pub fn setup() -> Setup {
    describe(&Look { version: no(), running: no(), profiles: no(), ours: no(), taken: vec![], programs: no() })
}
pub fn turn_on(_: Vec<Item>) -> Read<()> { no() }
pub fn turn_off(_: Vec<Item>) -> Read<()> { no() }
pub fn admin(_: &[String]) -> u32 { Outcome::Refused as u32 }

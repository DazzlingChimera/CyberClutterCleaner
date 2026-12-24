//! Stands in for systems we don't support yet, so nothing is ever changed there.
use crate::facts::Read;
use crate::firefox::*;
use crate::quiet::{self, Quiet};

const WHY: &str = "This system isn't supported yet.";
fn no<T>() -> Read<T> { Err(WHY.into()) }

pub fn setup() -> Setup {
    describe(&Look { version: no(), running: no(), profiles: no(), ours: no(), taken: vec![], programs: no() })
}
pub fn turn_on(_: Vec<Item>) -> Read<()> { no() }
pub fn turn_off(_: Vec<Item>) -> Read<()> { no() }
pub fn quiet() -> Quiet { Quiet { offers: vec![], by_hand: vec![], problem: WHY.into() } }
pub fn turn_down(_: Vec<quiet::Item>) -> Read<()> { no() }
pub fn put_back(_: Vec<quiet::Item>) -> Read<()> { no() }
pub fn put_everything_back() -> Read<()> { no() }
pub fn switched_on() -> Read<Vec<&'static str>> { no() }
pub fn turn_on_firewall() -> Read<()> { no() }
pub fn admin(_: &[String]) -> u32 { Outcome::Refused as u32 }

//! Whole days since 1 January 1970, which is all the rules need.
pub type Day = i64;

pub const fn day(y: i64, m: i64, d: i64) -> Day {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

pub fn today() -> Day {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as Day)
        .unwrap_or(0)
}

/// Windows automation dates count days from 30 December 1899.
pub fn from_ole(date: f64) -> Day {
    date.floor() as Day - 25569
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_days() {
        assert_eq!(day(1970, 1, 1), 0);
        assert_eq!(day(2000, 2, 29), 11016);
        assert_eq!(day(2026, 12, 23), 20810);
        assert_eq!(from_ole(25569.75), 0);
    }
}

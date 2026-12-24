//! Changes settings so that every change can be put back exactly.
//!
//! What was there before is written down first, in a part of the registry only administrators can
//! change. That record outlives the app, so a fresh download can still undo everything.
use crate::facts::Read;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;

/// Where the Firefox settings go. Windows' own privacy settings are listed in `quiet`, and nothing else is ever changed.
pub const POLICY: &str = r"SOFTWARE\Policies\Mozilla\Firefox";
pub const OURS: &str = r"SOFTWARE\CyberClutterCleaner";
const RECORD: &str = "Undo";

pub const SZ: u32 = 1;
pub const DWORD: u32 = 4;
pub const MULTI_SZ: u32 = 7;

/// A registry value exactly as stored, so it can be put back byte for byte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raw { pub kind: u32, pub bytes: Vec<u8> }

impl Raw {
    fn wide(kind: u32, parts: &[&str]) -> Raw {
        let mut units: Vec<u16> = parts.iter().flat_map(|p| p.encode_utf16().chain([0])).collect();
        if kind == MULTI_SZ { units.push(0); }
        Raw { kind, bytes: units.iter().flat_map(|u| u.to_le_bytes()).collect() }
    }
    pub fn text(s: &str) -> Raw { Raw::wide(SZ, &[s]) }
    pub fn number(n: u32) -> Raw { Raw { kind: DWORD, bytes: n.to_le_bytes().to_vec() } }
    /// Firefox reads long JSON settings from a list of lines.
    pub fn json(v: &Json) -> Raw {
        let text = serde_json::to_string_pretty(v).unwrap_or_default();
        Raw::wide(MULTI_SZ, &text.lines().collect::<Vec<_>>())
    }
    pub fn as_text(&self) -> String {
        let units: Vec<u16> = self.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        String::from_utf16_lossy(&units).trim_end_matches('\0').replace('\0', "\n")
    }
    pub fn as_object(&self) -> Read<Map<String, Json>> {
        let text = self.as_text();
        if text.trim().is_empty() { return Ok(Map::new()); }
        match serde_json::from_str(&text) {
            Ok(Json::Object(m)) => Ok(m),
            _ => Err("there are already Firefox rules that we can't read".into()),
        }
    }
}

/// Where settings are kept. The tests use one in memory.
pub trait Store {
    fn get(&self, key: &str, name: &str) -> Read<Option<Raw>>;
    /// Names of the values and keys directly inside, or `None` if there is no such key.
    fn names(&self, key: &str) -> Read<Option<Vec<String>>>;
    fn create(&mut self, key: &str) -> Read<()>;
    fn set(&mut self, key: &str, name: &str, value: &Raw) -> Read<()>;
    /// Deleting something that isn't there is fine.
    fn delete(&mut self, key: &str, name: &str) -> Read<()>;
    fn delete_empty_key(&mut self, key: &str) -> Read<()>;
}

/// One thing to change.
#[derive(Clone, Debug)]
pub enum Edit {
    /// A value of its own, in this key under `POLICY`.
    Value { key: &'static str, name: String, to: Raw },
    /// One entry in a JSON value that may also hold other people's entries.
    Entry { list: &'static str, id: &'static str, to: Json },
    /// A Windows setting, by its full place. Unlike the others, it may replace what's there,
    /// unless that's a rule someone else made.
    Setting { key: String, name: &'static str, to: Raw },
}

/// The part of the registry that holds everyone's own settings, each under their account's number.
pub const PEOPLE: &str = "HKEY_USERS";

/// The record is ours, but never follow it anywhere else.
fn allowed(key: &str) -> bool {
    key == POLICY || key.starts_with(&format!(r"{POLICY}\")) || crate::quiet::is_place(key)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Changed { item: String, key: String, name: String, before: Option<Raw>, after: Raw }

#[derive(Clone, Debug, Serialize, Deserialize)]
struct List { before: Option<Raw>, entries: BTreeMap<String, (String, Json)> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Record {
    #[serde(default)]
    values: Vec<Changed>,
    #[serde(default)]
    lists: BTreeMap<String, List>,
    /// Keys we made, outermost first.
    #[serde(default)]
    keys: Vec<String>,
}

fn under(key: &str) -> String { if key.is_empty() { POLICY.into() } else { format!(r"{POLICY}\{key}") } }

impl Record {
    pub fn load(store: &dyn Store) -> Read<Record> {
        match store.get(OURS, RECORD)? {
            None => Ok(Record::default()),
            Some(raw) => serde_json::from_str(&raw.as_text()).map_err(|_| "the undo record is damaged".to_string()),
        }
    }
    fn save(&self, store: &mut dyn Store) -> Read<()> {
        if self.values.is_empty() && self.lists.is_empty() {
            store.delete(OURS, RECORD)?;
            return store.delete_empty_key(OURS);
        }
        store.create(OURS)?;
        store.set(OURS, RECORD, &Raw::text(&serde_json::to_string(self).map_err(|e| e.to_string())?))
    }
    /// Names of the items that have something to undo.
    pub fn items(&self) -> Vec<String> {
        let mut all: Vec<String> = self.values.iter().map(|v| v.item.clone())
            .chain(self.lists.values().flat_map(|l| l.entries.values().map(|(i, _)| i.clone()))).collect();
        all.sort();
        all.dedup();
        all
    }
}

/// Make these changes. If one fails, the item it belongs to is put back before returning.
pub fn apply(store: &mut dyn Store, item: &str, edits: &[Edit]) -> Read<()> {
    let mut record = Record::load(store)?;
    if record.items().iter().any(|i| i == item) { undo(store, &[item.to_string()])?; record = Record::load(store)?; }

    // Look at everything first, so that someone else's setting stops us before anything changes.
    let mut writes: Vec<(String, String, Raw)> = vec![];
    for edit in edits {
        match edit {
            Edit::Value { key, name, to } => {
                let key = under(key);
                if store.get(&key, name)?.is_some() { return Err(format!("{name} is already set by someone else")); }
                record.values.push(Changed { item: item.into(), key: key.clone(), name: name.clone(), before: None, after: to.clone() });
                writes.push((key, name.clone(), to.clone()));
            }
            Edit::Setting { key, name, to } => {
                let before = store.get(key, name)?;
                if before.as_ref() == Some(to) { continue; }
                if before.is_some() && crate::quiet::is_rule(key) { return Err(format!("{name} is already set by someone else")); }
                record.values.push(Changed { item: item.into(), key: key.clone(), name: name.to_string(), before, after: to.clone() });
                writes.push((key.clone(), name.to_string(), to.clone()));
            }
            Edit::Entry { list, id, to } => {
                let now = store.get(POLICY, list)?;
                let mut all = now.as_ref().map_or(Ok(Map::new()), Raw::as_object)?;
                if all.contains_key(*id) { return Err(format!("{id} is already set by someone else")); }
                all.insert(id.to_string(), to.clone());
                record.lists.entry(list.to_string()).or_insert(List { before: now, entries: BTreeMap::new() })
                    .entries.insert(id.to_string(), (item.into(), to.clone()));
                writes.push((POLICY.into(), list.to_string(), Raw::json(&Json::Object(all))));
            }
        }
    }
    for (key, _, _) in &writes {
        let mut path = String::new();
        for part in key.split('\\') {
            if !path.is_empty() { path.push('\\'); }
            path.push_str(part);
            if !record.keys.contains(&path) && store.names(&path)?.is_none() { record.keys.push(path.clone()); }
        }
    }
    // The record goes first, so a power cut at any point can still be undone.
    if let Err(why) = record.save(store) {
        let _ = store.delete_empty_key(OURS);
        return Err(why);
    }
    let result = writes.iter().try_for_each(|(key, name, to)| {
        store.create(key)?;
        store.set(key, name, to)
    });
    if let Err(why) = result {
        return Err(match undo(store, &[item.to_string()]) {
            Ok(_) => why,
            Err(e) => format!("{why}, and putting it back failed too: {e}"),
        });
    }
    Ok(())
}

/// Put these items back. Returns the names of settings left alone because someone changed them since.
/// One that Windows won't let us put back stays in the record, and doesn't hold up the others.
pub fn undo(store: &mut dyn Store, items: &[String]) -> Read<Vec<String>> {
    let mut record = Record::load(store)?;
    let mut left = vec![];
    let mut stuck = String::new();
    let ours = |item: &String| items.contains(item);
    if record.values.iter().any(|c| ours(&c.item) && !allowed(&c.key)) { return Err("the undo record is damaged".into()); }

    record.values.retain(|c| {
        if !ours(&c.item) { return true; }
        let result = put_back(store, c, &mut left);
        result.map_err(|why| stuck = why).is_err()
    });

    for (name, list) in record.lists.iter_mut() {
        let going: Vec<String> = list.entries.iter().filter(|(_, (i, _))| ours(i)).map(|(id, _)| id.clone()).collect();
        if going.is_empty() { continue; }
        let now = store.get(POLICY, name)?;
        let mut all = now.as_ref().map_or(Ok(Map::new()), Raw::as_object)?;
        let mut touched = false;
        for id in going {
            let (_, to) = list.entries.remove(&id).unwrap_or_default();
            if all.get(&id) == Some(&to) { all.remove(&id); touched = true; } else if all.contains_key(&id) { left.push(id); }
        }
        if !touched { continue; }
        let same_as_before = list.before.as_ref().is_some_and(|b| b.as_object().is_ok_and(|b| b == all));
        match &list.before {
            Some(raw) if same_as_before => store.set(POLICY, name, raw)?,
            _ if all.is_empty() => store.delete(POLICY, name)?,
            _ => store.set(POLICY, name, &Raw::json(&Json::Object(all)))?,
        }
    }
    record.lists.retain(|_, l| !l.entries.is_empty());

    // Innermost first. A key that has other things in it stays.
    let mut kept = vec![];
    for key in record.keys.iter().rev() {
        match store.names(key)? {
            // An empty key does nothing, so one that Windows wants to keep is no reason to stop.
            Some(inside) if inside.is_empty() => { let _ = store.delete_empty_key(key); }
            Some(_) => kept.push(key.clone()),
            None => {}
        }
    }
    kept.reverse();
    record.keys = kept;
    record.save(store)?;
    if stuck.is_empty() { Ok(left) } else { Err(stuck) }
}

fn put_back(store: &mut dyn Store, c: &Changed, left: &mut Vec<String>) -> Read<()> {
    let now = store.get(&c.key, &c.name)?;
    if now.as_ref() == Some(&c.after) {
        return match &c.before {
            Some(raw) => store.set(&c.key, &c.name, raw),
            None => store.delete(&c.key, &c.name),
        };
    }
    if now != c.before { left.push(c.name.clone()); }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// Works like the registry. `fail_at` makes one write fail, `die_at` makes that and all later ones fail.
    #[derive(Clone, Default)]
    pub struct Memory { pub keys: BTreeMap<String, BTreeMap<String, Raw>>, writes: usize, fail_at: Option<usize>, die_at: Option<usize>, pub locked: String }

    impl Memory {
        fn write(&mut self) -> Read<()> {
            self.writes += 1;
            if self.fail_at == Some(self.writes) || self.die_at.is_some_and(|n| self.writes >= n) { return Err("no".into()); }
            Ok(())
        }
    }
    impl Store for Memory {
        fn get(&self, key: &str, name: &str) -> Read<Option<Raw>> { Ok(self.keys.get(key).and_then(|k| k.get(name)).cloned()) }
        fn names(&self, key: &str) -> Read<Option<Vec<String>>> {
            let Some(k) = self.keys.get(key) else { return Ok(None) };
            let inside = format!("{key}\\");
            Ok(Some(k.keys().cloned().chain(self.keys.keys().filter_map(|o| o.strip_prefix(&inside).map(String::from))).collect()))
        }
        fn create(&mut self, key: &str) -> Read<()> {
            self.write()?;
            let mut path = String::new();
            for p in key.split('\\') {
                if !path.is_empty() { path.push('\\'); }
                path.push_str(p);
                self.keys.entry(path.clone()).or_default();
            }
            Ok(())
        }
        fn set(&mut self, key: &str, name: &str, v: &Raw) -> Read<()> {
            self.write()?;
            if key == self.locked { return Err("locked".into()); }
            self.keys.get_mut(key).ok_or("no key")?.insert(name.into(), v.clone());
            Ok(())
        }
        fn delete(&mut self, key: &str, name: &str) -> Read<()> {
            self.write()?;
            if key == self.locked { return Err("locked".into()); }
            if let Some(k) = self.keys.get_mut(key) { k.remove(name); }
            Ok(())
        }
        fn delete_empty_key(&mut self, key: &str) -> Read<()> {
            self.write()?;
            if key == self.locked { return Err("locked".into()); }
            if self.names(key)?.is_some_and(|n| n.is_empty()) { self.keys.remove(key); }
            Ok(())
        }
    }

    const LIST: &str = "ExtensionSettings";
    fn dns() -> Vec<Edit> {
        vec![Edit::Value { key: "DNSOverHTTPS", name: "Enabled".into(), to: Raw::number(1) },
             Edit::Value { key: r"DNSOverHTTPS\ExcludedDomains", name: "1".into(), to: Raw::text("fritz.box") },
             Edit::Entry { list: "Preferences", id: "a", to: json!({"Value": 1}) }]
    }
    fn addon(id: &'static str) -> Vec<Edit> { vec![Edit::Entry { list: LIST, id, to: json!({"installation_mode": "normal_installed"}) }] }
    fn names(l: &[&str]) -> Vec<String> { l.iter().map(|s| s.to_string()).collect() }

    fn empty() -> Memory {
        let mut m = Memory::default();
        m.create(r"SOFTWARE\Policies").unwrap();
        m.writes = 0;
        m
    }
    /// A computer that already has rules, stored in an unusual but valid way.
    fn managed() -> Memory {
        let mut m = empty();
        m.create(POLICY).unwrap();
        m.set(POLICY, LIST, &Raw::text(r#"{ "work@example" : {"installation_mode":"force_installed"} }"#)).unwrap();
        m.set(POLICY, "DisableTelemetry", &Raw::number(1)).unwrap();
        m.writes = 0;
        m
    }

    #[test]
    fn undo_restores_the_exact_earlier_state() {
        for start in [empty(), managed()] {
            let mut m = start.clone();
            apply(&mut m, "dns", &dns()).unwrap();
            apply(&mut m, "one", &addon("one@x")).unwrap();
            apply(&mut m, "two", &addon("two@x")).unwrap();
            assert_ne!(m.keys, start.keys);
            assert_eq!(Record::load(&m).unwrap().items(), ["dns", "one", "two"]);
            // In a different order, and in two goes.
            assert!(undo(&mut m, &names(&["one", "dns"])).unwrap().is_empty());
            assert_eq!(Record::load(&m).unwrap().items(), ["two"]);
            assert!(undo(&mut m, &names(&["two"])).unwrap().is_empty());
            assert_eq!(m.keys, start.keys);
        }
    }

    #[test]
    fn a_failed_or_interrupted_write_can_always_be_undone() {
        for start in [empty(), managed()] {
            for n in 1..30 {
                let mut m = Memory { fail_at: Some(n), ..start.clone() };
                if apply(&mut m, "dns", &dns()).is_err() { assert_eq!(m.keys, start.keys, "failed at {n}"); }

                // The power goes out at write n of setting up, and again at write n of undoing.
                let mut m = Memory { die_at: Some(n), ..start.clone() };
                let _ = apply(&mut m, "dns", &dns());
                m = Memory { keys: m.keys, die_at: Some(n), ..Memory::default() };
                let _ = undo(&mut m, &names(&["dns"]));
                m = Memory { keys: m.keys, ..Memory::default() };
                undo(&mut m, &names(&["dns"])).unwrap();
                assert_eq!(m.keys, start.keys, "died at {n}");
            }
        }
    }

    /// Windows guards a few places even from administrators. Seen on Windows 11 with the setting for widgets.
    #[test]
    fn a_place_windows_guards_does_not_hold_up_the_rest() {
        let mut m = Memory { locked: under("DNSOverHTTPS"), ..empty() };
        assert!(apply(&mut m, "dns", &dns()).is_err());
        assert!(Record::load(&m).unwrap().items().is_empty());
        apply(&mut m, "one", &addon("one@x")).unwrap();
        assert!(undo(&mut m, &names(&["one"])).unwrap().is_empty());
        assert!(m.names(OURS).unwrap().is_none() && m.keys.values().all(|k| k.is_empty()));

        // It becomes guarded after we changed it.
        let mut m = empty();
        apply(&mut m, "dns", &dns()).unwrap();
        apply(&mut m, "one", &addon("one@x")).unwrap();
        m.locked = under("DNSOverHTTPS");
        assert!(undo(&mut m, &names(&["dns", "one"])).is_err());
        assert_eq!(Record::load(&m).unwrap().items(), ["dns"]);
        m.locked.clear();
        undo(&mut m, &names(&["dns"])).unwrap();
        assert_eq!(m.keys, empty().keys);
    }

    #[test]
    fn changes_made_by_others_are_kept() {
        let mut m = managed();
        let id = [Edit::Entry { list: LIST, id: "work@example", to: json!({}) }];
        assert!(apply(&mut m, "x", &id).is_err());
        assert_eq!(m.keys, managed().keys);

        apply(&mut m, "dns", &dns()).unwrap();
        apply(&mut m, "one", &addon("one@x")).unwrap();
        m.set(&under("DNSOverHTTPS"), "Enabled", &Raw::number(0)).unwrap();
        let mut all = m.get(POLICY, LIST).unwrap().unwrap().as_object().unwrap();
        all.insert("new@example".into(), json!({}));
        m.set(POLICY, LIST, &Raw::json(&Json::Object(all))).unwrap();
        assert_eq!(undo(&mut m, &names(&["dns", "one"])).unwrap(), ["Enabled"]);
        let after = m.get(POLICY, LIST).unwrap().unwrap().as_object().unwrap();
        assert_eq!(after.keys().collect::<Vec<_>>(), ["new@example", "work@example"]);
        assert_eq!(m.get(&under("DNSOverHTTPS"), "Enabled").unwrap(), Some(Raw::number(0)));
    }

    #[test]
    fn unreadable_rules_and_records_stop_everything() {
        let mut m = managed();
        m.set(POLICY, LIST, &Raw::text("{oops")).unwrap();
        let before = m.keys.clone();
        assert!(apply(&mut m, "one", &addon("one@x")).is_err());
        assert_eq!(m.keys, before);
        m.create(OURS).unwrap();
        m.set(OURS, RECORD, &Raw::text("oops")).unwrap();
        assert!(undo(&mut m, &names(&["one"])).is_err());
        assert!(apply(&mut m, "two", &dns()).is_err());
    }
}

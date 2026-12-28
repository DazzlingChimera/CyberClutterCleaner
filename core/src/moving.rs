//! The password move, from choosing the file to the to-do page. It remembers which files were
//! chosen, so the screens can only ask to delete "the chosen files" and never name one themselves.
use crate::closing::{self, Account};
use crate::facts::Read;
use crate::passwords::{self, Copy, Report, Site};
use crate::passwords_system as system;
use crate::todo;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What the screen after choosing a file shows.
#[derive(Serialize)]
pub struct Chosen {
    pub report: Report,
    pub name: String,
    pub folder: String,
    pub cloud: Option<&'static str>,
}

/// What the screen after deleting shows.
#[derive(Serialize)]
pub struct Deleted {
    /// Other password files nearby, which the person hasn't chosen.
    pub others: Vec<String>,
    /// Cloud services that may still hold a copy.
    pub clouds: Vec<&'static str>,
    /// Whether every password was compared with known leaks. If not, no site can be called fine.
    pub all_checked: bool,
    pub sites: Vec<Site>,
    /// The ones that could be closed instead, by name, and how the closing step knows them.
    pub closable: Vec<(String, Account)>,
}

/// The internet and the real Recycle Bin. The tests must never touch either.
struct Outside { ask_leaks: fn(&str) -> Read<String>, bins: fn(&Path) -> Vec<Copy> }

impl Default for Outside {
    fn default() -> Outside { Outside { ask_leaks: system::ask_leaks, bins: system::bins } }
}

#[derive(Default)]
pub struct Moving {
    outside: Outside,
    picked: Option<PathBuf>,
    files: Vec<Copy>,
    others: Vec<Copy>,
    clouds: Vec<&'static str>,
    sites: BTreeMap<String, Site>,
    /// Files whose passwords weren't all compared with known leaks.
    unchecked: BTreeSet<PathBuf>,
    page: Option<(PathBuf, u64)>,
    warned: bool,
}

impl Moving {
    pub fn choose(&mut self, file: PathBuf) { self.picked = Some(file); }

    /// Can be asked again, to repeat the leak check after the internet came back.
    pub fn read(&mut self) -> Read<Chosen> {
        let file = self.picked.clone().ok_or("Choose the file first.")?;
        let report = passwords::read_file(&file, &self.outside.ask_leaks)?;
        let cloud = passwords::cloud(&file, &system::onedrive());
        if let Some(c) = cloud { if !self.clouds.contains(&c) { self.clouds.push(c); } }
        for s in &report.sites { self.add(s); }
        if report.unchecked > 0 { self.unchecked.insert(file.clone()); } else { self.unchecked.remove(&file); }
        let part = |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
        let chosen = Chosen { name: part(file.file_name()), folder: part(file.parent().and_then(|p| p.file_name())), cloud, report };
        if !self.files.iter().any(|f| f.file == file) { self.files.push(Copy { shown: chosen.name.clone(), file }); }
        self.warned = false;
        Ok(chosen)
    }

    /// Someone can bring passwords from two browsers, one after the other.
    fn add(&mut self, s: &Site) {
        let Some(old) = self.sites.get_mut(&s.name) else { self.sites.insert(s.name.clone(), s.clone()); return };
        old.accounts = old.accounts.max(s.accounts);
        old.leaked |= s.leaked;
        old.weak |= s.weak;
        old.same_as.extend(s.same_as.iter().cloned());
        if old.host.is_empty() { old.host = s.host.clone(); }
    }

    pub fn delete(&mut self) -> Read<Deleted> {
        let mut near: Vec<Copy> = self.files.iter().flat_map(|f| passwords::beside(&f.file).into_iter().chain((self.outside.bins)(&f.file))).collect();
        passwords::delete(&self.files)?;
        near.retain(|n| !self.files.contains(n) && !self.files.iter().any(|f| f.file == n.file));
        near.sort_by(|a, b| a.file.cmp(&b.file));
        near.dedup_by(|a, b| a.file == b.file);
        self.files.clear();
        self.others = near;
        let mut sites: Vec<Site> = self.sites.values().cloned().collect();
        todo::sort(&mut sites);
        Ok(Deleted { others: self.others.iter().map(|o| o.shown.clone()).collect(), clouds: self.clouds.clone(),
            all_checked: self.unchecked.is_empty(), closable: closing::offered(&sites), sites })
    }

    /// Only the ones `delete` just listed.
    pub fn delete_others(&mut self) -> Read<()> {
        passwords::delete(&self.others)?;
        self.others.clear();
        Ok(())
    }

    /// Put these sites on a page on the desktop. Answers with its name.
    pub fn save(&mut self, names: &[String]) -> Read<String> {
        let mut sites: Vec<Site> = names.iter().filter_map(|n| self.sites.get(n)).cloned().collect();
        if sites.is_empty() { return Err("Tick at least one site first.".into()); }
        todo::sort(&mut sites);
        let links = passwords::in_parallel(&sites, 24, |s| todo::link(s, &system::has_change_page));
        let rows: Vec<_> = sites.into_iter().zip(links).collect();
        let (path, id) = match &self.page {
            Some(p) => p.clone(),
            None => (new_page(&system::desktop()?, "Password to-do list")?, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())),
        };
        std::fs::write(&path, todo::page(&rows, id)).map_err(|e| format!("The page couldn't be saved on your desktop ({:?}).", e.kind()))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.page = Some((path, id));
        Ok(name)
    }

    pub fn open_page(&self) -> Read<()> { system::open_file(&self.page.as_ref().ok_or("Save the page first.")?.0) }

    /// Whether a password file we know about is still on the computer.
    pub fn still_there(&self) -> bool { self.files.iter().any(|f| f.file.exists()) }

    /// Whether to stop the app from closing, because a password file is still there. Only once.
    pub fn hold(&mut self) -> bool { self.still_there() && !std::mem::replace(&mut self.warned, true) }
}

/// A list from an earlier time stays as it is.
pub fn new_page(desktop: &Path, name: &str) -> Read<PathBuf> {
    (1..100).map(|n| desktop.join(if n == 1 { format!("{name}.html") } else { format!("{name} ({n}).html") }))
        .find(|p| p.try_exists().is_ok_and(|there| !there)).ok_or("Your desktop couldn't be reached.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_is_held_once_and_two_browsers_are_joined() {
        let d = std::env::temp_dir().join(format!("tuneup-moving-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = |name: &str, rows: &str| {
            let p = d.join(name);
            std::fs::write(&p, format!("name,url,username,password\n{rows}\n")).unwrap();
            p
        };
        let mut m = Moving { outside: Outside { ask_leaks: |_| Err("offline".into()), bins: |_| vec![] }, ..Default::default() };
        assert!(!m.hold());
        m.choose(file("a.csv", "x,https://x.com,sam,sunshine1"));
        let c = m.read().unwrap();
        assert!(c.name == "a.csv" && c.report.unchecked == 1);
        assert!(m.hold() && !m.hold());
        m.choose(file("b.csv", "x,https://x.com,sam,Velvet7Harbor!Quilt2Onion\ny,https://y.com,sam,Marble-Kettle-Orbit-44"));
        m.read().unwrap();
        file("c.csv", "z,https://z.com,sam,sunshine1");
        let gone = m.delete().unwrap();
        assert!(!gone.all_checked && gone.sites.len() == 2 && gone.sites[0].name == "x.com" && gone.sites[0].weak);
        assert!(gone.others.len() == 1 && d.join("c.csv").exists() && !d.join("a.csv").exists() && !m.hold());
        m.delete_others().unwrap();
        assert!(std::fs::read_dir(&d).unwrap().next().is_none());
        assert_eq!(new_page(&d, "Password to-do list").unwrap(), d.join("Password to-do list.html"));
        std::fs::write(d.join("Password to-do list.html"), "").unwrap();
        assert_eq!(new_page(&d, "Password to-do list").unwrap(), d.join("Password to-do list (2).html"));
        std::fs::remove_dir_all(d).unwrap();
    }
}

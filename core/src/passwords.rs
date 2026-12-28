//! Reads a password file exported from a browser and says which sites need a new password.
//!
//! Passwords stay inside `read_file`, which wipes them before it returns. What comes out has
//! site names and yes-or-no answers, so the screens, the to-do page and the logs can't leak one.
use crate::facts::Read;
use crate::todo;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

/// Far more than any person's passwords.
pub const BIGGEST: u64 = 20 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Chrome, Edge, Brave and others that share Chrome's layout.
    Chrome,
    Firefox,
}

/// One website, whatever number of accounts someone has there.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Site {
    pub name: String,
    /// The exact address it was saved for, such as "login.example.com". Empty when it isn't a public website.
    #[serde(skip)]
    pub host: String,
    pub accounts: usize,
    pub leaked: bool,
    pub weak: bool,
    /// Other sites with the same password.
    pub same_as: BTreeSet<String>,
    /// Email, money, and accounts that open other accounts.
    pub important: bool,
}

impl Site {
    pub fn needs_change(&self) -> bool { self.leaked || self.weak || !self.same_as.is_empty() }
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub source: Source,
    /// Rows in the file, which is also how many Bitwarden will say it imported.
    pub total: usize,
    pub sites: Vec<Site>,
    /// Passwords we couldn't compare with known leaks, and why.
    pub unchecked: usize,
    pub unchecked_why: String,
}

// No Debug, so it can't be printed by accident.
struct Login { url: String, name: String, username: String, password: Zeroizing<String> }

/// Splits a CSV file into rows. Quotes can hold commas, line breaks and doubled quotes.
fn rows(text: &str) -> Vec<Vec<Zeroizing<String>>> {
    let (mut all, mut row) = (vec![], vec![]);
    let mut cell = Zeroizing::new(String::with_capacity(256));
    let (mut quoted, mut chars) = (false, text.chars().peekable());
    let fresh = || Zeroizing::new(String::with_capacity(256));
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => { chars.next(); cell.push('"'); }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            ',' if !quoted => row.push(std::mem::replace(&mut cell, fresh())),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => { row.push(std::mem::replace(&mut cell, fresh())); all.push(std::mem::take(&mut row)); }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); all.push(row); }
    all.retain(|r| r.len() > 1 || !r[0].is_empty());
    all
}

/// Which browser made this file, going by its first line. `None` means it isn't a password file we know.
pub fn source(start: &[u8]) -> Option<Source> {
    let line = start.split(|b| *b == b'\n').next()?;
    let line = std::str::from_utf8(line).ok()?.trim_start_matches('\u{feff}').trim().replace('"', "").to_lowercase();
    if line.starts_with("name,url,username,password") { Some(Source::Chrome) }
    else if line.starts_with("url,username,password,httprealm") { Some(Source::Firefox) }
    else { None }
}

fn logins(bytes: &[u8]) -> Read<(Source, usize, Vec<Login>)> {
    let source = source(bytes).ok_or("This isn't a password file from Chrome, Edge, Brave or Firefox. Choose the file you just downloaded. Its name usually has \"Passwords\" in it and ends in .csv.")?;
    let text = std::str::from_utf8(bytes).map_err(|_| "This file is damaged. Download it again.")?.trim_start_matches('\u{feff}');
    let mut all = rows(text).into_iter();
    let head: Vec<String> = all.next().unwrap_or_default().iter().map(|c| c.trim().to_lowercase()).collect();
    let place = |name: &str| head.iter().position(|h| h == name);
    let (url, user, pass) = (place("url").unwrap_or(0), place("username").unwrap_or(0), place("password").unwrap_or(0));
    let (mut total, mut out) = (0, vec![]);
    for mut row in all {
        if row.len() <= pass { return Err("This file is damaged. Download it again.".into()); }
        // Firefox lists its own sign-in, which Bitwarden leaves out as well.
        if row[url].as_str() == "chrome://FirefoxAccounts" { continue; }
        total += 1;
        let password = std::mem::take(&mut row[pass]);
        if password.is_empty() { continue; }
        let name = place("name").map(|n| row[n].to_string()).unwrap_or_default();
        out.push(Login { url: row[url].to_string(), name, username: row[user].to_string(), password });
    }
    if total == 0 { return Err("There are no passwords in this file.".into()); }
    Ok((source, total, out))
}

/// The site's name to show, and its address if it's a public website.
fn site_of(url: &str, name: &str) -> (String, String) {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    if scheme == "android" {
        // Phone apps are named back to front: com.example.app belongs to example.com.
        let mut parts = host.split('.');
        if let (Some(end), Some(start)) = (parts.next(), parts.next()) {
            let guess = format!("{start}.{end}").to_lowercase();
            if public(&guess) { return (todo::family(&guess).to_string(), guess); }
        }
        return (if host.is_empty() { name } else { host }.to_string(), String::new());
    }
    let host = if host.starts_with('[') { host } else { host.split(':').next().unwrap_or_default() };
    let host = host.trim_end_matches('.').to_lowercase();
    if public(&host) {
        let site = psl::domain_str(&host).unwrap_or(&host);
        return (todo::family(site).to_string(), host);
    }
    let shown = [host.as_str(), name].into_iter().find(|s| !s.is_empty()).unwrap_or("A site without a name");
    (shown.chars().take(80).collect(), String::new())
}

/// A normal website name, and not a router, a numbered address or something odd.
pub(crate) fn public(host: &str) -> bool {
    host.contains('.') && host.len() < 254
        && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && psl::suffix(host.as_bytes()).is_some_and(|s| s.is_known()) && psl::domain_str(host).is_some()
}

fn fingerprint(password: &str) -> String { Sha1::digest(password.as_bytes()).iter().map(|b| format!("{b:02X}")).collect() }

/// Which of these fingerprints are in known leaks. `ask` gets the first five characters and nothing else.
fn leaked(prints: &BTreeSet<String>, ask: &(dyn Fn(&str) -> Read<String> + Sync)) -> (BTreeSet<String>, usize, String) {
    let mut by_start: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for p in prints { by_start.entry(&p[..5]).or_default().push(p); }
    let starts: Vec<_> = by_start.into_iter().collect();
    let results = in_parallel(&starts, 16, |(start, prints)| {
        let answer = ask(start).or_else(|_| ask(start))?;
        // Made-up lines that hide the size of the answer have a count of 0.
        let found: BTreeSet<&str> = answer.lines().filter_map(|l| l.trim().split_once(':')).filter(|(_, n)| *n != "0").map(|(s, _)| s).collect();
        Ok(prints.iter().filter(|p| found.contains(&p[5..])).map(|p| p.to_string()).collect::<Vec<_>>())
    });
    let (mut all, mut missed, mut why) = (BTreeSet::new(), 0, String::new());
    for ((_, prints), r) in starts.iter().zip(results) {
        match r {
            Ok(found) => all.extend(found),
            Err(e) => { missed += prints.len(); why = e; }
        }
    }
    (all, missed, why)
}

/// Does the same for each item, several at a time, and gives the answers back in order.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], at_once: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let helpers: Vec<_> = (0..at_once.min(items.len())).map(|_| s.spawn(|| {
            let mut mine = vec![];
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = items.get(i) else { return mine };
                mine.push((i, work(item)));
            }
        })).collect();
        helpers.into_iter().flat_map(|h| h.join().expect("a helper stopped")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// Easy to guess, by the same measure Bitwarden uses.
fn weak(login: &Login, site: &str) -> bool {
    u8::from(zxcvbn::zxcvbn(&login.password, &[&login.username, site]).score()) <= 2
}

pub fn read(bytes: &[u8], ask: &(dyn Fn(&str) -> Read<String> + Sync)) -> Read<Report> {
    let (source, total, logins) = logins(bytes)?;
    let named: Vec<(String, String)> = logins.iter().map(|l| site_of(&l.url, &l.name)).collect();

    let mut used_at: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (l, (name, _)) in logins.iter().zip(&named) { used_at.entry(&l.password).or_default().insert(name); }
    let prints: Vec<String> = logins.iter().map(|l| fingerprint(&l.password)).collect();
    let (leaks, unchecked, unchecked_why) = leaked(&prints.iter().cloned().collect(), ask);
    let easy = in_parallel(&logins.iter().zip(&named).collect::<Vec<_>>(), 4, |(l, (name, _))| weak(l, name));

    let mut sites: BTreeMap<&str, Site> = BTreeMap::new();
    for (i, l) in logins.iter().enumerate() {
        let (name, host) = &named[i];
        let s = sites.entry(name).or_insert_with(|| Site { name: name.clone(), host: host.clone(), important: todo::important(name), ..Default::default() });
        s.accounts += 1;
        s.leaked |= leaks.contains(&prints[i]);
        s.weak |= easy[i];
        s.same_as.extend(used_at[l.password.as_str()].iter().filter(|o| *o != name).map(|o| o.to_string()));
    }
    let mut sites: Vec<Site> = sites.into_values().collect();
    todo::sort(&mut sites);
    Ok(Report { source, total, sites, unchecked, unchecked_why })
}

/// Read the file the person chose. Nothing is written anywhere.
pub fn read_file(path: &Path, ask: &(dyn Fn(&str) -> Read<String> + Sync)) -> Read<Report> {
    let broken = |e: std::io::Error| format!("The file couldn't be opened ({:?}).", e.kind());
    let size = std::fs::metadata(path).map_err(broken)?.len();
    if size > BIGGEST { return Err("This file is too big to be a password file.".into()); }
    let bytes = Zeroizing::new(std::fs::read(path).map_err(broken)?);
    read(&bytes, ask)
}

/// Whether a file is a browser's password file. Only its first line is read.
pub fn is_export(path: &Path) -> bool {
    use std::io::Read;
    let mut start = Zeroizing::new(vec![0u8; 200]);
    let Ok(n) = std::fs::File::open(path).and_then(|mut f| f.read(&mut start)) else { return false };
    source(&start[..n]).is_some()
}

/// The cloud service that copies this file online, if it's in one of their folders.
pub fn cloud(path: &Path, onedrive: &[PathBuf]) -> Option<&'static str> {
    let lower = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let parts = lower(path);
    if onedrive.iter().any(|o| { let o = lower(o); !o.is_empty() && parts.starts_with(&o) }) { return Some("OneDrive"); }
    let folders = &parts[..parts.len().saturating_sub(1)];
    let has = |test: &dyn Fn(&str) -> bool| folders.iter().any(|f| test(f));
    if has(&|f| f == "onedrive" || f.starts_with("onedrive - ")) { Some("OneDrive") }
    else if has(&|f| f == "dropbox" || f.starts_with("dropbox (")) { Some("Dropbox") }
    else if has(&|f| f == "iclouddrive") { Some("iCloud") }
    else if has(&|f| f == "google drive" || f == "my drive") { Some("Google Drive") }
    else { None }
}

/// Where a file in the Recycle Bin came from. `record` is the small file Windows keeps beside it.
pub fn binned_from(record: &[u8]) -> Option<String> {
    let number = |at: usize| Some(u64::from_le_bytes(record.get(at..at + 8)?.try_into().ok()?));
    let text = match number(0)? {
        1 => record.get(24..)?,
        2 => record.get(28..)?,
        _ => return None,
    };
    let letters: Vec<u16> = text.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&letters))
}

/// A password file we know about, and where it seems to be to the person.
#[derive(Clone, Debug, PartialEq)]
pub struct Copy { pub file: PathBuf, pub shown: String }

/// Other password files in this folder, such as from a second download.
pub fn beside(path: &Path) -> Vec<Copy> {
    let Some(folder) = path.parent() else { return vec![] };
    let mut all: Vec<Copy> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p != path && p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) && is_export(p))
        .map(|p| Copy { shown: p.display().to_string(), file: p }).collect();
    all.sort_by(|a, b| a.shown.cmp(&b.shown));
    all
}

/// Password files in one person's Recycle Bin folder.
pub fn in_bin(bin: &Path) -> Vec<Copy> {
    let mut all = vec![];
    for e in std::fs::read_dir(bin).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("$I") else { continue };
        if !name.to_lowercase().ends_with(".csv") { continue; }
        let file = bin.join(format!("$R{rest}"));
        if !is_export(&file) { continue; }
        let from = std::fs::read(e.path()).ok().and_then(|r| binned_from(&r)).unwrap_or(name);
        let short = from.rsplit(['\\', '/']).next().unwrap_or(&from).to_string();
        all.push(Copy { file, shown: format!("{short} (in the Recycle Bin)") });
    }
    all.sort_by(|a, b| a.shown.cmp(&b.shown));
    all
}

/// Delete password files for good and check that they're gone. Anything else is refused.
pub fn delete(files: &[Copy]) -> Read<()> {
    for f in files {
        if f.file.try_exists().is_ok_and(|there| !there) { continue; }
        if !is_export(&f.file) { return Err(format!("{} has changed since you chose it, so we left it alone.", f.shown)); }
        let gone = std::fs::remove_file(&f.file).map_err(|e| format!("{:?}", e.kind()))
            .and_then(|_| if f.file.try_exists().is_ok_and(|there| !there) { Ok(()) } else { Err("still there".into()) });
        if let Err(e) = gone { return Err(format!("{} couldn't be deleted ({e}). If it's open in another program, close that program and try again.", f.shown)); }
        // The bin's own note about the file.
        let name = f.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let Some(rest) = name.strip_prefix("$R") { let _ = std::fs::remove_file(f.file.with_file_name(format!("$I{rest}"))); }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Every password in these tests is made up.
    const FILE: &str = "name,url,username,password,note\r\n\
        example.com,https://login.example.com/in?x=1,sam,\"Tulip,Radio\"\"9\nCanoe-Lantern\",\r\n\
        shop.co.uk,https://www.shop.co.uk/,sam,sunshine1,\r\n\
        ,android://aGFzaA==@com.example.app/,sam,\"Tulip,Radio\"\"9\nCanoe-Lantern\",\r\n\
        mail,https://accounts.google.com/,sam@example.com,Velvet7Harbor!Quilt2Onion,my note\r\n\
        club.org,https://club.org/,sam,Velvet7Harbor!Quilt2Onion,\r\n\
        router,http://192.168.1.1/,admin,sunshine1,\r\n\
        empty,https://empty.com/,sam,,\r\n";

    fn quiet(_: &str) -> Read<String> { Ok("0000000000000000000000000000000000A:0\r\n".into()) }
    fn site<'a>(r: &'a Report, name: &str) -> &'a Site { r.sites.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no {name}")) }

    #[test]
    fn finds_reused_weak_and_leaked() {
        let print = fingerprint("sunshine1");
        let r = read(FILE.as_bytes(), &|start| Ok(if start == &print[..5] { format!("{}:41\r\n", &print[5..]) } else { quiet(start)? })).unwrap();
        assert_eq!((r.source, r.total, r.unchecked), (Source::Chrome, 7, 0));
        let shop = site(&r, "shop.co.uk");
        assert!(shop.leaked && shop.weak && shop.same_as.contains("192.168.1.1"));
        // The website and its phone app are one site, so that isn't reuse.
        let example = site(&r, "example.com");
        assert!(example.accounts == 2 && !example.needs_change() && example.host == "login.example.com");
        let google = site(&r, "google.com");
        assert!(google.important && !google.leaked && google.same_as == ["club.org".to_string()].into());
        assert!(site(&r, "192.168.1.1").host.is_empty());
        assert_eq!(r.sites[0].name, "google.com");
        assert!(!r.sites.iter().any(|s| s.name == "empty.com"));
    }

    #[test]
    fn only_five_characters_leave_and_no_password_comes_out() {
        let asked = Mutex::new(vec![]);
        let r = read(FILE.as_bytes(), &|s| { asked.lock().unwrap().push(s.to_string()); quiet(s) }).unwrap();
        let asked = asked.into_inner().unwrap();
        assert_eq!(asked.len(), 3);
        assert!(asked.iter().all(|a| a.len() == 5 && a.chars().all(|c| c.is_ascii_hexdigit())));
        let out = format!("{r:?}{}", serde_json::to_string(&r).unwrap());
        for secret in ["Tulip", "sunshine1", "Velvet7", "my note", "sam@"] { assert!(!out.contains(secret), "{secret}"); }
        for wrong in [&FILE.as_bytes()[..FILE.len() - 60], b"name,url,username,password\nx,https://x.com,Velvet7Harbor\n", b"Velvet7Harbor"] {
            if let Err(e) = read(wrong, &quiet) { assert!(!e.contains("Velvet7"), "{e}"); }
        }
    }

    #[test]
    fn a_failed_leak_check_is_never_a_pass() {
        let r = read(FILE.as_bytes(), &|_| Err("offline".into())).unwrap();
        assert_eq!((r.unchecked, r.unchecked_why.as_str()), (3, "offline"));
    }

    #[test]
    fn firefox_files_and_other_files() {
        let f = "\u{feff}\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\"\n\
            \"chrome://FirefoxAccounts\",\"a\",\"b\",,,\n\"https://example.com\",\"sam\",\"Marble\"\"Kettle Orbit 44 Fern\",,\"\",\"{1}\"\n";
        let r = read(f.as_bytes(), &quiet).unwrap();
        assert_eq!((r.source, r.total, r.sites.len()), (Source::Firefox, 1, 1));
        for other in ["", "date,amount\n1,2\n", "url,username,password,totp,extra,name\n", "name,url,username,password\n"] {
            assert!(read(other.as_bytes(), &quiet).is_err(), "{other}");
        }
        assert!(read(b"name,url,username,password\nx,https://x.com,sam,\xff\xfe\n", &quiet).is_err());
    }

    #[test]
    fn odd_addresses_never_become_links() {
        for odd in ["http://192.168.1.1:8080/", "https://router.lan/", "https://[::1]/", "https://a\"><b>.com/", "", "ftp", "https://com/", "javascript:alert(1)"] {
            assert_eq!(site_of(odd, "").1, "", "{odd}");
        }
        assert_eq!(site_of("https://me:x@Shop.Example.CO.UK:443/a", ""), ("example.co.uk".into(), "shop.example.co.uk".into()));
    }

    #[test]
    fn cloud_folders() {
        let c = |p: &str| cloud(Path::new(p), &[PathBuf::from("/home/sam/Files in the cloud")]);
        assert_eq!(c("/home/sam/files in the Cloud/Downloads/p.csv"), Some("OneDrive"));
        assert_eq!(c("/home/sam/OneDrive - School/p.csv"), Some("OneDrive"));
        assert_eq!(c("/home/sam/Dropbox/p.csv"), Some("Dropbox"));
        assert_eq!(c("/home/sam/Downloads/dropbox"), None);
        assert_eq!(cloud(Path::new("/home/sam/p.csv"), &[PathBuf::new()]), None);
    }

    #[test]
    fn copies_are_found_and_only_password_files_are_deleted() {
        let d = std::env::temp_dir().join(format!("tuneup-passwords-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let put = |name: &str, bytes: &[u8]| { std::fs::write(d.join(name), bytes).unwrap(); d.join(name) };
        let main = put("Chrome Passwords.csv", FILE.as_bytes());
        put("Chrome Passwords (1).csv", FILE.as_bytes());
        let bank = put("bank.csv", b"date,amount\n");
        let copies = beside(&main);
        assert!(copies.len() == 1 && copies[0].shown.ends_with("(1).csv"));

        let mut note = vec![2, 0, 0, 0, 0, 0, 0, 0];
        note.extend([0; 20]);
        note.extend("C:\\Users\\sam\\Old.csv\0".encode_utf16().flat_map(u16::to_le_bytes));
        put("$IABC.csv", &note);
        put("$RABC.csv", FILE.as_bytes());
        let binned = in_bin(&d);
        assert!(binned.len() == 1 && binned[0].shown == "Old.csv (in the Recycle Bin)");

        let mut all = vec![Copy { shown: "x".into(), file: main }];
        all.extend(copies);
        all.extend(binned);
        delete(&all).unwrap();
        delete(&all).unwrap(); // already gone is fine
        assert!(delete(&[Copy { shown: "bank".into(), file: bank }]).is_err());
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["bank.csv"]);
        std::fs::remove_dir_all(d).unwrap();
    }
}

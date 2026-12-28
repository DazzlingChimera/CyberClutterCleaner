//! Closing accounts nobody uses: which company an account belongs to, and the page for closing it.
//!
//! The app never signs in anywhere and can't see any account. It opens the right page and the person does the rest.
//! The list of pages is JustDeleteMe's. `tools/closing-pages.py` leaves out links that aren't on the company's own site.
use crate::facts::Read;
use crate::moving::new_page;
use crate::passwords::{public, Site};
use crate::passwords_system as system;
use crate::todo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Easy, Medium,
    /// Someone has to write to the company.
    Hard,
    /// Only for people in some countries.
    Limited,
    Impossible,
    /// Not on the list.
    Unknown,
}

#[derive(Deserialize)]
struct Company { name: String, sites: Vec<String>, url: String, how: How, notes: String }

/// One account to close, as the screens show it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Account {
    /// What the screens remember it by: a name from the list, a website, or what the person typed.
    pub id: String,
    pub name: String,
    pub how: How,
    /// What to do on the page, if the list says.
    pub notes: String,
    /// Whether there is a page to open, and whether it's the one for closing the account.
    pub page: bool,
    pub direct: bool,
    /// Email, money, or a way into other accounts. Not one to close without thinking.
    pub careful: bool,
}

fn companies() -> &'static [Company] {
    static ALL: OnceLock<Vec<Company>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("data/closing-pages.json")).expect("the list of closing pages is damaged"))
}

fn letters(text: &str) -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }

/// "Groupon (USA)" and "Amazon / Audible" are shown by their first part.
fn short(name: &str) -> &str { name.split(" / ").next().unwrap_or(name).split(" (").next().unwrap_or(name) }

/// `id` is a name from the list or a website.
fn find(id: &str) -> Option<&'static Company> {
    if let Some(c) = companies().iter().find(|c| c.name == id) { return Some(c); }
    let site = id.to_lowercase();
    let start = letters(site.split('.').next().unwrap_or_default());
    let mut on_site: Vec<_> = companies().iter().filter(|c| c.sites.iter().any(|s| *s == site || todo::family(s) == site)).collect();
    // Several services can share a website. The one named after it comes first, then any with a link.
    on_site.sort_by_key(|c| (letters(short(&c.name)) != start, c.url.is_empty()));
    on_site.first().copied()
}

fn shown(id: &str) -> String { id.trim().chars().filter(|c| !c.is_control()).take(80).collect() }

pub fn about(id: &str) -> Account {
    let id = shown(id);
    let Some(c) = find(&id) else {
        let site = id.to_lowercase();
        return Account { page: public(&site), direct: false, careful: todo::important(todo::family(&site)), how: How::Unknown, notes: String::new(), name: id.clone(), id };
    };
    Account { id: c.name.clone(), name: short(&c.name).to_string(), how: c.how, notes: c.notes.clone(), page: link(&c.name).is_some(), direct: !c.url.is_empty(),
        careful: c.sites.iter().any(|s| todo::important(todo::family(s))) }
}

/// The page to open. Only addresses from the list, or the front page of a real website.
pub fn link(id: &str) -> Option<String> {
    let id = shown(id);
    let site = match find(&id) {
        Some(c) if !c.url.is_empty() => return Some(c.url.clone()),
        Some(c) => c.sites.iter().min_by_key(|s| s.len())?.clone(),
        None => id.to_lowercase(),
    };
    public(&site).then(|| format!("https://{site}/"))
}

pub fn open(id: &str) -> Read<()> { system::open_link(&link(id).ok_or("We don't have a page for this one.")?) }

/// Companies whose name or website starts with what was typed, then those that have it elsewhere in the name.
pub fn search(typed: &str) -> Vec<Account> {
    let want = letters(typed);
    if want.chars().count() < 2 { return vec![]; }
    let mut hits: Vec<_> = companies().iter().filter_map(|c| {
        let name = letters(short(&c.name));
        let site = c.sites.iter().any(|s| letters(s).starts_with(&want));
        let rank = if name == want { 0 } else if name.starts_with(&want) { 1 } else if site { 2 }
            else if want.len() > 2 && name.contains(&want) { 3 } else { return None };
        Some(((rank, name.len(), name), c))
    }).collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen = BTreeSet::new();
    hits.into_iter().map(|(_, c)| about(&c.name)).filter(|a| seen.insert(a.name.clone())).take(5).collect()
}

/// The websites from a password file that can be offered for closing, each with the name it has there.
/// Email, banks and big sign-in accounts never are, and neither is anything that isn't a public website.
pub fn offered(sites: &[Site]) -> Vec<(String, Account)> {
    sites.iter().filter(|s| !s.host.is_empty()).map(|s| (s.name.clone(), about(&s.name))).filter(|(_, a)| !a.careful).collect()
}

/// Companies that lost data with this address in it. `ask` gets the address and nothing else.
pub fn forgotten(address: &str, ask: &dyn Fn(&str) -> Read<String>) -> Read<Vec<Account>> {
    let address = address.trim().to_lowercase();
    let fine = address.len() < 255 && !address.contains(|c: char| c.is_whitespace() || c.is_control())
        && address.split_once('@').is_some_and(|(name, site)| !name.is_empty() && public(site));
    if !fine { return Err("That doesn't look like an email address. Check it and try again.".into()); }
    let answer = ask(&address)?;
    let odd = || "The leak list sent an answer we couldn't read. Try again later.".to_string();
    let all: serde_json::Value = serde_json::from_str(&answer).map_err(|_| odd())?;
    // "Nothing found" is an empty value here. No value at all means something else went wrong.
    let leaks = match all.get("ExposedBreaches").ok_or_else(odd)? {
        serde_json::Value::Null => return Ok(vec![]),
        found => found.get("breaches_details").and_then(|d| d.as_array()).ok_or_else(odd)?,
    };
    let sites: BTreeSet<String> = leaks.iter().filter_map(|l| l.get("domain")?.as_str())
        .map(|d| d.trim().to_lowercase()).filter(|d| public(d))
        .map(|d| todo::family(psl::domain_str(&d).unwrap_or(&d)).to_string()).collect();
    let mut found: Vec<Account> = sites.iter().map(|s| about(s)).filter(|a| !a.careful).collect();
    found.sort_by_key(|a| (a.name.to_lowercase(), a.id.clone()));
    found.dedup_by(|a, b| a.id == b.id);
    Ok(found)
}

/// A page for the desktop with the accounts that are still open.
fn page(accounts: &[Account]) -> String {
    let mut rows = String::new();
    for (i, a) in accounts.iter().enumerate() {
        let name = todo::safe(&a.name);
        let go = link(&a.id).map_or("<small>Go to its website the way you usually do.</small>".to_string(), |url|
            format!("<a href=\"{}\" target=\"_blank\" rel=\"noreferrer noopener\" aria-label=\"{words}: {name}\">{words}</a>", todo::safe(&url), words = if a.direct { "Open the closing page" } else { "Open the site" }));
        let notes = if a.notes.is_empty() { String::new() } else { format!("<small>{}</small>", todo::safe(&a.notes)) };
        rows += &format!("<li><label><input type=\"checkbox\" id=\"a-{i}\"><span>{name}</span></label><div>{go}{notes}</div></li>\n");
    }
    include_str!("data/closing.html").replace("{{ACCOUNTS}}", &rows)
}

/// Answers with the page's name on the desktop.
pub fn save(ids: &[String]) -> Read<String> {
    let path = new_page(&system::desktop()?, "Accounts to close")?;
    std::fs::write(&path, page(&ids.iter().map(|i| about(i)).collect::<Vec<_>>())).map_err(|e| format!("The page couldn't be saved on your desktop ({:?}).", e.kind()))?;
    Ok(path.file_stem().unwrap_or_default().to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_link_is_secure_and_on_the_companys_own_site() {
        assert!(companies().len() > 2000);
        let mut names = BTreeSet::new();
        for c in companies() {
            assert!(names.insert(&c.name), "{} is there twice", c.name);
            if c.url.is_empty() { continue; }
            let host = c.url.strip_prefix("https://").unwrap().split(['/', '?', '#', ':']).next().unwrap().to_lowercase();
            assert!(c.sites.iter().any(|s| host == *s || host.ends_with(&format!(".{s}"))), "{}", c.url);
            assert!(!c.url.contains(|x: char| x.is_whitespace() || x == '"'), "{}", c.url);
        }
    }

    #[test]
    fn known_unknown_and_careful_accounts() {
        let t = about("tumblr.com");
        assert!(t.name == "Tumblr" && t.direct && t.page && !t.careful && link("tumblr.com") == link("Tumblr"));
        assert_eq!(link("tumblr.com").unwrap(), "https://www.tumblr.com/account/delete");
        let tiny = about("tuneup-forum.net");
        assert!(tiny.how == How::Unknown && tiny.page && !tiny.direct && link(&tiny.id).unwrap() == "https://tuneup-forum.net/");
        // Something typed by hand never turns into an address.
        for odd in ["Joe's Gym", "file:///c:/windows", "https://evil.example/x", "192.168.1.1", "a.com/x --new", ""] { assert_eq!(link(odd), None, "{odd}"); }
        for big in ["google.com", "facebook.com", "paypal.com"] { assert!(about(big).careful, "{big}"); }
    }

    #[test]
    fn searching_by_name() {
        assert_eq!(search("tumb")[0].name, "Tumblr");
        assert_eq!(search("NETFLIX")[0].name, "Netflix");
        assert_eq!(search("groupon")[0].name, "Groupon");
        assert!(search("t").is_empty() && search("zzqx").is_empty() && search("an").len() == 5);
    }

    #[test]
    fn big_accounts_and_routers_are_not_offered() {
        let site = |name: &str, host: &str| Site { name: name.into(), host: host.into(), ..Default::default() };
        let all = [site("google.com", "accounts.google.com"), site("tumblr.com", "tumblr.com"), site("192.168.1.1", ""), site("tuneup-forum.net", "tuneup-forum.net")];
        assert_eq!(offered(&all).iter().map(|(n, a)| (n.as_str(), a.id.as_str())).collect::<Vec<_>>(), [("tumblr.com", "Tumblr"), ("tuneup-forum.net", "tuneup-forum.net")]);
    }

    #[test]
    fn leaks_are_read_and_a_strange_answer_is_never_nothing() {
        let some = r#"{"ExposedBreaches":{"breaches_details":[{"breach":"a","domain":"www.tumblr.com"},{"domain":""},{"domain":"facebook.com"},{"domain":"tumblr.com"},{"domain":"<b>"}]}}"#;
        let found = forgotten(" Sam@Example.com ", &|a| { assert_eq!(a, "sam@example.com"); Ok(some.into()) }).unwrap();
        assert_eq!(found.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Tumblr"]);
        assert_eq!(forgotten("sam@example.com", &|_| Ok(r#"{"ExposedBreaches":null}"#.into())), Ok(vec![]));
        for bad in ["", "{}", "[]", r#"{"ExposedBreaches":{}}"#, r#"{"Error":"down"}"#] { assert!(forgotten("sam@example.com", &|_| Ok(bad.into())).is_err(), "{bad}"); }
        for bad in ["sam", "sam@", "@example.com", "a b@example.com", "sam@example"] { assert!(forgotten(bad, &|_| panic!("asked")).is_err(), "{bad}"); }
    }

    #[test]
    fn the_page_shows_names_as_text() {
        let p = page(&[about("Tumblr"), about("<script>alert(1)</script>"), about("tuneup-forum.net")]);
        assert!(p.contains(r#"href="https://www.tumblr.com/account/delete""#) && p.contains(">Open the closing page</a>") && p.contains(">Open the site</a>"));
        assert!(p.contains("&lt;script&gt;alert(1)") && !p.contains("<script>alert") && !p.contains("{{"));
    }
}

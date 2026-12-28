//! The to-do page: one file that works without this app. It lists sites and never says why,
//! because anyone who uses the computer could open it.
use crate::passwords::Site;
use std::collections::BTreeMap;

/// Email first, because it can reset the others. Then money, then shops with a saved card.
const IMPORTANT: [&str; 44] = [
    "google.com", "microsoft.com", "apple.com", "yahoo.com", "aol.com", "proton.me", "comcast.net", "xfinity.com", "att.com", "verizon.com",
    "gmx.com", "zoho.com", "fastmail.com", "icloud.com",
    "paypal.com", "venmo.com", "cash.app", "zellepay.com", "chase.com", "bankofamerica.com", "wellsfargo.com", "citi.com", "capitalone.com",
    "usbank.com", "pnc.com", "truist.com", "tdbank.com", "discover.com", "americanexpress.com", "ally.com", "navyfederal.org", "usaa.com",
    "schwab.com", "fidelity.com", "vanguard.com", "synchrony.com", "coinbase.com", "id.me", "login.gov", "irs.gov", "ssa.gov",
    "amazon.com", "facebook.com", "instagram.com",
];

/// Different addresses with one shared account.
const FAMILIES: [(&str, &[&str]); 7] = [
    ("google.com", &["gmail.com", "youtube.com", "googlemail.com"]),
    ("microsoft.com", &["live.com", "outlook.com", "hotmail.com", "msn.com", "office.com", "microsoftonline.com", "xbox.com", "skype.com"]),
    ("apple.com", &["icloud.com"]),
    ("facebook.com", &["messenger.com", "fb.com"]),
    ("x.com", &["twitter.com"]),
    ("amazon.com", &["amazon.co.uk", "amazon.ca", "amazon.de", "amazon.fr", "amazon.es", "amazon.it", "amazon.com.au"]),
    ("ebay.com", &["ebay.co.uk", "ebay.ca", "ebay.de", "ebay.fr", "ebay.es", "ebay.it", "ebay.com.au"]),
];

pub fn family(site: &str) -> &str { FAMILIES.iter().find(|(_, others)| others.contains(&site)).map_or(site, |(main, _)| main) }

pub fn important(site: &str) -> bool { IMPORTANT.contains(&site) }

pub fn sort(sites: &mut [Site]) {
    let place = |s: &Site| IMPORTANT.iter().position(|i| *i == s.name).unwrap_or(IMPORTANT.len());
    sites.sort_by(|a, b| (place(a), &a.name).cmp(&(place(b), &b.name)));
}

/// The change-password pages Apple collects for password managers.
fn listed(host: &str) -> Option<String> {
    let all: BTreeMap<String, String> = serde_json::from_str(include_str!("data/change-password-urls.json")).ok()?;
    let mut name = host;
    loop {
        if let Some(url) = all.get(name) { return Some(url.clone()).filter(|u| u.starts_with("https://")); }
        name = name.split_once('.')?.1;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Goes straight to the page for changing the password.
    Change(String),
    Home(String),
    /// A router, a phone app or something else without a public website.
    None,
}

/// `has_page` asks the site itself whether it has the standard change-password address.
pub fn link(site: &Site, has_page: &dyn Fn(&str) -> bool) -> Link {
    if site.host.is_empty() { return Link::None; }
    if let Some(url) = listed(&site.name).or_else(|| listed(&site.host)) { return Link::Change(url); }
    if has_page(&site.host) { return Link::Change(format!("https://{}/.well-known/change-password", site.host)); }
    Link::Home(format!("https://{}/", site.host))
}

pub(crate) fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// `id` keeps the ticks of two different lists apart.
pub fn page(sites: &[(Site, Link)], id: u64) -> String {
    let mut rows = String::new();
    for (i, (site, link)) in sites.iter().enumerate() {
        let name = safe(&site.name);
        let more = if site.accounts > 1 { format!(" <small>({} accounts)</small>", site.accounts) } else { String::new() };
        let go = match link {
            Link::Change(url) => format!("<a href=\"{}\" target=\"_blank\" rel=\"noreferrer noopener\" aria-label=\"Change password at {name}\">Change password</a>", safe(url)),
            Link::Home(url) => format!("<a href=\"{}\" target=\"_blank\" rel=\"noreferrer noopener\" aria-label=\"Open {name}\">Open the site</a><small>Sign in, then look for Account, Security or Password.</small>", safe(url)),
            Link::None => "<small>Open it the way you usually do, then look for Settings or Password.</small>".to_string(),
        };
        rows += &format!("<li><label><input type=\"checkbox\" id=\"site-{i}\"><span>{name}{more}</span></label><div>{go}</div></li>\n");
    }
    include_str!("data/todo.html").replace("{{LIST}}", &id.to_string()).replace("{{SITES}}", &rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(name: &str, host: &str) -> Site { Site { name: name.into(), host: host.into(), accounts: 1, ..Default::default() } }

    #[test]
    fn links_come_from_the_list_then_the_site_then_the_home_page() {
        let no = |_: &str| false;
        assert_eq!(link(&site("microsoft.com", "login.live.com"), &no), Link::Change("https://account.live.com/password/Change".into()));
        assert_eq!(link(&site("tiny.example", "www.tiny.example"), &|h| h == "www.tiny.example"), Link::Change("https://www.tiny.example/.well-known/change-password".into()));
        assert_eq!(link(&site("tiny.example", "www.tiny.example"), &no), Link::Home("https://www.tiny.example/".into()));
        assert_eq!(link(&site("192.168.1.1", ""), &|_| panic!("never asked")), Link::None);
    }

    #[test]
    fn the_page_gives_no_reasons_and_runs_nothing_from_the_file() {
        let plain = site("shop.com", "shop.com");
        let risky = Site { leaked: true, weak: true, same_as: ["other-site.com".to_string()].into(), ..plain.clone() };
        let one = |s: Site| page(&[(s, Link::Home("https://shop.com/".into()))], 1);
        assert_eq!(one(plain), one(risky));
        let odd = page(&[(site("<script>alert(1)</script>\"'", ""), Link::None)], 1);
        assert!(odd.contains("&lt;script&gt;alert(1)&lt;/script&gt;&quot;&#39;") && !odd.contains("<script>alert"));
        assert!(!odd.contains("{{"));
    }

    #[test]
    fn one_account_has_one_name() {
        assert_eq!((family("hotmail.com"), family("amazon.co.uk"), family("amazon.xyz")), ("microsoft.com", "amazon.com", "amazon.xyz"));
        for (main, _) in FAMILIES { assert_eq!(family(main), main); }
    }
}

//! Reads the list of installed browser extensions from their own description files.
//! It also reads which websites may send notifications. It never opens browser history, cookies or saved passwords.
use crate::facts::{Extension, Read};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const EVERY_SITE: [&str; 5] = ["<all_urls>", "*://*/*", "http://*/*", "https://*/*", "file:///*"];

/// Parts of the browser itself, which people did not add and cannot remove.
const BUILT_IN: [&str; 3] = [
    "nmmhkkegccagdldgiimedpiccmgmieda", // Chrome Web Store payments
    "ghbmnnjooekpmoecnnnilnnbdlolhkhi", // Google Docs offline
    "jmjflgjpcpepeafmmgdpfkogkghcpiha", // Edge relevant text changes
];

fn every_site(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|s| EVERY_SITE.contains(&s))))
}

fn json(path: &Path) -> Read<Value> {
    let text = fs::read_to_string(path).map_err(|e| format!("{:?}", e.kind()))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "unreadable file".to_string())
}

/// Folders inside `path`. A missing folder is an empty list; a blocked one is an error.
fn folders(path: &Path) -> Read<Vec<std::path::PathBuf>> {
    match fs::read_dir(path) {
        Ok(rd) => {
            let mut out = Vec::new();
            for e in rd {
                let e = e.map_err(|e| format!("{:?}", e.kind()))?;
                if e.path().is_dir() { out.push(e.path()); }
            }
            out.sort();
            Ok(out)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!("{:?}", e.kind())),
    }
}

fn chromium_name(folder: &Path, manifest: &Value, id: &str) -> String {
    let raw = manifest["name"].as_str().unwrap_or(id);
    let Some(key) = raw.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) else { return raw.to_string() };
    let locale = manifest["default_locale"].as_str().unwrap_or("en");
    for l in ["en", "en_US", locale] {
        if let Ok(Value::Object(m)) = json(&folder.join("_locales").join(l).join("messages.json")) {
            // Browsers ignore upper and lower case in these keys.
            if let Some(s) = m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str()) {
                return s.to_string();
            }
        }
    }
    id.to_string()
}

fn version_of(path: &Path) -> Vec<u32> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    name.split(['.', '_']).map(|p| p.parse().unwrap_or(0)).collect()
}

/// `user_data` is the browser's folder that holds "Default", "Profile 1" and so on.
pub fn chromium(user_data: &Path, browser: &'static str) -> Read<Vec<Extension>> {
    let mut found = BTreeMap::new();
    for profile in folders(user_data)? {
        for ext in folders(&profile.join("Extensions"))? {
            let id = ext.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if id.len() != 32 || BUILT_IN.contains(&id.as_str()) { continue; }
            // Old versions can linger, so only the newest one counts.
            let Some(newest) = folders(&ext)?.into_iter().max_by_key(|p| version_of(p)) else { continue };
            let m = match json(&newest.join("manifest.json")) {
                Ok(m) => m,
                Err(e) if e == "NotFound" => continue,
                Err(e) => return Err(e),
            };
            if m.get("theme").is_some() { continue; }
            let scripts = m["content_scripts"].as_array().is_some_and(|a| a.iter().any(|s| every_site(&s["matches"])));
            let sees_everything = scripts || every_site(&m["permissions"]) || every_site(&m["host_permissions"]);
            let name = chromium_name(&newest, &m, &id);
            found.insert(id.clone(), Extension { id, name, browser, sees_everything });
        }
    }
    Ok(found.into_values().collect())
}

/// Websites that may send notifications, from the browser's settings file. `user_data` as above.
pub fn alert_sites(user_data: &Path) -> Read<Vec<String>> {
    let mut found = std::collections::BTreeSet::new();
    for profile in folders(user_data)? {
        let settings = match json(&profile.join("Preferences")) {
            Ok(v) => v,
            Err(e) if e == "NotFound" => continue,
            Err(e) => return Err(e),
        };
        let Some(sites) = settings["profile"]["content_settings"]["exceptions"]["notifications"].as_object() else { continue };
        for (pattern, choice) in sites {
            // 1 means allowed. Looks like "https://news.example.com:443,*".
            if choice["setting"] != 1 { continue; }
            let site = pattern.split(',').next().unwrap_or(pattern);
            let site = site.split_once("://").map_or(site, |(_, rest)| rest);
            found.insert(site.strip_suffix(":443").or(site.strip_suffix(":80")).unwrap_or(site).trim_start_matches("[*.]").to_string());
        }
    }
    Ok(found.into_iter().collect())
}

/// A Firefox add-on, including ones that are turned off.
#[derive(Clone, Debug)]
pub struct Addon {
    pub extension: Extension,
    pub active: bool,
    /// Firefox added it because of a rule, not because someone picked it.
    pub from_policy: bool,
}

/// What people chose for themselves in Firefox.
#[derive(Clone, Debug, Default)]
pub struct Profiles {
    pub addons: Vec<Addon>,
    /// Settings changed from what Firefox came with, as written in its settings file.
    pub own: BTreeMap<String, String>,
}

fn addons_in(profile: &Path) -> Read<Vec<Addon>> {
    let list = match json(&profile.join("extensions.json")) {
        Ok(v) => v,
        Err(e) if e == "NotFound" => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut found = vec![];
    for a in list["addons"].as_array().ok_or("unreadable file")? {
        let mine = a["location"].as_str().is_some_and(|l| l.starts_with("app-profile"));
        if a["type"] != "extension" || !mine { continue; }
        let id = a["id"].as_str().unwrap_or_default().to_string();
        let name = a["defaultLocale"]["name"].as_str().unwrap_or(&id).to_string();
        let sees_everything = every_site(&a["userPermissions"]["origins"]);
        found.push(Addon {
            extension: Extension { id, name, browser: "Firefox", sees_everything },
            active: a["active"] == true,
            from_policy: a["installTelemetryInfo"]["source"] == "enterprise-policy",
        });
    }
    Ok(found)
}

/// `profiles` is Firefox's folder that holds one folder per profile.
pub fn firefox(profiles: &Path) -> Read<Vec<Extension>> {
    let mut found = BTreeMap::new();
    for profile in folders(profiles)? {
        for a in addons_in(&profile)? {
            if a.active { found.insert(a.extension.id.clone(), a.extension); }
        }
    }
    Ok(found.into_values().collect())
}

/// Lines such as `user_pref("network.trr.mode", 5);`
fn own_settings(profile: &Path) -> Read<BTreeMap<String, String>> {
    let mut own = BTreeMap::new();
    for file in ["prefs.js", "user.js"] {
        let text = match fs::read(profile.join(file)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{:?}", e.kind())),
        };
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("user_pref(\"") else { continue };
            if let Some((name, value)) = rest.split_once("\",") {
                own.insert(name.to_string(), value.trim().trim_end_matches(");").to_string());
            }
        }
    }
    Ok(own)
}

/// The profiles Firefox opens by itself. Old ones can linger for years and say nothing about today.
fn in_use(root: &Path) -> Read<Vec<std::path::PathBuf>> {
    let all = folders(&root.join("Profiles"))?;
    let text = fs::read_to_string(root.join("profiles.ini")).unwrap_or_default();
    let mut install = false;
    let mut used = vec![];
    for line in text.lines() {
        if line.starts_with('[') { install = line.starts_with("[Install"); }
        if let (true, Some(path)) = (install, line.strip_prefix("Default=")) {
            let folder = path.rsplit(['/', '\\']).next().unwrap_or(path);
            used.extend(all.iter().filter(|p| p.file_name().is_some_and(|n| n == folder)).cloned());
        }
    }
    Ok(if used.is_empty() { all } else { used })
}

/// `root` is Firefox's folder that holds `profiles.ini`. Missing means Firefox was never opened.
pub fn firefox_choices(root: &Path) -> Read<Profiles> {
    let mut out = Profiles::default();
    for profile in folders(&root.join("Profiles"))? { out.addons.extend(addons_in(&profile)?); }
    for profile in in_use(root)? { out.own.extend(own_settings(&profile)?); }
    Ok(out)
}

/// Take away an add-on that a rule added. Firefox must be closed, and notices when it next opens.
/// One that the person added themselves stays.
pub fn remove_policy_addon(root: &Path, id: &str) -> Read<()> {
    for profile in folders(&root.join("Profiles"))? {
        if !addons_in(&profile)?.iter().any(|a| a.extension.id == id && a.from_policy) { continue; }
        match fs::remove_file(profile.join("extensions").join(format!("{id}.xpi"))) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("{:?}", e.kind())),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, file: &str, text: &str) {
        let p = root.join(file);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tuneup-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn chrome_newest_version_and_translated_name() {
        let d = temp("chrome");
        let id = "abcdefghijklmnopabcdefghijklmnop";
        put(&d, &format!("Default/Extensions/{id}/9.0_0/manifest.json"), r#"{"name":"Old","permissions":["<all_urls>"]}"#);
        put(&d, &format!("Default/Extensions/{id}/10.0_0/manifest.json"),
            r#"{"name":"__MSG_AppName__","default_locale":"en","host_permissions":["https://example.com/*"]}"#);
        put(&d, &format!("Default/Extensions/{id}/10.0_0/_locales/en/messages.json"), r#"{"appname":{"message":"Coupon Finder"}}"#);
        let found = chromium(&d, "Chrome").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Coupon Finder");
        assert!(!found[0].sees_everything);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn missing_browser_is_empty_but_damaged_file_is_an_error() {
        let d = temp("broken");
        assert_eq!(chromium(&d, "Chrome"), Ok(vec![]));
        assert_eq!(firefox(&d), Ok(vec![]));
        put(&d, "Default/Extensions/abcdefghijklmnopabcdefghijklmnop/1/manifest.json", "{oops");
        assert!(chromium(&d, "Chrome").is_err());
        put(&d, "abc.default/extensions.json", "{}");
        assert!(firefox(&d).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn firefox_skips_built_in_and_turned_off() {
        let d = temp("firefox");
        put(&d, "abc.default/extensions.json", r#"{"addons":[
            {"id":"a@x","type":"extension","location":"app-profile","active":true,"defaultLocale":{"name":"A"},"userPermissions":{"origins":["<all_urls>"]}},
            {"id":"b@x","type":"extension","location":"app-builtin","active":true},
            {"id":"c@x","type":"extension","location":"app-profile","active":false}]}"#);
        let found = firefox(&d).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].sees_everything);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn firefox_choices_come_from_the_profile_in_use() {
        let d = temp("choices");
        put(&d, "profiles.ini", "[Profile0]\nPath=Profiles/old.default\nDefault=1\n[Install308046B0AF4A39CB]\nDefault=Profiles/new.default\n");
        put(&d, "Profiles/old.default/prefs.js", "user_pref(\"network.trr.mode\", 5);\n");
        put(&d, "Profiles/new.default/prefs.js", "// Mozilla\nuser_pref(\"dom.security.https_only_mode\", true);\n");
        let own = firefox_choices(&d).unwrap().own;
        assert_eq!(own.into_iter().collect::<Vec<_>>(), [("dom.security.https_only_mode".to_string(), "true".to_string())]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_allowed_sites_can_send_alerts() {
        let d = temp("alerts");
        assert!(alert_sites(&d.join("nothing")).unwrap().is_empty());
        put(&d, "Default/Preferences", r#"{"profile":{"content_settings":{"exceptions":{"notifications":{
            "https://win-prize.example:443,*":{"setting":1},"https://asked.example:443,*":{"setting":2},"https://[*.]mail.example,*":{"setting":1}}}}}}"#);
        put(&d, "Profile 1/Preferences", "{}");
        assert_eq!(alert_sites(&d).unwrap(), ["mail.example", "win-prize.example"]);
        put(&d, "Profile 2/Preferences", "{oops");
        assert!(alert_sites(&d).is_err());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_addons_from_a_rule_are_removed() {
        let d = temp("remove");
        for (profile, source) in [("a", "enterprise-policy"), ("b", "amo")] {
            put(&d, &format!("Profiles/{profile}/extensions.json"), &format!(
                r#"{{"addons":[{{"id":"x@x","type":"extension","location":"app-profile","active":true,"installTelemetryInfo":{{"source":"{source}"}}}}]}}"#));
            put(&d, &format!("Profiles/{profile}/extensions/x@x.xpi"), "zip");
        }
        remove_policy_addon(&d, "x@x").unwrap();
        assert!(!d.join("Profiles/a/extensions/x@x.xpi").exists());
        assert!(d.join("Profiles/b/extensions/x@x.xpi").exists());
        fs::remove_dir_all(d).unwrap();
    }
}

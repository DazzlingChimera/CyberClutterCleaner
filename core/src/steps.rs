//! What to do about each finding, one short step at a time.
use crate::facts::*;
use crate::rules::{Finding, Status};
use serde::{Deserialize, Serialize};

/// Everything the app may open. The screens can only ask for one of these by name.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Updates, Security, Privacy, Bitlocker, Prompts, Programs, Browsers,
    RecoveryKeys, WindowsDownload, FirefoxDownload, Bitwarden,
    Firefox, FirefoxImport, BlockedTest,
    BitwardenSignup, BitwardenTwoStep, BitwardenImport, BitwardenDownload,
    Chrome, Edge, FirefoxPasswords, OnedriveSite,
    // The big accounts.
    GoogleDevices, GooglePhone, GoogleEmail, GmailForwarding, GmailFilters, GoogleApps, GooglePassword, GoogleTwoStep,
    MicrosoftActivity, MicrosoftDevices, MicrosoftSignIn, OutlookForwarding, OutlookRules, MicrosoftApps, MicrosoftPassword,
    Apple,
    // Looking for forgotten accounts.
    GmailWelcome, GoogleLinked, OutlookMail,
    // Windows' own privacy pages.
    Location, Clipboard, Taskbar,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub text: String,
    pub page: Option<Page>,
}

fn go(page: Page, text: &str) -> Step { Step { text: text.into(), page: Some(page) } }
fn then(text: &str) -> Step { Step { text: text.into(), page: None } }

pub fn for_finding(x: &Finding, f: &Facts) -> Vec<Step> {
    if x.status == Status::Good { return vec![]; }
    let unsure = x.status == Status::Unknown;
    let windows_10 = f.os.as_ref().is_ok_and(|o| o.build < 22000);
    match x.id {
        "updates" if unsure => vec![go(Page::Updates, "Open Windows Update. It should say \"You're up to date\".")],
        "updates" if f.updates.as_ref().is_ok_and(|u| u.restart_needed) => vec![
            then("Save anything you're working on and close your programs."),
            go(Page::Updates, "Open Windows Update and choose Restart now. Leave the computer on until it comes back."),
            then("Open this app and check again."),
        ],
        "updates" => vec![
            go(Page::Updates, "Open Windows Update and choose Check for updates. If updates are paused, choose Resume updates."),
            then("Let everything install. If it asks to restart, save your work first, then restart."),
        ],
        "windows-version" if unsure => vec![go(Page::Updates, "Open Windows Update. A message there will say if this version is out of date.")],
        "windows-version" if windows_10 => vec![
            go(Page::Updates, "Open Windows Update and look for Enroll now, under a message about extended security updates. If you already enrolled, there's nothing to do."),
            then("Follow the steps and choose the free option, which backs up your settings. You'll need a Microsoft account."),
            then("If it offers Windows 11 instead, you can take that. It's free and gets updates for longer."),
        ],
        "windows-version" => vec![
            then("Copy anything you can't afford to lose to a USB drive or online storage, and plug a laptop in."),
            go(Page::Updates, "Open Windows Update. If it's waiting for a restart, do that first."),
            then("Turn on \"Get the latest updates as soon as they're available\", then choose Check for updates."),
            then("Look for \"Windows 11, version 26H2\" and choose Download and install. Ordinary security updates don't change the version."),
            then("If a message says the new version isn't ready for your device yet, stop here and try again in a few weeks. Microsoft holds it back when it knows of a problem."),
            go(Page::WindowsDownload, "If there's no such message and no new version, open Microsoft's download page. Under Windows 11 Installation Assistant, choose Download Now, open the file and follow it. This can take an hour or more, and your files stay."),
        ],
        "antivirus" => vec![
            go(Page::Security, "Open Windows Security and choose Virus & threat protection."),
            then("If something there has a red or yellow mark, press the button beside it, such as Turn on or Update."),
            then("If you see another antivirus's name, open that program. If it has expired, remove it and Windows' own protection takes over."),
        ],
        "firewall" => vec![
            go(Page::Security, "Open Windows Security and choose Firewall & network protection."),
            then("Domain, Private and Public should all say the firewall is on. Press Turn on beside any that doesn't."),
        ],
        "encryption" => encryption(f),
        "asks-first" => vec![
            go(Page::Prompts, "Open the settings for these messages."),
            then("Move the slider to the second position from the top, or higher. Then choose OK, and Yes if it asks."),
        ],
        "browser" if unsure => vec![go(Page::Browsers, "Open Default apps to see which browser opens your links.")],
        "browser" => {
            let mut steps = vec![];
            if f.firefox_installed != Ok(true) {
                steps.push(go(Page::FirefoxDownload, "Open Mozilla's site, download Firefox and open the file. Your current browser stays."));
            }
            steps.push(go(Page::Browsers, if windows_10 {
                "Open Default apps, click the browser under Web browser and choose Firefox."
            } else {
                "Open Default apps, choose Firefox from the list and press Set default at the top."
            }));
            steps
        }
        "password-manager" if unsure => vec![
            then("Think about how you sign in to websites. If a program such as Bitwarden or 1Password fills in your passwords, you have one."),
        ],
        "password-manager" => vec![
            go(Page::Bitwarden, "Open Bitwarden's site and create a free account."),
            then("For the master password, use four unrelated words. Write it on paper and keep it somewhere safe at home, because nobody can reset it for you."),
            then("Add Bitwarden to your browser and save your passwords as you sign in to sites. Keep the ones in your browser for now."),
        ],
        "extensions" if unsure => vec![then("In your browser, click the puzzle piece at the top right and choose Manage extensions. Remove any you don't recognize.")],
        "extensions" => vec![
            then("Open the browser named beside the add-on."),
            then("Click the puzzle piece at the top right, then choose Manage extensions."),
            then("Remove the ones you don't use or don't remember adding. If you're not sure about one, turn it off for a week and see if you miss it."),
        ],
        "remote-control" if unsure => vec![go(Page::Programs, "Open your installed apps and look for AnyDesk, TeamViewer or anything else you don't recognize.")],
        "remote-control" => vec![
            then("Ask yourself who set it up. If it was you, your work or someone you trust, you can keep it."),
            then("If a caller or a pop-up told you to install it, turn off Wi-Fi or unplug the internet cable now."),
            go(Page::Programs, "Open your installed apps, find the name shown above and choose Uninstall."),
            then("If a stranger did use it, call your bank from another phone, and change your passwords on a different device."),
        ],
        _ => vec![],
    }
}

/// How to stop websites sending alerts, for the browsers that have any.
pub fn for_alerts(sites: &Read<Vec<(String, &'static str)>>) -> Vec<Step> {
    let has = |browser: &str| sites.as_ref().map_or(true, |s| s.iter().any(|(_, b)| *b == browser));
    let mut steps = vec![];
    if has("Chrome") {
        steps.push(go(Page::Chrome, "Open Chrome. Click the three dots at the top right, then Settings, Privacy and security, Site settings, and Notifications."));
        steps.push(then("Under \"Allowed to send notifications\", click the three dots beside each site you don't want and choose Block."));
    }
    if has("Edge") {
        steps.push(go(Page::Edge, "Open Edge. Click the three dots at the top right, then Settings, Privacy, search, and services, Site permissions, and All sites."));
        steps.push(then("Open the site you don't want, and beside Notifications choose Block."));
    }
    if sites.as_ref().is_ok_and(|s| s.iter().any(|(_, b)| *b == "Brave")) {
        steps.push(then("In Brave, click the three lines at the top right, then Settings, Privacy and security, Site and Shields Settings, and Notifications. Block the sites you don't want."));
    }
    steps
}

fn encryption(f: &Facts) -> Vec<Step> {
    if f.encryption == Ok(Encryption::InProgress) { return vec![then("Leave the computer on and plugged in, then check again later.")]; }
    let home = f.os.as_ref().map(|o| o.edition.starts_with("Core"));
    let keep_key = then("Keep the recovery key on paper or in your Microsoft account, not only on this computer. Without it, a repair could lock you out of your files for good.");
    match home {
        // Home has the simpler "device encryption", and only on some computers.
        Ok(true) => vec![
            go(Page::Privacy, "Open Privacy & security and look for Device encryption."),
            then("If it isn't there, this computer may not support it, or you may need to sign in as an administrator. You can skip this one. Use a strong sign-in password and don't leave the computer unattended."),
            then("If it's there, turn it on. If it asks for a Microsoft account, sign in, because that's where it saves your recovery key."),
            go(Page::RecoveryKeys, "Check that your recovery key is in your Microsoft account. You should see this computer in the list."),
            keep_key,
        ],
        _ => vec![
            go(Page::Bitlocker, "Open BitLocker. Beside drive C, choose Turn on BitLocker, or Resume protection if it's paused."),
            then("When it asks where to keep your recovery key, choose your Microsoft account or print it."),
            keep_key,
            then("Follow the rest of the steps. You can keep using the computer while it works."),
        ],
    }
}

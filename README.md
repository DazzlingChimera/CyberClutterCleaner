# Cyber Clutter Cleaner

A run-once Windows program that helps people who aren't technical get safer online.

It starts with a **quick check**. Then it has six steps: **Firefox and a password manager**, the **password move**, **closing unused accounts**, **removing old browsers**, the **big accounts** and **protecting the computer**. It finishes with an emergency card and removes itself.

Every screen has one thing to read and one thing to do, with one yellow button. Lists and choices are folded away. "All steps" lets someone jump around, undo things and see the results of the check. The app remembers finished steps in its temporary files, so people can stop after any of them.

## Quick check

It looks at ten things and explains each in plain English. It changes no settings, sends no results anywhere, and doesn't need admin rights.

| It looks at | How |
| --- | --- |
| Remote-control programs | Names of installed and running programs |
| Virus protection, firewall | Windows Security's own status |
| Windows version | Build number, compared with Microsoft's end dates |
| Updates | Windows' update history, and whether a restart is waiting |
| Password manager | Known browser add-ons and installed programs |
| Browser | The default browser, and whether Firefox is installed |
| Browser add-ons | Their description files in Chrome, Edge, Brave and Firefox |
| Encryption | The status File Explorer uses for its padlock. If Windows hides that from a standard account, whether encryption was on when the computer started |
| "Allow this app?" prompts | The Windows setting for them |

It never opens saved passwords, cookies or browsing history. If something can't be read, it says "We couldn't check", never that all is well.

It doesn't ask about add-ons on its safe list, `core/src/data/known-addons.txt`: every add-on Mozilla recommends for Firefox, and well-known ones for Chrome and Edge. The list goes by ID, because copies with the same name are common in the stores. It's a snapshot, so check it now and then.

The only files the check leaves are the window's own temporary files, in `%TEMP%\CyberClutterCleaner`.

## Firefox setup

Explains why a password manager matters. Then it installs Firefox if it's missing, switches on the ticked parts, and walks the person through a free Bitwarden account. Someone who already has another password manager can keep it. Windows asks for permission first.

| Part | Setting | Starts ticked |
| --- | --- | --- |
| Block known scam sites | Quad9 inside Firefox, with fallback off | Yes |
| Block ads | uBlock Origin | Yes, unless there's another ad blocker |
| Stop notification requests | `Permissions` | Yes |
| Firefox's own password saving | `OfferToSaveLogins`, off. Passwords already in Firefox can still be opened and exported | Yes |
| Bitwarden | Its add-on | Yes, unless there's another password manager |
| Ask before insecure sites | `HttpsOnlyMode` | No, because it puts a warning in front of hotel Wi-Fi sign-in pages. Firefox already tries the secure address first |

- Settings go in `HKLM\SOFTWARE\Policies\Mozilla\Firefox`, so they apply to everyone who uses Firefox on the computer.
- Anything already there is left alone: add-ons, the person's own choices in Firefox, and a workplace's rules.
- What was there before is saved in `HKLM\SOFTWARE\CyberClutterCleaner` before each change. It stays after the app is gone, so a fresh download can still undo everything.
- Undo removes the add-ons this app added, with their own settings. It doesn't remove Firefox.
- Firefox's wait for Quad9 is cut from 30 to 3 seconds. Otherwise uBlock Origin holds up hotel Wi-Fi sign-in pages for over a minute ([Mozilla's bug](https://bugzilla.mozilla.org/show_bug.cgi?id=2095141)).
- Only Mozilla's own installer is run: the download is refused unless Windows confirms Mozilla signed it.

## Password move

Moves the passwords from Chrome, Edge, Brave or Firefox into Bitwarden.

1. Before this, the Bitwarden screens only go on once the person says that two-step login is on, the recovery code is on paper, and they can get into their email without Bitwarden.
2. They export their passwords to a file and choose it. The app finds passwords that are reused, easy to guess (by the same measure Bitwarden uses) or in known leaks.
3. They import the file into Bitwarden themselves and confirm that it worked.
4. The app deletes the file, checks that it's gone, and offers to delete other password files in the same folder or the Recycle Bin.
5. The person ticks the sites they don't use any more. Those go to the next step instead of the to-do list.
6. It saves `Password to-do list.html` on the desktop, with a change-password link for each site. The page works without the app and never says why a site is on it.

What happens to the passwords:

- They are read into memory, wiped after the check, and never written down. The screens only get site names and yes-or-no answers.
- Nothing is sent except the first five characters of each password's SHA-1 fingerprint, to [Have I Been Pwned](https://haveibeenpwned.com/API/v3), and two requests to each listed site that isn't on Apple's list, to find its change-password page.
- "Deleted" doesn't mean unrecoverable. Overwriting isn't reliable on modern drives, so encryption is what protects the rest.
- The old browser keeps its passwords until the last item on the to-do list.

The tests use made-up passwords only. They record everything the app sends, then search the computer for any password left in a file.

## Closing unused accounts

Goes through unwanted accounts one at a time: open the page, sign in, close it, next. It never connects to anyone's email, so there's nothing to register with Google or Microsoft. The names come from four places:

- The sites in the password file that the person ticked.
- Known leaks. If they type their email address, it's sent to [XposedOrNot](https://xposedornot.com), and nothing else is.
- A search for old welcome emails, which the app opens in their own Gmail. Outlook has no address for a search, so the screen says what to type. They look through it themselves and type the names in the app.
- Google's own page of apps they use Google to sign in to.

Email, banks and other big accounts are never offered, only warned about if someone types one in. The app can't see whether an account is really closed, so the person says so. What's left can go on the desktop as `Accounts to close.html`. Until then, only names are kept, with the window's temporary files.

The closing pages in `core/src/data/closing-pages.json` are a snapshot of [JustDeleteMe's list](https://github.com/jdm-contrib/jdm), under the license beside it. `tools/closing-pages.py` makes it, and leaves out links that aren't on the company's own site. Other sites open at their front page.

## Removing old browsers

Finds Chrome, Brave, Opera, Vivaldi and other browsers built on Chromium, and removes them one at a time.

- For each browser, the person first says that its passwords are in their password manager and its bookmarks are in Firefox. Nothing is removed unless Firefox is installed.
- The browser's own uninstaller does the work, started without administrator rights. It asks Windows for permission itself.
- What the browser saved stays on the computer, so installing it again brings everything back. The person can delete that too, after a warning. That can't be undone, and "Undo everything" doesn't bring browsers back.
- Edge can only be removed through Windows' Settings, and [only in the European Economic Area](https://blogs.windows.com/windows-insider/2025/06/02/updates-to-windows-for-the-digital-markets-act/). Elsewhere, the app shows how to stop it saving passwords. It never touches WebView2, which this app and many others need.

## Big accounts

Four questions about the person's email (devices, recovery phone, forwarding and filters, connected apps), then a new password and two-step login, then their bank and other big accounts. The app only opens the pages. It can't see any account, so it never says that one is safe.

## Protecting the computer

- Asks "Did you mean to have this?" about remote-control programs, powerful add-ons, and websites allowed to send alerts. The websites come from the settings files of Chrome, Edge and Brave. Firefox's list isn't read.
- Turns on the firewall if asked. Undo doesn't turn it off again.
- Turns down what Windows collects. The settings are listed in `core/src/quiet.rs`. Rules that were already there are left alone.
- Windows Home gets steps for activity history and clipboard sharing, because Microsoft doesn't list Home for those two rules. Everyone gets a step for the widgets panel, because Windows 11 stops other programs from changing it, even with administrator rights.

Not yet confirmed by a person on Windows Home, Windows 10 or a standard account.

## Finishing

"Undo everything" puts back every setting this app changed, now or from a fresh copy later. "Remove this app" waits for the program to close, then deletes it and its temporary files. A copy on a USB stick is kept. The to-do list, the emergency card and the undo record stay.

## Layout

- `core/src/windows.rs`: reads facts from Windows. A Mac version would add one more file like it.
- `core/src/rules.rs`: decides what the facts mean, and the wording.
- `core/src/steps.rs`: the instructions behind each "Show me how" button, and the only pages the app may open.
- `core/src/firefox.rs`: what the Firefox setup offers, and the settings behind each part.
- `core/src/oldbrowsers.rs` and `core/src/windows_removing.rs`: which old browsers are here, and removing them.
- `core/src/undo.rs`: makes changes so that they can be put back exactly.
- `core/src/quiet.rs`: what Windows collects, and the setting behind each part.
- `core/src/card.rs`: the emergency card.
- `core/src/windows_leaving.rs`: removes the app.
- `core/src/windows_setup.rs`: the only file that changes settings. The app starts itself again with administrator rights for this, and that copy accepts only a short list of named jobs.
- `core/src/passwords.rs`: reads a password file and decides which sites need a new password.
- `core/src/moving.rs`: remembers which files were chosen, so the screens can't name a file to delete.
- `core/src/todo.rs`: the to-do page and its links. The list of links is [Apple's](https://github.com/apple/password-manager-resources), under the license beside it.
- `core/src/closing.rs`: which company an account belongs to, and the only account pages the app may open.
- `core/src/windows_passwords.rs`: choosing a file, the Recycle Bin, and the only code that uses the internet from the window.
- `app/`: the window. Its screens are plain web pages in `app/ui`. `app.js` draws one screen at a time, and each step has a file of its own.
- `tests/`: runs the built program on GitHub's Windows machines and compares it with Windows' own tools.

The Windows end-of-support dates in `core/src/rules.rs` need a new line for each yearly Windows release. Until then, a newer version shows as "couldn't check".

## Building

On Windows with [Rust](https://rustup.rs) installed: `cargo build --release`. The program is `target\release\cyber-clutter-cleaner.exe`. Every push also builds it under **Actions**.

The font is Atkinson Hyperlegible Next, under the license in `app/ui/font-LICENSE.txt`.

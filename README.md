# Cyber Clutter Cleaner

A run-once Windows program that helps people who aren't technical get safer online.

It has two parts so far: the **quick check** and the **Firefox setup**.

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

The only files the check leaves are the window's own temporary files, in `%TEMP%\CyberClutterCleaner`.

## Firefox setup

Installs Firefox if it's missing, then switches on the parts the person ticks. Windows asks for permission first.

| Part | Setting | Starts ticked |
| --- | --- | --- |
| Block known scam sites | Quad9 inside Firefox, with fallback off | Yes |
| Block ads | uBlock Origin | Yes, unless there's another ad blocker |
| Stop notification requests | `Permissions` | Yes |
| Bitwarden | Its add-on | Yes, unless there's another password manager |
| Ask before insecure sites | `HttpsOnlyMode` | No, because it puts a warning in front of hotel Wi-Fi sign-in pages. Firefox already tries the secure address first |

- Settings go in `HKLM\SOFTWARE\Policies\Mozilla\Firefox`, so they apply to everyone who uses Firefox on the computer.
- Anything already there is left alone: add-ons, the person's own choices in Firefox, and a workplace's rules.
- What was there before is saved in `HKLM\SOFTWARE\CyberClutterCleaner` before each change. It stays after the app is gone, so a fresh download can still undo everything.
- Undo removes the add-ons this app added, with their own settings. It doesn't remove Firefox.
- Firefox's wait for Quad9 is cut from 30 to 3 seconds. Otherwise uBlock Origin holds up hotel Wi-Fi sign-in pages for over a minute ([Mozilla's bug](https://bugzilla.mozilla.org/show_bug.cgi?id=2095141)).
- Only Mozilla's own installer is run: the download is refused unless Windows confirms Mozilla signed it.

## Layout

- `core/src/windows.rs`: reads facts from Windows. A Mac version would add one more file like it.
- `core/src/rules.rs`: decides what the facts mean, and the wording.
- `core/src/steps.rs`: the instructions behind each "Show me how" button, and the only pages the app may open.
- `core/src/firefox.rs`: what the Firefox setup offers, and the settings behind each part.
- `core/src/undo.rs`: makes changes so that they can be put back exactly.
- `core/src/windows_setup.rs`: the only file that changes anything. The app starts itself again with administrator rights for this, and that copy accepts only a short list of named jobs.
- `app/`: the window. Its screens are plain web pages in `app/ui`.
- `tests/`: runs the built program on GitHub's Windows machines and compares it with Windows' own tools.

The Windows end-of-support dates in `core/src/rules.rs` need a new line for each yearly Windows release. Until then, a newer version shows as "couldn't check".

## Building

On Windows with [Rust](https://rustup.rs) installed: `cargo build --release`. The program is `target\release\cyber-clutter-cleaner.exe`. Every push also builds it under **Actions**.

The font is Atkinson Hyperlegible Next, under the license in `app/ui/font-LICENSE.txt`.

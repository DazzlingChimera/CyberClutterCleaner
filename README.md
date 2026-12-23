# Cyber Clutter Cleaner

A run-once Windows program that helps people who aren't technical get safer online.

This first version is the **quick check**. It looks at ten things and explains each in plain English. It changes no settings, sends no results anywhere, and doesn't need admin rights.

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

The only files it leaves are the window's own temporary files, in `%TEMP%\CyberClutterCleaner`.

## Layout

- `core/src/windows.rs`: reads facts from Windows. A Mac version would add one more file like it.
- `core/src/rules.rs`: decides what the facts mean, and the wording.
- `core/src/steps.rs`: the instructions behind each "Show me how" button, and the only pages the app may open.
- `app/`: the window. Its screens are plain web pages in `app/ui`.
- `tests/`: runs the built program on GitHub's Windows machines and compares it with Windows' own tools.

The Windows end-of-support dates in `core/src/rules.rs` need a new line for each yearly Windows release. Until then, a newer version shows as "couldn't check".

## Building

On Windows with [Rust](https://rustup.rs) installed: `cargo build --release`. The program is `target\release\cyber-clutter-cleaner.exe`. Every push also builds it under **Actions**.

The font is Atkinson Hyperlegible Next, under the license in `app/ui/font-LICENSE.txt`.

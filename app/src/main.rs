#![windows_subsystem = "windows"]
//! The window. The screens can only call the commands below.
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tuneup_core::card::Card;
use tuneup_core::closing::{self, Account};
use tuneup_core::firefox::{Item, Setup};
use tuneup_core::moving::{Chosen, Deleted, Moving};
use tuneup_core::oldbrowsers::OldBrowser;
use tuneup_core::quiet::{self, Quiet};
use tuneup_core::{leaving_system, removing_system, setup_system, Finding, Page};

#[tauri::command]
async fn quick_check() -> Result<Vec<Finding>, String> {
    tauri::async_runtime::spawn_blocking(tuneup_core::quick_check).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_page(page: Page) -> Result<(), String> { tuneup_core::system::open(page) }

#[tauri::command]
async fn firefox_setup() -> Result<Setup, String> {
    tauri::async_runtime::spawn_blocking(setup_system::setup).await.map_err(|e| e.to_string())
}

/// `on` switches these on, otherwise they are undone. Windows asks for permission either way.
#[tauri::command]
async fn firefox_change(on: bool, items: Vec<Item>) -> Result<(), String> {
    let work = move || if on { setup_system::turn_on(items) } else { setup_system::turn_off(items) };
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Looks and changes that take a moment run here, so the window doesn't freeze.
async fn work<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn computer_check() -> Result<Vec<Finding>, String> { work(tuneup_core::computer_check).await }

#[tauri::command]
async fn firewall_on() -> Result<(), String> { work(setup_system::turn_on_firewall).await? }

#[tauri::command]
async fn quiet_setup() -> Result<Quiet, String> { work(setup_system::quiet).await }

/// `down` turns these down, otherwise they are put back. Windows asks for permission either way.
#[tauri::command]
async fn quiet_change(down: bool, items: Vec<quiet::Item>) -> Result<(), String> {
    work(move || if down { setup_system::turn_down(items) } else { setup_system::put_back(items) }).await?
}

#[tauri::command]
async fn old_browsers() -> Result<Vec<OldBrowser>, String> { work(removing_system::installed).await? }

/// Answers with `true` once it's gone, or `false` when its own uninstaller has a window to follow.
/// `id` only picks one from the list above. It never becomes part of a command or a path.
#[tauri::command]
async fn old_browser_remove(id: String) -> Result<bool, String> { work(move || removing_system::remove(&id)).await? }

#[tauri::command]
async fn old_browser_left(id: String) -> Result<bool, String> { work(move || removing_system::left_behind(&id)).await? }

/// Can't be undone. The screen asks first.
#[tauri::command]
async fn old_browser_forget(id: String) -> Result<(), String> { work(move || removing_system::delete_left_behind(&id)).await? }

/// What this app has switched on, in Firefox and in Windows.
#[tauri::command]
async fn switched_on() -> Result<Vec<&'static str>, String> { work(setup_system::switched_on).await? }

#[tauri::command]
async fn undo_everything() -> Result<(), String> { work(setup_system::put_everything_back).await? }

/// Answers with the card's name on the desktop, and opens it for printing.
#[tauri::command]
async fn card_make(card: State<'_, Mutex<Card>>) -> Result<String, String> {
    card.lock().unwrap_or_else(|e| e.into_inner()).make()
}

/// Whether removing the app also deletes the program, which it doesn't on a USB stick.
#[tauri::command]
fn can_remove() -> bool { leaving_system::can_remove() }

/// Close the app and delete it. Refuses while a password file is still there.
#[tauri::command]
fn remove_app(app: AppHandle) -> Result<(), String> {
    let busy = "The app is still working. Wait a moment, then try again.";
    if app.state::<Passwords>().try_lock().map_err(|_| busy)?.still_there() {
        return Err("The password file is still on this computer. Go back to moving your passwords and delete it first.".into());
    }
    leaving_system::remove_after_closing(&scratch(&app).map_err(|e| e.to_string())?)?;
    app.exit(0);
    Ok(())
}

/// The browser component always writes some files. Keep them in the temporary folder.
fn scratch(app: &AppHandle) -> tauri::Result<std::path::PathBuf> { Ok(app.path().temp_dir()?.join("CyberClutterCleaner")) }

/// The password move in progress. It holds file and site names, never a password.
type Passwords = Mutex<Moving>;

/// Work on the password move without freezing the window.
async fn moving<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&mut Moving) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || work(&mut app.state::<Passwords>().lock().unwrap_or_else(|e| e.into_inner())))
        .await.map_err(|e| e.to_string())?
}

/// Answers with `false` when the person closes the window for choosing a file.
#[tauri::command]
async fn passwords_choose(app: AppHandle, window: WebviewWindow) -> Result<bool, String> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    #[cfg(not(windows))]
    let owner = { let _ = window; 0 };
    let pick = move || tuneup_core::passwords_system::pick(owner);
    let file = tauri::async_runtime::spawn_blocking(pick).await.map_err(|e| e.to_string())??;
    let Some(file) = file else { return Ok(false) };
    moving(app, |m| Ok(m.choose(file))).await.map(|_| true)
}

#[tauri::command]
async fn passwords_read(app: AppHandle) -> Result<Chosen, String> { moving(app, |m| m.read()).await }

#[tauri::command]
async fn passwords_delete(app: AppHandle) -> Result<Deleted, String> { moving(app, |m| m.delete()).await }

#[tauri::command]
async fn passwords_delete_others(app: AppHandle) -> Result<(), String> { moving(app, |m| m.delete_others()).await }

#[tauri::command]
async fn todo_save(app: AppHandle, sites: Vec<String>) -> Result<String, String> { moving(app, move |m| m.save(&sites)).await }

#[tauri::command]
async fn todo_open(app: AppHandle) -> Result<(), String> { moving(app, |m| m.open_page()).await }

/// Closing accounts. The screens only pass names around. The addresses stay in `closing`.
#[tauri::command]
fn closing_about(ids: Vec<String>) -> Vec<Account> { ids.iter().map(|i| closing::about(i)).collect() }

#[tauri::command]
fn closing_search(typed: String) -> Vec<Account> { closing::search(&typed) }

#[tauri::command]
async fn closing_open(id: String) -> Result<(), String> { work(move || closing::open(&id)).await? }

/// Sends this email address to XposedOrNot. The screen says so first.
#[tauri::command]
async fn closing_forgotten(address: String) -> Result<Vec<Account>, String> {
    work(move || closing::forgotten(&address, &tuneup_core::passwords_system::ask_forgotten)).await?
}

#[tauri::command]
async fn closing_save(ids: Vec<String>) -> Result<String, String> { work(move || closing::save(&ids)).await? }

/// Whether to stay open once more, because the password file is still there.
fn hold(app: &AppHandle) -> bool { app.state::<Passwords>().try_lock().is_ok_and(|mut m| m.hold()) }

/// Answers with `true` when the app stays open.
#[tauri::command]
fn close(app: AppHandle) -> bool {
    let stay = hold(&app);
    if !stay { app.exit(0) }
    stay
}

fn main() {
    // Started again by ourselves with administrator rights: do the one job, without a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--admin") { std::process::exit(setup_system::admin(&args) as i32); }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![quick_check, open_page, computer_check, firewall_on, quiet_setup, quiet_change,
            switched_on, undo_everything, card_make, can_remove, remove_app, firefox_setup, firefox_change,
            old_browsers, old_browser_remove, old_browser_left, old_browser_forget,
            passwords_choose, passwords_read, passwords_delete, passwords_delete_others, todo_save, todo_open,
            closing_about, closing_search, closing_open, closing_forgotten, closing_save, close])
        .manage(Passwords::default())
        .manage(Mutex::<Card>::default())
        .setup(|app| {
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Cyber Clutter Cleaner")
                .inner_size(980.0, 660.0)
                .min_inner_size(480.0, 480.0)
                .center()
                .data_directory(scratch(app.handle())?)
                .on_navigation(|url| url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri")
                .build()?;
            // The X in the corner gets the same reminder as the Close button.
            let same = window.clone();
            window.on_window_event(move |e| if let WindowEvent::CloseRequested { api, .. } = e {
                if hold(same.app_handle()) {
                    api.prevent_close();
                    let _ = same.eval("fileStillHere()");
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the window could not open");
}

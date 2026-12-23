#![windows_subsystem = "windows"]
//! The window. The screens can only call the commands below.
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tuneup_core::firefox::{Item, Setup};
use tuneup_core::moving::{Chosen, Deleted, Moving};
use tuneup_core::{setup_system, Finding, Page};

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

/// The password move in progress. It holds file and site names, never a password.
type State = Mutex<Moving>;

/// Work on the password move without freezing the window.
async fn moving<T: Send + 'static>(app: AppHandle, work: impl FnOnce(&mut Moving) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || work(&mut app.state::<State>().lock().unwrap_or_else(|e| e.into_inner())))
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

/// Whether to stay open once more, because the password file is still there.
fn hold(app: &AppHandle) -> bool { app.state::<State>().try_lock().is_ok_and(|mut m| m.hold()) }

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
        .invoke_handler(tauri::generate_handler![quick_check, open_page, firefox_setup, firefox_change,
            passwords_choose, passwords_read, passwords_delete, passwords_delete_others, todo_save, todo_open, close])
        .manage(State::default())
        .setup(|app| {
            // The browser component always writes some files. Keep them in the temporary folder.
            let scratch = app.path().temp_dir()?.join("CyberClutterCleaner");
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Cyber Clutter Cleaner")
                .inner_size(980.0, 660.0)
                .min_inner_size(480.0, 480.0)
                .center()
                .data_directory(scratch)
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

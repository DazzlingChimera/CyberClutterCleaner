#![windows_subsystem = "windows"]
//! The window. The screens can only call the commands below.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tuneup_core::firefox::{Item, Setup};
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

#[tauri::command]
fn close(app: AppHandle) { app.exit(0) }

fn main() {
    // Started again by ourselves with administrator rights: do the one job, without a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--admin") { std::process::exit(setup_system::admin(&args) as i32); }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![quick_check, open_page, firefox_setup, firefox_change, close])
        .setup(|app| {
            // The browser component always writes some files. Keep them in the temporary folder.
            let scratch = app.path().temp_dir()?.join("CyberClutterCleaner");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Cyber Clutter Cleaner")
                .inner_size(980.0, 660.0)
                .min_inner_size(480.0, 480.0)
                .center()
                .data_directory(scratch)
                .on_navigation(|url| url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri")
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the window could not open");
}

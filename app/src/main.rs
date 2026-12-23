#![windows_subsystem = "windows"]
//! The window. The screens can only call the three commands below.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tuneup_core::{Finding, Page};

#[tauri::command]
async fn quick_check() -> Result<Vec<Finding>, String> {
    tauri::async_runtime::spawn_blocking(tuneup_core::quick_check).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_page(page: Page) -> Result<(), String> { tuneup_core::system::open(page) }

#[tauri::command]
fn close(app: AppHandle) { app.exit(0) }

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![quick_check, open_page, close])
        .setup(|app| {
            // The browser component always writes some files. Keep them in the temporary folder.
            let scratch = app.path().temp_dir()?.join("CyberClutterCleaner");
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Cyber Clutter Cleaner")
                .inner_size(980.0, 700.0)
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

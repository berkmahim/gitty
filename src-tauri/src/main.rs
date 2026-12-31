#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gitty_core::{git, App};
use serde_json::Value;
use std::sync::Arc;
use tauri::State;

/// The single bridge to the core. Git work blocks, so it runs off the interface thread.
#[tauri::command]
async fn call(app: State<'_, Arc<App>>, cmd: String, args: Value) -> Result<Value, git::Error> {
    let app = app.inner().clone();
    tauri::async_runtime::spawn_blocking(move || app.call(&cmd, &args)).await.map_err(|e| git::Error::new(e.to_string()))?
}

fn main() {
    git::adopt_shell_path();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(Arc::new(App::new(None)))
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("Gitty could not start");
}

mod commands;
pub mod database;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::storage_status])
        .run(tauri::generate_context!())
        .expect("Failed to start SFT Dataset Studio");
}

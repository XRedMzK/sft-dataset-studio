//! Internal Studio records. Core edits need no UI or database connection.
//!
//! ```
//! use sft_dataset_studio::core::{Block, Dataset, Example, Role, Scope, Turn};
//!
//! let dataset = Dataset::new("Fixture");
//! let mut example = dataset.new_example();
//! let turn = Turn::new(Scope::Main, Some(Role::User));
//! let id = turn.id.clone();
//! example.insert_turn(0, turn)?;
//! example.insert_block(&id, 0, Block::text("[user]"))?;
//! let json = example.to_json()?;
//! assert_eq!(Example::from_json(&json)?, example);
//! # Ok::<(), sft_dataset_studio::core::CoreError>(())
//! ```

#[cfg(feature = "sqlite")]
pub mod ai;
pub mod core;
pub mod dataset;
pub mod formats;
pub mod intelligence;
pub mod templates;
pub mod tokenizer;
pub mod validator;

#[cfg(feature = "desktop")]
mod commands;
#[cfg(feature = "sqlite")]
pub mod database;
#[cfg(feature = "sqlite")]
pub mod exporter;
#[cfg(feature = "sqlite")]
pub mod importer;

#[cfg(feature = "desktop")]
pub fn run() {
    use commands::{editor::*, manager::*};
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(EditorStore::default())
        .manage(ManagerState::default())
        .invoke_handler(tauri::generate_handler![
            commands::storage_status,
            manager_run,
            manager_cancel,
            editor_catalog,
            editor_open,
            editor_create,
            editor_save
        ])
        .run(tauri::generate_context!())
        .expect("Failed to start SFT Dataset Studio");
}

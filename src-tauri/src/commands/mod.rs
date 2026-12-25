mod advanced;
pub(crate) mod editor;
pub(crate) mod manager;

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::database::{self, StorageError};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StorageStatus {
    app_version: &'static str,
    tauri_version: &'static str,
    file_name: &'static str,
    sqlite_version: &'static str,
    schema_version: u32,
}

// Only stable error codes cross IPC. Native errors can contain paths and SQL.
fn error_code(error: StorageError) -> &'static str {
    match error {
        StorageError::Busy => "busy",
        StorageError::InvalidDatabase => "invalidDatabase",
        StorageError::NewerSchema => "newerSchema",
        StorageError::Unavailable => "unavailable",
    }
}

fn inspect(directory: &Path) -> Result<StorageStatus, &'static str> {
    let info = database::check_storage(directory).map_err(error_code)?;
    Ok(StorageStatus {
        app_version: env!("CARGO_PKG_VERSION"),
        tauri_version: tauri::VERSION,
        file_name: info.file_name,
        sqlite_version: info.sqlite_version,
        schema_version: info.schema_version,
    })
}

#[tauri::command]
pub(crate) async fn storage_status(app: AppHandle) -> Result<StorageStatus, &'static str> {
    let directory = app.path().app_data_dir().map_err(|_| "unavailable")?;
    tauri::async_runtime::spawn_blocking(move || inspect(&directory))
        .await
        .map_err(|_| "unavailable")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_contains_versions_and_basename_only() {
        let temp = tempfile::tempdir().unwrap();
        let status = inspect(temp.path()).unwrap();
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({
                "appVersion": env!("CARGO_PKG_VERSION"),
                "tauriVersion": tauri::VERSION,
                "fileName": "studio.sqlite3",
                "sqliteVersion": rusqlite::version(),
                "schemaVersion": 4
            })
        );
    }

    #[test]
    fn ipc_error_does_not_expose_the_path() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert_eq!(inspect(file.path()).unwrap_err(), "unavailable");
    }
}

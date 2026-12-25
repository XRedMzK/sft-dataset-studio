use crate::{
    core::Example,
    database::{Entry, Snapshot, SqliteStore, Stamp, StoreError},
};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub(crate) struct EditorStore(pub(super) Arc<Mutex<Option<SqliteStore>>>);

fn code(error: StoreError) -> &'static str {
    match error {
        StoreError::Conflict => "conflict",
        StoreError::Core(_) => "invalid",
        StoreError::Open(e) => super::error_code(e),
        StoreError::Sql(e) => super::error_code(e.into()),
        _ => "invalidDatabase",
    }
}

async fn with_store<T: Send + 'static>(
    app: AppHandle,
    state: State<'_, EditorStore>,
    op: impl FnOnce(&mut SqliteStore) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, &'static str> {
    let dir = app.path().app_data_dir().map_err(|_| "unavailable")?;
    let store = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = store.lock().map_err(|_| "unavailable")?;
        if guard.is_none() {
            *guard = Some(SqliteStore::open(&dir).map_err(code)?);
        }
        op(guard.as_mut().ok_or("unavailable")?).map_err(code)
    })
    .await
    .map_err(|_| "unavailable")?
}

#[tauri::command]
pub(crate) async fn editor_catalog(
    app: AppHandle,
    state: State<'_, EditorStore>,
    include: Option<(String, String)>,
) -> Result<Option<Vec<Entry>>, &'static str> {
    with_store(app, state, move |db| {
        let rows = db.recent(include.as_ref().map(|(d, e)| (d.as_str(), e.as_str())))?;
        // Only a fresh database should receive the automatic first draft from M2.
        if rows.is_empty() && !db.dataset_ids(0, 1)?.is_empty() {
            return Ok(None);
        }
        Ok(Some(rows))
    })
    .await
}

#[tauri::command]
pub(crate) async fn editor_open(
    app: AppHandle,
    state: State<'_, EditorStore>,
    dataset_id: String,
    id: String,
) -> Result<Snapshot, &'static str> {
    with_store(app, state, move |db| db.open_draft(&dataset_id, &id)).await
}

#[tauri::command]
pub(crate) async fn editor_create(
    app: AppHandle,
    state: State<'_, EditorStore>,
    dataset_id: Option<String>,
    copy: Option<String>,
) -> Result<Snapshot, &'static str> {
    with_store(app, state, move |db| {
        db.create_draft(
            dataset_id.as_deref(),
            copy.as_deref().map(Example::from_json).transpose()?,
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn editor_save(
    app: AppHandle,
    state: State<'_, EditorStore>,
    json: String,
    revision: String,
) -> Result<Stamp, &'static str> {
    with_store(app, state, move |db| {
        db.save_draft(&Example::from_json(&json)?, &revision)
    })
    .await
}

use super::editor::EditorStore;
use crate::database::{Change, Details, Filter, Job, Policy, Progress, SqliteStore, StoreError};
use crate::database::{GenerationCommand, GenerationSession};
use crate::{
    database::{IssueFilter, ReportFormat, ValidationScope},
    validator::{Profile, RULES},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

type Result<T> = std::result::Result<T, StoreError>;
struct Source {
    path: PathBuf,
    digest: [u8; 32],
    valid: bool,
}

#[derive(Default)]
struct Shared {
    active: Mutex<Option<(u32, Job)>>,
    generation: Mutex<GenerationSession>,
    advanced: Mutex<super::advanced::Session>,
    source: Mutex<Option<Source>>,
}
#[derive(Default)]
pub(crate) struct ManagerState(Arc<Shared>);

struct Guard(Arc<Shared>);
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.active.lock() {
            *active = None;
        }
    }
}

impl ManagerState {
    fn start(&self, id: u32, job: Job) -> Result<Guard> {
        let mut active = self
            .0
            .active
            .lock()
            .map_err(|_| StoreError::Invalid("failed"))?;
        if active.is_some() {
            return Err(StoreError::Invalid("busy"));
        }
        *active = Some((id, job));
        Ok(Guard(self.0.clone()))
    }
    fn cancel(&self, id: u32) {
        if let Ok(active) = self.0.active.lock()
            && let Some((running, job)) = active.as_ref()
            && id == *running
        {
            job.cancel()
        }
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub(crate) enum Action {
    Intelligence {
        task: Box<crate::database::IntelligenceCommand>,
    },
    Ai {
        task: Box<GenerationCommand>,
    },
    Advanced {
        task: Box<super::advanced::Task>,
    },
    Catalog {
        offset: u32,
    },
    Destinations,
    Details {
        id: Option<String>,
        fields: Details,
    },
    Delete {
        dataset: String,
    },
    Clone {
        dataset: String,
    },
    Page {
        dataset: String,
        filter: Filter,
        offset: u32,
    },
    Select {
        dataset: String,
        ids: Option<Vec<String>>,
        filter: Option<Filter>,
        on: bool,
    },
    Preview {
        dataset: String,
        change: Change,
        count: i64,
    },
    Apply {
        dataset: String,
        change: Change,
        count: i64,
    },
    Statistics {
        dataset: String,
    },
    ValidationInfo {
        dataset: String,
    },
    Validate {
        dataset: String,
        scope: ValidationScope,
        profile: Profile,
    },
    Recheck {
        dataset: String,
        run: String,
    },
    ValidationIssues {
        dataset: String,
        run: String,
        filter: IssueFilter,
        offset: u32,
    },
    ExportReport {
        dataset: String,
        run: String,
        format: ReportFormat,
    },
    Analyze,
    Issues {
        offset: u32,
    },
    Line {
        line: i64,
    },
    Import {
        target: Option<String>,
        #[serde(default)]
        policy: Policy,
    },
    Export {
        dataset: String,
        selection: bool,
    },
    Find {
        dataset: String,
        other: Option<String>,
    },
    Group {
        index: u32,
        offset: u32,
    },
    Keep {
        key: i64,
        dataset: String,
        id: String,
    },
    Clear,
}
fn value(data: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(data)?)
}

fn execute(
    app: &AppHandle,
    db: &mut SqliteStore,
    shared: &Shared,
    action: Action,
    job: &Job,
) -> Result<Value> {
    use Action::*;
    // Paths never come from the webview. A chosen import is valid only for
    // this analysis, and its complete contents are verified again at commit.
    let mut source = shared
        .source
        .lock()
        .map_err(|_| StoreError::Invalid("failed"))?;
    let no_file = StoreError::Invalid("noFile");
    match action {
        Intelligence { task } => shared
            .generation
            .lock()
            .map_err(|_| StoreError::Invalid("failed"))?
            .intelligence(db, *task, job),
        Ai { task } => shared
            .generation
            .lock()
            .map_err(|_| StoreError::Invalid("failed"))?
            .execute(db, *task, job),
        Advanced { task } => shared
            .advanced
            .lock()
            .map_err(|_| StoreError::Invalid("failed"))?
            .execute(app, db, *task, job),
        Catalog { offset } => value(db.catalog(offset, 12)?),
        Destinations => value(db.destinations()?),
        Details { id, fields } => value(db.set_details(id.as_deref(), fields)?),
        Delete { dataset } => {
            db.delete_dataset(&dataset)?;
            Ok(json!(true))
        }
        Clone { dataset } => value(db.duplicate_dataset(&dataset, job)?),
        Page {
            dataset,
            filter,
            offset,
        } => {
            let page = db.page(&dataset, &filter, offset, 50)?;
            Ok(json!({"page":page,"card":db.card(&dataset)?}))
        }
        Select {
            dataset,
            ids,
            filter,
            on,
        } => value(db.select(&dataset, ids.as_deref(), filter.as_ref(), on)?),
        Preview {
            dataset,
            change,
            count,
        } => value(db.preview_selection(&dataset, &change, count)?),
        Apply {
            dataset,
            change,
            count,
        } => value(db.apply_selection(&dataset, &change, count, job)?),
        Statistics { dataset } => value(db.statistics(&dataset)?),
        ValidationInfo { dataset } => {
            Ok(json!({"state":db.validation_state(&dataset)?,"rules":RULES}))
        }
        Validate {
            dataset,
            scope,
            profile,
        } => value(db.validate_scope(&dataset, scope, &profile, job)?),
        Recheck { dataset, run } => value(db.recheck(&dataset, &run, job)?),
        ValidationIssues {
            dataset,
            run,
            filter,
            offset,
        } => value(db.validation_issues(&dataset, &run, &filter, offset)?),
        ExportReport {
            dataset,
            run,
            format,
        } => {
            let ext = format.extension();
            let file = app
                .dialog()
                .file()
                .set_title("Сохранить отчёт проверки")
                .add_filter(ext.to_uppercase(), &[ext])
                .set_file_name(format!("validation.{ext}"))
                .blocking_save_file()
                .ok_or(StoreError::Cancelled)?;
            let path = file.into_path().map_err(|_| no_file)?;
            value(db.export_validation(&dataset, &run, format, &path, job)?)
        }
        Analyze => {
            *source = None;
            let file = app
                .dialog()
                .file()
                .set_title("Импорт Native Studio JSONL v1")
                .add_filter("JSON Lines", &["jsonl", "ndjson"])
                .blocking_pick_file()
                .ok_or(StoreError::Cancelled)?;
            let path = file.into_path().map_err(|_| no_file)?;
            let a = db.analyze(&path, job)?;
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            *source = Some(Source {
                path,
                digest: a.digest,
                valid: a.errors == 0,
            });
            Ok(json!({"analysis":a,"file":name}))
        }
        Issues { offset } => value(db.issues(offset)?),
        Line { line } => value(db.issue_line(&source.as_ref().ok_or(no_file)?.path, line)?),
        Import { target, policy } => {
            let file = source.as_ref().filter(|s| s.valid).ok_or(no_file)?;
            let imported = db.import_jsonl(
                &file.path,
                Some(file.digest),
                target.as_deref(),
                policy,
                job,
            )?;
            *source = None;
            value(imported)
        }
        Export { dataset, selection } => {
            let file = app
                .dialog()
                .file()
                .set_title("Экспорт Native Studio JSONL v1")
                .add_filter("JSON Lines", &["jsonl"])
                .set_file_name("dataset.jsonl")
                .blocking_save_file()
                .ok_or(StoreError::Cancelled)?;
            let path = file.into_path().map_err(|_| no_file)?;
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
            {
                return Err(StoreError::Invalid("extension"));
            }
            value(db.export_jsonl(&dataset, selection, &path, job)?)
        }
        Find { dataset, other } => value(db.find_duplicates(&dataset, other.as_deref(), job)?),
        Group { index, offset } => value(db.group(index, offset)?),
        Keep { key, dataset, id } => value(db.keep_duplicate(key, &dataset, &id, job)?),
        Clear => {
            *source = None;
            db.clear_scan()?;
            Ok(json!(true))
        }
    }
}

fn message(err: StoreError) -> String {
    match err {
        StoreError::Conflict => "conflict".into(),
        StoreError::Invalid(code) => code.into(),
        StoreError::Open(e) => super::error_code(e).into(),
        StoreError::Io(_) => "io".into(),
        StoreError::Line(n, code) => format!("line:{n}:{code}"),
        StoreError::Cancelled => "cancelled".into(),
        StoreError::Json(_) | StoreError::Core(_) => "invalid".into(),
        _ => "failed".into(),
    }
}
#[tauri::command]
pub(crate) async fn manager_run(
    app: AppHandle,
    store: State<'_, EditorStore>,
    state: State<'_, ManagerState>,
    id: u32,
    action: Action,
    progress: Channel<Progress>,
) -> std::result::Result<Value, String> {
    let job = Job::new(move |p| {
        let _ = progress.send(p);
    });
    let guard = state.start(id, job.clone()).map_err(message)?;
    let dir = app.path().app_data_dir().map_err(|_| "unavailable")?;
    let store = store.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut lock = store.lock().map_err(|_| "failed")?;
        if lock.is_none() {
            *lock = Some(SqliteStore::open(&dir).map_err(message)?)
        }
        let db = lock.as_mut().ok_or("failed")?;
        // The generation engine owns cancellation so its terminal status and
        // earlier successes remain durable even when SQL is interrupted.
        if matches!(action, Action::Ai { .. } | Action::Intelligence { .. }) {
            execute(&app, db, &guard.0, action, &job)
        } else {
            db.interruptible(&job, |db| execute(&app, db, &guard.0, action, &job))
        }
        .map_err(message)
    })
    .await
    .map_err(|_| "failed")?
}
#[tauri::command]
pub(crate) fn manager_cancel(state: State<'_, ManagerState>, id: u32) {
    state.cancel(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_active_job_can_be_cancelled() {
        let state = ManagerState::default();
        let job = Job::default();
        let guard = state.start(4, job.clone()).unwrap();
        assert!(state.start(5, Job::default()).is_err());
        state.cancel(3);
        job.check().unwrap();
        state.cancel(4);
        assert!(matches!(job.check(), Err(StoreError::Cancelled)));
        drop(guard);
        assert!(state.start(5, Job::default()).is_ok());
    }
}

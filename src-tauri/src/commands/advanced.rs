use crate::{
    database::{ConversionPlan, Job, SqliteStore, StoreError},
    formats::{FormatAdapter, Profile, Strategy},
    tokenizer::{ByT5, TokenizerAdapter},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

type Result<T> = std::result::Result<T, StoreError>;
fn value(v: impl Serialize) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

#[derive(Default)]
pub(super) struct Session {
    path: Option<PathBuf>,
    prepared: Option<ConversionPlan>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub(crate) enum Task {
    Profile {
        profile: Profile,
    },
    Choose,
    File {
        input: Option<Profile>,
        output: Profile,
        strategy: Strategy,
    },
    Dataset {
        dataset: String,
        selection: bool,
        output: Profile,
        strategy: Strategy,
    },
    Commit {
        token: String,
        confirmed: bool,
        import: bool,
        array: bool,
    },
    Clear,
    Stats {
        dataset: String,
        tokenize: bool,
    },
    Bins {
        metric: String,
        offset: u32,
    },
    Templates,
    Template {
        id: String,
    },
    Save {
        id: Option<String>,
        revision: Option<String>,
        name: String,
        json: String,
    },
    Delete {
        id: String,
        revision: String,
    },
    Create {
        dataset: String,
        id: String,
    },
    Versions {
        dataset: String,
    },
    Snapshot {
        dataset: String,
        title: String,
        note: String,
        source: Option<String>,
    },
    Compare {
        dataset: String,
        left: String,
        right: String,
        offset: u32,
    },
    Restore {
        dataset: String,
        source: String,
    },
}

impl Session {
    fn prepare(&mut self, plan: ConversionPlan) -> Result<Value> {
        let v = value(plan.preview())?;
        self.prepared = Some(plan);
        Ok(v)
    }
    pub(super) fn execute(
        &mut self,
        app: &AppHandle,
        db: &mut SqliteStore,
        task: Task,
        job: &Job,
    ) -> Result<Value> {
        use Task::*;
        match task {
            Profile { profile } => value(profile.capabilities()?),
            Choose => {
                self.prepared = None;
                let path = app
                    .dialog()
                    .file()
                    .set_title("Выберите исходный файл")
                    .add_filter("JSON / JSON Lines", &["json", "jsonl", "ndjson"])
                    .blocking_pick_file()
                    .ok_or(StoreError::Cancelled)?
                    .into_path()
                    .map_err(|_| StoreError::Invalid("noFile"))?;
                let name = path
                    .file_name()
                    .ok_or(StoreError::Invalid("noFile"))?
                    .to_string_lossy()
                    .to_string();
                self.path = Some(path);
                value(name)
            }
            File {
                input,
                output,
                strategy,
            } => {
                self.prepared = None;
                let path = self.path.as_ref().ok_or(StoreError::Invalid("noFile"))?;
                self.prepare(db.prepare_file(path, input.as_ref(), &output, strategy, job)?)
            }
            Dataset {
                dataset,
                selection,
                output,
                strategy,
            } => {
                self.prepared = None;
                self.prepare(db.prepare_conversion(&dataset, selection, &output, strategy, job)?)
            }
            Commit {
                token,
                confirmed,
                import,
                array,
            } => {
                let plan = self
                    .prepared
                    .as_ref()
                    .filter(|v| v.preview().token == token)
                    .ok_or(StoreError::Invalid("conversionExpired"))?;
                plan.preview().report.authorize(confirmed)?;
                let result = if import {
                    value(Some(plan.import_new(db, confirmed, job)?.dataset))
                } else {
                    let ext = if array { "json" } else { "jsonl" };
                    let path = app
                        .dialog()
                        .file()
                        .set_title("Сохранить результат конвертации")
                        .add_filter(ext.to_uppercase(), &[ext])
                        .set_file_name(format!("converted.{ext}"))
                        .blocking_save_file()
                        .ok_or(StoreError::Cancelled)?
                        .into_path()
                        .map_err(|_| StoreError::Invalid("noFile"))?;
                    if !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
                    {
                        return Err(StoreError::Invalid("extension"));
                    }
                    plan.publish(db, &path, array, confirmed, job)?;
                    value(None::<String>)
                };
                self.prepared = None;
                result
            }
            Clear => {
                *self = Session::default();
                value(true)
            }
            Stats { dataset, tokenize } => value(db.advanced_statistics(
                &dataset,
                tokenize.then_some(&ByT5 as &dyn TokenizerAdapter),
                job,
            )?),
            Bins { metric, offset } => value(db.distribution(&metric, offset)?),
            Templates => value(db.templates()?),
            Template { id } => value(db.template(&id)?),
            Save {
                id,
                revision,
                name,
                json,
            } => {
                if id.is_some() != revision.is_some() {
                    return Err(StoreError::Invalid("conflict"));
                }
                value(db.save_template(id.as_deref().zip(revision.as_deref()), &name, &json)?)
            }
            Delete { id, revision } => {
                db.delete_template(&id, &revision)?;
                value(true)
            }
            Create { dataset, id } => value(db.from_template(&dataset, &id)?),
            Versions { dataset } => value(db.versions(&dataset)?),
            Snapshot {
                dataset,
                title,
                note,
                source,
            } => value(db.snapshot(&dataset, &title, &note, source.as_deref(), job)?),
            Compare {
                dataset,
                left,
                right,
                offset,
            } => value(db.compare_versions(&dataset, &left, &right, offset, job)?),
            Restore { dataset, source } => value(db.restore_version(&dataset, &source, job)?),
        }
    }
}

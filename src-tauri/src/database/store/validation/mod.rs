//! Read one Studio snapshot, publish one atomic report in a separate SQLite file.
mod export;
mod queries;
mod scan;
use super::{Job, Result, SqliteStore, StoreError};
use crate::validator::{Profile, Statistics, VERSION};
pub use export::ReportFormat;
pub use queries::{IssueFilter, IssuePage, IssueSort, ReportState};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ValidationScope {
    All,
    Selection,
    Single { id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub run_id: String,
    pub validator_version: String,
    pub dataset_id: String,
    pub name: String,
    pub dataset_updated: Option<String>,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    pub scope: ValidationScope,
    pub profile: Profile,
    pub checked: usize,
    pub reused: usize,
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    pub stats: Statistics,
}

fn last(db: &Connection, dataset: &str) -> Result<Option<Report>> {
    let data: Option<String> = db
        .query_row(
            "SELECT summary FROM audit.reports WHERE dataset=?1",
            [dataset],
            |r| r.get(0),
        )
        .optional()?;
    Ok(data.as_deref().map(serde_json::from_str).transpose()?)
}
fn require_run(db: &Connection, dataset: &str, run: &str) -> Result<Report> {
    last(db, dataset)?
        .filter(|r| r.run_id == run && r.dataset_id == dataset)
        .ok_or(StoreError::Invalid("staleReport"))
}
fn setup(db: &Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA audit.user_version", [], |r| r.get(0))?;
    let owner: i64 = db.query_row("PRAGMA audit.application_id", [], |r| r.get(0))?;
    if version == 1 && owner == 1397118038 {
        return Ok(());
    }
    if owner != 0
        || version != 0
        || db.query_row("SELECT count(*) FROM audit.sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        })? != 0
    {
        return Err(StoreError::Invalid("reportStorage"));
    }
    db.execute_batch(include_str!("schema.sql"))?;
    Ok(())
}
impl SqliteStore {
    fn reports<T>(&self, op: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let path = Path::new(self.db.path().ok_or(StoreError::Invalid("reportStorage"))?)
            .with_file_name("validation.sqlite3");
        self.db.execute(
            "ATTACH DATABASE ?1 AS audit",
            [path.to_str().ok_or(StoreError::Invalid("reportStorage"))?],
        )?;
        let result = (|| {
            let tx = self.db.unchecked_transaction()?;
            setup(&tx)?;
            let result = op(&tx)?;
            tx.commit()?;
            Ok(result)
        })();
        // Detach before returning the connection to the editor, including after rollback.
        self.db.flush_prepared_statement_cache();
        self.db.execute_batch("DETACH DATABASE audit")?;
        result
    }
    pub fn validate_scope(
        &self,
        dataset: &str,
        scope: ValidationScope,
        profile: &Profile,
        job: &Job,
    ) -> Result<Report> {
        if !profile.valid() {
            return Err(StoreError::Invalid("profile"));
        }
        self.reports(|db| scan::run(db, dataset, scope, profile, false, job))
    }
    pub fn recheck(&self, dataset: &str, run: &str, job: &Job) -> Result<Report> {
        self.reports(|db| {
            let previous = require_run(db, dataset, run)?;
            if previous.validator_version != VERSION || !previous.profile.valid() {
                return Err(StoreError::Invalid("profile"));
            }
            scan::run(db, dataset, previous.scope, &previous.profile, true, job)
        })
    }
}

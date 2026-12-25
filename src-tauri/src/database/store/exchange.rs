use super::{
    Job, Result, SqliteStore, StoreError,
    operations::recount,
    optional,
    pages::{check_selected, require},
    turns,
};
use crate::{
    core::Example,
    exporter::{atomic, write_line},
    importer::{self, Problem, Record},
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub id: String,
    pub name: String,
    pub exists: bool,
    pub records: i64,
    pub errors: i64,
    pub duplicates: i64,
    #[serde(skip)]
    pub digest: [u8; 32],
}
#[derive(Debug, Serialize)]
pub struct Issue {
    pub line: i64,
    pub code: String,
    pub message: String,
}
#[derive(Default, Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Policy {
    #[default]
    Skip,
    Replace,
    Generate,
}
#[derive(Debug, Default, Serialize)]
pub struct Imported {
    pub dataset: String,
    pub inserted: i64,
    pub skipped: i64,
    pub replaced: i64,
    pub generated: i64,
}
fn replace(db: &Connection, e: &Example) -> Result<()> {
    let mut stmt = db.prepare_cached(
        "UPDATE examples SET created_at=?3,updated_at=?4,tags=?5,meta=?6,extra=?7
         WHERE dataset_id=?1 AND id=?2",
    )?;
    stmt.execute(params![
        e.dataset_id,
        e.id,
        e.created_at.as_ref().map(|t| t.as_str()),
        e.updated_at.as_ref().map(|t| t.as_str()),
        optional(&e.tags)?,
        optional(&e.meta)?,
        super::encode(&e.extra)?
    ])?;
    db.prepare_cached("DELETE FROM turns WHERE dataset_id=?1 AND example_id=?2")?
        .execute([&e.dataset_id, &e.id])?;
    turns::insert(db, e)
}
fn contains(db: &Connection, dataset: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM datasets WHERE id=?1)",
        [dataset],
        |r| r.get(0),
    )?)
}
impl SqliteStore {
    pub fn analyze(&mut self, path: &Path, job: &Job) -> Result<Analysis> {
        // One disk-backed index for duplicate IDs and a pageable error log.
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS temp.issues;
            CREATE TEMP TABLE issues(line INTEGER PRIMARY KEY, offset INTEGER, code TEXT, message TEXT);
            CREATE TEMP TABLE seen(id TEXT PRIMARY KEY, first_line INTEGER) WITHOUT ROWID;",
        )?;
        let mut a = Analysis::default();
        a.digest = importer::scan(path, job, |line| {
            if line.number > 1 {
                a.records += 1
            }
            let problem = match line.content {
                Err(p) => p,
                Ok(Record::Header(d)) => {
                    a.exists = contains(&tx, &d.id)?;
                    a.id = d.id;
                    a.name = d.name;
                    return Ok(());
                }
                Ok(Record::Item(e)) => {
                    if e.dataset_id != a.id && !a.id.is_empty() {
                        Problem::new("dataset_id", "Пример принадлежит другому корпусу")
                    } else if tx
                        .prepare_cached("INSERT OR IGNORE INTO seen VALUES(?1,?2)")?
                        .execute(params![e.id, line.number])?
                        == 0
                    {
                        let first: i64 =
                            tx.query_row("SELECT first_line FROM seen WHERE id=?1", [e.id], |r| {
                                r.get(0)
                            })?;
                        Problem::new("duplicate_id", format!("Повтор ID из строки {first}"))
                    } else {
                        return Ok(());
                    }
                }
            };
            if problem.code == "duplicate_id" {
                a.duplicates += 1
            } else {
                a.errors += 1
            }
            tx.prepare_cached("INSERT INTO issues VALUES(?1,?2,?3,?4)")?
                .execute(params![
                    line.number,
                    line.offset,
                    problem.code,
                    problem.message
                ])?;
            Ok(())
        })?;
        tx.execute_batch("DROP TABLE temp.seen;")?;
        job.check()?;
        tx.commit()?;
        Ok(a)
    }

    pub fn issues(&self, offset: u32) -> Result<Vec<Issue>> {
        Ok(self
            .db
            .prepare("SELECT line,code,message FROM issues ORDER BY line LIMIT 20 OFFSET ?1")?
            .query_map([offset], |r| {
                Ok(Issue {
                    line: r.get(0)?,
                    code: r.get(1)?,
                    message: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn issue_line(&self, path: &Path, line: i64) -> Result<String> {
        let offset: i64 =
            self.db
                .query_row("SELECT offset FROM issues WHERE line=?1", [line], |r| {
                    r.get(0)
                })?;
        importer::line_preview(path, offset as u64)
    }

    /// The source header must match each input example before any remapping.
    /// No intermediate commit, including for a replacement in an existing dataset.
    pub fn import_jsonl(
        &mut self,
        path: &Path,
        expected: Option<[u8; 32]>,
        target: Option<&str>,
        policy: Policy,
        job: &Job,
    ) -> Result<Imported> {
        self.write(|db| {
            let mut result = Imported::default();
            let mut source = String::new();
            if let Some(id) = target {
                require(db, id)?;
            }
            let digest = importer::scan(path, job, |line| {
                let err = |p: Problem| StoreError::Line(line.number as u64, p.code.into());
                match line.content.map_err(err)? {
                    Record::Header(mut d) => {
                        source = d.id.clone();
                        if let Some(target) = target {
                            result.dataset = target.into();
                        } else {
                            if contains(db, &d.id)? {
                                d.id = Uuid::new_v4().to_string()
                            }
                            result.dataset = d.id.clone();
                            Self::insert_dataset(db, &d)?;
                        }
                    }
                    Record::Item(mut e) => {
                        if e.dataset_id != source {
                            return Err(StoreError::Line(line.number as u64, "dataset_id".into()));
                        }
                        e.dataset_id.clone_from(&result.dataset);
                        let exists: bool = db
                            .prepare_cached("SELECT EXISTS(SELECT 1 FROM examples WHERE dataset_id=?1 AND id=?2)")?
                            .query_row([&e.dataset_id, &e.id], |r| r.get(0))?;
                        if exists {
                            match policy {
                                Policy::Skip => {
                                    result.skipped += 1;
                                    return Ok(());
                                }
                                Policy::Replace => {
                                    replace(db, &e)?;
                                    result.replaced += 1;
                                    return Ok(());
                                }
                                Policy::Generate => {
                                    e.id = Uuid::new_v4().to_string();
                                    result.generated += 1;
                                }
                            }
                        }
                        Self::insert_record(db, &e)?;
                        result.inserted += 1;
                    }
                }
                Ok(())
            })?;
            if expected.is_some_and(|v| v != digest) {
                return Err(StoreError::Invalid("fileChanged"));
            }
            if target.is_none() {
                // Retain original timestamps and header extensions of a new corpus.
                db.execute("UPDATE datasets SET example_count=?2 WHERE id=?1", params![result.dataset, result.inserted])?;
            } else if result.inserted + result.replaced > 0 {
                recount(db, &result.dataset)?;
            }
            db.execute("DELETE FROM picked WHERE dataset=?1", [&result.dataset])?;
            job.check()?;
            Ok(result)
        })
    }

    pub fn export_jsonl(
        &self,
        dataset: &str,
        selection: bool,
        path: &Path,
        job: &Job,
    ) -> Result<i64> {
        if self
            .db
            .path()
            .is_some_and(|p| same_file(Path::new(p), path))
        {
            return Err(StoreError::Invalid("databasePath"));
        }
        atomic(path, job, |out| {
            let tx = self.db.unchecked_transaction()?;
            let mut d = Self::read_dataset(&tx, dataset)?;
            let total = if selection {
                check_selected(&tx, dataset)?
            } else {
                d.example_count.unwrap_or(0) as i64
            };
            d.example_count = Some(total as u64);
            write_line(out, d.to_json()?, 1)?;
            let mut done = 0;
            let sql = if selection {
                "SELECT id FROM picked WHERE dataset=?1 ORDER BY sequence"
            } else {
                "SELECT id FROM examples WHERE dataset_id=?1 ORDER BY sequence"
            };
            {
                let mut stmt = tx.prepare(sql)?;
                let mut rows = stmt.query([dataset])?;
                while let Some(row) = rows.next()? {
                    job.check()?;
                    let e = Self::read_example(&tx, dataset, &row.get::<_, String>(0)?)?;
                    write_line(out, e.to_json()?, done as u64 + 2)?;
                    done += 1;
                    job.tick(done, total)?;
                }
            }
            if done != total {
                return Err(StoreError::Corrupt("example_count".into()));
            }
            tx.commit()?;
            Ok(done)
        })
    }
}
pub(super) fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(),b.canonicalize()),(Ok(a),Ok(b)) if a==b)
}

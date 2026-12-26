use super::super::{duplicates::content, pages::check_selected};
use super::{Job, Report, Result, SqliteStore, StoreError, ValidationScope};
use crate::{
    core::{CoreError, Timestamp},
    validator::{self, Diagnostic, Facts, Findings, Profile, Statistics, VERSION},
};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::time::Instant;

fn plan(
    db: &Connection,
    dataset: &str,
    scope: &ValidationScope,
    incremental: bool,
) -> Result<usize> {
    db.execute_batch(
        "DROP TABLE IF EXISTS temp.validation_work;
        CREATE TEMP TABLE validation_work(seq INTEGER PRIMARY KEY,id TEXT UNIQUE,rev TEXT);",
    )?;
    let start = "INSERT INTO validation_work SELECT e.sequence,e.id,e.revision FROM examples e WHERE e.dataset_id=?1";
    let size = match scope {
        ValidationScope::Single { id } => {
            let n = db.execute(&format!("{start} AND e.id=?2"), [dataset, id])?;
            if n == 0 {
                return Err(StoreError::Conflict);
            }
            n
        }
        ValidationScope::All => db.execute(start, [dataset])?,
        ValidationScope::Selection => {
            // A recheck uses the original membership, even after restarting the app.
            let table = if incremental {
                "audit.records"
            } else {
                check_selected(db, dataset)?;
                "picked"
            };
            db.execute(
                &format!("{start} AND e.id IN (SELECT id FROM {table} WHERE dataset=?1)"),
                [dataset],
            )?
        }
    };
    if incremental {
        db.execute("DELETE FROM audit.records WHERE dataset=?1 AND NOT EXISTS
            (SELECT 1 FROM validation_work WHERE id=records.id AND rev=records.revision AND seq=records.seq)",[dataset])?;
        db.execute("DELETE FROM audit.findings WHERE dataset=?1 AND (code='SET001' OR id IS NULL OR NOT EXISTS
            (SELECT 1 FROM audit.records r WHERE r.dataset=?1 AND r.id=findings.id))",[dataset])?;
        db.execute("DELETE FROM validation_work WHERE id IN (SELECT id FROM audit.records WHERE dataset=?1)",[dataset])?;
    } else {
        db.execute("DELETE FROM audit.records WHERE dataset=?1", [dataset])?;
        db.execute("DELETE FROM audit.findings WHERE dataset=?1", [dataset])?;
    }
    Ok(size)
}

fn emit(db: &Connection, seq: i64, issues: Vec<Diagnostic>) -> Result<()> {
    if issues.is_empty() {
        return Ok(());
    }
    let mut stmt = db.prepare_cached(
        "INSERT INTO audit.findings(dataset,id,seq,code,category,level,payload)
        VALUES(?1,?2,?3,?4,?5,?6,?7)",
    )?;
    for d in issues {
        stmt.execute(params![
            d.dataset_id,
            d.example_id,
            seq,
            d.code,
            d.category,
            d.level.as_str(),
            serde_json::to_string(&d)?
        ])?;
    }
    Ok(())
}

// The digest is only a lookup key. Verify exact M3 content against one
// representative of each collision bucket before assigning membership.
fn bucket(db: &Connection, dataset: &str, digest: &[u8], key: &str) -> Result<i64> {
    let mut previous = -1;
    let mut stmt = db.prepare_cached(
        "SELECT id,collision FROM audit.records WHERE dataset=?1 AND digest=?2 AND collision>?3
         ORDER BY collision,seq LIMIT 1",
    )?;
    loop {
        let found: Option<(String, i64)> = stmt
            .query_row(params![dataset, digest, previous], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let Some((id, group)) = found else {
            return Ok(previous + 1);
        };
        if content(SqliteStore::read_example(db, dataset, &id)?)? == key {
            return Ok(group);
        }
        previous = group;
    }
}

fn broken(
    db: &Connection,
    dataset: &str,
    id: &str,
    error: CoreError,
    p: &Profile,
) -> Result<Findings> {
    let mut f = validator::invalid_record(dataset, Some(id), &error, p);
    for d in &mut f.issues {
        let (i, j) = validator::indices(&d.pointer);
        if let Some(i) = i {
            d.turn_id = db
                .query_row(
                    "SELECT id FROM turns WHERE dataset_id=?1 AND example_id=?2 AND position=?3",
                    params![dataset, id, i as i64],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(j) = j {
                d.block_id = db
                    .query_row(
                        "SELECT id FROM blocks WHERE dataset_id=?1 AND example_id=?2
                     AND turn_id=?3 AND position=?4",
                        params![dataset, id, d.turn_id, j as i64],
                        |r| r.get(0),
                    )
                    .optional()?;
            }
        }
    }
    Ok(f)
}
fn inspect(
    db: &Connection,
    dataset: &str,
    id: &str,
    p: &Profile,
) -> Result<(Findings, Option<[u8; 32]>, i64)> {
    match SqliteStore::read_example(db, dataset, id) {
        Ok(e) => {
            let findings = validator::validate_example(&e, dataset, p);
            let key = content(e)?;
            let hash: [u8; 32] = Sha256::digest(key.as_bytes()).into();
            let slot = bucket(db, dataset, &hash, &key)?;
            Ok((findings, Some(hash), slot))
        }
        Err(StoreError::Core(err)) => Ok((broken(db, dataset, id, err, p)?, None, 0)),
        Err(StoreError::Corrupt(_) | StoreError::Json(_)) => {
            let error = CoreError::missing("example", id);
            Ok((broken(db, dataset, id, error, p)?, None, 0))
        }
        Err(e) => Err(e),
    }
}
fn check_rows(db: &Connection, dataset: &str, p: &Profile, job: &Job, total: i64) -> Result<i64> {
    // Seek by sequence rather than walking increasing offsets. Only one
    // example at a time is materialized in a batch.
    const BATCH: i64 = 256;
    let mut stmt =
        db.prepare("SELECT seq,id,rev FROM validation_work WHERE seq>?1 ORDER BY seq LIMIT ?2")?;
    let mut last_seq = i64::MIN;
    let mut save = db.prepare(
        "INSERT INTO audit.records(dataset,id,seq,revision,facts,digest,collision)
        VALUES(?1,?2,?3,?4,?5,?6,?7)",
    )?;
    let mut n = 0;
    loop {
        job.check()?;
        let mut rows = stmt.query(params![last_seq, BATCH])?;
        let start = n;
        while let Some(row) = rows.next()? {
            job.check()?;
            let seq: i64 = row.get(0)?;
            last_seq = seq;
            let id: String = row.get(1)?;
            let rev: String = row.get(2)?;
            let (f, hash, slot) = inspect(db, dataset, &id, p)?;
            save.execute(params![
                dataset,
                id,
                seq,
                rev,
                serde_json::to_string(&f.facts)?,
                hash,
                slot
            ])?;
            emit(db, seq, f.issues)?;
            n += 1;
            job.tick(n, total)?;
        }
        if n - start < BATCH {
            break;
        }
    }
    Ok(n)
}

fn aggregate(
    db: &Connection,
    dataset: &str,
    p: &Profile,
    job: &Job,
    checked: i64,
    total: i64,
) -> Result<Statistics> {
    let mut stats = Statistics::default();
    let mut records = db.prepare("SELECT facts FROM audit.records WHERE dataset=?1")?;
    let mut rows = records.query([dataset])?;
    while let Some(r) = rows.next()? {
        let facts: Facts = serde_json::from_str(&r.get::<_, String>(0)?)?;
        stats.add(facts);
        job.tick(checked + stats.examples as i64, total)?;
    }
    // Regroup across the entire current scope so changes invalidate both
    // sides of a match, even if the other example did not change.
    let mut duplicates = db.prepare(
        "WITH groups AS (
       SELECT digest,collision,count(*) AS n,min(seq) AS first_seq FROM audit.records
       WHERE dataset=?1 AND digest IS NOT NULL GROUP BY digest,collision HAVING count(*)>1
     )
     SELECT r.id,r.seq,g.n,f.id FROM groups g JOIN audit.records r
       ON r.dataset=?1 AND r.digest=g.digest AND r.collision=g.collision
       JOIN audit.records f ON f.dataset=r.dataset AND f.digest=g.digest AND f.collision=g.collision AND f.seq=g.first_seq
       ORDER BY r.seq")?;
    let mut matches = duplicates.query([dataset])?;
    while let Some(row) = matches.next()? {
        job.check()?;
        let id: String = row.get(0)?;
        let first: String = row.get(3)?;
        stats.duplicate_groups += usize::from(id == first);
        stats.duplicate_examples += 1;
        emit(
            db,
            row.get(1)?,
            validator::duplicate(dataset, &id, &first, row.get::<_, i64>(2)? as usize, p),
        )?;
    }
    Ok(stats)
}

pub(super) fn run(
    db: &Connection,
    dataset: &str,
    scope: ValidationScope,
    p: &Profile,
    incremental: bool,
    job: &Job,
) -> Result<Report> {
    let start = Instant::now();
    let started_at = Timestamp::now().as_str().to_owned();
    job.check()?;
    let data = SqliteStore::read_dataset(db, dataset)?;
    let size = plan(db, dataset, &scope, incremental)?;
    let fresh: i64 = db.query_row("SELECT count(*) FROM validation_work", [], |r| r.get(0))?;
    let total = fresh + size as i64 + 1;
    job.report(0, total)?;
    let count = matches!(scope, ValidationScope::All).then_some(size as u64);
    emit(db, 0, validator::validate_dataset(&data, count, p))?;
    let checked = check_rows(db, dataset, p, job, total)?;
    let stats = aggregate(db, dataset, p, job, checked, total)?;
    let (errors, warnings, infos) = db.query_row(
        "SELECT count(*) FILTER(WHERE level='error'),count(*) FILTER(WHERE level='warning'),
        count(*) FILTER(WHERE level='info') FROM audit.findings WHERE dataset=?1",
        [dataset],
        |r| {
            Ok((
                r.get::<_, i64>(0)? as usize,
                r.get::<_, i64>(1)? as usize,
                r.get::<_, i64>(2)? as usize,
            ))
        },
    )?;
    let summary = Report {
        run_id: uuid::Uuid::new_v4().to_string(),
        validator_version: VERSION.into(),
        dataset_id: dataset.into(),
        name: data.name,
        dataset_updated: data.updated_at.map(|t| t.as_str().into()),
        started_at,
        finished_at: Timestamp::now().as_str().to_owned(),
        duration_ms: start.elapsed().as_millis() as u64,
        scope,
        profile: p.clone(),
        checked: checked as usize,
        reused: size - checked as usize,
        stats,
        errors,
        warnings,
        infos,
    };
    db.execute(
        "INSERT OR REPLACE INTO audit.reports VALUES(?1,?2)",
        params![dataset, serde_json::to_string(&summary)?],
    )?;
    db.execute_batch("DROP TABLE temp.validation_work")?;
    job.report(total, total)?;
    Ok(summary)
}

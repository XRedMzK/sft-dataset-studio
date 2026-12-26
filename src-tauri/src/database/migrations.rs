use rusqlite::{Connection, TransactionBehavior};

use super::StorageError;

const APP_ID: i32 = i32::from_be_bytes(*b"SFTS");
const MIGRATIONS: &[&str] = &[
    include_str!("001_app_meta.sql"),
    include_str!("002_data_core.sql"),
    include_str!("003_editor_revision.sql"),
    include_str!("004_advanced.sql"),
    include_str!("005_generation.sql"),
    include_str!("006_intelligence.sql"),
];

pub(super) fn prepare(db: &mut Connection) -> Result<u32, StorageError> {
    db.pragma_update(None, "foreign_keys", true)?;
    migrate(db, MIGRATIONS)
}

fn migrate(db: &mut Connection, steps: &[&str]) -> Result<u32, StorageError> {
    // Check the version under the same lock as the migration, even on first launch.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let start = usize::try_from(version).map_err(|_| StorageError::InvalidDatabase)?;
    if start > steps.len() {
        return Err(StorageError::NewerSchema);
    }

    let id: i32 = tx.pragma_query_value(None, "application_id", |row| row.get(0))?;
    if start == 0 {
        let occupied: bool =
            tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                r.get(0)
            })?;
        if id != 0 || occupied {
            return Err(StorageError::InvalidDatabase);
        }
        tx.pragma_update(None, "application_id", APP_ID)?;
    } else if id != APP_ID {
        return Err(StorageError::InvalidDatabase);
    }

    let target = u32::try_from(steps.len()).map_err(|_| StorageError::Unavailable)?;
    for sql in &steps[start..] {
        tx.execute_batch(sql)?;
    }
    if start < steps.len() {
        tx.pragma_update(None, "user_version", target)?;
    }
    let intact: String = tx.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
    if intact != "ok" {
        return Err(StorageError::InvalidDatabase);
    }
    tx.prepare("SELECT key, value FROM app_meta LIMIT 0")
        .map_err(|_| StorageError::InvalidDatabase)?;
    if target >= 2 {
        for statement in [
            "SELECT id, name, description, schema_version, created_at, updated_at, example_count, tags, meta, extra FROM datasets LIMIT 0",
            "SELECT sequence, dataset_id, id, schema_version, created_at, updated_at, tags, meta, extra FROM examples LIMIT 0",
            "SELECT dataset_id, example_id, id, position, scope, role, meta, extra FROM turns LIMIT 0",
            "SELECT dataset_id, example_id, turn_id, id, position, kind, version, data, meta, extra FROM blocks LIMIT 0",
        ] {
            tx.prepare(statement)
                .map_err(|_| StorageError::InvalidDatabase)?;
        }
    }
    if target >= 3 {
        tx.prepare("SELECT revision FROM examples LIMIT 0")
            .map_err(|_| StorageError::InvalidDatabase)?;
        let triggers:u32=tx.query_row("SELECT count(*) FROM sqlite_schema WHERE type='trigger'
            AND tbl_name='examples' AND name IN ('examples_revision_insert','examples_revision_update')",
            [], |r| r.get(0))?;
        if triggers != 2 {
            return Err(StorageError::InvalidDatabase);
        }
    }
    if target >= 4 {
        for sql in [
            "SELECT id, name, revision, body FROM templates LIMIT 0",
            "SELECT id, dataset, title, description, created, source, header, size FROM snapshots LIMIT 0",
            "SELECT version, pos, example, digest FROM snapshot_entries LIMIT 0",
            "SELECT digest, body FROM snapshot_objects LIMIT 0",
        ] {
            tx.prepare(sql).map_err(|_| StorageError::InvalidDatabase)?;
        }
        let guards: u32 = tx.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type='trigger'
             AND name IN ('freeze_header','freeze_entries','freeze_insert','freeze_objects',
                          'retain_version','retain_entry','release_objects')",
            [],
            |r| r.get(0),
        )?;
        if guards != 7 {
            return Err(StorageError::InvalidDatabase);
        }
    }
    if target >= 5 {
        for sql in [
            "SELECT id,config,slot,credential FROM ai_providers LIMIT 0",
            "SELECT id,version,template FROM ai_prompts LIMIT 0",
            "SELECT id,dataset,started,finished,status,config,total,examples,attempts FROM ai_runs LIMIT 0",
            "SELECT id,run,example,revision,state,error,attempts,duration_ms,generated_at,input,result,edited,edit_version FROM ai_items LIMIT 0",
        ] {
            tx.prepare(sql).map_err(|_| StorageError::InvalidDatabase)?;
        }
        let guards: u32 = tx.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type='trigger'
            AND tbl_name='ai_prompts' AND name IN ('freeze_prompt','retain_prompt')",
            [],
            |r| r.get(0),
        )?;
        if guards != 2 {
            return Err(StorageError::InvalidDatabase);
        }
    }
    if target >= 6 {
        for sql in [
            "SELECT id,dataset,snapshot,title,created,settings,summary FROM quality_runs LIMIT 0",
            "SELECT id,run,example,revision,category,task,complexity,length,thinking,multi,agent,calls,pending,errors,score,weak,repeated,preview,evidence FROM quality_rows LIMIT 0",
            "SELECT run,code,decision,updated FROM quality_decisions LIMIT 0",
            "SELECT id,run,created,task,provider,model,config,status,total FROM quality_reviews LIMIT 0",
            "SELECT review,example,created,digest,result,error FROM quality_results LIMIT 0",
            "SELECT run,a,b,method,field,similarity,review FROM quality_pairs LIMIT 0",
        ] {
            tx.prepare(sql).map_err(|_| StorageError::InvalidDatabase)?;
        }
    }
    tx.commit()?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_step_rolls_back_tables_file_id_and_version() {
        let mut db = Connection::open_in_memory().unwrap();
        let steps = [MIGRATIONS[0], "INSERT INTO missing_table VALUES(1)"];
        assert!(migrate(&mut db, &steps).is_err());
        for key in ["user_version", "application_id"] {
            let value: i32 = db.pragma_query_value(None, key, |r| r.get(0)).unwrap();
            assert_eq!(value, 0);
        }
        let count: u32 = db
            .query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(prepare(&mut db), Ok(MIGRATIONS.len() as u32));
    }

    #[test]
    fn upgrading_generation_database_preserves_m6_history() {
        let mut db = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut db, &MIGRATIONS[..5]), Ok(5));
        db.execute_batch("INSERT INTO datasets(id,schema_version,name,extra) VALUES('d',1,'fixture','{}');
            INSERT INTO ai_runs VALUES('r','d','time',NULL,'completed','{}',1,1,1);
            INSERT INTO ai_items(run,example,revision,state,result) VALUES('r','e','v','pending','{}');").unwrap();
        assert_eq!(prepare(&mut db), Ok(6));
        let state: String = db
            .query_row("SELECT state FROM ai_items WHERE run='r'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(state, "pending");
        let n: u32 = db
            .query_row("SELECT count(*) FROM quality_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn database_lock_is_retryable() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("locked.sqlite3");
        let mut first = Connection::open(&path).unwrap();
        let mut second = Connection::open(&path).unwrap();
        second.busy_timeout(std::time::Duration::ZERO).unwrap();
        let lock = first
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        assert_eq!(prepare(&mut second), Err(StorageError::Busy));
        lock.rollback().unwrap();
        assert_eq!(prepare(&mut second), Ok(MIGRATIONS.len() as u32));
    }
}

#![cfg(feature = "sqlite")]

use std::fs;

use rusqlite::Connection;
use sft_dataset_studio::database::{StorageError, check_storage};

#[test]
fn first_run_creates_metadata_and_reopening_preserves_it() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("Данные приложения").join("local");
    let info = check_storage(&dir).unwrap();
    assert_eq!(info.file_name, "studio.sqlite3");
    assert_eq!(info.sqlite_version, rusqlite::version());
    assert_eq!(info.schema_version, 6);

    let file = dir.join(info.file_name);
    let db = Connection::open(&file).unwrap();
    let version: u32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, info.schema_version);
    db.execute(
        "INSERT INTO app_meta (key, value) VALUES ('test', ?1)",
        ["проверка 📦"],
    )
    .unwrap();
    drop(db);

    assert_eq!(check_storage(&dir).unwrap(), info);
    let db = Connection::open(&file).unwrap();
    let value: String = db
        .query_row("SELECT value FROM app_meta WHERE key = 'test'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(value, "проверка 📦");
}

#[test]
fn a_newer_file_is_not_downgraded() {
    let temp = tempfile::tempdir().unwrap();
    let info = check_storage(temp.path()).unwrap();
    let path = temp.path().join(info.file_name);
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "user_version", info.schema_version + 1)
        .unwrap();
    drop(db);
    let before = fs::read(&path).unwrap();
    assert_eq!(check_storage(temp.path()), Err(StorageError::NewerSchema));
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn an_unrelated_sqlite_file_is_never_claimed() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("studio.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE unrelated (id INTEGER PRIMARY KEY);")
        .unwrap();
    drop(db);
    let before = fs::read(&path).unwrap();
    assert_eq!(
        check_storage(temp.path()),
        Err(StorageError::InvalidDatabase)
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn damaged_file_is_not_recreated() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("studio.sqlite3");
    let data = b"invalid sqlite header";
    fs::write(&path, data).unwrap();
    assert_eq!(
        check_storage(temp.path()),
        Err(StorageError::InvalidDatabase)
    );
    assert_eq!(fs::read(path).unwrap(), data);
}

#[test]
fn missing_table_is_not_silently_repaired() {
    let temp = tempfile::tempdir().unwrap();
    let info = check_storage(temp.path()).unwrap();
    let path = temp.path().join(info.file_name);
    Connection::open(&path)
        .unwrap()
        .execute("DROP TABLE app_meta", [])
        .unwrap();
    let before = fs::read(&path).unwrap();
    assert_eq!(
        check_storage(temp.path()),
        Err(StorageError::InvalidDatabase)
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

fn m0_file(dir: &std::path::Path) -> Connection {
    let db = Connection::open(dir.join("studio.sqlite3")).unwrap();
    db.execute_batch(include_str!("../src/database/001_app_meta.sql"))
        .unwrap();
    db.pragma_update(None, "application_id", i32::from_be_bytes(*b"SFTS"))
        .unwrap();
    db.pragma_update(None, "user_version", 1).unwrap();
    db.execute(
        "INSERT INTO app_meta (key, value) VALUES ('m0','сохранено')",
        [],
    )
    .unwrap();
    db
}

#[test]
fn upgrade_from_m0_preserves_metadata_and_only_runs_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = m0_file(dir.path());
    for _ in 0..2 {
        assert_eq!(check_storage(dir.path()).unwrap().schema_version, 6);
        let value: String = db
            .query_row("SELECT value FROM app_meta WHERE key='m0'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(value, "сохранено");
        let tables:i32=db.query_row("SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('datasets','examples','turns','blocks')",[],|r|r.get(0)).unwrap();
        assert_eq!(tables, 4);
        let id: i32 = db
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .unwrap();
        assert_eq!(id, i32::from_be_bytes(*b"SFTS"));
    }
}

#[test]
fn failing_second_migration_leaves_the_v1_file_usable() {
    let dir = tempfile::tempdir().unwrap();
    let db = m0_file(dir.path());
    db.execute_batch("CREATE TABLE blocks (unrelated TEXT); INSERT INTO blocks VALUES ('old')")
        .unwrap();
    assert!(check_storage(dir.path()).is_err());
    let version: i32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    let tables: i32 = db
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name IN ('datasets','examples','turns')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    let value: String = db
        .query_row("SELECT unrelated FROM blocks", [], |r| r.get(0))
        .unwrap();
    assert_eq!(value, "old");
    let value: String = db
        .query_row("SELECT value FROM app_meta WHERE key='m0'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(value, "сохранено");
}

#[test]
fn an_incomplete_current_schema_is_not_silently_recreated() {
    let dir = tempfile::tempdir().unwrap();
    let db = m0_file(dir.path());
    check_storage(dir.path()).unwrap();
    db.execute_batch("DROP TABLE blocks").unwrap();
    assert_eq!(
        check_storage(dir.path()),
        Err(StorageError::InvalidDatabase)
    );
    assert!(db.prepare("SELECT id FROM blocks").is_err());
}

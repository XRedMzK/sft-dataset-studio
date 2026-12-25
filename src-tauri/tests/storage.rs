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
    assert_eq!(info.schema_version, 1);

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

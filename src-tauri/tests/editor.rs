#![cfg(feature = "sqlite")]
use rusqlite::Connection;
use sft_dataset_studio::{
    core::{Block, Example, Role, Scope, Turn},
    database::{SqliteStore, StoreError, check_storage},
};

#[test]
fn first_example_and_later_examples_share_a_local_dataset() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SqliteStore::open(dir.path()).unwrap();
    assert!(store.editor_catalog().unwrap().is_empty());
    let first = store.create_draft(None, None).unwrap();
    let e = Example::from_json(&first.json).unwrap();
    assert!(e.turns.is_empty());
    assert!(!first.revision.is_empty());
    let second = store.create_draft(Some(&e.dataset_id), None).unwrap();
    let list = store.editor_catalog().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].id, e.id);
    assert_eq!(list[0].id, Example::from_json(&second.json).unwrap().id);
    assert_eq!(
        store.get_dataset(&e.dataset_id).unwrap().example_count,
        Some(2)
    );
    assert!(matches!(
        store.create_draft(Some("missing"), None),
        Err(StoreError::Conflict)
    ));
}

#[test]
fn simultaneous_edit_conflicts_and_a_copy_preserves_both_versions() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = SqliteStore::open(dir.path()).unwrap();
    let mut b = SqliteStore::open(dir.path()).unwrap();
    let original =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    let snapshot = a.create_draft(None, Some(original.clone())).unwrap();
    let mut winner = Example::from_json(&snapshot.json).unwrap();
    assert_eq!(winner.extra, original.extra);
    let stale = b.open_draft(&winner.dataset_id, &winner.id).unwrap();
    let mut loser = Example::from_json(&stale.json).unwrap();
    winner.set_text("reply", "[first]").unwrap();
    loser.set_text("reply", "[second]").unwrap();
    let stamp = a.save_draft(&winner, &snapshot.revision).unwrap();
    assert_ne!(stamp.revision, stale.revision);
    assert!(matches!(
        b.save_draft(&loser, &stale.revision),
        Err(StoreError::Conflict)
    ));
    let copy = b
        .create_draft(Some(&winner.dataset_id), Some(loser.clone()))
        .unwrap();
    let fork = Example::from_json(&copy.json).unwrap();
    assert_ne!(fork.id, winner.id);
    assert_eq!(fork.turns, loser.turns);
    assert_eq!(fork.extra, loser.extra);
    drop((a, b));
    let db = SqliteStore::open(dir.path()).unwrap();
    let saved = db.open_draft(&winner.dataset_id, &winner.id).unwrap();
    assert_eq!(saved.revision, stamp.revision);
    winner.updated_at = Some(stamp.updated_at);
    assert_eq!(Example::from_json(&saved.json).unwrap(), winner);
    assert!(saved.json.contains("9007199254740993"));
    assert!(!saved.json.contains("\"revision\""));
}

#[test]
fn m1_updates_deletion_and_reuse_of_an_id_invalidate_open_snapshots() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let first = db.create_draft(None, None).unwrap();
    let e = Example::from_json(&first.json).unwrap();
    db.update_example(&e).unwrap();
    assert!(matches!(
        db.save_draft(&e, &first.revision),
        Err(StoreError::Conflict)
    ));
    let current = db.open_draft(&e.dataset_id, &e.id).unwrap();
    db.delete_example(&e.dataset_id, &e.id).unwrap();
    assert!(matches!(
        db.save_draft(&e, &current.revision),
        Err(StoreError::Conflict)
    ));
    db.create_example(&e).unwrap();
    assert!(matches!(
        db.save_draft(&e, &current.revision),
        Err(StoreError::Conflict)
    ));
}

#[test]
fn late_write_failure_rolls_back_the_revision_and_retry_succeeds() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let first = db.create_draft(None, None).unwrap();
    let mut e = Example::from_json(&first.json).unwrap();
    let mut t = Turn::new(Scope::Main, Some(Role::User));
    t.blocks.push(Block::text("[test]"));
    e.insert_turn(0, t).unwrap();
    let sql = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON blocks BEGIN SELECT RAISE(ABORT,'stop'); END;",
    )
    .unwrap();
    assert!(db.save_draft(&e, &first.revision).is_err());
    let reopened = db.open_draft(&e.dataset_id, &e.id).unwrap();
    assert_eq!(reopened.revision, first.revision);
    assert_eq!(reopened.json, first.json);
    sql.execute_batch("DROP TRIGGER stop").unwrap();
    db.save_draft(&e, &first.revision).unwrap();
}

#[test]
fn migrate_a_populated_m1_file_without_rewriting_content() {
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    db.pragma_update(None, "application_id", i32::from_be_bytes(*b"SFTS"))
        .unwrap();
    db.execute_batch(include_str!("../src/database/001_app_meta.sql"))
        .unwrap();
    db.execute_batch(include_str!("../src/database/002_data_core.sql"))
        .unwrap();
    db.execute_batch("PRAGMA user_version=2;
      INSERT INTO datasets(id,schema_version,name,example_count,extra) VALUES('d',1,'test',1,'{}');
      INSERT INTO examples(dataset_id,id,schema_version,extra) VALUES('d','e',1,'{}');
      INSERT INTO turns(dataset_id,example_id,id,position,scope,extra) VALUES('d','e','t',0,'main','{}');
      INSERT INTO blocks(dataset_id,example_id,turn_id,id,position,kind,version,data,extra)
      VALUES('d','e','t','b',0,'org.ext','99','[9007199254740993]','{}');").unwrap();
    drop(db);
    assert_eq!(check_storage(dir.path()).unwrap().schema_version, 3);
    let mut store = SqliteStore::open(dir.path()).unwrap();
    let snapshot = store.open_draft("d", "e").unwrap();
    assert!(!snapshot.revision.is_empty());
    let e = Example::from_json(&snapshot.json).unwrap();
    store.save_draft(&e, &snapshot.revision).unwrap();
    assert!(
        store
            .open_draft("d", "e")
            .unwrap()
            .json
            .contains("[9007199254740993]")
    );
}

#[test]
fn a_missing_revision_trigger_fails_closed_even_after_opening() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SqliteStore::open(dir.path()).unwrap();
    let first = store.create_draft(None, None).unwrap();
    let mut e = Example::from_json(&first.json).unwrap();
    let conn = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    conn.execute_batch("DROP TRIGGER examples_revision_update")
        .unwrap();
    e.insert_turn(0, Turn::new(Scope::Main, None)).unwrap();
    assert!(matches!(
        store.save_draft(&e, &first.revision),
        Err(StoreError::Corrupt(_))
    ));
    assert!(
        store
            .get_example(&e.dataset_id, &e.id)
            .unwrap()
            .turns
            .is_empty()
    );
    assert!(check_storage(dir.path()).is_err());
}

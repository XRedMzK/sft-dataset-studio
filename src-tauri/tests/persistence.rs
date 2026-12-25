#![cfg(feature = "sqlite")]

use rusqlite::Connection;
use sft_dataset_studio::{
    core::*,
    database::{SqliteStore, StoreError},
};
use tempfile::{TempDir, tempdir};

fn open() -> (TempDir, SqliteStore, Dataset) {
    let dir = tempdir().unwrap();
    let mut store = SqliteStore::open(dir.path()).unwrap();
    let d = Dataset::from_json(include_str!("../../docs/schema/dataset.json")).unwrap();
    store.create_dataset(&d).unwrap();
    (dir, store, d)
}

fn fixture() -> Example {
    Example::from_json(include_str!("../../docs/schema/example.json")).unwrap()
}

fn inspect(dir: &TempDir) -> Connection {
    Connection::open(dir.path().join("studio.sqlite3")).unwrap()
}

fn row_counts(db: &Connection) -> [i64; 4] {
    ["datasets", "examples", "turns", "blocks"].map(|table| {
        db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    })
}

#[test]
fn dataset_crud_preserves_fields_and_protects_derived_count() {
    let (_dir, mut store, d) = open();
    assert_eq!(store.get_dataset(&d.id).unwrap(), d);
    let mut other = Dataset::new("Кириллица ' & 🙂");
    other.tags = Some(vec!["tag/一".into()]);
    other.meta = Some(Object::from([(
        "key".into(),
        Json::parse(r#"{"x": [false]}"#).unwrap(),
    )]));
    other.description = Some("abc\n123".into());
    store.create_dataset(&other).unwrap();
    assert_eq!(store.get_dataset(&other.id).unwrap(), other);
    let ids = store.dataset_ids(0, 10).unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(store.dataset_ids(1, 1).unwrap(), ids[1..]);
    let created = other.created_at.clone();
    other.rename("Переименован");
    other.example_count = Some(100);
    other.created_at = None;
    store.update_dataset(&other).unwrap();
    let updated = store.get_dataset(&other.id).unwrap();
    assert_eq!(updated.created_at, created);
    assert_eq!(updated.example_count, Some(0));
    assert_eq!(updated.name, other.name);
    assert_eq!(updated.meta, other.meta);
    store.delete_dataset(&other.id).unwrap();
    assert!(matches!(
        store.get_dataset(&other.id),
        Err(StoreError::Core(CoreError::NotFound { .. }))
    ));
    assert_eq!(store.get_dataset(&d.id).unwrap(), d);
}

#[test]
fn round_trip_after_reopen_keeps_history_summary_context_and_all_provenance() {
    let (dir, mut store, d) = open();
    let mut e = fixture();
    e.turns[2].blocks[0].meta = Some(Object::from([(
        "summary_metadata".into(),
        Json::parse("[true,null]").unwrap(),
    )]));
    let second =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    for example in [&e, &second] {
        store.create_example(example).unwrap();
    }
    drop(store);
    let store = SqliteStore::open(dir.path()).unwrap();
    assert_eq!(store.get_dataset(&d.id).unwrap().example_count, Some(2));
    for example in [&e, &second] {
        let restored = store.get_example(&d.id, &example.id).unwrap();
        assert_eq!(&restored, example);
        assert_eq!(restored.to_json().unwrap(), example.to_json().unwrap());
    }
    assert_eq!(row_counts(&inspect(&dir)), [1, 2, 13, 21]);
}

#[test]
fn future_block_and_unknown_metadata_survive_a_neighbor_edit() {
    let (dir, mut store, d) = open();
    let mut e = fixture();
    let raw = r#"{"id":"future","version":18446744073709551615,"kind":"text","data":{"n":3.4500000000000000000000000001e+700},"meta":{"extra":null},"additional":"🧭"}"#;
    let future = Block::from_json(raw).unwrap();
    e.insert_block("t2", 0, future.clone()).unwrap();
    store.create_example(&e).unwrap();
    let mut edited = store.get_example(&d.id, &e.id).unwrap();
    edited.set_text("b2", "[edit]").unwrap();
    edited.move_turn("t2", 0).unwrap();
    edited.move_block("b6", "t2", 1).unwrap();
    edited.remove_block("b10").unwrap();
    edited.tags = Some(vec!["checked".into()]);
    store.update_example(&edited).unwrap();
    drop(store);
    let store = SqliteStore::open(dir.path()).unwrap();
    let restored = store.get_example(&d.id, &e.id).unwrap();
    assert_eq!(restored.turns[0].blocks[0], future);
    assert_eq!(restored.turns, edited.turns);
    assert_eq!(restored.tags, edited.tags);
    assert_eq!(restored.extra, edited.extra);
    assert!(restored.updated_at.is_some());
    assert_eq!(store.get_dataset(&d.id).unwrap().example_count, Some(1));
}

#[test]
fn empty_drafts_and_example_order_survive_paging_and_updates() {
    let (_dir, mut store, d) = open();
    let mut first = d.new_example();
    let second = d.new_example();
    let third = d.new_example();
    for example in [&first, &second, &third] {
        store.create_example(example).unwrap();
    }
    assert_eq!(store.get_example(&d.id, &second.id).unwrap(), second);
    first
        .insert_turn(
            0,
            Turn::new(Scope::Main, Some(Role::Other("observer".into()))),
        )
        .unwrap();
    let created = first.created_at.clone();
    first.created_at = None;
    store.update_example(&first).unwrap();
    let read = store.get_example(&d.id, &first.id).unwrap();
    assert_eq!(read.created_at, created);
    assert_eq!(read.turns, first.turns);
    assert_eq!(
        store.example_ids(&d.id, 0, 2).unwrap(),
        [first.id, second.id.clone()]
    );
    assert_eq!(
        store.example_ids(&d.id, 2, 10).unwrap(),
        std::slice::from_ref(&third.id)
    );
    assert!(store.example_ids(&d.id, 0, 0).unwrap().is_empty());
    assert!(store.example_ids(&d.id, 4, 10).unwrap().is_empty());
    store.delete_example(&d.id, &second.id).unwrap();
    assert_eq!(store.example_ids(&d.id, 1, 10).unwrap(), [third.id]);
    assert_eq!(store.get_dataset(&d.id).unwrap().example_count, Some(2));
}

#[test]
fn ids_are_scoped_and_deletions_only_cascade_inside_their_parent() {
    let (dir, mut store, d) = open();
    let e = fixture();
    store.create_example(&e).unwrap();
    let d2 = Dataset::new("other");
    store.create_dataset(&d2).unwrap();
    let mut e2 = e.clone();
    e2.dataset_id = d2.id.clone();
    store.create_example(&e2).unwrap();
    let db = inspect(&dir);
    assert_eq!(row_counts(&db), [2, 2, 14, 24]);
    store.delete_example(&d.id, &e.id).unwrap();
    assert_eq!(row_counts(&db), [2, 1, 7, 12]);
    assert!(store.get_example(&d.id, &e.id).is_err());
    assert_eq!(store.get_dataset(&d.id).unwrap().example_count, Some(0));
    assert_eq!(store.get_example(&d2.id, &e.id).unwrap(), e2);
    store.delete_dataset(&d2.id).unwrap();
    assert_eq!(row_counts(&db), [1, 0, 0, 0]);
    assert!(
        !db.prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn duplicate_ids_missing_parents_and_missing_targets_do_not_change_storage() {
    let (dir, mut store, d) = open();
    let e = fixture();
    let missing = Dataset::new("missing");
    assert!(store.update_dataset(&missing).is_err());
    assert!(store.delete_dataset(&missing.id).is_err());
    assert!(store.create_example(&missing.new_example()).is_err());
    assert!(store.create_dataset(&d).is_err());
    assert!(store.update_example(&e).is_err());
    assert!(store.delete_example(&d.id, &e.id).is_err());
    assert_eq!(store.get_dataset(&d.id).unwrap(), d);
    store.create_example(&e).unwrap();
    let before = store.get_dataset(&d.id).unwrap();
    assert!(store.create_example(&e).is_err());
    assert_eq!(store.get_dataset(&d.id).unwrap(), before);
    assert_eq!(row_counts(&inspect(&dir)), [1, 1, 7, 12]);
}

#[test]
fn failure_mid_update_restores_old_turns_and_header_and_failure_mid_insert_restores_count() {
    let (dir, mut store, d) = open();
    let e = fixture();
    store.create_example(&e).unwrap();
    let before = store.get_dataset(&d.id).unwrap();
    let db = inspect(&dir);
    db.execute_batch(
        "CREATE TRIGGER fail_late BEFORE INSERT ON blocks
        WHEN NEW.id='b11' BEGIN SELECT RAISE(ABORT,'test failure'); END;",
    )
    .unwrap();
    let mut edited = e.clone();
    edited.set_text("b1", "[replacement]").unwrap();
    edited.tags = Some(vec!["new".into()]);
    assert!(matches!(
        store.update_example(&edited),
        Err(StoreError::Sql(_))
    ));
    assert_eq!(store.get_example(&d.id, &e.id).unwrap(), e);
    edited.id = "failed-insert".into();
    assert!(matches!(
        store.create_example(&edited),
        Err(StoreError::Sql(_))
    ));
    assert_eq!(store.get_dataset(&d.id).unwrap(), before);
    assert_eq!(row_counts(&db), [1, 1, 7, 12]);
    assert_eq!(store.example_ids(&d.id, 0, 10).unwrap(), [e.id]);
}

#[test]
fn invalid_headers_and_duplicate_ids_are_rejected_before_writing() {
    let (dir, mut store, d) = open();
    let mut invalid = Dataset::new("");
    invalid.example_count = Some(2);
    assert!(store.create_dataset(&invalid).is_err());
    let mut altered = d.clone();
    altered.schema_version = 2;
    assert!(matches!(
        store.update_dataset(&altered),
        Err(StoreError::Core(CoreError::UnsupportedVersion(2)))
    ));
    let mut e = fixture();
    e.turns[4].blocks[0].id = "b1".into();
    assert!(matches!(
        store.create_example(&e),
        Err(StoreError::Core(CoreError::DuplicateId { .. }))
    ));
    assert_eq!(store.get_dataset(&d.id).unwrap(), d);
    assert_eq!(row_counts(&inspect(&dir)), [1, 0, 0, 0]);
}

#[test]
fn corrupt_positions_fail_instead_of_silently_reordering_data() {
    let (dir, mut store, d) = open();
    let e = fixture();
    store.create_example(&e).unwrap();
    inspect(&dir)
        .execute("UPDATE blocks SET position=100 WHERE id='b1'", [])
        .unwrap();
    assert!(matches!(
        store.get_example(&d.id, &e.id),
        Err(StoreError::Corrupt(_))
    ));
}

#[test]
fn one_large_turn_has_no_fixed_block_limit_and_keeps_order() {
    let (_dir, mut store, d) = open();
    let mut e = d.new_example();
    let mut t = Turn::new(Scope::History, Some(Role::User));
    t.blocks = (0..4096).map(|i| Block::text(format!("行-{i}"))).collect();
    e.insert_turn(0, t).unwrap();
    let decoded = Example::from_json(&e.to_json().unwrap()).unwrap();
    store.create_example(&decoded).unwrap();
    assert_eq!(store.get_example(&d.id, &e.id).unwrap(), e);
}

#![cfg(feature = "sqlite")]
use sft_dataset_studio::{core::*, database::*, formats::*};
use std::fs;
use tempfile::{TempDir, tempdir};
fn setup() -> (TempDir, SqliteStore) {
    let temp = tempdir().unwrap();
    let mut db = SqliteStore::open(temp.path()).unwrap();
    let mut d = Dataset::new("source");
    d.id = "d".into();
    db.create_dataset(&d).unwrap();
    let mut e =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    e.id = "e".into();
    e.dataset_id = "d".into();
    db.create_example(&e).unwrap();
    (temp, db)
}
fn native() -> Profile {
    Profile::new(Kind::Native)
}
#[test]
fn import_external_array_preserves_precision_handles_escapes_and_extra_fields() {
    let (dir, mut db) = setup();
    let job = Job::default();
    let path = dir.path().join("input.json");
    fs::write(&path,"\u{feff} [\n{\"prompt\":\"🥣]}\",\"completion\":\"\\\"\",\"id\":\"p\",\"extra\":{\r\n\"x\":0.10000000000000000000001}},\n{\"prompt\":\"b\",\"completion\":\"c\"}\n]").unwrap();
    let plan = db
        .prepare_file(&path, None, &native(), Strategy::Strict, &job)
        .unwrap();
    assert_eq!(plan.preview().records, 2);
    assert_eq!(plan.preview().source, Kind::Prompt);
    let imported = plan.import_new(&mut db, false, &job).unwrap();
    assert_eq!(imported.inserted, 2);
    let e = db.get_example(&imported.dataset, "p").unwrap();
    assert!(e.to_json().unwrap().contains("0.10000000000000000000001"));
    assert!(project_message(&e).contains("🥣]}"));
}
fn project_message(e: &Example) -> String {
    Profile::new(Kind::Messages)
        .export(e, None, Strategy::Extended)
        .unwrap()
        .json
}
#[test]
fn database_file_native_roundtrip_recovers_every_record_and_header() {
    let (dir, db) = setup();
    let job = Job::default();
    let ext = dir.path().join("s.json");
    let native_path = dir.path().join("n.jsonl");
    let expected = dir.path().join("e.jsonl");
    db.export_jsonl("d", false, &expected, &job).unwrap();
    let p = db
        .prepare_conversion(
            "d",
            false,
            &Profile::new(Kind::Share),
            Strategy::Extended,
            &job,
        )
        .unwrap();
    p.publish(&db, &ext, true, false, &job).unwrap();
    let back = db
        .prepare_file(&ext, None, &native(), Strategy::Strict, &job)
        .unwrap();
    back.publish(&db, &native_path, false, false, &job).unwrap();
    assert_eq!(
        fs::read(&expected).unwrap(),
        fs::read(&native_path).unwrap()
    );
    let re = db
        .prepare_file(&native_path, None, &native(), Strategy::Strict, &job)
        .unwrap();
    let mut other = SqliteStore::open(&dir.path().join("other")).unwrap();
    re.import_new(&mut other, false, &job).unwrap();
    assert_eq!(
        db.get_example("d", "e").unwrap(),
        other.get_example("d", "e").unwrap()
    );
    assert_eq!(
        db.get_dataset("d").unwrap(),
        other.get_dataset("d").unwrap()
    )
}
#[test]
fn backend_blocks_loss_and_requires_consent_for_simplification() {
    let (dir, db) = setup();
    let job = Job::default();
    let old = db.get_example("d", "e").unwrap();
    let path = dir.path().join("old.jsonl");
    fs::write(&path, "old").unwrap();
    let p = Profile::new(Kind::Prompt);
    let blocked = db
        .prepare_conversion("d", false, &p, Strategy::Strict, &job)
        .unwrap();
    assert!(matches!(
        blocked.publish(&db, &path, false, true, &job),
        Err(StoreError::Invalid("incompatible"))
    ));
    let risk = db
        .prepare_conversion("d", false, &p, Strategy::Simplify, &job)
        .unwrap();
    assert!(risk.preview().report.risk > 0);
    assert!(matches!(
        risk.publish(&db, &path, false, false, &job),
        Err(StoreError::Invalid("confirmLoss"))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    risk.publish(&db, &path, false, true, &job).unwrap();
    assert_eq!(old, db.get_example("d", "e").unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 1)
}
#[test]
fn stale_preview_and_self_overwrite_are_rejected() {
    let (dir, mut db) = setup();
    let job = Job::default();
    let path = dir.path().join("input.jsonl");
    fs::write(&path, r#"{"messages":[]}"#).unwrap();
    let plan = db
        .prepare_file(&path, None, &native(), Strategy::Strict, &job)
        .unwrap();
    assert!(matches!(
        plan.publish(&db, &path, false, false, &job),
        Err(StoreError::Invalid("sameFile"))
    ));
    fs::write(&path, "[]").unwrap();
    assert!(matches!(
        plan.import_new(&mut db, false, &job),
        Err(StoreError::Invalid("fileChanged"))
    ));
    let plan = db
        .prepare_conversion("d", false, &native(), Strategy::Strict, &job)
        .unwrap();
    let mut e = db.get_example("d", "e").unwrap();
    e.tags = Some(vec!["changed".into()]);
    db.update_example(&e).unwrap();
    assert!(matches!(
        plan.publish(&db, &path, false, false, &job),
        Err(StoreError::Invalid("fileChanged"))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "[]");
    assert_eq!(db.destinations().unwrap().len(), 1)
}
#[test]
fn invalid_inputs_are_atomic_and_index_is_reusable() {
    let (dir, db) = setup();
    let path = dir.path().join("file");
    let job = Job::default();
    let a = r#"{"id":"a","messages":[]}"#;
    for s in [
        format!("[{a},{a}]"),
        format!("[{a},]"),
        format!("{a}{a}"),
        format!("[{a}"),
        format!("{a}\n{{}}"),
        format!("{a}\n{}", r#"{"text":"x"}"#),
        format!("{}{}", "{", "x".repeat(8 * 1024 * 1024)),
        r#"{"record":"dataset","schema_version":1,"id":"d","name":"x","example_count":1}"#.into(),
    ] {
        fs::write(&path, s).unwrap();
        assert!(
            db.prepare_file(&path, None, &native(), Strategy::Strict, &job)
                .is_err()
        );
    }
    fs::write(&path, a).unwrap();
    assert!(
        db.prepare_file(&path, None, &native(), Strategy::Strict, &job)
            .is_ok()
    );
    assert_eq!(db.destinations().unwrap().len(), 1)
}
#[test]
fn selected_only_and_cancelled_publish_keeps_previous_target() {
    let (dir, mut db) = setup();
    let job = Job::default();
    let path = dir.path().join("file");
    fs::write(&path, "old").unwrap();
    let mut e = db.get_example("d", "e").unwrap();
    e.id = "other".into();
    db.create_example(&e).unwrap();
    db.select("d", Some(&["e".into()]), None, true).unwrap();
    let plan = db
        .prepare_conversion("d", true, &native(), Strategy::Strict, &job)
        .unwrap();
    assert_eq!(plan.preview().records, 1);
    let switch = Job::default();
    let flag = switch.clone();
    let cancel = switch.with_report(move |p| {
        if p.total == 2 && p.done == 1 {
            flag.cancel()
        }
    });
    assert!(matches!(
        plan.publish(&db, &path, false, false, &cancel),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    plan.publish(&db, &path, false, false, &job).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 2);
    db.select("d", None, None, false).unwrap();
    assert!(plan.publish(&db, &path, false, false, &job).is_err());
}

#![cfg(feature = "sqlite")]
use sft_dataset_studio::{
    core::{Dataset, Example, Json},
    database::{Job, SqliteStore, StoreError},
};

fn store() -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = SqliteStore::open(dir.path()).unwrap();
    for id in ["x", "y"] {
        let mut d = Dataset::new(id);
        d.id = id.into();
        db.create_dataset(&d).unwrap();
    }
    (dir, db)
}
fn record(d: &str, id: &str) -> Example {
    let mut e =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    e.dataset_id = d.into();
    e.id = id.into();
    e.turns[0].id = format!("t-{id}");
    e.turns[0].blocks[0].id = format!("b-{id}");
    e.tags = Some(vec![id.into()]);
    e
}

#[test]
fn compare_entire_content_not_one_message_or_rounded_numbers() {
    let (_dir, mut db) = store();
    let job = Job::default();
    let inputs = [
        r#"{"x":[1,2],"n":9007199254740993}"#,
        r#"{"n":9007199254740993, "x":[1, 2]}"#,
        r#"{"n":9007199254740992, "x":[1,2]}"#,
        r#"{"n":9007199254740993, "x":[2,1]}"#,
    ];
    for (i, extra) in inputs.iter().enumerate() {
        let mut e = record("x", &i.to_string());
        e.extra
            .insert("source_extension".into(), Json::parse(extra).unwrap());
        db.create_example(&e).unwrap()
    }
    let mut different = record("x", "different");
    different
        .extra
        .insert("source_extension".into(), Json::parse(inputs[0]).unwrap());
    different.set_text("reply", "[other]").unwrap();
    db.create_example(&different).unwrap();
    let changed = Example::from_json(
        &record("x", "user")
            .to_json()
            .unwrap()
            .replace("[user]", "[other]"),
    )
    .unwrap();
    db.create_example(&changed).unwrap();
    assert_eq!(db.find_duplicates("x", None, &job).unwrap(), 1);
    let group = db.group(0, 0).unwrap();
    assert_eq!(group.count, 2);
    assert_eq!(
        group
            .items
            .iter()
            .map(|v| v.id.as_str())
            .collect::<Vec<_>>(),
        ["0", "1"]
    );
    assert_eq!(db.card("x").unwrap().count, 6);
    db.clear_scan().unwrap();
    assert!(db.keep_duplicate(group.key, "x", "0", &job).is_err());
    assert_eq!(db.card("x").unwrap().count, 6);
}
#[test]
fn cross_dataset_only_and_explicit_survivor_even_with_same_example_id() {
    let (_dir, mut db) = store();
    let job = Job::default();
    for (d, id) in [("x", "a"), ("x", "b"), ("y", "a")] {
        db.create_example(&record(d, id)).unwrap();
    }
    for id in ["c", "d"] {
        let mut e = record("x", id);
        e.turns.pop();
        db.create_example(&e).unwrap()
    }
    assert_eq!(db.find_duplicates("x", Some("y"), &job).unwrap(), 1);
    let group = db.group(0, 0).unwrap();
    assert_eq!(group.count, 3);
    assert!(db.keep_duplicate(group.key, "y", "missing", &job).is_err());
    let stop = Job::default();
    let cancelled = stop.clone().with_report(move |_| stop.cancel());
    assert!(matches!(
        db.keep_duplicate(group.key, "y", "a", &cancelled),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(db.card("x").unwrap().count, 4);
    assert_eq!(db.keep_duplicate(group.key, "y", "a", &job).unwrap(), 2);
    assert_eq!(db.example_ids("x", 0, 10).unwrap(), ["c", "d"]);
    assert_eq!(db.example_ids("y", 0, 10).unwrap(), ["a"]);
    assert!(db.get_example("y", "a").is_ok());
}
#[test]
fn large_groups_have_bounded_pages_and_refuse_stale_deletion() {
    let (_dir, mut db) = store();
    for i in 0..43 {
        db.create_example(&record("x", &i.to_string())).unwrap()
    }
    let job = Job::default();
    assert_eq!(db.find_duplicates("x", None, &job).unwrap(), 1);
    assert_eq!(db.group(0, 0).unwrap().items.len(), 20);
    let group = db.group(0, 40).unwrap();
    assert_eq!(group.items.len(), 3);
    let mut edited = db.get_example("x", "2").unwrap();
    edited.set_text("reply", "[edited]").unwrap();
    db.update_example(&edited).unwrap();
    assert!(matches!(
        db.keep_duplicate(group.key, "x", "1", &job),
        Err(StoreError::Conflict)
    ));
    assert_eq!(db.card("x").unwrap().count, 43);
}

#![cfg(feature = "sqlite")]
use rusqlite::Connection;
use sft_dataset_studio::{
    core::{Block, Dataset, Example, Json, Role, Scope, Turn},
    database::{Change, Details, Filter, Job, Sort, SqliteStore, StoreError},
};

fn setup() -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = SqliteStore::open(dir.path()).unwrap();
    for id in ["x", "y", "z"] {
        let mut d = Dataset::new(id);
        d.id = id.into();
        d.extra
            .insert("optional".into(), Json::parse("9007199254740993").unwrap());
        store.create_dataset(&d).unwrap();
    }
    (dir, store)
}
fn insert(db: &mut SqliteStore, id: &str, content: &str) {
    let mut e = db.get_dataset("x").unwrap().new_example();
    e.id = id.into();
    let mut t = Turn::new(Scope::Main, Some(Role::User));
    t.blocks.push(Block::text(content));
    e.turns.push(t);
    e.tags = Some(vec!["a".into()]);
    e.meta = Some(
        [(
            "origin".into(),
            Json::parse(r#"{"unknown":123456789012345678901}"#).unwrap(),
        )]
        .into(),
    );
    db.create_example(&e).unwrap();
}
fn pick(db: &mut SqliteStore, dataset: &str, ids: &[&str]) {
    let ids = ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        db.select(dataset, Some(&ids), None, true).unwrap(),
        ids.len() as i64
    );
}
fn run(db: &mut SqliteStore, dataset: &str, op: Change) {
    let n = db
        .select(dataset, None, Some(&Filter::default()), true)
        .unwrap();
    assert!(!db.preview_selection(dataset, &op, n).unwrap().is_empty());
    assert_eq!(
        db.apply_selection(dataset, &op, n, &Job::default())
            .unwrap(),
        n
    );
    assert_eq!(
        db.page(dataset, &Filter::default(), 0, 5).unwrap().selected,
        0
    );
}
fn cancel() -> Job {
    let j = Job::default();
    j.clone().with_report(move |_| j.cancel())
}

#[test]
fn catalog_details_and_independent_copy_with_cascades() {
    let (dir, mut db) = setup();
    let create = || Details {
        name: "Новый".into(),
        description: Some("🧩".into()),
        tags: Some(vec!["б".into()]),
        meta: Some(r#"{"n":0.1234567890123456789}"#.into()),
    };
    let new = db.set_details(None, create()).unwrap();
    assert_eq!(db.destinations().unwrap().len(), 4);
    assert_eq!(db.catalog(0, 2).unwrap().items[0].id, new);
    assert_eq!(db.catalog(3, 2).unwrap().items.len(), 1);
    db.set_details(Some("x"), create()).unwrap();
    let card = db.card("x").unwrap();
    assert_eq!(card.name, "Новый");
    assert_eq!(card.description.as_deref(), Some("🧩"));
    assert!(card.meta.unwrap().contains("0.1234567890123456789"));
    let mut bad = create();
    bad.meta = Some(r#"{"n":1,"n":1}"#.into());
    assert!(db.set_details(Some("x"), bad).is_err());
    insert(&mut db, "a", "[1]");
    insert(&mut db, "b", "[2]");
    assert!(db.duplicate_dataset("x", &cancel()).is_err());
    assert_eq!(db.catalog(0, 1).unwrap().total, 4);
    let copy = db.duplicate_dataset("x", &Job::default()).unwrap();
    assert_ne!(copy, "x");
    assert_eq!(
        db.get_dataset(&copy).unwrap().extra["optional"].as_str(),
        "9007199254740993"
    );
    let mut e = db.get_example("x", "b").unwrap();
    e.dataset_id = copy.clone();
    assert_eq!(db.get_example(&copy, "b").unwrap(), e);
    db.delete_dataset("x").unwrap();
    assert_eq!(db.card(&copy).unwrap().count, 2);
    let conn = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    for table in ["blocks", "turns", "examples"] {
        let n: i64 = conn
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE dataset_id='x'"),
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0)
    }
}

#[test]
fn search_filter_sort_and_remote_recent_id() {
    let (_dir, mut db) = setup();
    for i in 0..111 {
        insert(
            &mut db,
            &format!("e{i:03}"),
            if i % 2 == 0 {
                "Яблоко 🧩"
            } else {
                "[item]"
            },
        )
    }
    let mut filter = Filter {
        search: "ЯБЛОКО".into(),
        tag: "a".into(),
        meta: "ORIGIN".into(),
        sort: Sort::Last,
    };
    let result = db.page("x", &filter, 50, 50).unwrap();
    assert_eq!((result.total, result.items.len()), (56, 6));
    assert_eq!(result.items[0].id, "e010");
    filter.sort = Sort::Id;
    assert_eq!(db.page("x", &filter, 0, 1).unwrap().items[0].id, "e000");
    filter.tag = "absent".into();
    assert_eq!(db.page("x", &filter, 0, 1).unwrap().total, 0);
    let recent = db.recent(Some(("x", "e000"))).unwrap();
    assert_eq!(recent.len(), 51);
    assert_eq!(recent.last().unwrap().id, "e000");
    assert_eq!(db.editor_catalog().unwrap().len(), 50);
    assert_eq!(
        db.page("x", &Filter::default(), 0, 1000)
            .unwrap()
            .items
            .len(),
        100
    );
}
#[test]
fn selections_span_pages_and_can_match_a_filter() {
    let (_dir, mut db) = setup();
    for i in 0..112 {
        insert(
            &mut db,
            &i.to_string(),
            if i % 3 == 0 { "[hit]" } else { "[other]" },
        )
    }
    let filter = Filter {
        search: "[hit]".into(),
        ..Default::default()
    };
    assert_eq!(db.select("x", None, Some(&filter), true).unwrap(), 38);
    assert_eq!(
        db.select("x", Some(&["0".into()]), None, false).unwrap(),
        37
    );
    assert_eq!(
        db.page("x", &Filter::default(), 50, 50).unwrap().selected,
        37
    );
    assert!(
        db.select("x", Some(&["1".into(), "missing".into()]), None, true)
            .is_err()
    );
    assert_eq!(db.page("x", &filter, 0, 5).unwrap().selected, 37);
    assert_eq!(db.select("x", None, None, false).unwrap(), 0);
}
#[test]
fn copy_move_duplicate_and_remove_are_atomic() {
    let (_dir, mut db) = setup();
    insert(&mut db, "b", "[1]");
    insert(&mut db, "a", "[2]");
    run(&mut db, "x", Change::Copy { target: "y".into() });
    assert_eq!(db.card("x").unwrap().count, 2);
    assert_eq!(db.card("y").unwrap().count, 2);
    assert_eq!(db.example_ids("y", 0, 10).unwrap(), ["b", "a"]);
    run(&mut db, "y", Change::Move { target: "z".into() });
    assert_eq!(db.card("y").unwrap().count, 0);
    assert_eq!(
        db.get_example("z", "a").unwrap().turns,
        db.get_example("x", "a").unwrap().turns
    );
    assert_eq!(db.example_ids("z", 0, 10).unwrap(), ["b", "a"]);
    run(&mut db, "z", Change::Duplicate);
    assert_eq!(db.card("z").unwrap().count, 4);
    run(&mut db, "z", Change::Delete);
    assert_eq!(db.card("z").unwrap().count, 0);
}
#[test]
fn tag_metadata_updates_preserve_opaque_values_and_invalidate_drafts() {
    let (_dir, mut db) = setup();
    insert(&mut db, "a", "[1]");
    insert(&mut db, "b", "[2]");
    let original = db.open_draft("x", "b").unwrap();
    for _ in 0..2 {
        run(&mut db, "x", Change::AddTag { tag: "β".into() })
    }
    run(&mut db, "x", Change::RemoveTag { tag: "a".into() });
    run(
        &mut db,
        "x",
        Change::Metadata {
            patch: r#"{"n":1.2300000000000000000001,"erase":1}"#.into(),
            remove: vec![],
        },
    );
    run(
        &mut db,
        "x",
        Change::Metadata {
            patch: r#"{"flag":null}"#.into(),
            remove: vec!["erase".into()],
        },
    );
    for id in ["a", "b"] {
        let e = db.get_example("x", id).unwrap();
        assert_eq!(e.tags.unwrap(), ["β"]);
        let m = e.meta.unwrap();
        assert_eq!(m["origin"].as_str(), r#"{"unknown":123456789012345678901}"#);
        assert_eq!(m["n"].as_str(), "1.2300000000000000000001");
        assert!(!m.contains_key("erase"));
        assert_eq!(m["flag"].as_str(), "null");
    }
    assert!(matches!(
        db.save_draft(
            &Example::from_json(&original.json).unwrap(),
            &original.revision
        ),
        Err(StoreError::Conflict)
    ));
}
#[test]
fn cancellation_collision_and_stale_selection_restore_every_row() {
    let (dir, mut db) = setup();
    insert(&mut db, "a", "[a]");
    insert(&mut db, "b", "[b]");
    pick(&mut db, "x", &["a", "b"]);
    let op = Change::Move { target: "y".into() };
    assert!(matches!(
        db.apply_selection("x", &op, 2, &cancel()),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(db.card("x").unwrap().count, 2);
    assert_eq!(db.card("y").unwrap().count, 0);
    let mut b = db.get_example("x", "b").unwrap();
    b.dataset_id = "y".into();
    db.create_example(&b).unwrap();
    assert!(matches!(
        db.apply_selection("x", &op, 2, &Job::default()),
        Err(StoreError::Invalid("collision"))
    ));
    assert!(db.get_example("y", "a").is_err());
    let mut second = SqliteStore::open(dir.path()).unwrap();
    second
        .update_example(&second.get_example("x", "a").unwrap())
        .unwrap();
    assert!(matches!(
        db.apply_selection("x", &Change::Delete, 2, &Job::default()),
        Err(StoreError::Conflict)
    ));
    assert_eq!(db.card("x").unwrap().count, 2);
}
#[test]
fn statistics_count_roles_and_only_known_v1_blocks() {
    let (_dir, mut db) = setup();
    let mut e =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    e.dataset_id = "x".into();
    let mut unknown = Block::text("");
    unknown.content = sft_dataset_studio::core::Content::Opaque {
        kind: "thinking".into(),
        version: 2,
        data: Json::parse(r#"{"provenance":{"origin":"synthetic"}}"#).unwrap(),
    };
    e.turns[0].blocks.push(unknown);
    db.create_example(&e).unwrap();
    let s = db.statistics("x").unwrap();
    assert_eq!(
        (s.examples, s.turns, s.blocks, s.users, s.assistants),
        (1, 6, 10, 1, 3)
    );
    assert_eq!(
        (
            s.thinking,
            s.synthetic,
            s.calls,
            s.results,
            s.metadata,
            s.tagged
        ),
        (3, 1, 2, 2, 1, 1)
    );
}

#[test]
fn interruption_during_sql_cascade_rolls_back_and_releases_connection() {
    let (dir, mut store) = setup();
    for i in 0..160 {
        insert(&mut store, &i.to_string(), "[fixture]");
    }
    pick(&mut store, "x", &["3", "4"]);
    let job = Job::default();
    let result = store.interruptible(&job, |db| {
        // The cascades use one SQL statement. No per-record Rust checkpoints run here.
        job.cancel();
        db.delete_dataset("x")
    });
    assert!(matches!(result, Err(StoreError::Cancelled)));
    assert_eq!(
        store.page("x", &Filter::default(), 0, 50).unwrap().selected,
        2
    );
    assert_eq!(store.statistics("x").unwrap().blocks, 160);
    drop(store);
    let mut reopened = SqliteStore::open(dir.path()).unwrap();
    let page = reopened.page("x", &Filter::default(), 0, 50).unwrap();
    assert_eq!((page.total, page.selected), (160, 0));
    assert_eq!(reopened.get_example("x", "159").unwrap().turns.len(), 1);
    reopened.delete_dataset("x").unwrap();
}

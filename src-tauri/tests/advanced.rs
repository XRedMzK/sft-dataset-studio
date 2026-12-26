#![cfg(feature = "sqlite")]
use rusqlite::Connection;
use sft_dataset_studio::{core::*, database::*, tokenizer::*};
use tempfile::{TempDir, tempdir};
fn setup() -> (TempDir, SqliteStore) {
    let dir = tempdir().unwrap();
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let mut d = Dataset::new("One");
    d.id = "d".into();
    db.create_dataset(&d).unwrap();
    (dir, db)
}
fn fixture(id: &str) -> Example {
    let mut e =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    e.id = id.into();
    e.dataset_id = "d".into();
    e
}

#[test]
fn raw_byt5_is_exact_reversible_and_rejects_special_ids() {
    let t = &ByT5 as &dyn TokenizerAdapter;
    assert_eq!(t.tokenize("AЯ"), [68, 211, 178]);
    for s in ["", "\0", "🇷🇺", "<pad>\n🧩"] {
        let ids = t.tokenize(s);
        assert_eq!(ids.len(), t.count_tokens(s));
        assert_eq!(t.decode(&ids).unwrap(), s)
    }
    assert!(t.decode(&[2]).is_err());
    assert!(t.decode(&[259]).is_err());
    assert!(t.decode(&[211]).is_err());
}
#[test]
fn templates_are_editable_copies_persistent_and_immutable_builtins() {
    let (dir, mut db) = setup();
    let list = db.templates().unwrap();
    assert_eq!(list.len(), 7);
    for t in list {
        let body = db.template(&t.id).unwrap();
        let e = Example::from_json(&body.json).unwrap();
        assert!(e.blocks().count() >= 2);
        assert_eq!(sft_dataset_studio::validator::broken_links(&e), 0);
        assert!(db.delete_template(&t.id, "").is_err());
    }
    let id = db
        .save_template(None, "copy", &db.template("tool").unwrap().json)
        .unwrap();
    let rev = db.template(&id).unwrap().template.revision.unwrap();
    let f = fixture("one");
    db.save_template(Some((&id, &rev)), "edited", &f.to_json().unwrap())
        .unwrap();
    assert!(
        db.save_template(Some((&id, &rev)), "stale", &f.to_json().unwrap())
            .is_err()
    );
    drop(db);
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let t = db.template(&id).unwrap();
    assert_eq!(t.template.name, "edited");
    let first = db.from_template("d", &id).unwrap();
    let second = db.from_template("d", &id).unwrap();
    assert_ne!(first, second);
    let loaded = db.get_example("d", &first).unwrap();
    assert_eq!(loaded.turns, f.turns);
    assert_eq!(loaded.extra, f.extra);
    db.delete_template(&id, &t.template.revision.unwrap())
        .unwrap();
    assert_eq!(db.templates().unwrap().len(), 7);
    assert!(db.template(&id).is_err());
}
#[test]
fn upgrade_v3_preserves_foreign_keys_and_revision() {
    let temp = tempdir().unwrap();
    let conn = Connection::open(temp.path().join("studio.sqlite3")).unwrap();
    conn.pragma_update(None, "application_id", i32::from_be_bytes(*b"SFTS"))
        .unwrap();
    for sql in [
        include_str!("../src/database/001_app_meta.sql"),
        include_str!("../src/database/002_data_core.sql"),
        include_str!("../src/database/003_editor_revision.sql"),
    ] {
        conn.execute_batch(sql).unwrap()
    }
    conn.execute_batch("PRAGMA user_version=3; INSERT INTO datasets(id,schema_version,name,example_count,extra) VALUES('d',1,'x',1,'{}'); INSERT INTO examples(dataset_id,id,schema_version,extra) VALUES('d','e',1,'{}');").unwrap();
    let before: String = conn
        .query_row("SELECT revision FROM examples", [], |r| r.get(0))
        .unwrap();
    let db = SqliteStore::open(temp.path()).unwrap();
    assert_eq!(db.open_draft("d", "e").unwrap().revision, before);
    assert!(db.versions("d").unwrap().is_empty());
    assert_eq!(check_storage(temp.path()).unwrap().schema_version, 6);
}
#[test]
fn immutable_versions_share_objects_restore_order_metadata_and_keep_history() {
    let (dir, mut db) = setup();
    let job = Job::default();
    let conn = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    let objects = || {
        conn.query_row("SELECT count(*) FROM snapshot_objects", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let a = fixture("a");
    let b = fixture("b");
    db.create_example(&a).unwrap();
    db.create_example(&b).unwrap();
    let old = db.snapshot("d", "initial", "one", None, &job).unwrap();
    let fork = db.snapshot("d", "branch", "", Some(&old), &job).unwrap();
    assert_eq!(objects(), 2);
    assert_eq!(
        db.compare_versions("d", &old, &fork, 0, &job)
            .unwrap()
            .total,
        0
    );
    for sql in [
        "UPDATE snapshots SET title='overwrite'",
        "DELETE FROM snapshots",
        "DELETE FROM snapshot_entries",
        "UPDATE snapshot_objects SET body='{}'",
        "INSERT INTO snapshot_entries SELECT version,77,'new',digest FROM snapshot_entries LIMIT 1",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql}")
    }
    let mut d = db.get_dataset("d").unwrap();
    d.name = "two".into();
    d.meta = Some(Object::new());
    db.update_dataset(&d).unwrap();
    db.delete_example("d", "a").unwrap();
    let mut edit = b.clone();
    edit.set_text("request", "[edit]").unwrap();
    db.update_example(&edit).unwrap();
    db.create_example(&fixture("c")).unwrap();
    let newer = db.snapshot("d", "two", "", None, &job).unwrap();
    let diff = db.compare_versions("d", &old, &newer, 0, &job).unwrap();
    assert_eq!(
        (
            diff.added,
            diff.removed,
            diff.changed,
            diff.moved,
            diff.total
        ),
        (1, 1, 1, 1, 3)
    );
    assert_ne!(diff.before, diff.after);
    let rev = db.open_draft("d", "b").unwrap().revision;
    let restored = db.restore_version("d", &old, &job).unwrap();
    assert_eq!(objects(), 4);
    assert_eq!(db.get_dataset("d").unwrap().name, "One");
    assert_eq!(db.example_ids("d", 0, 10).unwrap(), ["a", "b"]);
    assert_eq!(db.get_example("d", "a").unwrap().turns, a.turns);
    assert_eq!(
        db.compare_versions("d", &restored, &old, 0, &job)
            .unwrap()
            .total,
        0
    );
    assert!(db.save_draft(&edit, &rev).is_err());
    drop(db);
    let mut db = SqliteStore::open(dir.path()).unwrap();
    assert_eq!(db.versions("d").unwrap().len(), 5);
    let current = db.versions("d").unwrap();
    assert_eq!(current[0].source.as_deref(), Some(old.as_str()));
    db.restore_version("d", &current[1].id, &job).unwrap();
    assert_eq!(db.get_dataset("d").unwrap().name, "two");
    assert_eq!(db.get_example("d", "b").unwrap().turns, edit.turns);
    db.delete_dataset("d").unwrap();
    assert_eq!(objects(), 0);
}
#[test]
fn cancellation_after_restore_starts_rolls_back_all_writes() {
    let (_dir, mut db) = setup();
    db.create_example(&fixture("one")).unwrap();
    let v = db.snapshot("d", "old", "", None, &Job::default()).unwrap();
    db.delete_example("d", "one").unwrap();
    db.create_example(&fixture("new")).unwrap();
    let before = db.open_draft("d", "new").unwrap();
    let cancel = Job::default();
    let restoring = std::sync::atomic::AtomicBool::new(false);
    let job = cancel.clone().with_report(move |p| {
        use std::sync::atomic::Ordering;
        if p.done == 0 {
            restoring.store(true, Ordering::Relaxed)
        } else if restoring.load(Ordering::Relaxed) {
            cancel.cancel()
        }
    });
    assert!(matches!(
        db.restore_version("d", &v, &job),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(db.open_draft("d", "new").unwrap().revision, before.revision);
    assert_eq!(db.versions("d").unwrap().len(), 1);
}
#[test]
fn statistics_are_exact_paged_and_do_not_mutate() {
    let (_dir, mut db) = setup();
    let job = Job::default();
    let zero = db.advanced_statistics("d", None, &job).unwrap();
    assert_eq!(zero.lengths.count, 0);
    let mut e = db.get_dataset("d").unwrap().new_example();
    for (i, s) in ["🧩", "aя", "abcde", "123456"].into_iter().enumerate() {
        let mut t = Turn::new(
            Scope::Main,
            Some(if i % 2 == 0 {
                Role::User
            } else {
                Role::Assistant
            }),
        );
        t.blocks.push(Block::text(s));
        e.turns.push(t);
    }
    db.create_example(&e).unwrap();
    let s = db.advanced_statistics("d", Some(&ByT5), &job).unwrap();
    assert_eq!(s.lengths.mean, 3.5);
    assert_eq!(s.lengths.median, 3.5);
    assert_eq!(s.lengths.max, 6);
    assert_eq!(s.tokens, Some(18));
    assert_eq!((s.mean_blocks, s.max_turns), (4.0, 4));
    let dist = db.distribution("roles", 0).unwrap();
    assert_eq!(dist.total, 2);
    assert_eq!(dist.items[0].lengths.as_ref().unwrap().median, 4.0);
    for (i, status) in ["approved", "rejected"].iter().enumerate() {
        let mut x = Example::from_json(
            &fixture(&format!("x{i}"))
                .to_json()
                .unwrap()
                .replace("pending", status),
        )
        .unwrap();
        if i == 1 {
            x.turns.pop();
        }
        db.create_example(&x).unwrap();
    }
    let rev = db.open_draft("d", &e.id).unwrap().revision;
    let s = db.advanced_statistics("d", None, &job).unwrap();
    assert_eq!(
        (s.thinking, s.synthetic, s.approved, s.rejected),
        (6, 2, 1, 1)
    );
    assert_eq!(
        (s.calls, s.results, s.broken_links, s.unique_tools),
        (4, 3, 1, 1)
    );
    assert_eq!(db.distribution("tools", 0).unwrap().items[0].count, 4);
    assert_eq!(db.distribution("channels", 0).unwrap().total, 3);
    assert_eq!(db.distribution("origins", 0).unwrap().total, 3);
    assert_eq!(s.tokens, None);
    assert_eq!(db.open_draft("d", &e.id).unwrap().revision, rev);
}
#[test]
fn key_rename_prevents_collisions_and_preserves_exact_values() {
    let (_dir, mut db) = setup();
    let mut x = fixture("one");
    x.meta = Some(serde_json::from_str(r#"{"x":90071992547409931234,"y":1}"#).unwrap());
    db.create_example(&x).unwrap();
    db.select("d", Some(&[x.id.clone()]), None, true).unwrap();
    let change = |to: &str| Change::RenameKey {
        from: "x".into(),
        to: to.into(),
    };
    assert!(db.preview_selection("d", &change("y"), 1).is_err());
    assert!(
        db.apply_selection("d", &change("y"), 1, &Job::default())
            .is_err()
    );
    db.apply_selection("d", &change("z"), 1, &Job::default())
        .unwrap();
    assert_eq!(
        db.get_example("d", "one").unwrap().meta.unwrap()["z"].as_str(),
        "90071992547409931234"
    );
}

#[test]
fn empty_corpus_and_missing_snapshot_guards() {
    use sft_dataset_studio::formats::{Kind, Profile, Strategy};
    let (dir, mut db) = setup();
    let job = Job::default();
    let stats = db.advanced_statistics("d", None, &job).unwrap();
    assert_eq!(stats.lengths.mean, 0.0);
    assert_eq!(stats.tokens, None);
    let plan = db
        .prepare_conversion(
            "d",
            false,
            &Profile::new(Kind::Messages),
            Strategy::Extended,
            &job,
        )
        .unwrap();
    assert!(plan.preview().report.blocked());
    let id = db.snapshot("d", "empty", "", None, &job).unwrap();
    db.create_example(&fixture("new")).unwrap();
    db.restore_version("d", &id, &job).unwrap();
    assert_eq!(db.get_dataset("d").unwrap().example_count, Some(0));
    assert_eq!(db.versions("d").unwrap().len(), 3);
    drop(db);
    let conn = Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    conn.execute_batch("DROP TRIGGER freeze_entries").unwrap();
    drop(conn);
    assert!(SqliteStore::open(dir.path()).is_err())
}

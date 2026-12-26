#![cfg(feature = "sqlite")]

use rusqlite::Connection;
use sft_dataset_studio::{
    core::{Dataset, Example},
    database::{
        IssueFilter, IssueSort, Job, Report, ReportFormat, SqliteStore, StoreError,
        ValidationScope::*,
    },
    validator::{Level, Preset, Profile, VERSION},
};
use std::fs;
use tempfile::{TempDir, tempdir};

fn fixture(n: usize) -> (TempDir, SqliteStore) {
    let dir = tempdir().unwrap();
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let mut data = Dataset::new("=demo, «🧩»");
    data.id = "d1".into();
    db.create_dataset(&data).unwrap();
    let mut e =
        Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    for i in 0..n {
        e.id = format!("case-{i}");
        db.create_example(&e).unwrap();
    }
    (dir, db)
}
fn run(db: &SqliteStore) -> Report {
    db.validate_scope("d1", All, &Profile::default(), &Job::default())
        .unwrap()
}
fn stop_after_one() -> Job {
    let signal = Job::default();
    signal.clone().with_report(move |p| {
        if p.done == 1 {
            signal.cancel()
        }
    })
}

#[test]
fn diagnostics_do_not_write_source_and_duplicates_match_m3() {
    let (dir, mut db) = fixture(2);
    let job = Job::default();
    assert_eq!(db.find_duplicates("d1", None, &job).unwrap(), 1);
    let path = dir.path().join("studio.sqlite3");
    let bytes = fs::read(&path).unwrap();
    let r = run(&db);
    assert_eq!(r.validator_version, VERSION);
    assert_eq!(
        (r.checked, r.reused, r.stats.examples, r.stats.turns),
        (2, 0, 2, 12)
    );
    assert_eq!(
        (r.stats.duplicate_groups, r.stats.duplicate_examples),
        (1, 2)
    );
    for origin in ["recorded", "manual", "synthetic"] {
        assert_eq!(r.stats.origins[origin], 2)
    }
    assert_eq!(r.stats.unapproved, 2);
    assert_eq!(r.stats.blocks["tool_call"], 4);
    assert_eq!(r.stats.roles["assistant"], 6);
    assert_eq!(r.stats.turn_counts["6–10"], 2);
    let filter = IssueFilter {
        category: "dataset".into(),
        search: "set001".into(),
        grouped: true,
        sort: IssueSort::Code,
        ..Default::default()
    };
    let issues = db.validation_issues("d1", &r.run_id, &filter, 0).unwrap();
    assert_eq!(issues.total, 2);
    assert_eq!(issues.items[1].issue.example_id.as_deref(), Some("case-1"));
    assert!(issues.items[1].revision.is_some());
    let same = db.recheck("d1", &r.run_id, &job).unwrap();
    assert_eq!((same.checked, same.reused), (0, 2));
    assert_eq!(same.stats, r.stats);
    assert!(db.validation_issues("d1", &r.run_id, &filter, 0).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn incremental_invalidates_both_sides_and_refreshes_membership() {
    let (_dir, mut db) = fixture(2);
    let job = Job::default();
    let r = run(&db);
    let mut e = db.get_example("d1", "case-0").unwrap();
    e.set_text("request", " ").unwrap();
    db.update_example(&e).unwrap();
    assert!(db.validation_state("d1").unwrap().stale);
    let next = db.recheck("d1", &r.run_id, &job).unwrap();
    assert_eq!((next.checked, next.reused), (1, 1));
    assert_eq!(next.stats.duplicate_groups, 0);
    assert_eq!(
        db.validation_issues(
            "d1",
            &next.run_id,
            &IssueFilter {
                search: "SET001".into(),
                ..Default::default()
            },
            0
        )
        .unwrap()
        .total,
        0
    );
    let clean = run(&db);
    assert_eq!(next.stats, clean.stats);
    assert_eq!(
        (next.errors, next.warnings, next.infos),
        (clean.errors, clean.warnings, clean.infos)
    );
    db.delete_example("d1", "case-0").unwrap();
    e.id = "new".into();
    db.create_example(&e).unwrap();
    let changed = db.recheck("d1", &clean.run_id, &job).unwrap();
    assert_eq!((changed.checked, changed.reused), (1, 1));
    assert!(!db.validation_state("d1").unwrap().stale);
}

#[test]
fn selection_is_a_snapshot_even_after_restart_and_single_is_isolated() {
    let (dir, mut db) = fixture(3);
    let p = Profile::preset(Preset::Agentic);
    let job = Job::default();
    assert!(db.validate_scope("d1", Selection, &p, &job).is_err());
    db.select("d1", Some(&["case-0".into(), "case-2".into()]), None, true)
        .unwrap();
    assert_eq!(db.validation_state("d1").unwrap().selected, 2);
    let r = db.validate_scope("d1", Selection, &p, &job).unwrap();
    assert_eq!(r.stats.duplicate_examples, 2);
    drop(db);
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let state = db.validation_state("d1").unwrap();
    assert_eq!(state.report.as_ref(), Some(&r));
    assert_eq!(state.selected, 0);
    db.delete_example("d1", "case-2").unwrap();
    let next = db.recheck("d1", &r.run_id, &job).unwrap();
    assert_eq!(
        (next.checked, next.reused, next.stats.duplicate_examples),
        (0, 1, 0)
    );
    let single = db
        .validate_scope(
            "d1",
            Single {
                id: "case-1".into(),
            },
            &p,
            &job,
        )
        .unwrap();
    assert_eq!(single.stats.examples, 1);
    let list = db
        .validation_issues("d1", &single.run_id, &IssueFilter::default(), 0)
        .unwrap();
    assert!(
        list.items
            .iter()
            .all(|i| i.issue.example_id.as_deref() == Some("case-1"))
    );
    assert!(
        db.validate_scope(
            "d1",
            Single {
                id: "absent".into()
            },
            &p,
            &job
        )
        .is_err()
    );
    assert_eq!(db.validation_state("d1").unwrap().report, Some(single));
}

#[test]
fn cancellation_rolls_back_report_and_keeps_old_export() {
    let (dir, mut db) = fixture(5);
    let r = run(&db);
    let job = stop_after_one();
    assert!(matches!(
        db.interruptible(&job, |s| s.validate_scope(
            "d1",
            All,
            &Profile::preset(Preset::Reasoning),
            &job
        )),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(db.validation_state("d1").unwrap().report, Some(r.clone()));
    let path = dir.path().join("old.json");
    fs::write(&path, "old").unwrap();
    let before = fs::read_dir(dir.path()).unwrap().count();
    assert!(matches!(
        db.export_validation(
            "d1",
            &r.run_id,
            ReportFormat::Json,
            &path,
            &stop_after_one()
        ),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), "old");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), before);
    assert_eq!(run(&db).stats, r.stats);
}

#[test]
fn full_json_csv_and_filtered_pages() {
    let (dir, db) = fixture(45);
    let r = run(&db);
    let j = Job::default();
    let n = (r.errors + r.warnings + r.infos) as i64;
    let filter = IssueFilter {
        level: "warning".into(),
        category: "dataset".into(),
        search: "SET001".into(),
        sort: IssueSort::Position,
        grouped: true,
    };
    let page = db.validation_issues("d1", &r.run_id, &filter, 40).unwrap();
    assert_eq!((page.total, page.items.len()), (45, 5));
    assert_eq!(page.items[4].issue.example_id.as_deref(), Some("case-44"));
    let json = dir.path().join("отчёт.json");
    let csv = dir.path().join("отчёт.csv");
    assert!(
        db.export_validation("d1", &r.run_id, ReportFormat::Csv, &json, &j)
            .is_err()
    );
    assert_eq!(
        db.export_validation("d1", &r.run_id, ReportFormat::Json, &json, &j)
            .unwrap(),
        n
    );
    assert_eq!(
        db.export_validation("d1", &r.run_id, ReportFormat::Csv, &csv, &j)
            .unwrap(),
        n
    );
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(json).unwrap()).unwrap();
    assert_eq!(doc["report"], serde_json::to_value(&r).unwrap());
    let issues = doc["issues"].as_array().unwrap();
    assert_eq!(issues.len(), n as usize);
    let mut parser = csv::Reader::from_path(csv).unwrap();
    let mut lines = parser.records().map(Result::unwrap);
    let header = lines.next().unwrap();
    assert_eq!(&header[0], "report");
    assert_eq!(&header[1], VERSION);
    assert_eq!(&header[6], "'=demo, «🧩»");
    assert_eq!(
        serde_json::from_str::<Profile>(&header[2]).unwrap(),
        r.profile
    );
    for d in issues {
        let row = lines.next().unwrap();
        assert_eq!(&row[0], "issue");
        assert_eq!(d["code"], &row[15]);
        assert_eq!(d["pointer"], &row[14]);
    }
    assert!(lines.next().is_none());
}

#[test]
fn empty_scope_and_custom_profile_without_findings_still_export_summary() {
    let (dir, db) = fixture(0);
    let r = run(&db);
    assert_eq!(r.stats.examples, 0);
    assert_eq!(r.errors + r.warnings + r.infos, 1);
    let mut custom = Profile::preset(Preset::Custom);
    custom.rules.insert("SET003".into(), Level::Off);
    let job = Job::default();
    let result = db.validate_scope("d1", All, &custom, &job).unwrap();
    let path = dir.path().join("empty.csv");
    assert_eq!(
        db.export_validation("d1", &result.run_id, ReportFormat::Csv, &path, &job)
            .unwrap(),
        0
    );
    assert_eq!(csv::Reader::from_path(path).unwrap().records().count(), 1);
    custom.rules.insert("UNKNOWN".into(), Level::Off);
    assert!(db.validate_scope("d1", All, &custom, &job).is_err());
    assert_eq!(db.validation_state("d1").unwrap().report, Some(result));
}

#[test]
fn broken_known_block_reports_address_and_does_not_abort_scan() {
    let (dir, db) = fixture(2);
    let path = dir.path().join("studio.sqlite3");
    Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE blocks SET data='{}' WHERE id='request' AND example_id='case-0'",
            [],
        )
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    let r = run(&db);
    assert_eq!(r.checked, 2);
    let list = db
        .validation_issues(
            "d1",
            &r.run_id,
            &IssueFilter {
                level: "error".into(),
                ..Default::default()
            },
            0,
        )
        .unwrap();
    let d = &list.items[0].issue;
    assert_eq!(d.example_id.as_deref(), Some("case-0"));
    assert_eq!(d.turn_id.as_deref(), Some("prompt"));
    assert_eq!(d.block_id.as_deref(), Some("request"));
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn unrelated_sidecar_is_never_reinitialized() {
    let (dir, db) = fixture(1);
    let path = dir.path().join("validation.sqlite3");
    Connection::open(&path)
        .unwrap()
        .execute("CREATE TABLE unrelated(n)", [])
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    assert!(matches!(
        db.validation_state("d1"),
        Err(StoreError::Invalid("reportStorage"))
    ));
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert!(db.get_example("d1", "case-0").is_ok());
}

#[test]
fn selection_conflict_requires_refresh_but_recheck_uses_new_revisions() {
    let (_dir, mut db) = fixture(2);
    let p = Profile::default();
    let job = Job::default();
    db.select("d1", Some(&["case-0".into()]), None, true)
        .unwrap();
    let r = db.validate_scope("d1", Selection, &p, &job).unwrap();
    let mut e = db.get_example("d1", "case-0").unwrap();
    e.set_text("request", "").unwrap();
    db.update_example(&e).unwrap();
    assert!(matches!(
        db.validate_scope("d1", Selection, &p, &job),
        Err(StoreError::Conflict)
    ));
    let next = db.recheck("d1", &r.run_id, &job).unwrap();
    assert_eq!((next.checked, next.reused, next.errors), (1, 0, 1));
}

#[test]
fn cached_issues_are_scoped_by_dataset_even_when_example_ids_match() {
    let (_dir, mut db) = fixture(2);
    let mut d = Dataset::new("other");
    d.id = "d2".into();
    db.create_dataset(&d).unwrap();
    let mut e = db.get_example("d1", "case-0").unwrap();
    e.dataset_id = d.id;
    db.create_example(&e).unwrap();
    let first = run(&db);
    let job = Job::default();
    let second = db
        .validate_scope("d2", All, &Profile::default(), &job)
        .unwrap();
    assert_eq!(second.stats.duplicate_groups, 0);
    assert_eq!(
        db.validation_state("d1").unwrap().report,
        Some(first.clone())
    );
    assert!(
        db.validation_issues("d2", &first.run_id, &IssueFilter::default(), 0)
            .is_err()
    );
    assert_eq!(
        db.recheck("d1", &first.run_id, &job).unwrap().stats,
        first.stats
    );
}

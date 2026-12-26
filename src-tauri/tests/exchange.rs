#![cfg(feature = "sqlite")]
use sft_dataset_studio::{
    core::{Content, Dataset, Example},
    database::{Job, Policy, SqliteStore, StoreError},
    importer::LINE_LIMIT,
};
use std::{fs, path::Path};
const HEADER: &str = r#"{"record":"dataset","schema_version":1,"id":"d","name":"東京","description":"🧩","tags":["б","a"],"created_at":"2026-12-24T11:00:00Z","updated_at":"2026-12-24T11:00:00Z","meta":{"new":1.23000000000001},"unknown":1234567890123456789123456789}"#;
const ITEM: &str = r#"{"record":"example","schema_version":1,"id":"one","dataset_id":"d","tags":["β","a"],"meta":{"n":1.2300000000000000001e+1200},"turns":[{"id":"t","scope":"history","role":"observer","blocks":[{"kind":"vendor.media","id":"b","version":18446744073709551615,"data":{"unknown":[null,"🧩 \n 東京",9007199254740993]},"ext":true},{"id":"b1","kind":"text","version":1,"data":{"text":"[тест]","extra":0.100000000000000000001}}],"extra":[3,2,1]}],"flag":"1"}"#;
fn db() -> (tempfile::TempDir, SqliteStore) {
    let d = tempfile::tempdir().unwrap();
    let db = SqliteStore::open(d.path()).unwrap();
    (d, db)
}
fn write(p: &Path, lines: &[&str]) {
    fs::write(p, lines.join("\r\n")).unwrap()
}
fn cancel_at_first_item() -> Job {
    let job = Job::default();
    job.clone().with_report(move |p| {
        if p.done > 0 {
            job.cancel()
        }
    })
}
#[test]
fn crlf_bom_no_final_lf_full_selected_and_reimport() {
    let (dir, mut store) = db();
    let job = Job::default();
    let input = dir.path().join("in.jsonl");
    let output = dir.path().join("out.jsonl");
    let other = ITEM.replace("one", "two");
    write(&input, &[&format!("\u{feff}{HEADER}"), ITEM, &other]);
    let a = store.analyze(&input, &job).unwrap();
    assert_eq!((a.records, a.errors, a.duplicates), (2, 0, 0));
    let r = store
        .import_jsonl(&input, Some(a.digest), None, Policy::default(), &job)
        .unwrap();
    assert_eq!((r.dataset.as_str(), r.inserted), ("d", 2));
    assert!(matches!(
        store.get_example("d", "one").unwrap().turns[0].blocks[0].content,
        Content::Opaque { .. }
    ));
    fs::write(&output, "old").unwrap();
    assert_eq!(store.export_jsonl("d", false, &output, &job).unwrap(), 2);
    let file = fs::read_to_string(&output).unwrap();
    assert!(file.ends_with('\n'));
    assert!(file.contains("1.2300000000000000001e+1200"));
    assert!(file.contains("0.100000000000000000001"));
    let rows: Vec<_> = file.lines().collect();
    assert_eq!(rows.len(), 3);
    let mut expected = Dataset::from_json(HEADER).unwrap();
    expected.example_count = Some(2);
    assert_eq!(Dataset::from_json(rows[0]).unwrap(), expected);
    assert_eq!(
        Example::from_json(rows[1]).unwrap(),
        Example::from_json(ITEM).unwrap()
    );
    assert_eq!(
        Example::from_json(rows[2]).unwrap(),
        Example::from_json(&other).unwrap()
    );
    let copy = store
        .import_jsonl(&output, None, None, Policy::Skip, &job)
        .unwrap();
    assert_ne!(copy.dataset, "d");
    let mut item = Example::from_json(ITEM).unwrap();
    item.dataset_id = copy.dataset.clone();
    assert_eq!(store.get_example(&copy.dataset, "one").unwrap(), item);
    store
        .select("d", Some(&["two".into(), "one".into()]), None, true)
        .unwrap();
    assert_eq!(store.export_jsonl("d", true, &output, &job).unwrap(), 2);
    assert_eq!(fs::read_to_string(&output).unwrap(), file);
    store.select("d", None, None, false).unwrap();
    store
        .select("d", Some(&["two".into()]), None, true)
        .unwrap();
    assert_eq!(store.export_jsonl("d", true, &output, &job).unwrap(), 1);
    let data = fs::read_to_string(output).unwrap();
    assert_eq!(
        Dataset::from_json(data.lines().next().unwrap())
            .unwrap()
            .example_count,
        Some(1)
    );
    assert_eq!(
        Example::from_json(data.lines().nth(1).unwrap()).unwrap().id,
        "two"
    );
}
#[test]
fn multiline_raw_fragment_is_one_physical_record() {
    let (dir, mut store) = db();
    store
        .create_dataset(&Dataset::from_json(HEADER).unwrap())
        .unwrap();
    let raw = ITEM.replace("[null", "[ \n   null");
    store
        .create_example(&Example::from_json(&raw).unwrap())
        .unwrap();
    let out = dir.path().join("native.jsonl");
    store
        .export_jsonl("d", false, &out, &Job::default())
        .unwrap();
    let result = fs::read_to_string(out).unwrap();
    assert_eq!(result.lines().count(), 2);
    assert!(result.contains(r#"🧩 \n 東京"#));
}
#[test]
fn issue_pages_include_exact_line_and_byte_address_after_overlong_input() {
    let (dir, mut store) = db();
    let input = dir.path().join("bad.jsonl");
    let mut data = [
        HEADER,
        ITEM,
        ITEM,
        "{",
        r#"{"record":"example","schema_version":2}"#,
        r#"{"record":"example","schema_version":1}"#,
        &ITEM.replace("\"d\"", "\"x\""),
        r#"{"id":1,"id":2}"#,
    ]
    .join("\n")
    .into_bytes();
    data.extend_from_slice(b"\n\xff\n");
    data.extend(std::iter::repeat_n(b' ', LINE_LIMIT + 100));
    data.extend_from_slice(b"\n{}\n");
    data.extend_from_slice(b"{}\n".repeat(21).as_slice());
    fs::write(&input, data).unwrap();
    let a = store.analyze(&input, &Job::default()).unwrap();
    assert_eq!((a.errors, a.duplicates), (29, 1));
    let issues = store.issues(0).unwrap();
    assert_eq!(issues.len(), 20);
    assert_eq!(issues[0].line, 3);
    for (i, code) in [
        "duplicate_id",
        "invalid_json",
        "schema_version",
        "missing_field",
        "dataset_id",
        "duplicate_key",
        "utf8",
        "line_limit",
        "missing_field",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(issues[i].code, *code, "index {i}");
    }
    assert_eq!(store.issues(20).unwrap().len(), 10);
    assert_eq!(store.issue_line(&input, 11).unwrap().trim(), "{}");
    assert!(store.issue_line(&input, 1).is_err());
    assert!(store.dataset_ids(0, 1).unwrap().is_empty());
}
#[test]
fn missing_or_incorrect_header_cannot_be_imported() {
    let (dir, mut store) = db();
    let input = dir.path().join("bad.jsonl");
    for header in [
        "",
        ITEM,
        "null",
        r#"{"record":"dataset","schema_version":17}"#,
    ] {
        write(&input, &[header]);
        assert!(store.analyze(&input, &Job::default()).unwrap().errors > 0);
        assert!(matches!(
            store.import_jsonl(&input, None, None, Policy::Skip, &Job::default()),
            Err(StoreError::Line(1, _))
        ));
        assert!(store.dataset_ids(0, 1).unwrap().is_empty());
    }
}
#[test]
fn repeated_ids_and_target_collisions_support_all_policies() {
    let (dir, mut store) = db();
    let file = dir.path().join("test.jsonl");
    let job = Job::default();
    let replacement = ITEM.replace("тест", "правка");
    write(&file, &[HEADER, ITEM, &replacement]);
    let a = store.analyze(&file, &job).unwrap();
    assert_eq!(a.duplicates, 1);
    let r = store
        .import_jsonl(&file, Some(a.digest), None, Policy::default(), &job)
        .unwrap();
    assert_eq!((r.inserted, r.skipped), (1, 1));
    assert_eq!(
        store.get_example("d", "one").unwrap(),
        Example::from_json(ITEM).unwrap()
    );
    let before = store.open_draft("d", "one").unwrap();
    let sequence = store.editor_catalog().unwrap()[0].sequence;
    write(&file, &[HEADER, &replacement]);
    let r = store
        .import_jsonl(&file, None, Some("d"), Policy::Replace, &job)
        .unwrap();
    assert_eq!(r.replaced, 1);
    assert_eq!(store.editor_catalog().unwrap()[0].sequence, sequence);
    assert_ne!(
        store.open_draft("d", "one").unwrap().revision,
        before.revision
    );
    assert_eq!(
        store.get_example("d", "one").unwrap(),
        Example::from_json(&replacement).unwrap()
    );
    let r = store
        .import_jsonl(&file, None, Some("d"), Policy::Generate, &job)
        .unwrap();
    assert_eq!((r.generated, r.inserted), (1, 1));
    assert_eq!(store.get_dataset("d").unwrap().example_count, Some(2));
    let target = Dataset::new("target");
    store.create_dataset(&target).unwrap();
    store
        .import_jsonl(&file, None, Some(&target.id), Policy::Skip, &job)
        .unwrap();
    assert_eq!(store.get_dataset(&target.id).unwrap().name, "target");
    assert_eq!(
        store.get_example(&target.id, "one").unwrap().dataset_id,
        target.id
    );
}
#[test]
fn rollback_after_replace_on_parse_mismatch_file_change_or_cancel() {
    let (dir, mut store) = db();
    let file = dir.path().join("test.jsonl");
    let job = Job::default();
    write(&file, &[HEADER, ITEM]);
    let a = store.analyze(&file, &job).unwrap();
    store
        .import_jsonl(&file, None, None, Policy::Skip, &job)
        .unwrap();
    let before = store.open_draft("d", "one").unwrap();
    let dataset = store.get_dataset("d").unwrap();
    for extra in [
        "{",
        &ITEM.replace("\"d\"", "\"x\""),
        &ITEM.replace("one", "two"),
    ] {
        write(&file, &[HEADER, &ITEM.replace("тест", "замена"), extra]);
        assert!(
            store
                .import_jsonl(&file, Some(a.digest), Some("d"), Policy::Replace, &job)
                .is_err()
        );
        let after = store.open_draft("d", "one").unwrap();
        assert_eq!(
            (after.json.as_str(), after.revision.as_str()),
            (before.json.as_str(), before.revision.as_str())
        );
        assert_eq!(store.get_dataset("d").unwrap(), dataset);
    }
    assert!(matches!(
        store.import_jsonl(
            &file,
            None,
            Some("d"),
            Policy::Replace,
            &cancel_at_first_item()
        ),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(
        store.open_draft("d", "one").unwrap().revision,
        before.revision
    );
}
#[test]
fn export_cancellation_and_failed_persist_leave_no_temporary_files() {
    let (dir, mut store) = db();
    let out = dir.path().join("old.jsonl");
    store
        .create_dataset(&Dataset::from_json(HEADER).unwrap())
        .unwrap();
    store
        .create_example(&Example::from_json(ITEM).unwrap())
        .unwrap();
    fs::write(&out, "original").unwrap();
    let destination = dir.path().join("folder");
    fs::create_dir(&destination).unwrap();
    let count = || fs::read_dir(dir.path()).unwrap().count();
    let expected = count();
    assert!(matches!(
        store.export_jsonl("d", false, &out, &cancel_at_first_item()),
        Err(StoreError::Cancelled)
    ));
    assert_eq!(fs::read_to_string(&out).unwrap(), "original");
    assert!(
        store
            .export_jsonl("d", false, &destination, &Job::default())
            .is_err()
    );
    assert!(
        store
            .export_jsonl(
                "d",
                false,
                &dir.path().join("studio.sqlite3"),
                &Job::default()
            )
            .is_err()
    );
    assert_eq!(count(), expected);
}

#[test]
fn empty_dataset_and_repeated_id_policies_round_trip_after_restart() {
    let (dir, mut store) = db();
    let input = dir.path().join("input.jsonl");
    let output = dir.path().join("output.jsonl");
    let job = Job::default();
    write(&input, &[HEADER]);
    let a = store.analyze(&input, &job).unwrap();
    assert_eq!((a.records, a.errors), (0, 0));
    store
        .import_jsonl(&input, Some(a.digest), None, Policy::Skip, &job)
        .unwrap();
    assert_eq!(store.export_jsonl("d", false, &output, &job).unwrap(), 0);
    assert_eq!(fs::read_to_string(&output).unwrap().lines().count(), 1);
    write(&input, &[HEADER, ITEM, &ITEM.replace("тест", "изменено")]);
    let a = store.analyze(&input, &job).unwrap();
    let r = store
        .import_jsonl(&input, Some(a.digest), Some("d"), Policy::Replace, &job)
        .unwrap();
    assert_eq!((r.inserted, r.replaced), (1, 1));
    let copy = store
        .import_jsonl(&input, Some(a.digest), None, Policy::Generate, &job)
        .unwrap();
    assert_eq!((copy.inserted, copy.generated), (2, 1));
    drop(store);
    let store = SqliteStore::open(dir.path()).unwrap();
    assert!(
        store
            .get_example("d", "one")
            .unwrap()
            .to_json()
            .unwrap()
            .contains("изменено")
    );
    let ids = store.example_ids(&copy.dataset, 0, 20).unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], "one");
    assert_ne!(ids[1], "one");
    let f = sft_dataset_studio::database::Filter {
        search: "0.100000000000000000001".into(),
        ..Default::default()
    };
    assert_eq!(store.page(&copy.dataset, &f, 0, 50).unwrap().total, 2);
}

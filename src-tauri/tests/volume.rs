#![cfg(feature = "sqlite")]
use sft_dataset_studio::database::{Filter, Job, Policy, SqliteStore, StoreError};
use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

fn memory(stage: &str, start: Instant) {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mem = status
        .lines()
        .filter(|s| s.starts_with("VmRSS:") || s.starts_with("VmHWM:"))
        .collect::<Vec<_>>();
    println!("{stage}: {:.3}s {mem:?}", start.elapsed().as_secs_f64());
}

fn volume(n: i64) {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.jsonl");
    let output = dir.path().join("output.jsonl");
    let again = dir.path().join("again.jsonl");
    let mut db = SqliteStore::open(dir.path()).unwrap();
    write_fixture(n, &input);
    println!("records={n} input={}", input.metadata().unwrap().len());
    let start = Instant::now();
    let job = Job::default();
    let a = db.analyze(&input, &job).unwrap();
    assert_eq!((a.records, a.duplicates, a.errors), (n, 0, 0));
    memory("analysis", start);
    let cancel = Job::default();
    let count = Arc::new(AtomicUsize::new(0));
    let signal = count.clone();
    let interrupted = cancel.clone().with_report(move |p| {
        if p.done > 0 && p.done < p.total {
            signal.fetch_add(1, Ordering::Relaxed);
            if p.done >= p.total / 3 {
                cancel.cancel()
            }
        }
    });
    let start = Instant::now();
    assert!(matches!(
        db.interruptible(&interrupted, |db| db.import_jsonl(
            &input,
            Some(a.digest),
            None,
            Policy::Skip,
            &interrupted
        )),
        Err(StoreError::Cancelled)
    ));
    assert!(count.load(Ordering::Relaxed) > 1);
    assert!(db.dataset_ids(0, 1).unwrap().is_empty());
    memory("cancel + rollback", start);
    let start = Instant::now();
    assert_eq!(
        db.import_jsonl(&input, Some(a.digest), None, Policy::Skip, &job)
            .unwrap()
            .inserted,
        n
    );
    memory("import", start);
    let start = Instant::now();
    let page = db
        .page("d", &Filter::default(), (n - 50) as u32, 50)
        .unwrap();
    assert_eq!(page.total, n);
    assert_eq!(page.items.len(), 50);
    assert_eq!(page.items[49].id, format!("e{}", n - 1));
    assert!(db.recent(Some(("d", "e0"))).unwrap().len() <= 51);
    memory("last page + recent", start);
    let start = Instant::now();
    let stats = db.statistics("d").unwrap();
    assert_eq!(
        (
            stats.examples,
            stats.turns,
            stats.blocks,
            stats.tagged,
            stats.metadata
        ),
        (n, n * 2, n * 2, n, n)
    );
    memory("statistics", start);
    let start = Instant::now();
    assert_eq!(db.export_jsonl("d", false, &output, &job).unwrap(), n);
    println!(
        "output={} db={}",
        output.metadata().unwrap().len(),
        dir.path().join("studio.sqlite3").metadata().unwrap().len()
    );
    memory("export", start);
    let start = Instant::now();
    let copy = tempfile::tempdir().unwrap();
    let mut second = SqliteStore::open(copy.path()).unwrap();
    assert_eq!(
        second
            .import_jsonl(&output, None, None, Policy::Skip, &job)
            .unwrap()
            .inserted,
        n
    );
    assert_eq!(second.export_jsonl("d", false, &again, &job).unwrap(), n);
    let mut left = BufReader::new(File::open(&output).unwrap());
    let mut right = BufReader::new(File::open(&again).unwrap());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for _ in 0..=n {
        a.clear();
        b.clear();
        assert!(left.read_until(b'\n', &mut a).unwrap() > 0);
        right.read_until(b'\n', &mut b).unwrap();
        assert_eq!(a, b);
    }
    assert!(left.fill_buf().unwrap().is_empty());
    assert!(right.fill_buf().unwrap().is_empty());
    memory("reimport + reexport + comparison", start);
    drop(second);
    let start = Instant::now();
    let filter = Filter {
        search: format!("тест {} 🧩", n - 1),
        ..Default::default()
    };
    let hits = db.page("d", &filter, 0, 50).unwrap();
    assert_eq!(hits.total, 1);
    assert_eq!(hits.items[0].id, format!("e{}", n - 1));
    memory("filtered search", start);
    let start = Instant::now();
    assert_eq!(
        db.select("d", None, Some(&Filter::default()), true)
            .unwrap(),
        n
    );
    assert_eq!(db.page("d", &Filter::default(), 0, 50).unwrap().selected, n);
    assert_eq!(db.select("d", None, None, false).unwrap(), 0);
    memory("select all + clear", start);
    let start = Instant::now();
    assert_eq!(db.find_duplicates("d", None, &job).unwrap(), 0);
    db.clear_scan().unwrap();
    memory("deduplication", start);
    #[cfg(target_os = "linux")]
    if n == 100_000 {
        let status = fs::read_to_string("/proc/self/status").unwrap();
        let peak = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert!(peak < 128 * 1024, "Peak resident memory {peak} KiB");
    }
}

#[test]
fn several_thousand_records() {
    volume(4096)
}

#[test]
#[ignore = "Run explicitly in release mode with --ignored --nocapture"]
fn hundred_thousand_records() {
    volume(100_000)
}

fn write_fixture(n: i64, input: &std::path::Path) {
    let mut out = BufWriter::new(File::create(input).unwrap());
    writeln!(out,r#"{{"record":"dataset","schema_version":1,"id":"d","name":"[load]","example_count":{n},"tags":["test"],"ext":1.23000000000000000003}}"#).unwrap();
    for i in 0..n {
        writeln!(out,r#"{{"record":"example","schema_version":1,"id":"e{i}","dataset_id":"d","turns":[{{"id":"t","role":"user","scope":"main","blocks":[{{"id":"u","kind":"text","version":1,"data":{{"text":"[тест {i} 🧩]"}}}}]}},{{"id":"s","role":"assistant","scope":"main","blocks":[{{"id":"a","kind":"text","version":1,"data":{{"text":"[fixture]","v":9007199254740993}}}}]}}],"meta":{{"index":{i}}},"tags":["volume"]}}"#).unwrap()
    }
    out.flush().unwrap();
    drop(out);
}

#[test]
#[ignore = "Run separately in release mode"]
fn validation_hundred_thousand_records() {
    use sft_dataset_studio::{
        database::{IssueFilter, ReportFormat, ValidationScope},
        validator::{Preset, Profile},
    };
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.jsonl");
    let mut db = SqliteStore::open(dir.path()).unwrap();
    let job = Job::default();
    let n = 100_000;
    write_fixture(n, &input);
    let start = Instant::now();
    db.import_jsonl(&input, None, None, Policy::Skip, &job)
        .unwrap();
    memory("import", start);
    let profile = Profile::preset(Preset::Reasoning);
    let cancel = Job::default();
    let stopped = cancel.clone().with_report(move |p| {
        if p.done >= 32768 {
            cancel.cancel()
        }
    });
    let start = Instant::now();
    assert!(matches!(
        db.interruptible(&stopped, |db| db.validate_scope(
            "d",
            ValidationScope::All,
            &profile,
            &stopped
        )),
        Err(StoreError::Cancelled)
    ));
    assert!(db.validation_state("d").unwrap().report.is_none());
    memory("cancel + rollback", start);
    let start = Instant::now();
    let report = db
        .interruptible(&job, |db| {
            db.validate_scope("d", ValidationScope::All, &profile, &job)
        })
        .unwrap();
    assert_eq!(
        (
            report.checked,
            report.reused,
            report.stats.turns,
            report.warnings,
            report.errors
        ),
        (100000, 0, 200000, 100000, 0)
    );
    assert_eq!(report.stats.blocks["text"], 200000);
    memory("validation + aggregation", start);
    println!(
        "source={} cache={}",
        dir.path().join("studio.sqlite3").metadata().unwrap().len(),
        dir.path()
            .join("validation.sqlite3")
            .metadata()
            .unwrap()
            .len()
    );
    let start = Instant::now();
    let page = db
        .validation_issues(
            "d",
            &report.run_id,
            &IssueFilter {
                grouped: true,
                ..Default::default()
            },
            99960,
        )
        .unwrap();
    assert_eq!(page.items.len(), 40);
    assert_eq!(page.items[39].issue.example_id.as_deref(), Some("e99999"));
    memory("last 40 issues", start);
    let start = Instant::now();
    let mut example = db.get_example("d", "e50000").unwrap();
    example.set_text("a", "").unwrap();
    db.update_example(&example).unwrap();
    let changed = db.recheck("d", &report.run_id, &job).unwrap();
    assert_eq!(
        (
            changed.checked,
            changed.reused,
            changed.errors,
            changed.warnings
        ),
        (1, 99999, 1, 100000)
    );
    memory("edit + incremental", start);
    for f in [ReportFormat::Json, ReportFormat::Csv] {
        let start = Instant::now();
        let file = dir.path().join(format!("report.{}", f.extension()));
        assert_eq!(
            db.export_validation("d", &changed.run_id, f, &file, &job)
                .unwrap(),
            100001
        );
        println!("{} bytes={}", f.extension(), file.metadata().unwrap().len());
        memory(f.extension(), start);
    }
    #[cfg(target_os = "linux")]
    {
        let status = fs::read_to_string("/proc/self/status").unwrap();
        let peak = status
            .lines()
            .find_map(|s| s.strip_prefix("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(peak < 128 * 1024, "validation peak RSS {peak} KiB");
    }
}

#[test]
#[ignore = "Run separately in release mode"]
fn advanced_hundred_thousand_records() {
    use sft_dataset_studio::{
        formats::{Kind, Profile, Strategy},
        tokenizer::ByT5,
    };
    let temp = tempfile::tempdir().unwrap();
    let path = |s: &str| temp.path().join(s);
    let mut db = SqliteStore::open(temp.path()).unwrap();
    let job = Job::default();
    let n = 100_000;
    write_fixture(n, &path("in"));
    let start = Instant::now();
    db.import_jsonl(&path("in"), None, None, Policy::Skip, &job)
        .unwrap();
    memory("import", start);
    let start = Instant::now();
    let out = Profile::new(Kind::Messages);
    let switch = Job::default();
    let stop = switch.clone();
    let cancel = switch.with_report(move |p| {
        if p.done >= 4096 {
            stop.cancel()
        }
    });
    assert!(matches!(
        db.prepare_conversion("d", false, &out, Strategy::Extended, &cancel),
        Err(StoreError::Cancelled)
    ));
    memory("cancel preview at 4096", start);
    let start = Instant::now();
    let plan = db
        .prepare_conversion("d", false, &out, Strategy::Extended, &job)
        .unwrap();
    assert_eq!(plan.preview().records, n);
    assert_eq!(plan.preview().report.risk, 0);
    memory("prepare messages extended", start);
    let start = Instant::now();
    plan.publish(&db, &path("hf"), false, false, &job).unwrap();
    drop(plan);
    memory("publish", start);
    let start = Instant::now();
    let plan = db
        .prepare_file(
            &path("hf"),
            None,
            &Profile::new(Kind::Native),
            Strategy::Strict,
            &job,
        )
        .unwrap();
    assert_eq!(plan.preview().records, n);
    memory("read messages to native", start);
    let start = Instant::now();
    let mut other = SqliteStore::open(&path("other")).unwrap();
    assert_eq!(
        plan.import_new(&mut other, false, &job).unwrap().inserted,
        n
    );
    drop(plan);
    memory("commit other library", start);
    let start = Instant::now();
    db.export_jsonl("d", false, &path("before"), &job).unwrap();
    other
        .export_jsonl("d", false, &path("after"), &job)
        .unwrap();
    let mut a = BufReader::new(File::open(path("before")).unwrap()).lines();
    let mut b = BufReader::new(File::open(path("after")).unwrap()).lines();
    for _ in 0..=n {
        assert_eq!(a.next().unwrap().unwrap(), b.next().unwrap().unwrap());
    }
    assert!(a.next().is_none() && b.next().is_none());
    println!(
        "native bytes {}, messages bytes {}",
        fs::metadata(path("before")).unwrap().len(),
        fs::metadata(path("hf")).unwrap().len()
    );
    memory("two exports + all records equal", start);
    let start = Instant::now();
    let stats = db.advanced_statistics("d", Some(&ByT5), &job).unwrap();
    assert_eq!(stats.examples, n);
    assert_eq!(stats.turns, 2 * n);
    assert_eq!(stats.blocks, 2 * n);
    println!("tokens {:?} lengths {:?}", stats.tokens, stats.lengths);
    memory("statistics + tokenizer", start);
    let start = Instant::now();
    let one = db.snapshot("d", "first", "", None, &job).unwrap();
    memory("first snapshot", start);
    let start = Instant::now();
    let two = db.snapshot("d", "second", "", None, &job).unwrap();
    assert_eq!(
        db.compare_versions("d", &one, &two, 0, &job).unwrap().total,
        0
    );
    let conn = rusqlite::Connection::open(path("studio.sqlite3")).unwrap();
    assert_eq!(
        conn.query_row("SELECT count(*) FROM snapshot_objects", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        n
    );
    memory("second snapshot + diff", start);
    #[cfg(target_os = "linux")]
    {
        let status = fs::read_to_string("/proc/self/status").unwrap();
        let peak = status
            .lines()
            .find_map(|s| s.strip_prefix("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert!(peak < 128 * 1024, "Peak resident memory {peak} KiB");
    }
}

#[test]
#[ignore = "Generation queue only, no HTTP. Run separately in release mode"]
fn generation_hundred_thousand_records() {
    use serde_json::{Value, json};
    use sft_dataset_studio::database::GenerationSession;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.jsonl");
    let mut db = SqliteStore::open(dir.path()).unwrap();
    write_fixture(100_000, &input);
    let job = Job::default();
    db.import_jsonl(&input, None, None, Policy::Skip, &job)
        .unwrap();
    let mut session = GenerationSession::ephemeral();
    let mut execute = |value: Value, job: &Job| {
        session
            .execute(&mut db, serde_json::from_value(value).unwrap(), job)
            .unwrap()
    };
    let p = execute(
        json!({"op":"provider","config":{
        "id":"","name":"fixture","api":"ollama","endpoint":"http://127.0.0.1:1","model_id":"fixture",
        "max_tokens":16,"temperature":0.3,"top_p":1,"timeout_ms":100,"extra":{}
    },"clear":false}),
        &job,
    );
    let now = Instant::now();
    let preview = execute(
        json!({"op":"preview","spec":{
            "dataset":"d","provider":p["config"]["id"],"template":"thinking","version":1,
            "selection":{"kind":"all"},"candidates":2,
            "include":{"history":false,"context":false,"summary":false,"system":false},
            "limits":{"batch":20,"parallel":2,"rpm":30,"retries":0,"stop_on_error":false,
                "max_requests":100,"budget_micros":0,"per_request_micros":0}
        }}),
        &job,
    );
    assert_eq!(preview["examples"], 100_000);
    assert_eq!(preview["total"], 200_000);
    assert_eq!(preview["example"], "e0");
    memory("generation preview", now);
    let now = Instant::now();
    let last = execute(
        json!({"op":"inspect","token":preview["token"],"index":99999}),
        &job,
    );
    assert_eq!(last["example"], "e99999");
    assert!(last["body"].to_string().contains("[тест 99999 🧩]"));
    memory("generation last request", now);
    let stop = Job::default();
    let cancel = stop.clone();
    let stop = stop.with_report(move |p| {
        assert_eq!(p.done, 0);
        assert_eq!(p.total, 200_000);
        cancel.cancel();
    });
    let now = Instant::now();
    let r = execute(
        json!({"op":"start","token":preview["token"],"confirmed":true}),
        &stop,
    );
    assert_eq!(r["attempts"], 0);
    assert_eq!(r["queued"], 200_000);
    assert_eq!(r["status"], "cancelled");
    memory("generation enqueue + cancel", now);
    let now = Instant::now();
    let page = execute(json!({"op":"items","run":r["id"],"offset":199_980}), &job);
    assert_eq!(page["items"].as_array().unwrap().len(), 20);
    assert_eq!(page["items"][19]["example"], "e99999");
    memory("generation last page", now);
}

#[test]
#[ignore = "M7 local analytics and similarity, no HTTP"]
fn intelligence_hundred_thousand_records() {
    use serde_json::{Value, json};
    use sft_dataset_studio::database::GenerationSession;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("data.jsonl");
    let mut db = SqliteStore::open(dir.path()).unwrap();
    write_fixture(100_000, &file);
    db.import_jsonl(&file, None, None, Policy::Skip, &Job::default())
        .unwrap();
    let mut session = GenerationSession::ephemeral();
    let mut cmd = |action: Value, job: &Job| {
        session.intelligence(&mut db, serde_json::from_value(action).unwrap(), job)
    };
    let scan = json!({"op":"scan","dataset":"d","settings":{"targets":{"thinking":40}}});
    let job = Job::default();
    let cancel = Job::default();
    let flag = cancel.clone();
    let cancel = cancel.with_report(move |p| {
        if p.done >= 4096 {
            flag.cancel()
        }
    });
    let start = Instant::now();
    assert!(matches!(
        cmd(scan.clone(), &cancel),
        Err(StoreError::Cancelled)
    ));
    memory("M7 cancel", start);
    let start = Instant::now();
    let r = cmd(scan, &job).unwrap();
    memory("M7 full analysis", start);
    let c = &r["summary"]["counts"];
    println!("M7 counts {c}");
    assert_eq!(c["examples"], 100_000);
    assert_eq!(c["turns"], 200_000);
    assert_eq!(c["repeated"], 100_000);
    assert_eq!(c["exact"], 0);
    let start = Instant::now();
    let page = cmd(
        json!({"op":"rows","run":r["id"],"filter":{"key":"repeated"},"offset":99990}),
        &job,
    )
    .unwrap();
    assert_eq!(page["items"].as_array().unwrap().len(), 10);
    memory("M7 filter + last page", start);
    let start = Instant::now();
    let pairs = cmd(
        json!({"op":"pairs","run":r["id"],"method":"normalized","field":"answer","offset":99990}),
        &job,
    )
    .unwrap();
    assert_eq!(pairs["total"], 99999);
    memory("M7 last pairs", start);
    assert_eq!(
        cmd(json!({"op":"history","dataset":"d","offset":0}), &job).unwrap()["total"],
        1
    );
    println!(
        "M7 db bytes {}",
        fs::metadata(dir.path().join("studio.sqlite3"))
            .unwrap()
            .len()
    );
}

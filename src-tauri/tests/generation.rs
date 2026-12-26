#![cfg(feature = "sqlite")]
#[path = "generation/mock.rs"]
mod mock;
use mock::Mock;
use serde_json::{Value, json};
use sft_dataset_studio::{
    core::*,
    database::{GenerationSession, Job, SqliteStore, StoreError},
};
use std::{
    fs,
    time::{Duration, Instant},
};
use tempfile::{TempDir, tempdir};
struct Studio {
    db: SqliteStore,
    dir: TempDir,
    session: GenerationSession,
    provider: Value,
}
fn example(id: &str) -> Example {
    let mut e = Dataset::new("fixture").new_example();
    e.id = id.to_string();
    e.dataset_id = "d".into();
    e.tags = Some(vec![format!("tag-{id}")]);
    for (scope, role, text) in [
        (Scope::History, Role::User, "[history]"),
        (Scope::Main, Role::System, "[system]"),
        (Scope::Main, Role::User, "[user] {{system}}"),
        (Scope::Main, Role::Assistant, "[answer]"),
    ] {
        let mut t = Turn::new(scope, Some(role.clone()));
        if role == Role::System {
            t.blocks
                .push(Block::new(Content::Context(Text::new("[context]"))));
            t.blocks
                .push(Block::new(Content::Summary(Text::new("[summary]"))));
        }
        if role == Role::Assistant {
            t.blocks.push(Block::new(Content::Thinking(Thinking::new(
                "[recorded]",
                Some(Provenance::Recorded {
                    extra: Object::new(),
                }),
            ))));
            t.blocks.push(Block::new(Content::Thinking(Thinking::new(
                "[manual]",
                Some(Provenance::Manual {
                    extra: Object::new(),
                }),
            ))));
        }
        t.blocks.push(Block::text(text));
        e.turns.push(t)
    }
    e
}
impl Studio {
    fn new(server: &Mock, n: usize) -> Self {
        let dir = tempdir().unwrap();
        let mut db = SqliteStore::open(dir.path()).unwrap();
        let mut dataset = Dataset::new("fixture");
        dataset.id = "d".into();
        db.create_dataset(&dataset).unwrap();
        for i in 0..n {
            db.create_example(&example(&i.to_string())).unwrap()
        }
        let mut s = Self {
            db,
            dir,
            session: GenerationSession::ephemeral(),
            provider: Value::Null,
        };
        s.save(json!({"id":"","name":"Fixture","api":"openai","endpoint":server.url,"model_id":"mock","max_tokens":123,"temperature":0.3,"top_p":0.95,"timeout_ms":3000,"extra":{"seed":42}}),None);
        s
    }
    fn save(&mut self, config: Value, key: Option<&str>) {
        self.provider =
            self.cmd(json!({"op":"provider","config":config,"key":key,"clear":false}))["config"]
                .clone()
    }
    fn try_cmd(&mut self, cmd: Value) -> std::result::Result<Value, StoreError> {
        self.session.execute(
            &mut self.db,
            serde_json::from_value(cmd).unwrap(),
            &Job::default(),
        )
    }
    fn cmd(&mut self, cmd: Value) -> Value {
        self.try_cmd(cmd).unwrap()
    }
    fn spec(&self, task: &str) -> Value {
        json!({"dataset":"d","provider":self.provider["id"],"template":task,"version":1,"selection":{"kind":"single","id":"0"},
        "include":{"history":true,"context":true,"summary":false,"system":false},"candidates":1,
        "limits":{"batch":5,"parallel":1,"retries":0,"rpm":0,"stop_on_error":false,"max_requests":1000,"budget_micros":0,"per_request_micros":0}})
    }
    fn preview(&mut self, spec: Value) -> Value {
        self.cmd(json!({"op":"preview","spec":spec}))
    }
    fn start(&mut self, spec: Value) -> Value {
        let v = self.preview(spec);
        self.cmd(json!({"op":"start","token":v["token"],"confirmed":true}))
    }
    fn items(&mut self, run: &Value) -> Value {
        self.cmd(json!({"op":"items","run":run["id"],"offset":0}))["items"].clone()
    }
    fn candidate(&mut self, id: i64) -> Value {
        self.cmd(json!({"op":"candidate","id":id}))
    }
    fn review(&mut self, ids: &[i64]) -> Value {
        let items: Vec<_> = ids
            .iter()
            .map(|id| json!({"id":id,"version":self.candidate(*id)["version"]}))
            .collect();
        self.cmd(json!({"op":"review","items":items}))
    }
    fn accept(&mut self, ids: &[i64]) -> Value {
        let review = self.review(ids);
        self.cmd(json!({"op":"accept","token":review["token"],"confirmed":true}))
    }
    fn original(&self) -> Example {
        self.db.get_example("d", "0").unwrap()
    }
    fn reopen(&mut self) {
        self.db = SqliteStore::open(self.dir.path()).unwrap();
        self.session = GenerationSession::ephemeral()
    }
}

#[test]
fn providers_models_probe_and_exact_request_contracts() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    for (api, path) in [
        ("openai", "/v1/chat/completions"),
        ("llama", "/v1/chat/completions"),
        ("ollama", "/api/chat"),
        ("http", "/custom"),
    ] {
        let mut p = s.provider.clone();
        p["api"] = json!(api);
        p["id"] = json!("");
        p["endpoint"] = json!(format!(
            "{}{}",
            mock.url,
            if api == "http" { path } else { "" }
        ));
        s.save(p, None);
        if api != "http" {
            assert_eq!(
                s.cmd(json!({"op":"probe","models":true,"id":s.provider["id"]})),
                if api == "ollama" {
                    json!([{"id":"mock","attributes":{"family":"stub","quantization":"Q4"}}])
                } else {
                    json!([{"id":"mock","attributes":{"owned_by":"local"}}])
                }
            )
        }
        let test = s.cmd(json!({"op":"probe","models":false,"id":s.provider["id"]}));
        assert_eq!(test["tokens"], if api == "ollama" { 5 } else { 9 });
        assert!(!test.to_string().contains("[private]"));
        let calls = mock.stats.calls.lock().unwrap();
        let (route, body, ..) = calls.last().unwrap();
        assert_eq!(route, &format!("POST {path} HTTP/1.1\r\n"));
        assert_eq!(body["stream"], false);
        if api == "ollama" {
            assert_eq!(body["options"]["num_predict"], 123)
        } else {
            assert_eq!(body["seed"], 42);
            assert_eq!(body["max_tokens"], 123)
        }
    }
    assert_eq!(
        s.cmd(json!({"op":"catalog"}))["providers"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    s.cmd(json!({"op":"remove","id":s.provider["id"]}));
    assert!(
        s.try_cmd(json!({"op":"probe","models":true,"id":s.provider["id"]}))
            .is_err()
    );
}
#[test]
fn invalid_endpoints_overrides_and_credential_reuse_blocked() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    for bad in [
        "invalid",
        "http://example.org",
        "file:///tmp/x",
        "https://user:pass@example.org",
        "https://a.com/?api_key=xyz",
        "http://localhost.example.com",
        "https://a.com#fragment",
    ] {
        let mut p = s.provider.clone();
        p["endpoint"] = json!(bad);
        assert!(
            s.try_cmd(json!({"op":"provider","config":p,"clear":false}))
                .is_err()
        );
    }
    for bad in [
        "Authorization",
        "headers",
        "api_key",
        "messages",
        "n",
        "stream",
        "tools",
        "max_tokens",
        "model",
    ] {
        let mut p = s.provider.clone();
        p["extra"][bad] = json!(1);
        assert!(
            s.try_cmd(json!({"op":"provider","config":p,"clear":false}))
                .is_err()
        );
    }
    s.save(s.provider.clone(), Some("session-fixture-secret"));
    let mut p = s.provider.clone();
    p["endpoint"] = json!("https://example.org");
    assert!(
        s.try_cmd(json!({"op":"provider","config":p,"clear":false}))
            .is_err()
    );
    assert_eq!(mock.count(), 0);
}
#[test]
fn extraction_preview_multi_edit_accept_provenance_and_reopen() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    let before = s.original();
    let mut spec = s.spec("thinking");
    spec["candidates"] = json!(2);
    let v = s.preview(spec);
    assert_eq!(mock.count(), 0);
    assert_eq!(
        v["fields"],
        json!(["assistant", "context", "history", "user"])
    );
    let run = s.cmd(json!({"op":"start","token":v["token"],"confirmed":true}));
    assert_eq!(run["pending"], 2);
    assert_eq!(run["done_examples"], 1);
    assert_eq!(mock.stats.calls.lock().unwrap()[0].1, v["body"]);
    let body = v["body"].to_string();
    assert!(
        body.contains("[answer]")
            && body.contains("{{system}}")
            && !body.contains("[system]")
            && !body.contains("[manual]")
    );
    assert_eq!(s.original(), before);
    assert_eq!(s.candidate(1)["provenance"]["review_status"], "pending");
    s.cmd(json!({"op":"reject","id":2,"version":0}));
    assert_eq!(s.candidate(2)["state"], "rejected");
    let v = s.review(&[1]);
    s.cmd(json!({"op":"edit","id":1,"version":0,"text":"[edited]"}));
    assert!(
        s.try_cmd(json!({"op":"accept","token":v["token"],"confirmed":true}))
            .is_err()
    );
    assert_eq!(s.original(), before);
    s.reopen();
    let history = s.cmd(json!({"op":"history","dataset":"d","offset":0}));
    assert_eq!(history["items"][0]["id"], run["id"]);
    assert_eq!(s.candidate(1)["usd"], 0.001);
    assert_eq!(s.candidate(1)["original"], "[fixture-0]");
    s.accept(&[1]);
    let e = s.original();
    assert_eq!(e.turns[..3], before.turns[..3]);
    assert_eq!(e.turns[3].blocks[..2], before.turns[3].blocks[..2]);
    assert_eq!(e.turns[3].blocks[3], before.turns[3].blocks[2]);
    let block = json!(e.turns[3].blocks[2]);
    assert_eq!(block["data"]["text"], "[edited]");
    let p = &block["data"]["provenance"];
    for field in [
        "provider",
        "model_id",
        "source_example_id",
        "generated_at",
        "parameters",
        "prompt_template_id",
        "prompt_template_version",
        "request_sha256",
        "input_fields",
    ] {
        assert!(!p[field].is_null(), "{field}")
    }
    assert_eq!(p["review_status"], "approved");
    assert_eq!(p["origin"], "synthetic");
    assert_eq!(p["generation_task"], "thinking");
    assert_eq!(Example::from_json(&e.to_json().unwrap()).unwrap(), e);
    assert_eq!(s.candidate(1)["state"], "approved");
}

#[test]
fn refinement_uses_only_synthetic_and_regeneration_preserves_prior_blocks() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    assert_eq!(s.preview(s.spec("refinement"))["error"], "noSynthetic");
    s.start(s.spec("thinking"));
    let mut spec = s.spec("refinement");
    spec["refine"] = json!(1);
    let v = s.preview(spec.clone());
    assert!(v["body"].to_string().contains("[fixture-0]"));
    assert!(!v["body"].to_string().contains("[manual]"));
    s.start(spec);
    s.accept(&[2]);
    let old = s.original();
    assert!(
        s.preview(s.spec("refinement"))["body"]
            .to_string()
            .contains("[fixture-1]")
    );
    s.start(s.spec("thinking"));
    assert_eq!(s.original(), old);
    s.accept(&[3]);
    assert_eq!(s.original().turns[3].blocks[..3], old.turns[3].blocks[..3]);
}

#[test]
fn summary_context_instruction_custom_answer_have_provenance_and_no_implicit_writes() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    for (task, kind) in [
        ("summary", "summary"),
        ("context", "context"),
        ("instruction", "text"),
        ("custom", "context"),
        ("answer", "text"),
    ] {
        let before = s.original();
        let run = s.start(s.spec(task));
        assert_eq!(run["pending"], 1, "{task}");
        assert_eq!(s.original(), before);
        let id = s.items(&run)[0]["id"].as_i64().unwrap();
        let ids = s.accept(&[id]);
        let result = s.db.get_example("d", ids[0].as_str().unwrap()).unwrap();
        let turn = if task == "answer" {
            assert_eq!(s.original(), before);
            assert_ne!(ids[0], "0");
            result.turns.last().unwrap()
        } else {
            &result.turns[1]
        };
        let block = json!(turn.blocks.last().unwrap());
        assert_eq!(block["kind"], kind);
        assert_eq!(block["data"]["provenance"]["generation_task"], task);
        assert_eq!(block["data"]["provenance"]["origin"], "synthetic");
    }
}

#[test]
fn key_never_round_trips_to_history_database_export_or_echo() {
    let mock = Mock::new(&[202, 403, 200], 0);
    let mut s = Studio::new(&mock, 1);
    let key = "session-fixture-secret";
    s.save(s.provider.clone(), Some(key));
    let catalog = s.cmd(json!({"op":"catalog"}));
    assert_eq!(catalog["providers"][0]["credential"], "session");
    assert!(!catalog.to_string().contains(key));
    for code in ["secret", "denied"] {
        let r = s.start(s.spec("thinking"));
        assert_eq!(s.items(&r)[0]["error"], code);
    }
    s.start(s.spec("thinking"));
    assert!(
        mock.stats
            .calls
            .lock()
            .unwrap()
            .iter()
            .all(|c| c.3 && !c.1.to_string().contains(key))
    );
    assert!(
        s.try_cmd(json!({"op":"edit","id":3,"version":0,"text":key}))
            .is_err()
    );
    s.accept(&[3]);
    let path = s.dir.path().join("out.jsonl");
    s.db.export_jsonl("d", false, &path, &Job::default())
        .unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains(key));
    assert!(!fs::read_to_string(&path).unwrap().contains(&mock.url));
    assert!(
        !s.cmd(json!({"op":"history","dataset":"d","offset":0}))
            .to_string()
            .contains(key)
    );
    s.reopen();
    assert!(
        s.try_cmd(json!({"op":"probe","id":s.provider["id"],"models":true}))
            .is_err()
    );
    let data = fs::read(s.dir.path().join("studio.sqlite3")).unwrap();
    assert!(!data.windows(key.len()).any(|w| w == key.as_bytes()));
}

#[test]
fn failures_do_not_stop_batch_and_retry_is_scoped_to_unfinished_items() {
    let mock = Mock::new(&[201, 203, 204, 205, 302, 400, 401, 404, 500, 200], 0);
    let mut s = Studio::new(&mock, 10);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    let run = s.start(spec.clone());
    assert_eq!(run["status"], "partial");
    assert_eq!(run["errors"], 9);
    let items = s.items(&run);
    for (i, code) in [
        "invalidResponse",
        "invalidResponse",
        "invalidResponse",
        "invalidResponse",
        "redirect",
        "http",
        "denied",
        "notFound",
        "server",
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(items[i]["error"], *code)
    }
    assert_eq!(mock.count(), 10);
    spec["selection"] = json!({"kind":"retry","run":run["id"]});
    s.reopen();
    let retry = s.start(spec);
    assert_eq!(retry["pending"], 9);
    assert_eq!(mock.count(), 19);
    assert_eq!(s.items(&run), items);
}

#[test]
fn timeout_backoff_rate_limit_and_stop_on_error() {
    let mock = Mock::new(&[429, 503], 0);
    let mut s = Studio::new(&mock, 1);
    let mut spec = s.spec("thinking");
    spec["limits"]["retries"] = json!(2);
    let r = s.start(spec);
    assert_eq!(r["pending"], 1);
    assert_eq!(r["attempts"], 3);
    let calls = mock.stats.calls.lock().unwrap();
    assert!(calls[1].2.duration_since(calls[0].2) >= Duration::from_millis(235));
    assert!(calls[2].2.duration_since(calls[1].2) >= Duration::from_millis(485));
    drop(calls);
    let slow = Mock::new(&[], 300);
    let mut s = Studio::new(&slow, 3);
    let mut p = s.provider.clone();
    p["timeout_ms"] = json!(60);
    s.save(p, None);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    spec["limits"]["stop_on_error"] = json!(true);
    let r = s.start(spec);
    assert_eq!(r["status"], "stopped");
    assert_eq!(r["queued"], 2);
    assert_eq!(s.items(&r)[0]["error"], "timeout");
}
#[test]
fn concurrency_request_cost_and_rate_bounds() {
    let mock = Mock::new(&[], 60);
    let mut s = Studio::new(&mock, 7);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    spec["limits"]["parallel"] = json!(2);
    spec["limits"]["batch"] = json!(3);
    spec["limits"]["budget_micros"] = json!(9000);
    spec["limits"]["per_request_micros"] = json!(2000);
    let run = s.start(spec.clone());
    assert_eq!(run["status"], "budget");
    assert_eq!(run["attempts"], 4);
    assert_eq!(mock.peak(), 2);
    spec["limits"]["rpm"] = json!(600);
    spec["limits"]["max_requests"] = json!(3);
    let run = s.start(spec);
    assert_eq!(run["pending"], 3);
    let calls = mock.stats.calls.lock().unwrap();
    assert!(calls[6].2.duration_since(calls[4].2) >= Duration::from_millis(180))
}

#[test]
fn cancellation_is_durable_during_io_and_after_progress() {
    let mock = Mock::new(&[], 25);
    let mut s = Studio::new(&mock, 6);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    let job = Job::default();
    let stop = job.clone();
    let job = job.with_report(move |progress| {
        if progress.done == 2 {
            stop.cancel()
        }
    });
    let v = s.preview(spec);
    let cmd =
        serde_json::from_value(json!({"op":"start","token":v["token"],"confirmed":true})).unwrap();
    let r = s.session.execute(&mut s.db, cmd, &job).unwrap();
    assert_eq!(r["pending"], 2);
    assert_eq!(r["queued"], 4);
    assert_eq!(r["status"], "cancelled");
    s.reopen();
    assert_eq!(s.items(&r)[0]["state"], "pending");

    let mock = Mock::new(&[], 2000);
    let mut s = Studio::new(&mock, 1);
    let job = Job::default();
    let stop = job.clone();
    let v = s.preview(s.spec("thinking"));
    let cmd =
        serde_json::from_value(json!({"op":"start","token":v["token"],"confirmed":true})).unwrap();
    let calls = mock.stats.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        while calls.calls.lock().unwrap().is_empty() && start.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(5));
        }
        stop.cancel()
    });
    let now = Instant::now();
    let r = s.session.execute(&mut s.db, cmd, &job).unwrap();
    assert_eq!(r["status"], "cancelled");
    assert!(now.elapsed() < Duration::from_millis(1200));
    assert_eq!(mock.stats.calls.lock().unwrap().len(), 1);
    let conn = rusqlite::Connection::open(s.dir.path().join("studio.sqlite3")).unwrap();
    let input: String = conn
        .query_row(
            "SELECT input FROM ai_items WHERE state='queued' AND attempts=1 AND result IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let manifest: Value = serde_json::from_str(&input).unwrap();
    assert_eq!(manifest["fields"], v["fields"]);
    assert_eq!(manifest["sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn filtered_selected_confirmation_and_stale_source() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 3);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"filter","tag":"tag-1","search":"","meta":""});
    let v = s.preview(spec.clone());
    assert_eq!(v["example"], "1");
    assert_eq!(v["examples"], 1);
    assert!(
        s.try_cmd(json!({"op":"start","token":v["token"],"confirmed":false}))
            .is_err()
    );
    s.db.select("d", Some(&["0".into(), "2".into()]), None, true)
        .unwrap();
    spec["selection"] = json!({"kind":"selected"});
    let v = s.preview(spec);
    assert_eq!(v["examples"], 2);
    let other = s.cmd(json!({"op":"inspect","token":v["token"],"index":1}));
    assert_eq!(other["example"], "2");
    s.db.update_example(&s.original()).unwrap();
    assert!(
        s.try_cmd(json!({"op":"start","token":v["token"],"confirmed":true}))
            .is_err()
    );
    assert_eq!(mock.count(), 0)
}

#[test]
fn bulk_requires_preview_rechecks_every_revision_and_rolls_back() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 2);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    s.start(spec);
    let before = s.original();
    let v = s.review(&[1, 2]);
    assert_eq!(v["items"].as_array().unwrap().len(), 2);
    assert!(
        s.try_cmd(json!({"op":"accept","token":v["token"],"confirmed":false}))
            .is_err()
    );
    let v = s.review(&[1, 2]);
    s.db.update_example(&s.db.get_example("d", "1").unwrap())
        .unwrap();
    assert!(
        s.try_cmd(json!({"op":"accept","token":v["token"],"confirmed":true}))
            .is_err()
    );
    assert_eq!(s.original(), before);
    assert_eq!(s.candidate(1)["state"], "pending");
    s.start({
        let mut v = s.spec("thinking");
        v["selection"]["id"] = json!("1");
        v
    });
    s.accept(&[1, 3]);
    assert_eq!(s.candidate(3)["state"], "approved");
}
#[test]
fn prompt_revisions_are_immutable_and_rollback_creates_a_new_version() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    let mut t = json!({"name":"test","id":"","version":0,"task":"thinking","system":"[s]","body":"{{user}} {{assistant}} {{history}} {{context}} {{summary}} {{system}}"});
    t = s.cmd(json!({"op":"prompt","template":t}));
    let old = t.clone();
    t["system"] = json!("[update]");
    t = s.cmd(json!({"op":"prompt","template":t}));
    assert_eq!(t["version"], 2);
    assert!(s.try_cmd(json!({"op":"prompt","template":old})).is_err());
    let mut v = s.cmd(json!({"op":"version","id":t["id"],"version":1}));
    assert_eq!(v, old);
    v["version"] = json!(2);
    let restored = s.cmd(json!({"op":"prompt","template":v}));
    assert_eq!(restored["version"], 3);
    let mut spec = s.spec("thinking");
    spec["template"] = t["id"].clone();
    spec["version"] = json!(3);
    spec["include"]["context"] = json!(false);
    spec["include"]["history"] = json!(false);
    let v = s.preview(spec);
    assert_eq!(v["fields"], json!(["assistant", "user"]));
    assert_eq!(v["body"]["messages"][0]["content"], "[s]");
    t["body"] = json!("{{api_key}}");
    assert!(s.try_cmd(json!({"op":"prompt","template":t})).is_err());
}
#[test]
fn v4_upgrade_preserves_data_and_detects_missing_generation_tables() {
    let dir = tempdir().unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("studio.sqlite3")).unwrap();
    conn.pragma_update(None, "application_id", i32::from_be_bytes(*b"SFTS"))
        .unwrap();
    for step in [
        include_str!("../src/database/001_app_meta.sql"),
        include_str!("../src/database/002_data_core.sql"),
        include_str!("../src/database/003_editor_revision.sql"),
        include_str!("../src/database/004_advanced.sql"),
    ] {
        conn.execute_batch(step).unwrap()
    }
    conn.execute_batch("PRAGMA user_version=4; INSERT INTO datasets(id,schema_version,name,extra) VALUES('d',1,'fixture','{}')").unwrap();
    let db = SqliteStore::open(dir.path()).unwrap();
    assert_eq!(db.get_dataset("d").unwrap().name, "fixture");
    drop(db);
    conn.execute_batch("DROP TABLE ai_items").unwrap();
    assert!(SqliteStore::open(dir.path()).is_err());
}
#[test]
#[ignore = "local HTTP throughput measurement"]
fn mock_throughput() {
    let mock = Mock::new(&[], 5);
    let mut s = Studio::new(&mock, 500);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    spec["limits"]["parallel"] = json!(8);
    spec["limits"]["batch"] = json!(50);
    let start = Instant::now();
    let r = s.start(spec);
    println!(
        "500 items: {:?}, max concurrent {}",
        start.elapsed(),
        mock.peak()
    );
    assert_eq!(r["pending"], 500);
    assert!(mock.peak() <= 8)
}

#[test]
fn discovery_is_read_only_and_does_not_borrow_saved_credentials() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    s.save(s.provider.clone(), Some("session-fixture-secret"));
    let mut draft = s.provider.clone();
    draft["model_id"] = json!("");
    draft["endpoint"] = json!(format!("{}/v1/chat/completions", mock.url));
    let models = s.cmd(json!({"op":"discover","config":draft}));
    assert_eq!(models[0]["attributes"], json!({"owned_by":"local"}));
    assert_eq!(
        s.cmd(json!({"op":"catalog"}))["providers"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let calls = mock.stats.calls.lock().unwrap();
    assert_eq!(calls[0].0, "GET /v1/models HTTP/1.1\r\n");
    assert!(!calls[0].3);
}

#[test]
fn source_tool_calls_and_metadata_are_excluded_and_unchanged() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    let mut e = s.original();
    e.turns[0]
        .blocks
        .push(Block::new(Content::ToolCall(ToolCall {
            name: "[ignored]".into(),
            call_id: "tool".into(),
            arguments: Json::parse(r#"{"command":"[ignored]"}"#).unwrap(),
            schema: None,
            extra: Object::new(),
        })));
    e.turns[3]
        .blocks
        .push(Block::new(Content::ToolResult(ToolResult {
            call_id: "tool".into(),
            output: Json::parse(r#""[ignored]""#).unwrap(),
            extra: Object::new(),
        })));
    e.extra.insert(
        "fixture".into(),
        Json::parse("900719925474099334123").unwrap(),
    );
    s.db.update_example(&e).unwrap();
    s.start(s.spec("thinking"));
    assert!(
        !mock.stats.calls.lock().unwrap()[0]
            .1
            .to_string()
            .contains("[ignored]")
    );
    s.accept(&[1]);
    let after = s.original();
    assert_eq!(e.extra, after.extra);
    assert_eq!(after.turns[0], e.turns[0]);
    assert_eq!(after.turns[3].blocks.last(), e.turns[3].blocks.last());
}
#[test]
fn interrupted_run_is_recovered_without_automatic_network_access() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 3);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    spec["limits"]["max_requests"] = json!(1);
    let run = s.start(spec.clone());
    let conn = rusqlite::Connection::open(s.dir.path().join("studio.sqlite3")).unwrap();
    conn.execute_batch("UPDATE ai_runs SET status='running',finished=NULL")
        .unwrap();
    s.reopen();
    let v = s.cmd(json!({"op":"history","dataset":"d","offset":0}));
    assert_eq!(v["items"][0]["status"], "interrupted");
    assert_eq!(v["items"][0]["pending"], 1);
    assert_eq!(mock.count(), 1);
    spec["selection"] = json!({"kind":"retry","run":run["id"]});
    spec["limits"]["max_requests"] = json!(4);
    assert_eq!(s.start(spec)["pending"], 2);
    assert_eq!(mock.count(), 3);
    s.db.delete_dataset("d").unwrap();
    assert_eq!(
        conn.query_row("SELECT count(*) FROM ai_items", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        0
    );
}
#[test]
fn cost_overrun_reduces_allowance_and_failed_attempts_consume_budget() {
    let mock = Mock::new(&[500], 0);
    let mut s = Studio::new(&mock, 4);
    let mut spec = s.spec("thinking");
    spec["selection"] = json!({"kind":"all"});
    spec["limits"]["retries"] = json!(1);
    spec["limits"]["budget_micros"] = json!(1500);
    spec["limits"]["per_request_micros"] = json!(500);
    let r = s.start(spec);
    assert_eq!(r["status"], "budget");
    assert_eq!(r["attempts"], 2);
    assert_eq!(mock.count(), 2);
}

#[test]
fn alternatives_share_a_source_and_only_one_can_be_accepted_per_revision() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    let mut spec = s.spec("thinking");
    spec["candidates"] = json!(2);
    let run = s.start(spec);
    assert!(matches!(
        s.try_cmd(json!({"op":"review","items":[{"id":1,"version":0},{"id":2,"version":0}]})),
        Err(StoreError::Invalid("alternatives"))
    ));
    s.accept(&[1]);
    assert_eq!(s.items(&run)[1]["stale"], true);
    assert!(matches!(
        s.try_cmd(json!({"op":"review","items":[{"id":2,"version":0}]})),
        Err(StoreError::Conflict)
    ));
}

#[test]
fn generation_lease_blocks_other_sessions_until_released() {
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    let lock = fs::File::open(s.dir.path().join("studio.generation.lock")).unwrap();
    lock.try_lock().unwrap();
    let cmd = json!({"op":"probe","models":true,"id":s.provider["id"]});
    assert!(matches!(
        s.try_cmd(cmd.clone()),
        Err(StoreError::Invalid("busy"))
    ));
    assert_eq!(mock.count(), 0);
    drop(lock);
    s.cmd(cmd);
    assert_eq!(mock.count(), 1)
}

#[cfg(all(feature = "desktop", target_os = "linux"))]
#[test]
#[ignore = "Run scripts/test-vault.sh in an isolated D-Bus session"]
fn isolated_secret_service_round_trip() {
    assert_eq!(
        std::env::var("STUDIO_TEST_ISOLATED_VAULT").as_deref(),
        Ok("1")
    );
    let mock = Mock::new(&[], 0);
    let mut s = Studio::new(&mock, 1);
    s.session = GenerationSession::default();
    s.save(s.provider.clone(), Some("session-fixture-secret"));
    let catalog = s.cmd(json!({"op":"catalog"}));
    assert_eq!(catalog["providers"][0]["credential"], "vault");
    s.reopen();
    s.session = GenerationSession::default();
    assert_eq!(s.start(s.spec("thinking"))["pending"], 1);
    assert!(mock.stats.calls.lock().unwrap()[0].3);
    let entry = {
        use sha2::{Digest, Sha256};
        let db = rusqlite::Connection::open(s.dir.path().join("studio.sqlite3")).unwrap();
        let slot: String = db
            .query_row("SELECT slot FROM ai_providers", [], |r| r.get(0))
            .unwrap();
        let account = format!(
            "{:x}",
            Sha256::digest(format!(
                "{}\n{}\n{}",
                s.provider["id"].as_str().unwrap(),
                mock.url,
                slot
            ))
        );
        keyring::Entry::new("studio.sftdataset.app", &account).unwrap()
    };
    s.cmd(json!({"op":"remove","id":s.provider["id"]}));
    assert!(matches!(entry.get_password(), Err(keyring::Error::NoEntry)));
}

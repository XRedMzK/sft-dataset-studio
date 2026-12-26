#![cfg(feature = "sqlite")]
#[path = "generation/mock.rs"]
mod mock;
use mock::Mock;
use serde_json::{Value, json};
use sft_dataset_studio::{
    core::*,
    database::{GenerationSession, Job, SqliteStore, StoreError},
    intelligence::{Corpus, Settings, analyze},
};
use tempfile::{TempDir, tempdir};
fn pair(id: &str, user: &str, answer: &str) -> Example {
    let mut e = Dataset::new("fixture").new_example();
    e.dataset_id = "d".into();
    e.id = id.into();
    for (role, text) in [(Role::User, user), (Role::Assistant, answer)] {
        let mut t = Turn::new(Scope::Main, Some(role));
        t.blocks.push(Block::text(text));
        e.turns.push(t);
    }
    e
}
fn thought(e: &mut Example, status: ReviewStatus) {
    let mut t = Thinking::new(
        "[explanation]",
        Some(Provenance::Synthetic(Box::new(Generation {
            provider: "fixture".into(),
            model_id: "model".into(),
            source_example_id: e.id.clone(),
            generated_at: Timestamp::now(),
            parameters: Object::new(),
            review_status: status,
            extra: Object::new(),
        }))),
    );
    t.channel = Some("fixture".into());
    e.turns[1]
        .blocks
        .insert(0, Block::new(Content::Thinking(t)));
}
fn tools(e: &mut Example, id: &str, valid: bool) {
    let mut turn = Turn::new(Scope::Main, Some(Role::Assistant));
    turn.blocks.push(Block::new(Content::ToolCall(ToolCall {
        call_id: id.into(),
        name: "fixture_tool".into(),
        arguments: Json::parse(r#"{"private":"hidden-args"}"#).unwrap(),
        schema: None,
        extra: Object::new(),
    })));
    e.turns.push(turn);
    if valid {
        let mut t = Turn::new(Scope::Main, Some(Role::Tool));
        t.blocks.push(Block::new(Content::ToolResult(ToolResult {
            call_id: id.into(),
            output: Json::parse(r#""hidden-output""#).unwrap(),
            extra: Object::new(),
        })));
        e.turns.push(t);
    }
}
struct Run {
    db: SqliteStore,
    s: GenerationSession,
    dir: TempDir,
}
impl Run {
    fn new(items: Vec<Example>) -> Self {
        let dir = tempdir().unwrap();
        let mut db = SqliteStore::open(dir.path()).unwrap();
        let mut d = Dataset::new("fixture");
        d.id = "d".into();
        db.create_dataset(&d).unwrap();
        for e in items {
            db.create_example(&e).unwrap()
        }
        Self {
            dir,
            db,
            s: GenerationSession::ephemeral(),
        }
    }
    fn reopen(&mut self) {
        self.db = SqliteStore::open(self.dir.path()).unwrap();
        self.s = GenerationSession::ephemeral();
    }
    fn do_job(&mut self, a: Value, j: &Job) -> std::result::Result<Value, StoreError> {
        self.s
            .intelligence(&mut self.db, serde_json::from_value(a).unwrap(), j)
    }
    fn cmd(&mut self, a: Value) -> Value {
        self.do_job(a, &Job::default()).unwrap()
    }
    fn bad(&mut self, a: Value) {
        assert!(self.do_job(a, &Job::default()).is_err())
    }
    fn scan(&mut self) -> Value {
        self.cmd(json!({"op":"scan","dataset":"d","settings":{}}))
    }
    fn ai(&mut self, a: Value) -> Value {
        self.s
            .execute(
                &mut self.db,
                serde_json::from_value(a).unwrap(),
                &Job::default(),
            )
            .unwrap()
    }
    fn provider(&mut self, m: &Mock, api: &str) -> Value {
        self.ai(json!({"op":"provider","config":{"id":"","api":api,"endpoint":m.url,"name":"Local","model_id":"fixture","timeout_ms":3000,"max_tokens":123,"top_p":0.9,"temperature":0.2,"extra":{}},"clear":false,"key":"session-fixture-secret"}))["config"]["id"].clone()
    }
    fn preview(&mut self, run: &Value, p: &Value, task: &str) -> Value {
        self.cmd(json!({"op":"preview","run":run["id"],"filter":{},"options":{"task":task,"provider":p,"rpm":0,"cap":20,"threshold":0.95}}))
    }
    fn assess(&mut self, v: &Value) -> Value {
        self.cmd(json!({"op":"assess","token":v["token"],"confirmed":true}))
    }
    fn results(&mut self, r: &Value, a: &Value) -> Value {
        self.cmd(json!({"op":"results","run":r["id"],"review":a["id"],"offset":0}))
    }
    fn pairs(&mut self, r: &Value, method: &str, field: &str) -> Value {
        self.cmd(json!({"op":"pairs","run":r["id"],"method":method,"field":field,"offset":0}))
    }
}
#[test]
fn structure_provenance_chains_and_phrases() {
    let mut a = pair("a", "[question]", "one two three");
    thought(&mut a, ReviewStatus::Pending);
    tools(&mut a, "t", true);
    tools(&mut a, "u", true);
    let mut b = pair("b", "[other]", "one two three");
    thought(&mut b, ReviewStatus::Approved);
    tools(&mut b, "t", false);
    let mut r = Run::new(vec![a.clone(), b]);
    let report = r.scan();
    let c = &report["summary"]["counts"];
    assert_eq!(c["turns"], 9);
    assert_eq!(c["thinking"], 2);
    assert_eq!(c["thoughts"], 2);
    assert_eq!(c["approved"], 1);
    assert_eq!(c["calls"], 3);
    assert_eq!(c["chains"], 2);
    assert_eq!(c["valid"], 1);
    assert_eq!(c["pending"], 1);
    assert_eq!(c["agent"], 1);
    assert_eq!(report["summary"]["bins"]["tools"]["fixture_tool"], 3);
    assert_eq!(report["summary"]["bins"]["channels"]["fixture"], 2);
    assert_eq!(report["summary"]["phrases"][0], json!(["one two three", 2]));
    assert_eq!(r.db.get_example("d", "a").unwrap(), a);
}
#[test]
fn classification_methods_and_explainable_scores() {
    let mut a = pair("a", "python", "[reply]");
    a.tags = Some(vec!["category:Translation".into()]);
    let mut b = pair("b", "[marker]", "");
    b.meta = Some([("topic".into(), Json::parse(r#""fixture""#).unwrap())].into());
    let mut r = Run::new(vec![a, b, pair("c", "2+2", "[x]")]);
    let report =
        r.cmd(json!({"op":"scan","dataset":"d","settings":{"categories":{"Custom":["marker"]}}}));
    for (id, method, category) in [
        ("a", "label", "Translation"),
        ("b", "custom", "Custom"),
        ("c", "rules", "Mathematics"),
    ] {
        let row = r.cmd(json!({"op":"detail","run":report["id"],"example":id}));
        let info = &row["classification"];
        assert_eq!(info["category"], category);
        assert_eq!(info["method"], method);
        assert_eq!(info["timestamp"], report["created"]);
        assert!(info["confidence"].is_null());
        assert_eq!(row["scores"].as_array().unwrap().len(), 8);
        for score in row["scores"].as_array().unwrap() {
            assert!(!score["explanation"].as_str().unwrap().is_empty());
            assert!(score["source"].is_string());
            assert_eq!(score["timestamp"], report["created"]);
        }
        assert!(row["scores"][3]["score"].is_null());
        if id == "b" {
            assert_eq!(row["scores"][1]["score"], 0);
            assert_eq!(row["evidence"]["topic"], "fixture");
        }
    }
}
#[test]
fn local_rule_fixture_coverage() {
    let fixtures = [
        ("calculate", "Mathematics"),
        ("python", "Programming"),
        ("кто такой", "General Knowledge"),
        ("обоснуй", "Reasoning"),
        ("физика", "Science"),
        ("перечисли", "Instruction Following"),
        ("резюме", "Summarization"),
        ("переведи", "Translation"),
        ("диалог", "Dialogue"),
        ("стих", "Creative Writing"),
        ("[]", "Other"),
        ("tool", "Tool Usage"),
        ("agent", "Agentic Tasks"),
    ];
    for (label, expected) in fixtures {
        let mut e = pair("a", label, "x");
        if label == "agent" || label == "tool" {
            tools(&mut e, "t", true)
        }
        if label == "agent" {
            tools(&mut e, "u", true)
        }
        assert_eq!(
            analyze(&e, &Settings::default(), &mut Corpus::default()).category,
            expected
        )
    }
}
#[test]
fn normalized_ngram_template_and_exact_are_distinct() {
    let text = "alpha bravo charlie delta echo foxtrot november";
    let mut r = Run::new(vec![
        pair("a", text, "blue item 1"),
        pair("b", text, "blue item 1"),
        pair(
            "c",
            "ALPHA BRAVO charlie delta echo foxtrot november!",
            "blue item 2",
        ),
        pair(
            "d",
            "alpha bravo charlie delta echo foxtrot novembErS",
            "new",
        ),
        pair("e", "unrelated", "other"),
    ]);
    let report = r.scan();
    assert_eq!(r.pairs(&report, "exact", "dialogue")["total"], 1);
    assert_eq!(r.pairs(&report, "normalized", "user")["total"], 2);
    assert_eq!(r.pairs(&report, "template", "answer")["total"], 2);
    let near = r.pairs(&report, "ngram", "user");
    assert_eq!(near["total"], 1);
    assert_eq!(near["items"][0]["b"], "d");
    assert_eq!(r.db.get_dataset("d").unwrap().example_count, Some(5));
}
#[test]
fn balance_decisions_and_restart() {
    let source = pair("b", "[]", "");
    let mut r = Run::new(vec![pair("a", "2+2", "x"), source.clone()]);
    for settings in [
        json!({"targets":{"category:Other":90,"category:Translation":20}}),
        json!({"targets":{"agent":-1}}),
        json!({"categories":{"Dialogue":[]}}),
    ] {
        r.bad(json!({"op":"scan","dataset":"d","settings":settings}));
    }
    let v=r.cmd(json!({"op":"scan","dataset":"d","settings":{"targets":{"category:Mathematics":25,"category:Science":15,"thinking":80,"complex":15}}}));
    let balance = v["summary"]["balance"].as_array().unwrap();
    assert_eq!(
        balance
            .iter()
            .find(|a| a["key"] == "category:Mathematics")
            .unwrap()["delta"],
        25.
    );
    assert_eq!(
        balance.iter().find(|a| a["key"] == "thinking").unwrap()["delta"],
        -80.
    );
    assert!(balance.iter().find(|a| a["key"] == "agent").unwrap()["target"].is_null());
    let g = r
        .cmd(json!({"op":"rows","run":v["id"],"filter":{"key":"category:Mathematics"},"offset":0}));
    assert_eq!(g["items"][0]["example"], "a");
    for (key, decision) in [("target:thinking", "accepted"), ("weak", "rejected")] {
        r.cmd(json!({"op":"decide","run":v["id"],"code":key,"decision":decision}));
    }
    r.reopen();
    let report = r.cmd(json!({"op":"report","run":v["id"]}));
    assert_eq!(report["summary"], v["summary"]);
    assert_eq!(report["decisions"]["target:thinking"], "accepted");
    assert_eq!(report["decisions"]["weak"], "rejected");
    assert_eq!(r.db.get_example("d", "b").unwrap(), source);
}
#[test]
fn explicit_handoff_to_m6_and_revision_checks() {
    let mut r = Run::new(vec![
        pair("a", "2+2", ""),
        pair("b", "unknown", ""),
        pair("c", "2+3", "answer"),
    ]);
    let v = r.scan();
    let mut cmd = json!({"op":"handoff","run":v["id"],"confirmed":false,"filter":{"key":"weak","category":"Mathematics"}});
    r.bad(cmd.clone());
    cmd["confirmed"] = json!(true);
    assert_eq!(r.cmd(cmd.clone())["selected"], 1);
    let p=r.ai(json!({"op":"provider","config":{"id":"","api":"llama","endpoint":"http://127.0.0.1:1","name":"Mock","model_id":"fixture","timeout_ms":200,"max_tokens":50,"top_p":0.9,"temperature":0.1,"extra":{}},"clear":false}));
    let plan=r.ai(json!({"op":"preview","spec":{"dataset":"d","provider":p["config"]["id"],"template":"answer","version":1,"selection":{"kind":"selected"},"candidates":1,"include":{"system":false,"history":false,"context":false,"summary":false},"limits":{"batch":4,"parallel":1,"rpm":1,"max_requests":5,"retries":0,"stop_on_error":false,"budget_micros":0,"per_request_micros":0}}}));
    assert_eq!(plan["example"], "a");
    assert_eq!(plan["examples"], 1);
    let mut example = r.db.get_example("d", "a").unwrap();
    example.tags = Some(vec!["updated".into()]);
    r.db.update_example(&example).unwrap();
    r.bad(cmd);
    assert_eq!(r.cmd(json!({"op":"report","run":v["id"]}))["stale"], true);
}
#[test]
fn compares_snapshots_without_restore_and_rolls_back_cancelled_scan() {
    let mut r = Run::new(vec![pair("a", "[t]", "x")]);
    let job = Job::default();
    let a = r.db.snapshot("d", "first", "", None, &job).unwrap();
    r.db.create_example(&pair("b", "[t]", "x")).unwrap();
    let b = r.db.snapshot("d", "second", "", None, &job).unwrap();
    let run = |id: &str| json!({"op":"scan","dataset":"d","snapshot":id,"settings":{}});
    let left = r.cmd(run(&a));
    let right = r.cmd(run(&b));
    assert_eq!(left["summary"]["counts"]["exact"], 0);
    assert_eq!(right["summary"]["counts"]["exact"], 1);
    assert_ne!(
        left["summary"]["means"]["overall"],
        right["summary"]["means"]["overall"]
    );
    r.bad(json!({"op":"handoff","run":right["id"],"filter":{},"confirmed":true}));
    let stop = job.clone();
    let j = job.with_report(move |progress| {
        if progress.done == 1 {
            stop.cancel()
        }
    });
    assert!(matches!(r.do_job(run(&a), &j), Err(StoreError::Cancelled)));
    assert_eq!(
        r.cmd(json!({"op":"history","dataset":"d","offset":0}))["total"],
        2
    );
    assert_eq!(r.db.get_dataset("d").unwrap().example_count, Some(2));
}
#[test]
fn ai_review_tasks_classification_and_safe_projection() {
    let m = Mock::new(&[206, 206, 206, 206, 206, 206, 206, 206, 207], 0);
    let mut e = pair("a", "[question]", "answer");
    tools(&mut e, "a", true);
    thought(&mut e, ReviewStatus::Approved);
    e.turns[0]
        .blocks
        .push(Block::new(Content::Summary(Text::new("[summary]"))));
    let mut r = Run::new(vec![e.clone()]);
    let p = r.provider(&m, "openai");
    let v = r.scan();
    for task in [
        "quality",
        "alignment",
        "thinking",
        "contradictions",
        "repetition",
        "summary",
        "tools",
        "refusal",
        "classification",
    ] {
        let preview = r.preview(&v, &p, task);
        let raw = preview.to_string();
        assert!(!raw.contains("session-fixture-secret"));
        assert!(!raw.contains("hidden-args") && !raw.contains("hidden-output"));
        assert_eq!(raw.contains("[explanation]"), task == "thinking");
        assert_eq!(raw.contains("fixture_tool"), task == "tools");
        let before = m.count();
        let a = r.assess(&preview);
        assert_eq!(m.count(), before + 1);
        assert_eq!(a["status"], "completed");
        let output = r.results(&v, &a);
        let first = &output["items"][0];
        assert_eq!(first["provider"], "Local");
        assert_eq!(first["model_id"], "fixture");
        assert!(first["timestamp"].is_string());
        if task == "classification" {
            assert_eq!(first["result"]["category"], "Translation")
        } else {
            assert_eq!(first["result"]["score"], 84);
            assert_eq!(first["result"]["confidence"], 0.61);
        }
        assert_eq!(
            m.stats.calls.lock().unwrap().last().unwrap().1,
            preview["body"]
        );
    }
    r.reopen();
    assert_eq!(
        r.cmd(json!({"op":"reviews","run":v["id"],"offset":0}))["total"],
        9
    );
    assert_eq!(r.db.get_example("d", "a").unwrap(), e);
}
#[test]
fn review_is_explicit_bounded_and_resilient() {
    let m = Mock::new(&[503, 212, 206], 15);
    let mut r = Run::new(vec![
        pair("a", "[u1]", "a"),
        pair("b", "[u2]", "b"),
        pair("c", "[u3]", "c"),
    ]);
    let p = r.provider(&m, "llama");
    let v = r.scan();
    let preview = r.preview(&v, &p, "quality");
    r.bad(json!({"op":"assess","token":preview["token"],"confirmed":false}));
    assert_eq!(m.count(), 0);
    r.bad(json!({"op":"preview","run":v["id"],"filter":{},"options":{"task":"quality","provider":p,"rpm":0,"cap":2,"threshold":0.9}}));
    let preview = r.preview(&v, &p, "quality");
    assert_eq!(
        r.cmd(json!({"op":"inspect","token":preview["token"],"index":2}))["example"],
        "c"
    );
    let a = r.assess(&preview);
    assert_eq!(a["status"], "partial");
    let items = r.results(&v, &a);
    assert_eq!(items["items"][0]["error"], "server");
    assert_eq!(items["items"][1]["error"], "invalidResponse");
    assert_eq!(items["items"][2]["result"]["score"], 84);
    assert_eq!(m.peak(), 1);
    assert_eq!(m.count(), 3);
}
#[test]
fn embeddings_cosine_openai_llama_and_ollama() {
    for (api, path) in [
        ("ollama", "/api/embed"),
        ("openai", "/v1/embeddings"),
        ("llama", "/v1/embeddings"),
        ("http", "/"),
    ] {
        let m = Mock::new(&[208, 209, 210, 211], 0);
        let mut r = Run::new(
            (0..4)
                .map(|i| pair(&i.to_string(), &format!("question {i}"), "[private-answer]"))
                .collect(),
        );
        let p = r.provider(&m, api);
        let v = r.scan();
        let preview = r.preview(&v, &p, "embedding");
        assert!(!preview.to_string().contains("private-answer"));
        let a = r.assess(&preview);
        assert_eq!(a["status"], "partial");
        let pairs = r.pairs(&v, "embedding", "user");
        assert_eq!(pairs["total"], 1);
        assert!(pairs["items"][0]["similarity"].as_f64().unwrap() > 0.99);
        let calls = m.stats.calls.lock().unwrap();
        assert_eq!(calls[0].0, format!("POST {path} HTTP/1.1\r\n"));
        assert_eq!(calls[0].1, preview["body"]);
        assert!(calls[0].3);
    }
}
#[test]
fn cancellation_during_batch_keeps_completed_assessments() {
    let m = Mock::new(&[206, 206, 206], 5);
    let mut r = Run::new(vec![
        pair("1", "x", "1"),
        pair("2", "x", "2"),
        pair("3", "x", "3"),
    ]);
    let p = r.provider(&m, "ollama");
    let v = r.scan();
    let preview = r.preview(&v, &p, "quality");
    let job = Job::default();
    let stop = job.clone();
    let job = job.with_report(move |p| {
        if p.done == 1 {
            stop.cancel()
        }
    });
    let a = r
        .do_job(
            json!({"op":"assess","token":preview["token"],"confirmed":true}),
            &job,
        )
        .unwrap();
    assert_eq!(a["status"], "cancelled");
    assert_eq!(m.count(), 1);
    let saved = r.results(&v, &a);
    assert_eq!(saved["total"], 1);
    assert_eq!(saved["items"][0]["result"]["score"], 84);
}

#[test]
fn empty_corpus_does_not_invent_denominators_or_advice() {
    let mut r = Run::new(vec![]);
    let v = r.cmd(json!({"op":"scan","dataset":"d","settings":{"targets":{"thinking":55}}}));
    let summary = &v["summary"];
    assert_eq!(summary["counts"]["examples"], 0);
    assert_eq!(summary["recommendations"], json!([]));
    assert!(summary["means"]["overall"]["value"].is_null());
    assert!(
        summary["balance"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["actual"].is_null() && t["delta"].is_null())
    );
}

#[test]
fn editing_after_preview_invalidates_entire_review_before_http() {
    let m = Mock::new(&[206], 0);
    let mut r = Run::new(vec![pair("a", "U", "x"), pair("b", "V", "y")]);
    let p = r.provider(&m, "openai");
    let v = r.scan();
    let preview = r.preview(&v, &p, "quality");
    let mut e = r.db.get_example("d", "b").unwrap();
    e.turns[1].blocks.push(Block::text("modified"));
    r.db.update_example(&e).unwrap();
    let e = r.db.get_example("d", "b").unwrap();
    let cmd = json!({"op":"assess","token":preview["token"],"confirmed":true});
    r.bad(cmd.clone());
    r.bad(cmd);
    assert_eq!(m.count(), 0);
    assert_eq!(
        r.cmd(json!({"op":"reviews","run":v["id"],"offset":0}))["total"],
        0
    );
    assert_eq!(r.db.get_example("d", "b").unwrap(), e);
}

#[test]
fn indexed_ngram_retrieval_on_known_pairs() {
    // All 140 base strings precede all 140 edits so the large-corpus index
    // must find earlier matches without relying on adjacent record order.
    use sha2::{Digest, Sha256};
    let mut items = Vec::new();
    for variant in ["a", "b", "c"] {
        for i in 0..140 {
            let seed = if variant == "c" { "distractor" } else { "base" };
            let mut s = format!("{:x}", Sha256::digest(format!("{seed}-{i}")));
            if variant == "b" {
                for n in [10, 30, 50] {
                    s.replace_range(n..n + 1, "z");
                }
            }
            items.push(pair(&format!("{variant}{i}"), &s, "x"));
        }
    }
    let mut r = Run::new(items);
    let run = r.scan();
    let mut hits = std::collections::BTreeSet::new();
    let mut offset = 0;
    loop {
        let page = r.cmd(
            json!({"op":"pairs","run":run["id"],"method":"ngram","field":"user","offset":offset}),
        );
        let rows = page["items"].as_array().unwrap();
        for row in rows {
            let i = row["a"].as_str().unwrap().strip_prefix('a').unwrap();
            assert_eq!(row["b"], format!("b{i}"));
            assert!(hits.insert(i.to_owned()));
        }
        offset += rows.len();
        if offset == page["total"].as_u64().unwrap() as usize {
            break;
        }
        assert!(!rows.is_empty());
    }
    eprintln!("M7 known pairs: {}/140, false positives: 0", hits.len());
    assert!(hits.len() >= 130);
}

use serde_json::{Value, json};
use sft_dataset_studio::{
    core::{Dataset, Example},
    validator::*,
};

fn doc() -> Value {
    json!({"record":"example","schema_version":1,"id":"e","dataset_id":"d","turns":[
        {"id":"u","scope":"main","role":"user","blocks":[{"id":"q","version":1,"kind":"text","data":{"text":"[u]"}}]},
        {"id":"a","scope":"main","role":"assistant","blocks":[{"id":"r","version":1,"kind":"text","data":{"text":"[a]"}}]}
    ]})
}
fn check(v: &Value, p: Preset) -> Findings {
    validate_json(&serde_json::to_vec(v).unwrap(), "d", &Profile::preset(p))
}
fn has(r: &Findings, code: &str) -> bool {
    r.issues.iter().any(|d| d.code == code)
}
fn get<'a>(r: &'a Findings, code: &str) -> &'a Diagnostic {
    r.issues
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("{code} absent in {r:?}"))
}
fn generation() -> Value {
    json!({"origin":"synthetic","provider":"fixture","model_id":"stub","generated_at":"2026-03-01T10:00:00Z","parameters":{},"source_example_id":"old","review_status":"approved"})
}
fn thinking(p: Value) -> Value {
    let mut v = doc();
    v["turns"][1]["blocks"].as_array_mut().unwrap().insert(0,json!({"id":"b","kind":"thinking","version":1,"data":{"text":"[fixture]","channel":"c","provenance":p}}));
    v
}
#[test]
fn ordinary_sft_is_clean_and_belongs_to_parent() {
    let v = doc();
    let r = check(&v, Preset::General);
    assert!(r.issues.is_empty(), "{r:?}");
    assert_eq!(r.facts.characters, 6);
    let e = Example::from_json(&v.to_string()).unwrap();
    assert!(has(
        &validate_example(&e, "other", &Profile::default()),
        "STR007"
    ));
}
#[test]
fn empty_user_and_assistant_are_located() {
    for (i, id, code) in [(0, "q", "TXT001"), (1, "r", "TXT002")] {
        let mut v = doc();
        v["turns"][i]["blocks"][0]["data"]["text"] = json!(" \n\t");
        let r = check(&v, Preset::General);
        let d = get(&r, code);
        assert_eq!(d.block_id.as_deref(), Some(id));
        assert_eq!(d.level, Level::Error);
        assert_eq!(d.dataset_id, "d");
        assert_eq!(d.example_id.as_deref(), Some("e"));
        assert_eq!(v.pointer(&d.pointer).unwrap(), " \n\t");
        if i == 1 {
            assert!(r.facts.unanswered)
        }
    }
}
#[test]
fn empty_thinking_is_distinct_from_empty_reply() {
    let mut v = thinking(json!({"origin":"manual"}));
    v["turns"][1]["blocks"][0]["data"]["text"] = json!("");
    let r = check(&v, Preset::General);
    assert!(has(&r, "TXT003") && !has(&r, "TXT002"));
}
#[test]
fn unfamiliar_block_and_future_version_are_opaque_but_damaged_known_blocks_fail() {
    for (kind, version) in [("vendor", 1), ("text", 2), ("text", 1)] {
        let mut v = doc();
        v["turns"][1]["blocks"][0] =
            json!({"kind":kind,"version":version,"id":"b","data":[9007199254740993_u64]});
        let r = check(&v, Preset::General);
        if kind == "text" && version == 1 {
            assert_eq!(get(&r, "STR009").level, Level::Error)
        } else {
            assert_eq!(get(&r, "STR010").level, Level::Info);
            assert!(r.facts.opaque);
            assert!(!r.issues.iter().any(|d| d.level == Level::Error));
        }
    }
}
#[test]
fn shapes_schema_ids_and_metadata_are_checked() {
    for (pointer, value, code) in [
        ("/turns/0/blocks/0/id", json!("u"), "STR006"),
        ("/turns/1/id", json!("u"), "STR006"),
        ("/turns/1/id", json!("  "), "STR005"),
        ("/turns/0/scope", json!("invalid"), "STR004"),
        ("/turns/0/blocks", json!(false), "STR004"),
        ("/schema_version", json!(2), "STR002"),
        ("/turns", json!([]), "STR011"),
        ("/turns/0/blocks", json!([]), "STR012"),
    ] {
        let mut v = doc();
        *v.pointer_mut(pointer).unwrap() = value;
        let r = check(&v, Preset::General);
        assert_eq!(get(&r, code).pointer, pointer);
    }
    let mut v = doc();
    v["turns"][0]["meta"] = json!(["bad"]);
    assert_eq!(
        get(&check(&v, Preset::General), "STR008")
            .turn_id
            .as_deref(),
        Some("u")
    );
    v["turns"][0]["meta"] = json!({"nested":[null,""]});
    assert!(has(&check(&v, Preset::General), "TXT007"));
    v["turns"][1].as_object_mut().unwrap().remove("role");
    assert_eq!(
        get(&check(&v, Preset::General), "STR003").pointer,
        "/turns/1/role"
    );
}
#[test]
fn raw_invalid_json_utf8_surrogates_and_duplicate_keys() {
    for (raw, code) in [
        (&b"{broken"[..], "STR001"),
        (&b"\xff"[..], "TXT006"),
        (br#"{"x":"\ud800"}"#, "TXT006"),
        (br#"{"x":1,"x":2}"#, "STR001"),
    ] {
        assert!(
            has(&validate_json(raw, "d", &Profile::default()), code),
            "{raw:?}"
        )
    }
}
#[test]
fn provenance_origins_are_kept_separate_and_reproducible() {
    for p in [
        json!({"origin":"recorded"}),
        json!({"origin":"manual"}),
        generation(),
    ] {
        let v = thinking(p.clone());
        let r = check(&v, Preset::General);
        assert!(r.issues.is_empty(), "{r:?}");
        assert_eq!(r.facts.origins[p["origin"].as_str().unwrap()], 1);
        assert_eq!(r.facts.unapproved, 0);
    }
}
#[test]
fn all_missing_synthetic_fields_identified_without_editing() {
    let v = thinking(json!({"origin":"synthetic"}));
    let r = check(&v, Preset::General);
    assert_eq!(r.issues.len(), 6);
    for code in ["PRV004", "PRV005", "PRV006", "PRV007", "PRV008", "PRV009"] {
        let d = get(&r, code);
        assert_eq!(d.level, Level::Error);
        assert_eq!(d.block_id.as_deref(), Some("b"));
        assert!(d.pointer.starts_with("/turns/1/blocks/0/data/provenance/"));
    }
}
#[test]
fn malformed_and_unapproved_synthetic_fields() {
    for (field, val, code) in [
        ("generated_at", json!("2026-02-31T02:00:00Z"), "PRV007"),
        ("parameters", json!(null), "PRV008"),
        ("review_status", json!("unchecked"), "PRV009"),
        ("provider", json!(" "), "PRV004"),
        ("model_id", json!(""), "PRV005"),
        ("source_example_id", json!(false), "PRV006"),
        ("review_status", json!("pending"), "PRV010"),
        ("review_status", json!("rejected"), "PRV011"),
    ] {
        let mut p = generation();
        p[field] = val;
        let r = check(&thinking(p), Preset::Reasoning);
        assert!(get(&r, code).pointer.ends_with(field));
        if matches!(code, "PRV010" | "PRV011") {
            assert_eq!(r.facts.unapproved, 1)
        }
    }
}
#[test]
fn unknown_origin_preserved_and_absence_distinguished() {
    let mut v = thinking(json!({"origin":"future","n":9007199254740993_u64}));
    let e = Example::from_json(&v.to_string()).unwrap();
    let before = e.to_json().unwrap();
    let r = validate_example(&e, "d", &Profile::default());
    assert_eq!(get(&r, "PRV002").level, Level::Warning);
    assert_eq!(r.facts.origins["unknown"], 1);
    assert_eq!(e.to_json().unwrap(), before);
    v["turns"][1]["blocks"][0]["data"]
        .as_object_mut()
        .unwrap()
        .remove("provenance");
    assert_eq!(
        get(&check(&v, Preset::Reasoning), "PRV001").level,
        Level::Warning
    );
}
fn tool() -> Value {
    let mut v = doc();
    v["turns"][1]["blocks"] = json!([{"id":"c","kind":"tool_call","version":1,"data":{"name":"stub","call_id":"c","arguments":{},"schema":{"type":"object"}}}]);
    v["turns"].as_array_mut().unwrap().push(json!({"id":"tool","role":"tool","scope":"main","blocks":[{"id":"result","kind":"tool_result","version":1,"data":{"call_id":"c","output":null}}]}));
    v
}
#[test]
fn missing_result_or_orphan_and_profile_severity() {
    let mut v = tool();
    v["turns"][2]["blocks"][0]["data"]["call_id"] = json!("orphan");
    let r = check(&v, Preset::General);
    assert_eq!(get(&r, "TOOL006").level, Level::Warning);
    assert_eq!(get(&r, "TOOL007").block_id.as_deref(), Some("result"));
    assert!(r.facts.invalid_tools);
    assert_eq!(
        get(&check(&v, Preset::Agentic), "TOOL006").level,
        Level::Error
    );
}
#[test]
fn duplicate_calls_and_duplicate_results() {
    for (i, code) in [(1, "TOOL002"), (2, "TOOL008")] {
        let mut v = tool();
        let mut b = v["turns"][i]["blocks"][0].clone();
        b["id"] = json!("other");
        v["turns"][i]["blocks"].as_array_mut().unwrap().push(b);
        assert_eq!(
            get(&check(&v, Preset::General), code).block_id.as_deref(),
            Some("other")
        );
    }
}
#[test]
fn reverse_parallel_and_sequential_calls_are_valid() {
    let mut v = tool();
    for i in [1, 2] {
        let mut b = v["turns"][i]["blocks"][0].clone();
        b["data"]["call_id"] = json!("d");
        b["id"] = json!(format!("second-{i}"));
        v["turns"][i]["blocks"]
            .as_array_mut()
            .unwrap()
            .insert(usize::from(i == 1), b);
    }
    let r = check(&v, Preset::Agentic);
    assert!(r.issues.is_empty(), "{r:?}");
    let e = Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    assert!(
        !validate_example(&e, "d1", &Profile::preset(Preset::Agentic))
            .facts
            .invalid_tools
    );
}
#[test]
fn incorrect_result_order() {
    let mut v = tool();
    v["turns"].as_array_mut().unwrap().swap(1, 2);
    assert!(has(&check(&v, Preset::Agentic), "TOOL009"));
}
#[test]
fn tool_schema_and_fields_are_diagnostic_only() {
    for (key, value, code) in [
        ("name", json!(" "), "TOOL003"),
        ("call_id", json!(""), "TOOL001"),
        (
            "schema",
            json!({"properties":{"nested":{"type":"invalid"}}}),
            "TOOL005",
        ),
        ("arguments", json!([]), "TOOL013"),
    ] {
        let mut v = tool();
        v["turns"][1]["blocks"][0]["data"][key] = value;
        assert!(has(&check(&v, Preset::General), code), "{key}");
    }
    let mut v = tool();
    v["turns"][1]["blocks"][0]["data"]
        .as_object_mut()
        .unwrap()
        .remove("arguments");
    assert!(has(&check(&v, Preset::General), "TOOL004"));
}
#[test]
fn limits_count_code_points_and_allow_individual_settings() {
    let mut v = doc();
    v["turns"][1]["blocks"][0]["data"]["text"] = json!("🧩🧩🧩🧩");
    let e = Example::from_json(&v.to_string()).unwrap();
    let mut p = Profile {
        kind: Preset::Custom,
        message_limit: 4,
        example_limit: 6,
        ..Default::default()
    };
    let r = validate_example(&e, "d", &p);
    assert!(r.facts.long && !has(&r, "TXT004"));
    p.message_limit = 3;
    p.rules.insert("SET002".into(), Level::Off);
    p.rules.insert("TXT004".into(), Level::Error);
    let r = validate_example(&e, "d", &p);
    assert!(!has(&r, "SET002"));
    assert_eq!(get(&r, "TXT004").level, Level::Error);
    assert!(p.valid());
    p.rules.insert("no".into(), Level::Off);
    assert!(!p.valid());
}
#[test]
fn profiles_and_explainable_sequences() {
    assert!(has(&check(&doc(), Preset::Reasoning), "DIA009"));
    assert!(has(&check(&doc(), Preset::Agentic), "TOOL012"));
    let mut v = doc();
    let mut another = v["turns"][1].clone();
    another["id"] = json!("two");
    another["blocks"][0]["id"] = json!("second");
    v["turns"].as_array_mut().unwrap().push(another);
    let r = check(&v, Preset::General);
    assert!(has(&r, "TXT005") && has(&r, "DIA002"));
    v["turns"][2]["scope"] = json!("history");
    v["turns"][1]["blocks"][0]["data"]["text"] = json!("xx\nxx\nxx");
    let r = check(&v, Preset::General);
    assert!(has(&r, "DIA005") && has(&r, "TXT008"));
    v["turns"].as_array_mut().unwrap().swap(0, 1);
    let r = check(&v, Preset::General);
    assert!(has(&r, "DIA001") && has(&r, "DIA003"));
}
#[test]
fn codes_unique_and_dataset_header_checked() {
    let mut codes = std::collections::BTreeSet::new();
    for r in RULES {
        assert!(codes.insert(r.code));
        assert!(!r.title.is_empty() && !r.description.is_empty() && !r.suggestion.is_empty());
    }
    let mut d = Dataset::new("x");
    d.example_count = Some(1);
    assert_eq!(validate_dataset(&d, Some(0), &Profile::default()).len(), 2);
    assert!(
        validate_json(d.to_json().unwrap().as_bytes(), &d.id, &Profile::default())
            .issues
            .is_empty()
    );
}

#[test]
fn repeated_answers_are_located_after_thinking_and_kept_separate_from_history() {
    let mut v = thinking(json!({"origin":"manual"}));
    let mut turn = v["turns"][1].clone();
    turn["id"] = json!("other");
    turn["blocks"][0]["id"] = json!("other-reason");
    turn["blocks"][1]["id"] = json!("other-text");
    v["turns"].as_array_mut().unwrap().push(turn);
    let r = check(&v, Preset::Reasoning);
    assert_eq!(get(&r, "TXT005").block_id.as_deref(), Some("other-text"));
    v["turns"][2]["scope"] = json!("history");
    let r = check(&v, Preset::Reasoning);
    assert!(!has(&r, "TXT005"));
    assert_eq!(get(&r, "DIA005").level, Level::Warning);
}

#[test]
fn missing_tool_data_carries_precise_code_and_pointer() {
    for (i, field, code) in [
        (1, "call_id", "TOOL001"),
        (1, "name", "TOOL003"),
        (1, "arguments", "TOOL004"),
        (2, "output", "TOOL014"),
    ] {
        let mut v = tool();
        v["turns"][i]["blocks"][0]["data"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        let r = check(&v, Preset::General);
        assert!(r.facts.invalid_tools);
        assert_eq!(
            get(&r, code).pointer,
            format!("/turns/{i}/blocks/0/data/{field}")
        );
    }
}

#[test]
fn order_and_metadata_rules_preserve_legitimate_zero_and_false() {
    let mut v = thinking(json!({"origin":"manual","provider":"fixture"}));
    v["meta"] = json!({"n":0,"f":false});
    v["turns"][0]["meta"] = json!({"empty":[null," ",{}]});
    v["turns"][1]["blocks"].as_array_mut().unwrap().reverse();
    let r = check(&v, Preset::Reasoning);
    let m: Vec<_> = r.issues.iter().filter(|d| d.code == "TXT007").collect();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].pointer, "/turns/0/meta");
    assert_eq!(get(&r, "TXT009").block_id.as_deref(), Some("b"));
    assert_eq!(get(&r, "PRV013").level, Level::Warning);
}

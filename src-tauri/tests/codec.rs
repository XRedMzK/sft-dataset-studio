use serde_json::Value;
use sft_dataset_studio::core::*;

const DATASET: &str = include_str!("../../docs/schema/dataset.json");
const EXAMPLE: &str = include_str!("../../docs/schema/example.json");

fn value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}

#[test]
fn scope_parsing_preserves_the_v1_values_and_error_path() {
    for (name, scope) in [("history", Scope::History), ("main", Scope::Main)] {
        assert_eq!(name.parse::<Scope>(), Ok(scope));
        assert_eq!(Scope::try_from(name), Ok(scope));
        assert_eq!(scope.as_str(), name);
    }
    for name in ["", "Main", "history ", "other"] {
        let error = name.parse::<Scope>().unwrap_err();
        assert!(matches!(&error, CoreError::Invalid { path, .. } if path == "/scope"));
        assert_eq!(Scope::try_from(name), Err(error));
    }
}

#[test]
fn approved_v1_fixtures_preserve_absent_fields_and_numbers() {
    let d = Dataset::from_json(DATASET).unwrap();
    let e = Example::from_json(EXAMPLE).unwrap();
    assert_eq!(d.id, e.dataset_id);
    assert_eq!(d.created_at, None);
    assert_eq!(value(&d.to_json().unwrap()), value(DATASET));
    assert_eq!(value(&e.to_json().unwrap()), value(EXAMPLE));
    assert_eq!(
        serde_json::from_str::<Example>(&serde_json::to_string(&e).unwrap()).unwrap(),
        e
    );
    assert_eq!(e.turns.len(), 7);
    assert_eq!(e.blocks().count(), 12);
    assert!(
        matches!(&e.turns[4].blocks[0].content, Content::Thinking(t) if t.provenance.is_none())
    );
    assert_eq!(e.turns[2].role, None);
    assert_eq!(e.turns[0].role, Some(Role::System));
}

#[test]
fn opaque_values_are_preserved_even_if_the_kind_is_known_in_v1() {
    for data in [
        "null",
        r#""строка""#,
        "false",
        "[1,2,null]",
        "1.23000000000000000000000001234e+2000",
        r#"{"$serde_json::private::Number":"txt","n":99999999999999999999999999999999999999}"#,
    ] {
        let raw = format!(
            r#"{{"id":"b","kind":"thinking","version":2,"data":{data},"meta":{{"k":{data}}},"new":{data}}}"#
        );
        let b = Block::from_json(&raw).unwrap();
        assert!(matches!(&b.content, Content::Opaque{data: v, ..} if v.as_str()==data));
        let out = b.to_json().unwrap();
        assert!(out.contains(data));
        assert_eq!(Block::from_json(&out).unwrap(), b);
    }
}

#[test]
fn nested_duplicate_keys_are_rejected_before_decode_with_an_escaped_path() {
    let raw = r#"{"id":"x","kind":"unknown","version":1,"data":{"a/b~":[{"x":1,"\u0078":2}]}}"#;
    let err = Block::from_json(raw).unwrap_err();
    assert!(matches!(err, CoreError::Invalid{path,..} if path == "/data/a~1b~0/0/x"));
    assert!(Json::parse(r#"{"x":1,"x":1}"#).is_err());
    assert!(Dataset::from_json(&DATASET.replace("\"d1\"", "\"d1\",\"id\":\"d2\"")).is_err());
}

#[test]
fn unknown_role_unknown_kind_and_unknown_origin_survive() {
    let raw = r#"{"id":"t","role":"observer","scope":"history","blocks":[
        {"id":"b","kind":"vendor.audio","version":1,"data":{"key":[1,2]}},
        {"id":"z","kind":"thinking","version":1,"data":{"text":"","provenance":{"origin":"vendor","custom":true}}}
    ]}"#;
    let turn = Turn::from_json(raw).unwrap();
    assert!(matches!(turn.role, Some(Role::Other(_))));
    assert_eq!(value(&turn.to_json().unwrap()), value(raw));
}

#[test]
fn versions_and_wrong_envelopes_fail_at_record_boundary() {
    let future = DATASET.replace("\"schema_version\": 1", "\"schema_version\": 2");
    assert_eq!(
        Dataset::from_json(&future),
        Err(CoreError::UnsupportedVersion(2))
    );
    assert!(Example::from_json(DATASET).is_err());
    assert!(Dataset::from_json(EXAMPLE).is_err());
    assert!(Example::from_json(&format!("{EXAMPLE}[]")).is_err());
    assert!(Dataset::from_json(&DATASET.replace("\"d1\"", "\"\"")).is_err());
    assert!(Turn::from_json(r#"{"id":"t","scope":"history","blocks":[]}"#).is_err());
    assert!(Turn::from_json(r#"{"id":"t","scope":"other","blocks":[],"role":null}"#).is_err());
}

#[test]
fn malformed_known_payloads_do_not_become_opaque() {
    for (kind, data) in [
        ("text", "null"),
        ("summary", "{}"),
        ("context", r#"{"text":1}"#),
        ("thinking", r#"{"text":"","channel":false}"#),
        (
            "thinking",
            r#"{"text":"","provenance":{"origin":"synthetic"}}"#,
        ),
        ("tool_call", r#"{"call_id":"c","name":"stub"}"#),
        ("tool_result", r#"{"call_id":"c"}"#),
    ] {
        let raw = format!(r#"{{"id":"b","kind":"{kind}","version":1,"data":{data}}}"#);
        assert!(Block::from_json(&raw).is_err(), "{raw}");
    }
    let raw = EXAMPLE.replace(r#""text": "[thinking]""#, r#""text": null"#);
    let err = Example::from_json(&raw).unwrap_err();
    assert!(matches!(err,CoreError::Invalid{path,..} if path == "/turns/4/blocks/0/data/text"));
}

#[test]
fn duplicate_ids_and_shadowing_extensions_fail_without_overwrite() {
    for id in ["b1", "t1"] {
        let raw = EXAMPLE.replace("\"b2\"", &format!("\"{id}\""));
        assert!(matches!(
            Example::from_json(&raw),
            Err(CoreError::DuplicateId { .. })
        ));
    }
    let mut d = Dataset::new("");
    d.extra.insert("tags".into(), Json::parse("[]").unwrap());
    assert!(d.to_json().is_err());
    let mut b = Block::text("value");
    if let Content::Text(v) = &mut b.content {
        v.extra.insert("text".into(), Json::parse("0").unwrap());
    }
    assert!(b.to_json().is_err());
}

#[test]
fn timestamps_and_optional_empty_values_are_not_rewritten() {
    let raw = r#"{"id":"d","name":"","record":"dataset","schema_version":1,
        "created_at":"2026-01-02T03:04:05.100+03:00","tags":[],"description":"","meta":{},"example_count":0}"#;
    let dataset = Dataset::from_json(raw).unwrap();
    assert_eq!(value(&dataset.to_json().unwrap()), value(raw));
    assert!(Dataset::from_json(&raw.replace("2026-01-02", "2026-13-02")).is_err());
}

#[test]
fn raw_values_cannot_bypass_duplicate_detection_through_serde() {
    assert!(serde_json::from_str::<Json>(r#"{"a":[{"x":1,"x":2}]}"#).is_err());
    let broken = EXAMPLE.replace(r#""n": 1"#, r#""n": 1, "n": 3"#);
    assert!(serde_json::from_str::<Example>(&broken).is_err());
}

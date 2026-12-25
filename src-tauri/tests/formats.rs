use sft_dataset_studio::{core::*, formats::*};
fn import(kind: Kind, s: &str) -> Example {
    let d = Dataset::new("source");
    let p = Profile::detect(&serde_json::from_str(s).unwrap()).unwrap();
    assert_eq!(p.kind, kind);
    p.import(s, &d).unwrap().example
}
fn project(e: &Example, kind: Kind) -> String {
    Profile::new(kind)
        .export(e, None, Strategy::Simplify)
        .unwrap()
        .json
}
#[test]
fn messages_parts_channels_parallel_calls_and_unknown_fields() {
    let e = import(
        Kind::Messages,
        r#"{"id":"u","metadata":{"big":900719925474099300001},"tags":["💠"],"messages":[
    {"role":"user","content":[{"type":"text","text":"[0]"},{"type":"image","x":1.300000000000000007}]},
    {"role":"assistant","content":"[1]","channel":"analysis"},
    {"role":"assistant","reasoning_content":"[2]","content":null,"tool_calls":[
    {"id":"a","type":"function","x":[3],"function":{"name":"noop","arguments":"{\"x\":9007199254740993}","y":true}},
    {"id":"b","type":"function","function":{"name":"noop","arguments":{}}}]},
    {"role":"tool","tool_call_id":"b","content":{"ok":true}},
    {"role":"tool","tool_call_id":"a","content":"[]"},
    {"role":"assistant","content":"[3]","channel":"final","other":{"n":3}}
    ],"extra":1.2345678901234567890123456}"#,
    );
    assert_eq!(e.id, "u");
    assert_eq!(e.turns.len(), 6);
    assert!(matches!(
        e.turns[0].blocks[1].content,
        Content::Opaque { .. }
    ));
    assert!(
        matches!(&e.turns[1].blocks[0].content,Content::Thinking(v) if v.channel.as_deref()==Some("analysis"))
    );
    assert_eq!(sft_dataset_studio::validator::broken_links(&e), 0);
    let json = project(&e, Kind::Messages);
    for f in [
        "900719925474099300001",
        "💠",
        "1.2345678901234567890123456",
        r#""x":[3]"#,
        r#""y":true"#,
        "9007199254740993",
        "other",
        "final",
    ] {
        assert!(json.contains(f), "{f}")
    }
    assert!(e.to_json().unwrap().contains("1.300000000000000007"));
}
#[test]
fn prompt_strings_and_conversational_completion() {
    let mut e = import(Kind::Prompt, r#"{"prompt":"α","completion":"β","size":90}"#);
    let p = Profile::new(Kind::Prompt);
    let out = p.export(&e, None, Strategy::Strict).unwrap();
    assert!(!out.report.blocked());
    assert!(out.report.authorize(false).is_err());
    out.report.authorize(true).unwrap();
    assert!(out.json.contains(r#""prompt":"α""#));
    e.turns.push(e.turns[0].clone());
    assert!(p.compatibility(&e, Strategy::Strict).blocked());
    let e = import(
        Kind::Prompt,
        r#"{"prompt":[{"role":"system","content":"[0]"},{"role":"user","content":"[1]"}],"completion":[{"role":"assistant","content":"[2]"}]}"#,
    );
    assert_eq!(e.turns.len(), 3);
    assert!(project(&e, Kind::Prompt).contains("system"));
}
#[test]
fn share_system_tools_function_and_conversations_variants() {
    let source = r#"{"system":"[s]","tools":[{"name":"noop"}],"conversations":[{"from":"human","value":"[u]","attr":8},{"from":"gpt","value":null,"function_call":{"name":"noop","arguments":{"q":2},"field":9}},{"from":"observation","value":"[r]"}],"ext":"β"}"#;
    let e = import(Kind::Share, source);
    assert_eq!(e.turns[0].role, Some(Role::System));
    assert_eq!(e.turns[1].role, Some(Role::User));
    let out = project(&e, Kind::Share);
    for f in [
        "system",
        "tools",
        "human",
        "gpt",
        "function_call",
        "attr",
        "field",
        "observation",
        "β",
    ] {
        assert!(out.contains(f), "{f}")
    }
    let e2 = import(Kind::Share, &out);
    assert_eq!(sft_dataset_studio::validator::broken_links(&e2), 0);
    let e3 = import(Kind::Conversations, &project(&e, Kind::Conversations));
    assert_eq!(e3.turns.len(), 4);
    let e4 = Profile::new(Kind::Conversations)
        .import(source, &Dataset::new("d"))
        .unwrap();
    assert_eq!(e4.example.turns[2].role, Some(Role::Assistant));
}
#[test]
fn structured_text_is_deterministic_unmarked_text_is_rejected() {
    let e = import(
        Kind::Text,
        r#"{"text":"<|im_start|>user\n[1]\n[2]<|im_end|>\n<|im_start|>assistant\n[3]<|im_end|>"}"#,
    );
    let e2 = import(Kind::Text, &project(&e, Kind::Text));
    assert_eq!(e2.turns.len(), 2);
    assert!(matches!(&e2.turns[0].blocks[0].content,Content::Text(t) if t.text=="[1]\n[2]"));
    for s in [
        r#"{"text":"plain"}"#,
        r#"{"text":"[{}]"}"#,
        r#"{"text":"[]","text":"[]"}"#,
    ] {
        assert!(
            Profile::new(Kind::Text)
                .import(s, &Dataset::new("d"))
                .is_err()
        );
    }
}
#[test]
fn custom_mapping_supports_role_names_fields_and_channels_and_rejects_collisions() {
    let p = Profile {
        kind: Kind::Custom,
        mapping: Some(Mapping {
            messages: "items".into(),
            role: "who".into(),
            content: "msg".into(),
            user: "reader".into(),
            assistant: "writer".into(),
            channel: "mode".into(),
            thinking: "plan".into(),
            ..Default::default()
        }),
    };
    let json =
        r#"{"items":[{"who":"reader","msg":"[a]"},{"who":"writer","msg":"[b]","mode":"plan"}]}"#;
    let e = p.import(json, &Dataset::new("x")).unwrap().example;
    assert_eq!(e.turns[0].role, Some(Role::User));
    assert!(matches!(e.turns[1].blocks[0].content, Content::Thinking(_)));
    let out = p.export(&e, None, Strategy::Simplify).unwrap();
    for s in ["items", "who", "writer", "msg", "plan"] {
        assert!(out.json.contains(s))
    }
    let mut bad = p.fields().unwrap();
    bad.role = bad.content.clone();
    assert!(bad.validate().is_err());
    bad.role = "tool_calls".into();
    assert!(bad.validate().is_err());
}
#[test]
fn extension_recovers_exact_v1_for_all_profiles_and_detects_edited_projection() {
    let e = Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap();
    let mut d = Dataset::new("header");
    d.id.clone_from(&e.dataset_id);
    for k in [
        Kind::Messages,
        Kind::Conversations,
        Kind::Text,
        Kind::Prompt,
        Kind::Share,
        Kind::Native,
    ] {
        let p = Profile::new(k);
        let projection = p.export(&e, Some(&d), Strategy::Extended).unwrap();
        projection.report.authorize(false).unwrap();
        let data = p.import(&projection.json, &d).unwrap();
        assert_eq!(data.example, e);
        if k == Kind::Native {
            continue;
        }
        assert_eq!(data.header, Some(d.clone()));
        let edited = projection.json.replacen('{', r#"{"new":5,"#, 1);
        assert!(matches!(
            p.import(&edited, &d),
            Err(FormatError::Field("extensionChanged"))
        ));
        let report = p.compatibility(&e, Strategy::Strict);
        assert!(report.unsupported > 0 && report.converted > 0 && report.risk > 0);
        assert!(report.authorize(true).is_err());
    }
}
#[test]
fn structural_collisions_cannot_silently_overwrite_extra_data() {
    let e = import(Kind::Messages, r#"{"messages":[],"conversations":"extra"}"#);
    let p = Profile::new(Kind::Share);
    let out = p.export(&e, None, Strategy::Simplify).unwrap();
    assert!(out.report.blocked());
    let out = p.export(&e, None, Strategy::Extended).unwrap();
    out.report.authorize(false).unwrap();
    assert_eq!(p.import(&out.json, &Dataset::new("d")).unwrap().example, e);
}

#[test]
fn structured_analysis_parts_and_nullable_columns_do_not_invent_provenance() {
    let e = import(
        Kind::Messages,
        r#"{"messages":[
      {"role":"assistant","channel":"analysis","content":["[0]",{"type":"text","text":"[1]","locale":"ru"}]},
      {"role":"assistant","channel":null,"reasoning_content":null,"content":[{"type":"thinking","thinking":"[2]"},{"type":"text","text":"[3]"}]}
    ]}"#,
    );
    for b in &e.turns[0].blocks {
        assert!(
            matches!(&b.content,Content::Thinking(v) if v.channel.as_deref()==Some("analysis") && v.provenance.is_none())
        );
    }
    assert!(matches!(&e.turns[1].blocks[0].content,Content::Thinking(v) if v.text=="[2]"));
    assert!(e.to_json().unwrap().contains(r#""reasoning_content":null"#));
    let input = r#"{"text":"[{\"role\":\"assistant\",\"role\":\"user\",\"content\":\"[0]\"}]"}"#;
    assert!(
        Profile::new(Kind::Text)
            .import(input, &Dataset::new("x"))
            .is_err()
    );
}
#[test]
fn malformed_arguments_cannot_silence_a_blocking_finding() {
    let input = r#"{"messages":[{"role":"assistant","function_call":{"call_id":"f","name":"noop","arguments":"{"}},{"role":"tool","tool_call_id":"f","content":"[0]"}]}"#;
    let p = Profile::new(Kind::Messages);
    let r = p.import(input, &Dataset::new("d")).unwrap();
    let mut report = r.report;
    report.merge(p.compatibility(&r.example, Strategy::Strict));
    assert!(report.blocked());
    assert_eq!(report.issues["ARGUMENTS"].level, "error");
    assert!(report.authorize(true).is_err());
}

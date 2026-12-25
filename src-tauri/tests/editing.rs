use sft_dataset_studio::core::*;

fn fixture() -> Example {
    Example::from_json(include_str!("../../docs/schema/example.json")).unwrap()
}

fn extended() -> Example {
    Example::from_json(include_str!("../../docs/schema/example-extended.json")).unwrap()
}

fn generation(example: &Example) -> &Generation {
    let block = example.blocks().find(|b| b.id == "explanation").unwrap();
    let Content::Thinking(t) = &block.content else {
        panic!("expected thinking")
    };
    let Some(Provenance::Synthetic(g)) = &t.provenance else {
        panic!("expected synthetic")
    };
    g
}

#[test]
fn constructors_assign_independent_ids_dates_and_empty_collections() {
    let mut d = Dataset::new("Тест");
    assert_ne!(d.id, Dataset::new("Тест").id);
    assert_eq!(d.created_at, d.updated_at);
    assert!(d.created_at.is_some());
    assert_eq!(d.example_count, Some(0));
    d.description = Some("Описание".into());
    d.tags = Some(vec!["тег".into(), "タグ".into()]);
    d.rename("Новое имя");
    assert_eq!(d.name, "Новое имя");
    assert_eq!(Dataset::from_json(&d.to_json().unwrap()).unwrap(), d);
    let e = d.new_example();
    assert_eq!(e.dataset_id, d.id);
    assert_ne!(e.id, d.new_example().id);
    assert_eq!(e.created_at, e.updated_at);
    assert!(e.created_at.is_some() && e.turns.is_empty());
    assert_eq!(Example::from_json(&e.to_json().unwrap()).unwrap(), e);
}

#[test]
fn insert_move_remove_turns_and_set_custom_roles_without_sorting() {
    let mut e = Dataset::new("").new_example();
    let first = Turn::new(Scope::Main, Some(Role::Assistant));
    let second = Turn::new(Scope::History, None);
    e.insert_turn(0, first.clone()).unwrap();
    e.insert_turn(0, second.clone()).unwrap();
    e.move_turn(&second.id, 1).unwrap();
    assert_eq!(e.turns, [first.clone(), second.clone()]);
    e.set_role(&second.id, Some(Role::Other("critic".into())))
        .unwrap();
    e.set_scope(&second.id, Scope::Main).unwrap();
    assert_eq!(e.turns[1].role, Some(Role::Other("critic".into())));
    assert_eq!(e.turns[1].scope, Scope::Main);
    assert_eq!(e.remove_turn(&first.id).unwrap(), first);
    assert_eq!(e.turns.len(), 1);
}

#[test]
fn move_blocks_between_turns_preserves_opaque_fields_metadata_and_ids() {
    let mut e = fixture();
    let mut block = Block::text("一\nдва");
    block.meta = Some(Object::from([(
        "x".into(),
        Json::parse("[1,null]").unwrap(),
    )]));
    e.insert_block("t4", 2, block.clone()).unwrap();
    e.move_block(&block.id, "t4", 0).unwrap();
    assert_eq!(e.turns[3].blocks[0], block);
    let opaque = e.turns[3].blocks[2].clone();
    e.move_block("b6", "t1", 0).unwrap();
    assert_eq!(e.turns[0].blocks[0], opaque);
    e.move_block("b6", "t1", 1).unwrap();
    assert_eq!(e.turns[0].blocks[1], opaque);
    assert_eq!(e.remove_block(&block.id).unwrap(), block);
    assert_eq!(e.blocks().count(), 12);
}

#[test]
fn invalid_edits_do_not_change_fields_order_or_modification_time() {
    let mut e = fixture();
    let before = e.clone();
    assert!(e.move_turn("t1", 7).is_err());
    assert!(e.move_turn("missing", 0).is_err());
    assert!(e.remove_turn("missing").is_err());
    assert!(e.insert_turn(8, Turn::new(Scope::Main, None)).is_err());
    assert!(e.insert_turn(0, e.turns[1].clone()).is_err());
    assert!(
        e.insert_block("t1", 0, e.turns[1].blocks[0].clone())
            .is_err()
    );
    assert!(e.insert_block("t1", 2, Block::text("")).is_err());
    assert!(e.insert_block("missing", 0, Block::text("")).is_err());
    assert!(e.remove_block("missing").is_err());
    assert!(e.move_block("b1", "t1", 1).is_err());
    assert!(e.move_block("b1", "missing", 0).is_err());
    assert!(e.move_block("b1", "t4", 3).is_err());
    assert!(e.move_block("missing", "t2", 0).is_err());
    assert!(e.set_role("t2", Some(Role::Other("".into()))).is_err());
    assert!(e.set_scope("missing", Scope::History).is_err());
    assert!(e.set_text("b6", "").is_err());
    assert!(
        e.edit_block("b1", |b| {
            b.id = "other".into();
            Ok(())
        })
        .is_err()
    );
    assert!(
        e.edit_block("b1", |b| {
            b.extra.insert("meta".into(), Json::parse("null")?);
            Ok(())
        })
        .is_err()
    );
    assert_eq!(e, before);
}

#[test]
fn context_summary_and_text_are_independent() {
    let mut e = fixture();
    let prior = e.turns[0].clone();
    let context = e.turns[2].blocks[1].clone();
    e.edit_block("b3", |b| {
        b.meta = Some(Object::from([("page".into(), Json::parse("3")?)]));
        Ok(())
    })
    .unwrap();
    e.set_text("b3", "[summary-2]").unwrap();
    assert_eq!(e.turns[2].blocks[1], context);
    e.set_text("b4", "[context-2]").unwrap();
    e.set_text("b12", "[answer-2]").unwrap();
    assert_eq!(e.turns[0], prior);
    assert!(matches!(&e.turns[2].blocks[0].content,Content::Summary(t) if t.text=="[summary-2]"));
    assert!(matches!(&e.turns[2].blocks[1].content,Content::Context(t) if t.text=="[context-2]"));
    assert!(e.turns[2].blocks[0].meta.is_some());
    assert!(e.turns[6].blocks[0].extra.contains_key("extension"));
    assert_eq!(Example::from_json(&e.to_json().unwrap()).unwrap(), e);
}

#[test]
fn recorded_manual_and_synthetic_thinking_remain_distinct() {
    let mut e = extended();
    let original = e.turns[0].clone();
    assert!(
        matches!(&original.blocks[0].content,Content::Thinking(t) if matches!(t.provenance,Some(Provenance::Recorded{..})))
    );
    assert!(
        matches!(&e.turns[2].blocks[0].content,Content::Thinking(t) if matches!(t.provenance,Some(Provenance::Manual{..})))
    );
    let g = generation(&e);
    assert_eq!(g.provider, "fixture");
    assert_eq!(g.model_id, "stub-1");
    assert_eq!(g.generated_at.as_str(), "2026-12-25T13:00:00+03:00");
    assert_eq!(g.source_example_id, "e1");
    assert_eq!(
        g.parameters["options"].as_str(),
        r#"{"seed": 9007199254740993}"#
    );
    assert_eq!(g.review_status, ReviewStatus::Pending);
    let serialized = e.to_json().unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&serialized).unwrap(),
        serde_json::from_str::<serde_json::Value>(include_str!(
            "../../docs/schema/example-extended.json"
        ))
        .unwrap()
    );
    assert_eq!(Example::from_json(&serialized).unwrap(), e);
    e.set_text("manual", "[manual-2]").unwrap();
    assert_eq!(e.turns[0], original);
}

#[test]
fn replacing_a_supplied_explanation_only_changes_the_synthetic_block() {
    let mut e = extended();
    let before = e.clone();
    let mut replacement = generation(&e).clone();
    replacement.model_id = "stub-2".into();
    replacement.review_status = ReviewStatus::Approved;
    replacement.extra.clear();
    e.replace_synthetic("explanation", "[replacement]".into(), replacement)
        .unwrap();
    assert_ne!(e.updated_at, before.updated_at);
    assert_eq!(generation(&e).review_status, ReviewStatus::Pending);
    assert_eq!(generation(&e).model_id, "stub-2");
    assert_eq!(generation(&e).extra, generation(&before).extra);
    for (a, b) in e.blocks().zip(before.blocks()) {
        if a.id == "explanation" {
            assert_eq!(a.id, b.id);
            assert_eq!(a.meta, b.meta);
            assert_eq!(a.extra, b.extra);
            assert!(
                matches!(&a.content,Content::Thinking(t) if t.text=="[replacement]" && t.channel.as_deref()==Some("explanation") && t.extra.contains_key("vendor.data"))
            );
        } else {
            assert_eq!(a, b);
        }
    }
}

#[test]
fn failed_replacement_never_relabels_recorded_content_or_drops_extensions() {
    let mut e = extended();
    let old = e.clone();
    for target in ["missing", "recorded", "manual", "reply"] {
        assert!(
            e.replace_synthetic(target, String::new(), generation(&old).clone())
                .is_err()
        );
    }
    let mut conflicting = generation(&e).clone();
    conflicting
        .extra
        .insert("vendor.provenance".into(), Json::parse("null").unwrap());
    assert!(
        e.replace_synthetic("explanation", String::new(), conflicting)
            .is_err()
    );
    let mut invalid = generation(&e).clone();
    invalid.provider.clear();
    assert!(
        e.replace_synthetic("explanation", String::new(), invalid)
            .is_err()
    );
    assert!(e.set_text("recorded", "[changed]").is_err());
    assert_eq!(e, old);
}

#[test]
fn calls_resolve_by_id_with_reversed_results_and_sequential_turns() {
    let e = fixture();
    let b = e.call_for_result("b10").unwrap();
    assert_eq!(b.call_id, "B");
    assert_eq!(b.arguments.as_str(), r#""{\"n\":2}""#);
    assert_eq!(e.call_for_result("b11").unwrap().call_id, "A");
    let e = extended();
    let call = e.call_for_result("response1").unwrap();
    assert_eq!(call.call_id, "C");
    assert!(
        call.schema
            .as_ref()
            .unwrap()
            .as_str()
            .contains("properties")
    );
    assert!(call.arguments.as_str().contains("🧩"));
    assert_eq!(e.call_for_result("response2").unwrap().call_id, "D");
}

#[test]
fn unresolved_or_ambiguous_calls_are_editable_and_never_guessed() {
    let mut e = fixture();
    assert!(e.call_for_result("b1").is_err());
    assert!(e.call_for_result("missing").is_err());
    e.remove_block("b8").unwrap();
    assert!(e.call_for_result("b11").is_err());
    let mut duplicate = e.turns[4].blocks[1].clone();
    duplicate.id = "another".into();
    e.insert_block("t5", 0, duplicate).unwrap();
    assert!(e.call_for_result("b10").is_err());
    assert_eq!(Example::from_json(&e.to_json().unwrap()).unwrap(), e);
}

#[test]
fn typed_tool_edit_preserves_the_original_schema_and_extensions() {
    let mut e = extended();
    let schema = e.call_for_result("response1").unwrap().schema.clone();
    e.edit_block("call1", |block| {
        let Content::ToolCall(call) = &mut block.content else {
            unreachable!()
        };
        call.arguments = Json::parse(r#"{"new":true}"#)?;
        call.extra.insert("unknown".into(), Json::parse("[1,2]")?);
        Ok(())
    })
    .unwrap();
    let read = Example::from_json(&e.to_json().unwrap()).unwrap();
    let call = read.call_for_result("response1").unwrap();
    assert_eq!(call.arguments.as_str(), r#"{"new":true}"#);
    assert_eq!(call.extra["unknown"].as_str(), "[1,2]");
    assert_eq!(call.schema, schema);
}

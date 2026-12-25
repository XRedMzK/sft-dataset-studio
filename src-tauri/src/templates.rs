//! Empty structures only. Placeholder names are inert strings.
use crate::core::*;
pub const BUILTINS: [(&str, &str); 7] = [
    ("basic", "Basic SFT"),
    ("reasoning", "Reasoning SFT"),
    ("dialogue", "Multi-turn Dialogue"),
    ("tool", "Tool Calling"),
    ("agent", "Agentic Trajectory"),
    ("context", "Context + Summary"),
    ("final", "Thinking + Final Answer"),
];

fn turn(e: &mut Example, role: Role, blocks: Vec<Block>) {
    let mut t = Turn::new(Scope::Main, Some(role));
    t.blocks = blocks;
    e.turns.push(t);
}

pub fn builtin(key: &str) -> Option<Example> {
    if !BUILTINS.iter().any(|(id, _)| *id == key) {
        return None;
    }
    let mut e = Dataset::new("template").new_example();
    e.id = key.into();
    e.dataset_id = "template".into();
    e.created_at = None;
    e.updated_at = None;
    let blank = || Block::text("");
    if key == "context" {
        turn(
            &mut e,
            Role::System,
            vec![
                Block::new(Content::Context(Text::new(""))),
                Block::new(Content::Summary(Text::new(""))),
            ],
        );
    }
    if key == "reasoning" {
        turn(&mut e, Role::System, vec![blank()])
    }
    turn(&mut e, Role::User, vec![blank()]);
    if key == "dialogue" {
        turn(&mut e, Role::Assistant, vec![blank()]);
        turn(&mut e, Role::User, vec![blank()]);
    }
    if matches!(key, "tool" | "agent") {
        for i in 1..=if key == "agent" { 2 } else { 1 } {
            let call_id = format!("call-{i}");
            let call = ToolCall {
                call_id: call_id.clone(),
                name: format!("tool_{i}"),
                arguments: Json::parse("{}").ok()?,
                schema: None,
                extra: Object::new(),
            };
            turn(
                &mut e,
                Role::Assistant,
                vec![Block::new(Content::ToolCall(call))],
            );
            let result = ToolResult {
                call_id,
                output: Json::parse("null").ok()?,
                extra: Object::new(),
            };
            turn(
                &mut e,
                Role::Tool,
                vec![Block::new(Content::ToolResult(result))],
            );
        }
    }
    let mut answer = vec![];
    if matches!(key, "reasoning" | "final") {
        let mut v = Thinking::new(
            "",
            Some(Provenance::Manual {
                extra: Object::new(),
            }),
        );
        v.channel = Some("analysis".into());
        answer.push(Block::new(Content::Thinking(v)));
    }
    answer.push(blank());
    turn(&mut e, Role::Assistant, answer);
    for (i, t) in e.turns.iter_mut().enumerate() {
        t.id = format!("t{i}");
        for (j, b) in t.blocks.iter_mut().enumerate() {
            b.id = format!("b{i}-{j}")
        }
    }
    Some(e)
}

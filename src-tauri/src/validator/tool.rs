use super::{At, Check, Example, rules::*};
use crate::core::{Content, Role, Scope};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn inspect(c: &mut Check<'_>, e: &Example) {
    let mut calls = BTreeMap::new();
    let mut results = BTreeSet::new();
    let mut pending = BTreeSet::new();
    let mut has_call = false;
    for (i, t) in e.turns.iter().enumerate() {
        let turn = At::turn(i, t);
        for (j, b) in t.blocks.iter().enumerate() {
            let at = turn.block(j, b);
            if let Content::ToolCall(v) = &b.content {
                has_call |= t.scope == Scope::Main;
                if t.role != Some(Role::Assistant) {
                    c.issue(TOOL010, at, "/kind")
                }
                if v.call_id.trim().is_empty() {
                    c.issue(TOOL001, at, "/data/call_id")
                } else if calls.insert(v.call_id.as_str(), (i, j)).is_some() {
                    c.issue(TOOL002, at, "/data/call_id")
                }
                if v.name.trim().is_empty() {
                    c.issue(TOOL003, at, "/data/name")
                }
                // Json enforces syntax at construction. Non-object values are legal in v1.
                if !v.arguments.as_str().trim_start().starts_with('{') {
                    c.issue(TOOL013, at, "/data/arguments")
                }
                if let Some(schema) = &v.schema
                    && c.profile.level(TOOL005) != Level::Off
                {
                    // Only inspect against the embedded meta-schema. Never compile user
                    // schemas or retrieve their references.
                    match serde_json::from_str(schema.as_str()) {
                        Ok(raw) => {
                            if let Err(err) = jsonschema::draft202012::meta::validate(&raw) {
                                c.issue(
                                    TOOL005,
                                    at,
                                    &format!("/data/schema{}", err.instance_path()),
                                );
                            }
                        }
                        Err(_) => c.issue(TOOL005, at, "/data/schema"),
                    }
                }
            }
        }
    }
    for (i, t) in e.turns.iter().enumerate() {
        let turn = At::turn(i, t);
        if !pending.is_empty()
            && matches!(t.role, Some(Role::Assistant | Role::User))
            && !t
                .blocks
                .iter()
                .any(|b| matches!(b.content, Content::ToolResult(_)))
        {
            c.issue(TOOL011, turn, "/role");
        }
        for (j, b) in t.blocks.iter().enumerate() {
            let at = turn.block(j, b);
            match &b.content {
                Content::ToolCall(v) if !v.call_id.trim().is_empty() => {
                    pending.insert(v.call_id.as_str());
                }
                Content::ToolResult(v) => {
                    if t.role != Some(Role::Tool) {
                        c.issue(TOOL010, at, "/kind")
                    }
                    let id = v.call_id.as_str();
                    if id.trim().is_empty() {
                        c.issue(TOOL001, at, "/data/call_id");
                        continue;
                    }
                    if !results.insert(id) {
                        c.issue(TOOL008, at, "/data/call_id")
                    }
                    match calls.get(id) {
                        None => c.issue(TOOL007, at, "/data/call_id"),
                        Some(pos) if *pos > (i, j) => c.issue(TOOL009, at, "/data/call_id"),
                        Some(_) => {
                            pending.remove(id);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for (id, (i, j)) in calls {
        if !results.contains(id) {
            let t = &e.turns[i];
            c.issue(
                TOOL006,
                At::turn(i, t).block(j, &t.blocks[j]),
                "/data/call_id",
            );
        }
    }
    if !has_call {
        c.issue(TOOL012, At::default(), "/turns")
    }
}

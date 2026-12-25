use super::{At, Check, Example, rules::*};
use crate::core::{Content, Object, Role};
use serde_json::Value;
use std::collections::BTreeMap;

fn empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.iter().all(empty),
        Value::Object(o) => o.values().all(empty),
        _ => false,
    }
}
pub(super) fn metadata(c: &mut Check<'_>, at: At<'_>, meta: Option<&Object>) {
    if let Some(obj) = meta
        && (obj.keys().any(|k| k.trim().is_empty())
            || obj
                .values()
                .all(|v| serde_json::from_str(v.as_str()).is_ok_and(|value| empty(&value))))
    {
        c.issue(TXT007, at, "/meta");
    }
}
fn repeats(text: &str) -> bool {
    let mut previous = None;
    let mut n = 0;
    for ch in text.chars() {
        n = if previous == Some(ch) { n + 1 } else { 1 };
        previous = Some(ch);
        if n >= 16 && !ch.is_whitespace() {
            return true;
        }
    }
    let mut last = "";
    n = 0;
    for line in text.lines() {
        let line = line.trim();
        n = if line == last { n + 1 } else { 1 };
        if !line.is_empty() && n >= 3 {
            return true;
        }
        last = line;
    }
    false
}
pub(super) fn inspect(c: &mut Check<'_>, e: &Example) {
    metadata(c, At::default(), e.meta.as_ref());
    let mut seen = BTreeMap::new();
    for (i, t) in e.turns.iter().enumerate() {
        let turn = At::turn(i, t);
        metadata(c, turn, t.meta.as_ref());
        let mut length = 0;
        let mut has_body = false;
        let mut answer = false;
        let mut texts = Vec::new();
        let mut first_text = None;
        let mut blank = None;
        let mut long_at = None;
        for (j, b) in t.blocks.iter().enumerate() {
            let at = turn.block(j, b);
            metadata(c, at, b.meta.as_ref());
            let text = match &b.content {
                Content::Text(v) => {
                    if v.text.trim().is_empty() {
                        blank.get_or_insert(at);
                    } else {
                        first_text.get_or_insert(at);
                        answer = true;
                        has_body = true;
                    }
                    texts.push(v.text.as_str());
                    &v.text
                }
                Content::Thinking(v) => {
                    if v.text.trim().is_empty() {
                        c.issue(TXT003, at, "/data/text")
                    }
                    if answer && t.role == Some(Role::Assistant) {
                        c.issue(TXT009, at, "/kind")
                    }
                    &v.text
                }
                Content::Summary(v) | Content::Context(v) => {
                    if v.text.trim().is_empty() {
                        c.issue(TXT010, at, "/data/text")
                    } else {
                        has_body = true
                    }
                    &v.text
                }
                _ => {
                    has_body = true;
                    continue;
                }
            };
            length += text.chars().count();
            if length > c.profile.message_limit {
                long_at.get_or_insert(at);
            }
            if repeats(text) {
                c.issue(TXT008, at, "/data/text")
            }
        }
        let role = match &t.role {
            Some(Role::User) => Some(("user", TXT001)),
            Some(Role::Assistant) => Some(("assistant", TXT002)),
            _ => None,
        };
        if !has_body && let Some((_, rule)) = role {
            if let Some(at) = blank {
                c.issue(rule, at, "/data/text")
            } else {
                c.issue(rule, turn, "/blocks")
            }
        } else if let Some(at) = blank {
            c.issue(TXT010, at, "/data/text")
        }
        if let Some((r, _)) = role
            && let Some(at) = first_text
        {
            let first = seen.entry((t.scope.as_str(), r, texts)).or_insert(i);
            if *first != i {
                c.detail(
                    TXT005,
                    at,
                    "/data/text",
                    &format!("Первое вхождение в ходе {}.", *first + 1),
                );
            }
        }
        c.result.facts.characters += length;
        if let Some(at) = long_at {
            c.detail(
                TXT004,
                at,
                "/data/text",
                &format!("Символов {length}, порог {}.", c.profile.message_limit),
            )
        }
    }
}

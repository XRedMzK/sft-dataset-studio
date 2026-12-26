use super::{At, Check, Example, rules::*};
use crate::core::{Content, Role, Scope};

pub(super) fn inspect(c: &mut Check<'_>, e: &Example) {
    let (mut main, mut system, mut user, mut context, mut answered) =
        (false, false, false, false, false);
    let mut pending = None;
    for (i, t) in e.turns.iter().enumerate() {
        let turn = At::turn(i, t);
        if t.scope == Scope::Main {
            main = true
        } else if main {
            c.issue(DIA005, turn, "/scope")
        }
        if t.role == Some(Role::System) {
            if system {
                c.issue(DIA006, turn, "/role")
            }
            system = true;
            if t.scope == Scope::Main && (user || answered) {
                c.issue(DIA004, turn, "/role")
            }
        }
        let mut thinking = false;
        let mut response = false;
        let mut text = false;
        for (j, b) in t.blocks.iter().enumerate() {
            let at = turn.block(j, b);
            match &b.content {
                Content::Thinking(_) => {
                    thinking = true;
                    if !context {
                        c.issue(DIA007, at, "/kind")
                    }
                    if t.role != Some(Role::Assistant) {
                        c.issue(DIA010, at, "/kind")
                    }
                }
                Content::Summary(v) | Content::Context(v) => context |= !v.text.trim().is_empty(),
                Content::ToolResult(_) => {
                    context = true;
                    if t.scope == Scope::Main {
                        answered = false
                    }
                }
                Content::Text(v) if !v.text.trim().is_empty() => {
                    if matches!(t.role, Some(Role::System | Role::User)) {
                        context = true
                    }
                    text = true;
                    response = true;
                }
                Content::ToolCall(_) => response = true,
                Content::Opaque { .. } => {
                    context |= t.role == Some(Role::User);
                    response = true
                }
                _ => {}
            }
        }
        if t.scope != Scope::Main {
            continue;
        }
        match &t.role {
            Some(Role::User) => {
                if let Some(prev) = pending.replace(turn) {
                    c.issue(DIA003, prev, "/role");
                    c.issue(DIA004, turn, "/role")
                }
                user = true;
                answered = false;
            }
            Some(Role::Assistant) => {
                if !user {
                    c.issue(DIA001, turn, "/role")
                }
                if answered {
                    c.issue(DIA002, turn, "/role")
                }
                if text && !thinking {
                    c.issue(DIA009, turn, "/blocks")
                }
                if response {
                    pending = None;
                    answered = true;
                }
            }
            Some(Role::Other(_)) => c.issue(DIA004, turn, "/role"),
            _ => {}
        }
    }
    if let Some(prev) = pending {
        c.issue(DIA003, prev, "/role")
    }
    if !main && !e.turns.is_empty() {
        c.issue(DIA008, At::default(), "/turns")
    }
}

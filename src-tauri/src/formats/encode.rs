use super::*;
use crate::core::{Content, Role, ToolCall, Turn};

// Merge opaque attributes without ever replacing the target's structural keys.
// A collision can be recovered only from the embedded v1 representation.
fn extras(
    dst: &mut Object,
    extra: &Object,
    mode: Strategy,
    id: &str,
    r: &mut LossReport,
) -> Result<()> {
    let mut fields = extra.clone();
    if let Some(raw) = fields.remove(FIELDS) {
        if let Ok(o) = parse::<Object>(&raw) {
            for (k, v) in o {
                if fields.insert(k, v).is_some() {
                    collision(r, mode, id)
                }
            }
        } else {
            fields.insert(FIELDS.into(), raw);
        }
    }
    for (k, v) in fields {
        if k == EXT || dst.contains_key(&k) {
            collision(r, mode, id)
        } else {
            dst.insert(k, v);
        }
    }
    Ok(())
}
fn collision(r: &mut LossReport, mode: Strategy, id: &str) {
    r.unsupported += 1;
    let level = if mode == Strategy::Extended {
        "info"
    } else {
        r.risk += 1;
        "error"
    };
    r.note(
        "COLLISION",
        level,
        id,
        "",
        "Служебное поле занято. Выберите расширение Studio или Native.",
        1,
    )
}
fn call(c: &ToolCall, share: bool, mode: Strategy, id: &str, r: &mut LossReport) -> Result<Object> {
    let mut args = Object::new();
    put(&mut args, "name", &c.name)?;
    args.insert("arguments".into(), c.arguments.clone());
    if let Some(s) = &c.schema {
        args.insert("schema".into(), s.clone());
    }
    let mut extra = c.extra.clone();
    let wrapper = extra.remove("studio.wrapper");
    extras(&mut args, &extra, mode, id, r)?;
    if share {
        if args.contains_key("call_id") {
            collision(r, mode, id)
        }
        args.insert("call_id".into(), json(&c.call_id)?);
        if wrapper.is_some() {
            r.gap(
                mode,
                id,
                "/turns",
                "WRAPPER",
                "Обёртка функции не представлена в ShareGPT.",
                1,
            )
        }
        return Ok(args);
    }
    let mut outer = Object::new();
    put(&mut outer, "id", &c.call_id)?;
    put(&mut outer, "type", "function")?;
    put(&mut outer, "function", args)?;
    if let Some(v) = wrapper {
        if let Ok(o) = parse::<Object>(&v) {
            extras(&mut outer, &o, mode, id, r)?
        } else {
            collision(r, mode, id)
        }
    }
    Ok(outer)
}
fn role(t: &Turn, m: &Mapping) -> String {
    match &t.role {
        Some(Role::User) => m.user.clone(),
        Some(Role::Assistant) => m.assistant.clone(),
        Some(Role::System) => m.system.clone(),
        Some(Role::Tool) => m.tool.clone(),
        Some(Role::Other(v)) => v.to_owned(),
        None => "other".into(),
    }
}
fn message(
    t: &Turn,
    p: &Profile,
    m: &Mapping,
    mode: Strategy,
    id: &str,
    r: &mut LossReport,
) -> Result<Object> {
    let mut row = Object::new();
    put(&mut row, &m.role, role(t, m))?;
    let mut extra = t.extra.clone();
    if let Some(channel) = extra.remove("studio.channel") {
        row.insert(m.channel.clone(), channel);
    }
    if let Some(meta) = &t.meta {
        put(&mut row, "metadata", meta)?;
    }
    let mut text = Vec::new();
    let mut reasoning = Vec::new();
    let mut calls = Vec::new();
    let mut result = None;
    for b in &t.blocks {
        match &b.content {
            Content::Text(v) | Content::Summary(v) | Content::Context(v) => {
                text.push(v.text.clone())
            }
            Content::Thinking(v) => reasoning.push(v.text.clone()),
            Content::ToolCall(v) => calls.push(v),
            Content::ToolResult(v) if t.blocks.len() == 1 => result = Some(v),
            Content::ToolResult(_) | Content::Opaque { .. } => text.push(b.to_json()?),
        }
    }
    if !reasoning.is_empty() {
        if text.is_empty() && calls.is_empty() && result.is_none() {
            if row.contains_key(&m.channel) {
                collision(r, mode, id);
            }
            row.insert(m.channel.clone(), json(&m.thinking)?);
            text = reasoning;
        } else {
            put(&mut row, "reasoning_content", reasoning.join("\n"))?
        }
    }
    if let Some(v) = result {
        put(&mut row, "tool_call_id", &v.call_id)?;
        row.insert(m.content.clone(), v.output.clone());
    } else if text.is_empty() {
        row.insert(m.content.clone(), Json::parse("null")?);
    } else {
        put(&mut row, &m.content, text.join("\n"))?;
    }
    if calls.len() == 1 && p.kind == Kind::Share {
        put(
            &mut row,
            "function_call",
            call(calls[0], true, mode, id, r)?,
        )?;
    } else if !calls.is_empty() {
        let list = calls
            .into_iter()
            .map(|c| call(c, false, mode, id, r))
            .collect::<Result<Vec<_>>>()?;
        put(&mut row, "tool_calls", list)?;
    }
    extras(&mut row, &extra, mode, id, r)?;
    Ok(row)
}
fn pair(turns: &[Turn]) -> Result<String> {
    if let [t] = turns
        && let [b] = t.blocks.as_slice()
        && let Content::Text(v) = &b.content
    {
        return Ok(v.text.clone());
    }
    if turns.is_empty() {
        return Ok(String::new());
    }
    Ok(serde_json::to_string(turns)?)
}
pub(super) fn write(
    p: &Profile,
    e: &Example,
    header: Option<&Dataset>,
    mode: Strategy,
) -> Result<Projection> {
    e.validate()?;
    let mut report = loss::analyze(p, e, mode);
    if p.kind == Kind::Native {
        return Ok(Projection {
            json: e.to_json()?,
            report,
        });
    }
    let m = p.fields()?;
    let mut dst = Object::new();
    if p.kind == Kind::Prompt {
        let cut = e.turns.len().saturating_sub(1);
        put(&mut dst, "prompt", pair(&e.turns[..cut])?)?;
        put(&mut dst, "completion", pair(&e.turns[cut..])?)?;
    } else {
        let mut rows = Vec::new();
        for (i, t) in e.turns.iter().enumerate() {
            if i == 0
                && p.kind == Kind::Share
                && t.role == Some(Role::System)
                && t.extra.is_empty()
                && t.meta.is_none()
                && let [b] = t.blocks.as_slice()
                && let Content::Text(v) = &b.content
            {
                put(&mut dst, "system", &v.text)?;
                continue;
            }
            rows.push(message(t, p, &m, mode, &e.id, &mut report)?)
        }
        if p.kind == Kind::Text {
            put(&mut dst, "text", serde_json::to_string(&rows)?)?;
        } else {
            put(&mut dst, &m.messages, rows)?;
        }
    }
    if let Some(v) = &e.meta {
        put(&mut dst, "metadata", v)?;
    }
    if let Some(v) = &e.tags {
        put(&mut dst, "tags", v)?;
    }
    extras(&mut dst, &e.extra, mode, &e.id, &mut report)?;
    if !dst.contains_key("id") {
        put(&mut dst, "id", &e.id)?;
    }
    if mode == Strategy::Extended {
        let mut extension = Object::new();
        put(&mut extension, "marker", "studio/v1")?;
        put(&mut extension, "example", e)?;
        if let Some(d) = header {
            put(&mut extension, "dataset", d)?
        }
        put(&mut extension, "view_hash", fingerprint(&dst)?)?;
        put(&mut dst, EXT, extension)?;
    }
    Ok(Projection {
        json: serde_json::to_string(&dst)?,
        report,
    })
}

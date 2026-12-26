use super::*;
use crate::core::{Block, Content, Role, Scope, ToolCall, ToolResult, Turn};

fn keep(extra: &mut Object, fields: Object, report: &mut LossReport) -> Result<()> {
    if !fields.is_empty() {
        report.preserved += fields.len() as u64;
        put(extra, FIELDS, fields)?;
    }
    Ok(())
}
fn mapped_role(name: &str, m: &Mapping, custom: bool) -> Role {
    for (v, r) in [
        (&m.system, Role::System),
        (&m.user, Role::User),
        (&m.assistant, Role::Assistant),
        (&m.tool, Role::Tool),
    ] {
        if v == name {
            return r;
        }
    }
    if !custom {
        match name {
            "human" => return Role::User,
            "gpt" | "function_call" => return Role::Assistant,
            "function" | "observation" | "tool_result" => return Role::Tool,
            _ => {}
        }
    }
    Role::from(name.to_owned())
}
fn call(value: Json, seq: usize, report: &mut LossReport, id: &str) -> Result<Block> {
    let mut outer: Object = if value.as_str().starts_with('"') {
        parse(&Json::parse(&string(&value)?)?)?
    } else {
        parse(&value)?
    };
    let provided = outer
        .remove("id")
        .or_else(|| outer.remove("call_id"))
        .map(|v| string(&v))
        .transpose()?;
    let call_id = provided.unwrap_or_else(|| {
        report.note(
            "IMPLICIT_ID",
            "warning",
            id,
            "/turns",
            "Для вызова без ID назначен локальный идентификатор.",
            1,
        );
        format!("studio-call-{seq}")
    });
    let mut inner = if let Some(v) = outer.remove("function") {
        parse(&v)?
    } else {
        std::mem::take(&mut outer)
    };
    let name = string(&inner.remove("name").ok_or(Field("toolName"))?)?;
    let mut args = inner.remove("arguments").ok_or(Field("toolArgs"))?;
    if args.as_str().starts_with('"') {
        let s = string(&args)?;
        if let Ok(value) = Json::parse(&s) {
            args = value;
            report.converted += 1;
        } else {
            report.note(
                "ARGUMENTS_JSON",
                "warning",
                id,
                "/turns",
                "Строка arguments не разбирается как JSON. Сохранена строка.",
                1,
            );
        }
    }
    let schema = inner.remove("schema");
    let mut extra = Object::new();
    if let Some(t) = outer.get("type")
        && string(t).ok().as_deref() == Some("function")
    {
        outer.remove("type");
    }
    if !outer.is_empty() {
        put(&mut extra, "studio.wrapper", outer)?
    }
    keep(&mut extra, inner, report)?;
    Ok(Block::new(Content::ToolCall(ToolCall {
        call_id,
        name,
        arguments: args,
        schema,
        extra,
    })))
}

fn part(raw: Json, channel: Option<&str>) -> Result<Block> {
    if raw.as_str().starts_with('"') {
        if let Some(channel) = channel {
            let mut value = crate::core::Thinking::new(string(&raw)?, None);
            value.channel = Some(channel.into());
            return Ok(Block::new(Content::Thinking(value)));
        }
        return Ok(Block::text(string(&raw)?));
    }
    if let Ok(mut fields) = parse::<Object>(&raw)
        && let Some(kind) = fields.remove("type").as_ref().and_then(|v| string(v).ok())
    {
        let kind = match kind.as_str() {
            "reasoning" | "analysis" => "thinking",
            "input_text" | "output_text" | "text" if channel.is_some() => "thinking",
            "input_text" | "output_text" => "text",
            k => k,
        };
        if kind == "thinking" {
            if let Some(channel) = channel
                && !fields.contains_key("channel")
            {
                put(&mut fields, "channel", channel)?;
            }
            if !fields.contains_key("text")
                && let Some(text) = fields.remove("thinking")
            {
                fields.insert("text".into(), text);
            }
        }
        if matches!(
            kind,
            "text" | "thinking" | "summary" | "context" | "tool_call" | "tool_result"
        ) {
            return Ok(Block::new(Content::from_parts(
                kind.into(),
                1,
                json(fields)?,
                "",
            )?));
        }
    }
    Ok(Block::new(Content::Opaque {
        kind: "external.part".into(),
        version: 1,
        data: raw,
    }))
}
fn text_rows(raw: &Json) -> Result<Vec<Object>> {
    let s = string(raw)?;
    let input = s.trim();
    if input.starts_with('[') {
        return parse(&Json::parse(input)?);
    }
    if input.starts_with('{') {
        let mut obj: Object = parse(&Json::parse(input)?)?;
        let rows = obj
            .remove("messages")
            .or_else(|| obj.remove("conversations"))
            .ok_or(Field("textStructure"))?;
        if !obj.is_empty() {
            return Err(Field("nestedFields"));
        }
        return parse(&rows);
    }
    let mut rows = Vec::new();
    let mut rest = input;
    while !rest.is_empty() {
        let record = rest
            .strip_prefix("<|im_start|>")
            .ok_or(Field("textStructure"))?;
        let (role, content) = record.split_once('\n').ok_or(Field("textStructure"))?;
        let (text, next) = content
            .split_once("<|im_end|>")
            .ok_or(Field("textStructure"))?;
        if role.trim().is_empty() {
            return Err(Field("textStructure"));
        }
        rows.push(Object::from([
            ("role".into(), json(role.trim())?),
            ("content".into(), json(text)?),
        ]));
        rest = next.trim_start();
    }
    if rows.is_empty() {
        return Err(Field("textStructure"));
    }
    Ok(rows)
}

struct Reader<'a> {
    map: Mapping,
    custom: bool,
    example: &'a mut Example,
    report: &'a mut LossReport,
    pending: BTreeSet<String>,
    calls: usize,
}
impl Reader<'_> {
    fn messages(&mut self, rows: Vec<Object>) -> Result<()> {
        for mut o in rows {
            let m = &self.map;
            let raw_role = o
                .remove(&m.role)
                .or_else(|| {
                    if self.custom {
                        None
                    } else {
                        o.remove("role").or_else(|| o.remove("from"))
                    }
                })
                .ok_or(Field("role"))?;
            let name = string(&raw_role)?;
            let role = mapped_role(&name, m, self.custom);
            let mut t = Turn::new(Scope::Main, Some(role.clone()));
            let mut body = o.remove(&m.content).or_else(|| {
                if self.custom {
                    None
                } else {
                    o.remove("content").or_else(|| o.remove("value"))
                }
            });
            let mut channel = o.get(&m.channel).and_then(|v| string(v).ok());
            if channel.is_some() {
                o.remove(&m.channel);
            }
            let thinking = channel.as_ref().is_some_and(|v| {
                v == &m.thinking || (!self.custom && matches!(v.as_str(), "reasoning" | "thinking"))
            });
            for key in ["reasoning_content", "reasoning", "thinking"] {
                if let Some(raw) = o.remove(key) {
                    if raw.as_str() == "null" {
                        o.insert(key.into(), raw);
                        continue;
                    }
                    let mut fields = if raw.as_str().starts_with('"') {
                        Object::from([("text".into(), raw)])
                    } else {
                        parse(&raw)?
                    };
                    if !fields.contains_key("provenance")
                        && let Some(p) = o.remove("provenance")
                    {
                        fields.insert("provenance".into(), p);
                    }
                    t.blocks.push(Block::new(Content::from_parts(
                        "thinking".into(),
                        1,
                        json(fields)?,
                        "",
                    )?))
                }
            }
            let mut calls = Vec::new();
            if name == "function_call" && !self.custom && !o.contains_key("function_call") {
                calls.push(body.take().ok_or(Field("toolArgs"))?);
            }
            if let Some(raw) = o.remove("function_call") {
                if raw.as_str() != "null" {
                    calls.push(raw)
                } else {
                    o.insert("function_call".into(), raw);
                }
            }
            if let Some(raw) = o.remove("tool_calls") {
                if raw.as_str() != "null" {
                    calls.extend(parse::<Vec<Json>>(&raw)?)
                } else {
                    o.insert("tool_calls".into(), raw);
                }
            }
            if role == Role::Tool {
                let call_id =
                    if let Some(raw) = o.remove("tool_call_id").or_else(|| o.remove("call_id")) {
                        string(&raw)?
                    } else if self.pending.len() == 1 {
                        self.report.note(
                            "IMPLICIT_LINK",
                            "warning",
                            &self.example.id,
                            "/turns",
                            "Результат без ID связан с единственным ожидающим вызовом.",
                            1,
                        );
                        self.pending.first().cloned().ok_or(Field("toolLink"))?
                    } else {
                        return Err(Field("toolLink"));
                    };
                self.pending.remove(&call_id);
                t.blocks.push(Block::new(Content::ToolResult(ToolResult {
                    call_id,
                    output: body.take().ok_or(Field("output"))?,
                    extra: Object::new(),
                })));
            } else if let Some(raw) = body {
                let analysis = if thinking { channel.as_deref() } else { None };
                if raw.as_str().starts_with('[') {
                    for v in parse::<Vec<Json>>(&raw)? {
                        t.blocks.push(part(v, analysis)?)
                    }
                } else if raw.as_str().starts_with('{') {
                    t.blocks.push(part(raw, analysis)?);
                } else if raw.as_str() != "null" {
                    let s = string(&raw)?;
                    if thinking {
                        let mut fields = Object::from([
                            ("text".into(), json(s)?),
                            ("channel".into(), json(channel.take())?),
                        ]);
                        if let Some(p) = o.remove("provenance") {
                            fields.insert("provenance".into(), p);
                        }
                        t.blocks.push(Block::new(Content::from_parts(
                            "thinking".into(),
                            1,
                            json(fields)?,
                            "",
                        )?))
                    } else {
                        t.blocks.push(Block::text(s))
                    }
                }
            } else if t.blocks.is_empty() && calls.is_empty() {
                return Err(Field("content"));
            }
            if let Some(v) = channel && (!thinking || t.blocks.is_empty() ||
                !t.blocks.iter().all(|b|matches!(&b.content,Content::Thinking(x) if x.channel.as_ref()==Some(&v)))) {
                put(&mut t.extra, "studio.channel", v)?
            }
            for raw in calls {
                self.calls += 1;
                let block = call(raw, self.calls, self.report, &self.example.id)?;
                if let Content::ToolCall(v) = &block.content {
                    self.pending.insert(v.call_id.clone());
                }
                t.blocks.push(block)
            }
            if let Some(meta) = o.get("metadata")
                && let Ok(value) = parse::<Object>(meta)
            {
                t.meta = Some(value);
                o.remove("metadata");
            }
            keep(&mut t.extra, o, self.report)?;
            self.report.converted += 2;
            self.example.turns.push(t);
        }
        Ok(())
    }
}

pub(super) fn read(p: &Profile, row: &str, d: &Dataset) -> Result<ImportedRecord> {
    if p.kind == Kind::Native {
        let example = Example::from_json(row)?;
        return Ok(ImportedRecord {
            example,
            header: None,
            report: LossReport::default(),
        });
    }
    Json::parse(row)?;
    let mut obj: Object = serde_json::from_str(row)?;
    if !p.recognizes(&obj)? {
        return Err(Field("sourceSchema"));
    }
    if let Some(v) = obj.get(EXT)
        && let Ok(data) = parse::<Object>(v)
        && data.get("marker").and_then(|m| string(m).ok()).as_deref() == Some("studio/v1")
    {
        if data
            .keys()
            .any(|k| !matches!(k.as_str(), "marker" | "example" | "dataset" | "view_hash"))
        {
            return Err(Field("extensionFields"));
        }
        obj.remove(EXT);
        if string(data.get("view_hash").ok_or(Field("extension"))?)? != fingerprint(&obj)? {
            return Err(Field("extensionChanged"));
        }
        let example = Example::from_json(data.get("example").ok_or(Field("extension"))?.as_str())?;
        let header = data
            .get("dataset")
            .map(|h| Dataset::from_json(h.as_str()))
            .transpose()?;
        let mut report = LossReport::default();
        report.note(
            "RESTORED",
            "info",
            &example.id,
            "/_studio_v1",
            "Прочитана полная запись v1 из расширения Studio.",
            1,
        );
        return Ok(ImportedRecord {
            example,
            header,
            report,
        });
    }
    let mut e = d.new_example();
    let mut report = LossReport::default();
    if let Some(v) = obj.get("id")
        && let Ok(s) = string(v)
        && !s.trim().is_empty()
    {
        e.id = s;
        obj.remove("id");
        report.preserved += 1;
    }
    if let Some(raw) = obj.get("metadata")
        && let Ok(meta) = parse::<Object>(raw)
    {
        e.meta = Some(meta);
        obj.remove("metadata");
        report.preserved += 1;
    }
    if let Some(raw) = obj.get("tags")
        && let Ok(tags) = parse::<Vec<String>>(raw)
    {
        e.tags = Some(tags);
        obj.remove("tags");
        report.preserved += 1;
    }
    let mut r = Reader {
        map: p.fields()?,
        custom: p.kind == Kind::Custom,
        example: &mut e,
        report: &mut report,
        pending: BTreeSet::new(),
        calls: 0,
    };
    if let Some(system) = obj.get("system")
        && let Ok(text) = string(system)
    {
        let mut t = Turn::new(Scope::Main, Some(Role::System));
        t.blocks.push(Block::text(text));
        r.example.turns.push(t);
        obj.remove("system");
        r.report.converted += 1;
    }
    match p.kind {
        Kind::Prompt => {
            for (key, role) in [("prompt", "user"), ("completion", "assistant")] {
                let raw = obj.remove(key).ok_or(Field("pair"))?;
                if raw.as_str().starts_with('[') {
                    r.messages(parse(&raw)?)?
                } else {
                    r.messages(vec![Object::from([
                        ("role".into(), json(role)?),
                        ("content".into(), raw),
                    ])])?
                }
            }
        }
        Kind::Text => r.messages(text_rows(
            &obj.remove("text").ok_or(Field("textStructure"))?,
        )?)?,
        _ => r.messages(parse(
            &obj.remove(&r.map.messages).ok_or(Field("messages"))?,
        )?)?,
    }
    keep(&mut e.extra, obj, &mut report)?;
    e.validate()?;
    Ok(ImportedRecord {
        example: e,
        header: None,
        report,
    })
}

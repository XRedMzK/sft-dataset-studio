use super::{json::pointer, *};
use std::collections::HashSet;

fn required(path: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        return Err(CoreError::invalid(path, "must not be empty"));
    }
    Ok(())
}

fn extensions(path: &str, fields: &Object, known: &[&str]) -> Result<()> {
    for name in known {
        if fields.contains_key(*name) {
            return Err(CoreError::invalid(
                pointer(path, name),
                "extension shadows a known key",
            ));
        }
    }
    Ok(())
}

fn header(id: &str, version: u32) -> Result<()> {
    if version != SCHEMA_VERSION {
        return Err(CoreError::UnsupportedVersion(version));
    }
    required("/id", id)
}

impl Dataset {
    pub fn validate(&self) -> Result<()> {
        header(&self.id, self.schema_version)?;
        extensions(
            "",
            &self.extra,
            &[
                "record",
                "schema_version",
                "id",
                "name",
                "description",
                "created_at",
                "updated_at",
                "example_count",
                "tags",
                "meta",
            ],
        )
    }
}

fn register<'a>(ids: &mut HashSet<&'a str>, id: &'a str, path: &str) -> Result<()> {
    let path = format!("{path}/id");
    required(&path, id)?;
    if !ids.insert(id) {
        return Err(CoreError::DuplicateId {
            path,
            id: id.into(),
        });
    }
    Ok(())
}

impl Example {
    pub fn validate(&self) -> Result<()> {
        header(&self.id, self.schema_version)?;
        required("/dataset_id", &self.dataset_id)?;
        extensions(
            "",
            &self.extra,
            &[
                "record",
                "schema_version",
                "id",
                "dataset_id",
                "turns",
                "created_at",
                "updated_at",
                "tags",
                "meta",
            ],
        )?;
        let mut ids = HashSet::new();
        for (i, turn) in self.turns.iter().enumerate() {
            turn.validate_at(&format!("/turns/{i}"), &mut ids)?;
        }
        Ok(())
    }
}

impl Turn {
    pub fn validate(&self) -> Result<()> {
        self.validate_at("", &mut HashSet::new())
    }

    fn validate_at<'a>(&'a self, path: &str, ids: &mut HashSet<&'a str>) -> Result<()> {
        register(ids, &self.id, path)?;
        if let Some(Role::Other(value)) = &self.role {
            required(&format!("{path}/role"), value)?;
            if !matches!(Role::from(value.clone()), Role::Other(_)) {
                return Err(CoreError::invalid(format!("{path}/role"), "reserved role"));
            }
        }
        extensions(
            path,
            &self.extra,
            &["id", "role", "scope", "blocks", "meta"],
        )?;
        for (i, block) in self.blocks.iter().enumerate() {
            let at = format!("{path}/blocks/{i}");
            register(ids, &block.id, &at)?;
            block.validate_at(&at)?;
        }
        Ok(())
    }
}

impl Block {
    pub fn validate(&self) -> Result<()> {
        required("/id", &self.id)?;
        self.validate_at("")
    }

    fn validate_at(&self, path: &str) -> Result<()> {
        extensions(
            path,
            &self.extra,
            &["id", "kind", "version", "data", "meta"],
        )?;
        let data = &format!("{path}/data");
        match &self.content {
            Content::Text(v) | Content::Context(v) | Content::Summary(v) => {
                extensions(data, &v.extra, &["text"])
            }
            Content::Thinking(v) => {
                if let Some(origin) = &v.provenance {
                    origin.validate_at(&format!("{data}/provenance"))?;
                }
                extensions(data, &v.extra, &["text", "channel", "provenance"])
            }
            Content::ToolCall(v) => {
                required(&format!("{data}/call_id"), &v.call_id)?;
                required(&format!("{data}/name"), &v.name)?;
                extensions(data, &v.extra, &["call_id", "name", "arguments", "schema"])
            }
            Content::ToolResult(v) => {
                required(&format!("{data}/call_id"), &v.call_id)?;
                extensions(data, &v.extra, &["call_id", "output"])
            }
            Content::Opaque { kind, version, .. } => {
                required(&format!("{path}/kind"), kind)?;
                if *version == 0 {
                    return Err(CoreError::invalid(
                        format!("{path}/version"),
                        "must be positive",
                    ));
                }
                if *version == 1
                    && matches!(
                        kind.as_str(),
                        "text" | "context" | "summary" | "thinking" | "tool_call" | "tool_result"
                    )
                {
                    return Err(CoreError::invalid(
                        format!("{path}/kind"),
                        "known block must be typed",
                    ));
                }
                Ok(())
            }
        }
    }
}

impl Provenance {
    fn validate_at(&self, path: &str) -> Result<()> {
        match self {
            Self::Recorded { extra } | Self::Manual { extra } => {
                extensions(path, extra, &["origin"])
            }
            Self::Other { origin, extra } => {
                required(&format!("{path}/origin"), origin)?;
                if matches!(origin.as_str(), "manual" | "recorded" | "synthetic") {
                    return Err(CoreError::invalid(
                        format!("{path}/origin"),
                        "reserved origin",
                    ));
                }
                extensions(path, extra, &["origin"])
            }
            Self::Synthetic(g) => {
                required(&format!("{path}/provider"), &g.provider)?;
                required(&format!("{path}/model_id"), &g.model_id)?;
                required(&format!("{path}/source_example_id"), &g.source_example_id)?;
                extensions(
                    path,
                    &g.extra,
                    &[
                        "origin",
                        "provider",
                        "model_id",
                        "generated_at",
                        "parameters",
                        "source_example_id",
                        "review_status",
                    ],
                )
            }
        }
    }
}

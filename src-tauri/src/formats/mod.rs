//! Pure, record-at-a-time adapters. All routes have a typed Studio v1 boundary.
mod decode;
mod encode;
mod loss;
use crate::core::{Dataset, Example, Json, Object};
pub use loss::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub type Result<T> = std::result::Result<T, FormatError>;
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("{0}")]
    Field(&'static str),
    #[error(transparent)]
    Core(#[from] crate::core::CoreError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
use FormatError::Field;
pub(crate) const EXT: &str = "_studio_v1";
const FIELDS: &str = "studio.external";
fn json<T: Serialize>(v: T) -> Result<Json> {
    Ok(Json::parse(&serde_json::to_string(&v)?)?)
}
fn parse<T: serde::de::DeserializeOwned>(v: &Json) -> Result<T> {
    Ok(serde_json::from_str(v.as_str())?)
}
fn string(v: &Json) -> Result<String> {
    parse(v)
}
fn put<T: Serialize>(obj: &mut Object, key: &str, v: T) -> Result<()> {
    if obj.insert(key.into(), json(v)?).is_some() {
        return Err(Field("mappingCollision"));
    }
    Ok(())
}
fn fingerprint(obj: &Object) -> Result<String> {
    // Sorting the outer fields makes top-level key order immaterial. A change to
    // a projection must never silently resurrect an outdated embedded record.
    let mut bytes = serde_json::to_vec(obj)?;
    bytes.retain(|b| !matches!(b, b'\r' | b'\n'));
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Native,
    Messages,
    Conversations,
    Prompt,
    Text,
    Share,
    Custom,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub messages: String,
    pub role: String,
    pub content: String,
    pub channel: String,
    pub system: String,
    pub user: String,
    pub assistant: String,
    pub tool: String,
    pub thinking: String,
}
impl Default for Mapping {
    fn default() -> Self {
        Self {
            messages: "messages".into(),
            role: "role".into(),
            content: "content".into(),
            channel: "channel".into(),
            system: "system".into(),
            user: "user".into(),
            assistant: "assistant".into(),
            tool: "tool".into(),
            thinking: "analysis".into(),
        }
    }
}
impl Mapping {
    pub fn validate(&self) -> Result<()> {
        let keys = [&self.role, &self.content, &self.channel];
        let roles = [&self.system, &self.user, &self.assistant, &self.tool];
        let reserved = [
            "tool_calls",
            "function_call",
            "tool_call_id",
            "call_id",
            "reasoning",
            "reasoning_content",
            "thinking",
            "metadata",
            "provenance",
            EXT,
        ];
        if keys.into_iter().collect::<BTreeSet<_>>().len() != 3
            || roles.into_iter().collect::<BTreeSet<_>>().len() != 4
            || keys
                .into_iter()
                .chain(roles)
                .chain([&self.messages, &self.thinking])
                .any(|k| k.trim().is_empty() || k.len() > 128)
            || keys.iter().any(|k| reserved.contains(&k.as_str()))
            || ["id", "metadata", "tools", "tags", "system", EXT].contains(&self.messages.as_str())
        {
            return Err(Field("mapping"));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub kind: Kind,
    #[serde(default)]
    pub mapping: Option<Mapping>,
}
impl Profile {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            mapping: None,
        }
    }
    pub fn detect(obj: &Object) -> Result<Self> {
        let kind = if obj.contains_key("schema_version") && obj.contains_key("record") {
            Kind::Native
        } else if obj.contains_key("messages") {
            Kind::Messages
        } else if let Some(raw) = obj.get("conversations") {
            let list: Vec<Object> = parse(raw)?;
            if list.first().is_some_and(|o| o.contains_key("from")) {
                Kind::Share
            } else {
                Kind::Conversations
            }
        } else if obj.contains_key("prompt") && obj.contains_key("completion") {
            Kind::Prompt
        } else if obj.contains_key("text") {
            Kind::Text
        } else {
            return Err(Field("unknownFormat"));
        };
        Ok(Self::new(kind))
    }
    pub fn fields(&self) -> Result<Mapping> {
        let m = match self.kind {
            Kind::Custom => self.mapping.clone().ok_or(Field("mapping"))?,
            Kind::Share => Mapping {
                messages: "conversations".into(),
                role: "from".into(),
                content: "value".into(),
                user: "human".into(),
                assistant: "gpt".into(),
                tool: "observation".into(),
                ..Mapping::default()
            },
            Kind::Conversations => Mapping {
                messages: "conversations".into(),
                ..Mapping::default()
            },
            _ => Mapping::default(),
        };
        m.validate()?;
        Ok(m)
    }
}
#[derive(Serialize, Debug)]
pub struct Capabilities {
    pub kind: Kind,
    pub fields: Mapping,
    pub multiple_turns: bool,
    pub channels: bool,
    pub tools: bool,
    pub native: bool,
}
pub struct ImportedRecord {
    pub example: Example,
    pub header: Option<Dataset>,
    pub report: LossReport,
}
pub struct Projection {
    pub json: String,
    pub report: LossReport,
}

/// Detection can be ambiguous. A caller may explicitly choose the input profile.
pub trait FormatAdapter {
    fn capabilities(&self) -> Result<Capabilities>;
    fn recognizes(&self, row: &Object) -> Result<bool>;
    fn import(&self, row: &str, dataset: &Dataset) -> Result<ImportedRecord>;
    fn compatibility(&self, e: &Example, mode: Strategy) -> LossReport;
    fn export(&self, e: &Example, header: Option<&Dataset>, mode: Strategy) -> Result<Projection>;
}
impl FormatAdapter for Profile {
    fn capabilities(&self) -> Result<Capabilities> {
        let chat = self.kind != Kind::Prompt;
        Ok(Capabilities {
            kind: self.kind,
            fields: self.fields()?,
            multiple_turns: chat,
            channels: chat,
            tools: chat,
            native: self.kind == Kind::Native,
        })
    }
    fn recognizes(&self, row: &Object) -> Result<bool> {
        Ok(match self.kind {
            Kind::Native => row.contains_key("record") && row.contains_key("schema_version"),
            Kind::Text => row.contains_key("text"),
            Kind::Prompt => row.contains_key("prompt") && row.contains_key("completion"),
            _ => row.contains_key(&self.fields()?.messages),
        })
    }
    fn import(&self, row: &str, dataset: &Dataset) -> Result<ImportedRecord> {
        decode::read(self, row, dataset)
    }
    fn compatibility(&self, e: &Example, mode: Strategy) -> LossReport {
        // Include collisions found when merging the actual target fields.
        match encode::write(self, e, None, mode) {
            Ok(projection) => projection.report,
            Err(_) => {
                let mut report = LossReport::default();
                report.note(
                    "INVALID",
                    "error",
                    &e.id,
                    "",
                    "Проверьте структуру примера и профиль.",
                    1,
                );
                report
            }
        }
    }
    fn export(&self, e: &Example, header: Option<&Dataset>, mode: Strategy) -> Result<Projection> {
        encode::write(self, e, header, mode)
    }
}

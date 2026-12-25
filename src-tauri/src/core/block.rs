use serde::{Deserialize, Serialize, Serializer, ser::SerializeMap};

use super::{Json, Object, Timestamp, model::new_id};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Block {
    pub id: String,
    #[serde(flatten)]
    pub content: Content,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Object>,
    #[serde(flatten)]
    pub extra: Object,
}

impl Block {
    pub fn new(content: Content) -> Self {
        Self {
            id: new_id(),
            content,
            meta: None,
            extra: Object::new(),
        }
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self::new(Content::Text(Text::new(text)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Text(Text),
    Thinking(Thinking),
    Context(Text),
    Summary(Text),
    ToolCall(ToolCall),
    ToolResult(ToolResult),
    Opaque {
        kind: String,
        version: u64,
        data: Json,
    },
}

impl Content {
    pub fn kind(&self) -> &str {
        match self {
            Self::Text(_) => "text",
            Self::Thinking(_) => "thinking",
            Self::Context(_) => "context",
            Self::Summary(_) => "summary",
            Self::ToolCall(_) => "tool_call",
            Self::ToolResult(_) => "tool_result",
            Self::Opaque { kind, .. } => kind,
        }
    }

    pub fn version(&self) -> u64 {
        match self {
            Self::Opaque { version, .. } => *version,
            _ => 1,
        }
    }

    fn serialize_data<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Text(v) | Self::Context(v) | Self::Summary(v) => v.serialize(serializer),
            Self::Thinking(v) => v.serialize(serializer),
            Self::ToolCall(v) => v.serialize(serializer),
            Self::ToolResult(v) => v.serialize(serializer),
            Self::Opaque { data, .. } => data.serialize(serializer),
        }
    }

    /// Serialize only the payload, without the block envelope.
    pub fn data_json(&self) -> serde_json::Result<String> {
        serde_json::to_string(&Data(self))
    }
}

struct Data<'a>(&'a Content);

impl Serialize for Data<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize_data(serializer)
    }
}

impl Serialize for Content {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("kind", self.kind())?;
        map.serialize_entry("version", &self.version())?;
        map.serialize_entry("data", &Data(self))?;
        map.end()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Text {
    pub text: String,
    #[serde(flatten)]
    pub extra: Object,
}

impl Text {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            extra: Object::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Thinking {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// None means unknown. Never infer recorded reasoning from the presence of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    #[serde(flatten)]
    pub extra: Object,
}

impl Thinking {
    pub fn new(text: impl Into<String>, provenance: Option<Provenance>) -> Self {
        Self {
            text: text.into(),
            channel: None,
            provenance,
            extra: Object::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "origin", rename_all = "snake_case")]
pub enum Provenance {
    Recorded {
        #[serde(flatten)]
        extra: Object,
    },
    Manual {
        #[serde(flatten)]
        extra: Object,
    },
    Synthetic(Box<Generation>),
    #[serde(untagged)]
    Other {
        origin: String,
        #[serde(flatten)]
        extra: Object,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Generation {
    pub provider: String,
    pub model_id: String,
    pub generated_at: Timestamp,
    pub parameters: Object,
    pub source_example_id: String,
    pub review_status: ReviewStatus,
    #[serde(flatten)]
    pub extra: Object,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ToolCall {
    pub call_id: String,
    pub name: String,
    pub arguments: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<Json>,
    #[serde(flatten)]
    pub extra: Object,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ToolResult {
    pub call_id: String,
    pub output: Json,
    #[serde(flatten)]
    pub extra: Object,
}

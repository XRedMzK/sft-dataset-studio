use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use super::{Block, CoreError, Object, Result, SCHEMA_VERSION};

pub(super) fn new_id() -> String {
    Uuid::new_v4().to_string()
}

/// Preserve the supplied offset and fractional precision on a round trip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Timestamp(String);

impl Timestamp {
    pub fn now() -> Self {
        Self(
            OffsetDateTime::now_utc()
                .format(&Rfc3339)
                .expect("system time in RFC 3339 range"),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Timestamp {
    type Error = time::error::Parse;

    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        OffsetDateTime::parse(&value, &Rfc3339)?;
        Ok(Self(value))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "record", rename = "dataset")]
pub struct Dataset {
    pub id: String,
    pub schema_version: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<Timestamp>,
    /// Absent on legacy headers. Storage maintains this field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Object>,
    #[serde(flatten)]
    pub extra: Object,
}

impl Dataset {
    pub fn new(name: impl Into<String>) -> Self {
        let now = Timestamp::now();
        Self {
            id: new_id(),
            schema_version: SCHEMA_VERSION,
            name: name.into(),
            created_at: Some(now.clone()),
            updated_at: Some(now),
            example_count: Some(0),
            description: None,
            tags: None,
            meta: None,
            extra: Object::new(),
        }
    }

    pub fn rename(&mut self, name: impl Into<String>) {
        self.name = name.into();
        self.updated_at = Some(Timestamp::now());
    }

    pub fn new_example(&self) -> Example {
        let now = Timestamp::now();
        Example {
            id: new_id(),
            dataset_id: self.id.clone(),
            schema_version: SCHEMA_VERSION,
            turns: Vec::new(),
            created_at: Some(now.clone()),
            updated_at: Some(now),
            tags: None,
            meta: None,
            extra: Object::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "record", rename = "example")]
pub struct Example {
    pub id: String,
    pub dataset_id: String,
    pub schema_version: u32,
    pub turns: Vec<Turn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Object>,
    #[serde(flatten)]
    pub extra: Object,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub id: String,
    pub scope: Scope,
    pub role: Option<Role>,
    pub blocks: Vec<Block>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Object>,
    #[serde(flatten)]
    pub extra: Object,
}

impl Turn {
    pub fn new(scope: Scope, role: Option<Role>) -> Self {
        Self {
            id: new_id(),
            scope,
            role,
            blocks: Vec::new(),
            meta: None,
            extra: Object::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    History,
    Main,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Main => "main",
        }
    }
}

impl std::str::FromStr for Scope {
    type Err = CoreError;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "history" => Ok(Self::History),
            "main" => Ok(Self::Main),
            _ => Err(CoreError::invalid("/scope", "expected history or main")),
        }
    }
}

impl TryFrom<&str> for Scope {
    type Error = CoreError;

    fn try_from(value: &str) -> Result<Self> {
        value.parse()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
    Other(String),
}

impl From<String> for Role {
    fn from(value: String) -> Self {
        match value.as_str() {
            "system" => Self::System,
            "user" => Self::User,
            "assistant" => Self::Assistant,
            "tool" => Self::Tool,
            _ => Self::Other(value),
        }
    }
}

impl From<Role> for String {
    fn from(role: Role) -> Self {
        match role {
            Role::System => "system".into(),
            Role::User => "user".into(),
            Role::Assistant => "assistant".into(),
            Role::Tool => "tool".into(),
            Role::Other(value) => value,
        }
    }
}

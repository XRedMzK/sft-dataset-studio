use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use std::collections::BTreeMap;

use super::{
    json::{check_json, pointer},
    *,
};

// Consume only recognized keys. Remaining values and nested vendor fields
// are retained as raw JSON rather than flowing through a floating-point DOM.
struct Fields<'a> {
    path: String,
    rest: BTreeMap<String, &'a RawValue>,
}

impl<'a> Fields<'a> {
    fn new(input: &'a str, path: &str) -> Result<Self> {
        let rest = serde_json::from_str(input).map_err(|e| CoreError::invalid(path, e))?;
        Ok(Self {
            path: path.into(),
            rest,
        })
    }

    fn take<T: Deserialize<'a>>(&mut self, key: &str) -> Result<T> {
        let value = self
            .rest
            .remove(key)
            .ok_or_else(|| CoreError::invalid(pointer(&self.path, key), "missing field"))?;
        serde_json::from_str(value.get())
            .map_err(|e| CoreError::invalid(pointer(&self.path, key), e))
    }

    fn optional<T: Deserialize<'a>>(&mut self, key: &str) -> Result<Option<T>> {
        if self.rest.contains_key(key) {
            self.take(key).map(Some)
        } else {
            Ok(None)
        }
    }

    fn extensions(self) -> Object {
        self.rest
            .into_iter()
            .map(|(key, raw)| (key, Json::from_checked(raw)))
            .collect()
    }

    fn children<T>(&mut self, key: &str, decode: fn(&str, &str) -> Result<T>) -> Result<Vec<T>> {
        let values = self.take::<Vec<&RawValue>>(key)?;
        values
            .into_iter()
            .enumerate()
            .map(|(i, value)| decode(value.get(), &format!("{}/{key}/{i}", self.path)))
            .collect()
    }

    fn header(&mut self, expected: &str) -> Result<u32> {
        if self.take::<String>("record")? != expected {
            return Err(CoreError::invalid(
                "/record",
                format!("expected {expected}"),
            ));
        }
        let version = self.take::<u32>("schema_version")?;
        if version != SCHEMA_VERSION {
            return Err(CoreError::UnsupportedVersion(version));
        }
        Ok(version)
    }
}

impl Dataset {
    fn decode(input: &str, path: &str) -> Result<Self> {
        let mut f = Fields::new(input, path)?;
        Ok(Self {
            schema_version: f.header("dataset")?,
            id: f.take("id")?,
            name: f.take("name")?,
            description: f.optional("description")?,
            example_count: f.optional("example_count")?,
            created_at: f.optional("created_at")?,
            updated_at: f.optional("updated_at")?,
            tags: f.optional("tags")?,
            meta: f.optional("meta")?,
            extra: f.extensions(),
        })
    }
}

impl Example {
    fn decode(input: &str, path: &str) -> Result<Self> {
        let mut f = Fields::new(input, path)?;
        Ok(Self {
            schema_version: f.header("example")?,
            id: f.take("id")?,
            dataset_id: f.take("dataset_id")?,
            turns: f.children("turns", Turn::decode)?,
            created_at: f.optional("created_at")?,
            updated_at: f.optional("updated_at")?,
            tags: f.optional("tags")?,
            meta: f.optional("meta")?,
            extra: f.extensions(),
        })
    }
}

impl Turn {
    fn decode(input: &str, path: &str) -> Result<Self> {
        let mut f = Fields::new(input, path)?;
        Ok(Self {
            id: f.take("id")?,
            scope: f.take("scope")?,
            role: f.take("role")?,
            blocks: f.children("blocks", Block::decode)?,
            meta: f.optional("meta")?,
            extra: f.extensions(),
        })
    }
}

impl Block {
    fn decode(input: &str, path: &str) -> Result<Self> {
        let mut f = Fields::new(input, path)?;
        Ok(Self {
            id: f.take("id")?,
            content: Content::from_parts(
                f.take("kind")?,
                f.take("version")?,
                Json::from_checked(f.take("data")?),
                path,
            )?,
            meta: f.optional("meta")?,
            extra: f.extensions(),
        })
    }
}

impl Content {
    pub(crate) fn from_parts(kind: String, version: u64, data: Json, path: &str) -> Result<Self> {
        if version != 1 {
            return Ok(Self::Opaque {
                kind,
                version,
                data,
            });
        }
        let path = format!("{path}/data");
        let fields = || Fields::new(data.as_str(), &path);
        match kind.as_str() {
            "text" | "context" | "summary" => {
                let mut f = fields()?;
                let text = Text {
                    text: f.take("text")?,
                    extra: f.extensions(),
                };
                Ok(match kind.as_str() {
                    "text" => Self::Text(text),
                    "context" => Self::Context(text),
                    _ => Self::Summary(text),
                })
            }
            "thinking" => {
                let mut f = fields()?;
                let provenance = f
                    .optional::<&RawValue>("provenance")?
                    .map(|value| Provenance::decode(value.get(), &format!("{path}/provenance")))
                    .transpose()?;
                Ok(Self::Thinking(Thinking {
                    text: f.take("text")?,
                    channel: f.optional("channel")?,
                    provenance,
                    extra: f.extensions(),
                }))
            }
            "tool_call" => {
                let mut f = fields()?;
                Ok(Self::ToolCall(ToolCall {
                    call_id: f.take("call_id")?,
                    name: f.take("name")?,
                    arguments: f.take("arguments")?,
                    schema: f.optional("schema")?,
                    extra: f.extensions(),
                }))
            }
            "tool_result" => {
                let mut f = fields()?;
                Ok(Self::ToolResult(ToolResult {
                    call_id: f.take("call_id")?,
                    output: f.take("output")?,
                    extra: f.extensions(),
                }))
            }
            _ => Ok(Self::Opaque {
                kind,
                version,
                data,
            }),
        }
    }
}

impl Provenance {
    fn decode(input: &str, path: &str) -> Result<Self> {
        let mut f = Fields::new(input, path)?;
        let origin = f.take::<String>("origin")?;
        Ok(match origin.as_str() {
            "recorded" => Self::Recorded {
                extra: f.extensions(),
            },
            "manual" => Self::Manual {
                extra: f.extensions(),
            },
            "synthetic" => Self::Synthetic(Box::new(Generation {
                provider: f.take("provider")?,
                model_id: f.take("model_id")?,
                generated_at: f.take("generated_at")?,
                parameters: f.take("parameters")?,
                source_example_id: f.take("source_example_id")?,
                review_status: f.take("review_status")?,
                extra: f.extensions(),
            })),
            _ => Self::Other {
                origin,
                extra: f.extensions(),
            },
        })
    }
}

// Use the same entry points for standalone entities and nested records.
macro_rules! json_record {
    ($ty:ty) => {
        impl $ty {
            pub fn from_json(input: &str) -> Result<Self> {
                check_json(input)?;
                let record = Self::decode(input, "")?;
                record.validate()?;
                Ok(record)
            }

            pub fn to_json(&self) -> Result<String> {
                self.validate()?;
                serde_json::to_string(self).map_err(|e| CoreError::invalid("", e))
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(de: D) -> std::result::Result<Self, D::Error> {
                let raw = Box::<RawValue>::deserialize(de)?;
                Self::from_json(raw.get()).map_err(serde::de::Error::custom)
            }
        }
    };
}

json_record!(Dataset);
json_record!(Example);
json_record!(Turn);
json_record!(Block);

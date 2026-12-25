use std::collections::{BTreeMap, HashSet};
use std::fmt;

use serde::{
    Deserialize, Serialize,
    de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use serde_json::value::RawValue;

use super::{CoreError, Result};

/// Arbitrary values stay as JSON text, including decimal and integer literals.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Json(Box<RawValue>);

pub type Object = BTreeMap<String, Json>;

impl Json {
    pub fn parse(input: &str) -> Result<Self> {
        check_json(input)?;
        serde_json::from_str(input)
            .map(Self)
            .map_err(|e| CoreError::invalid("", e))
    }

    pub(super) fn from_checked(raw: &RawValue) -> Self {
        Self(raw.to_owned())
    }

    pub fn as_str(&self) -> &str {
        self.0.get()
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: de::Deserializer<'de>>(de: D) -> std::result::Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(de)?;
        check_json(raw.get()).map_err(de::Error::custom)?;
        Ok(Self(raw))
    }
}

impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}
impl Eq for Json {}

pub(super) fn pointer(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

// Validate *before* decoding into maps. RawValue alone would happily keep
// duplicate keys, and a conventional object decoder can silently drop them.
pub(crate) fn check_json(input: &str) -> Result<()> {
    let mut de = serde_json::Deserializer::from_str(input);
    let mut check = Check {
        path: String::new(),
    };
    (&mut check)
        .deserialize(&mut de)
        .and_then(|_| de.end())
        .map_err(|e| CoreError::invalid(check.path, e))
}

struct Check {
    path: String,
}

impl<'de> DeserializeSeed<'de> for &mut Check {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, de: D) -> std::result::Result<(), D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for &mut Check {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> std::result::Result<(), M::Error> {
        let mut keys = HashSet::new();
        let base = self.path.len();
        while let Some(key) = map.next_key::<String>()? {
            self.path = pointer(&self.path, &key);
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate object key"));
            }
            map.next_value_seed(&mut *self)?;
            self.path.truncate(base);
        }
        Ok(())
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> std::result::Result<(), S::Error> {
        let base = self.path.len();
        for index in 0.. {
            self.path.push_str(&format!("/{index}"));
            let end = seq.next_element_seed(&mut *self)?.is_none();
            self.path.truncate(base);
            if end {
                break;
            }
        }
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> std::result::Result<(), E> {
        Ok(())
    }
}

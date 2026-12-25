use thiserror::Error;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("invalid field at {path}: {reason}")]
    Invalid { path: String, reason: String },
    #[error("unsupported schema version {0} at /schema_version")]
    UnsupportedVersion(u32),
    #[error("duplicate id {id:?} at {path}")]
    DuplicateId { path: String, id: String },
    #[error("unknown {entity} {id:?}")]
    NotFound { entity: &'static str, id: String },
    #[error("invalid index {index} at {path}")]
    Index { path: String, index: usize },
}

impl CoreError {
    pub(crate) fn invalid(path: impl Into<String>, reason: impl ToString) -> Self {
        Self::Invalid {
            path: path.into(),
            reason: reason.to_string(),
        }
    }

    pub(crate) fn missing(entity: &'static str, id: &str) -> Self {
        Self::NotFound {
            entity,
            id: id.into(),
        }
    }
}

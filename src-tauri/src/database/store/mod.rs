mod conversion;
pub use conversion::*;
mod datasets;
mod duplicates;
mod editor;
mod examples;
mod exchange;
mod generation;
pub use generation::*;
mod intelligence;
pub use intelligence::*;
mod job;
mod operations;
mod pages;
mod statistics;
pub use statistics::*;
mod templates;
mod turns;
mod validation;
mod versions;
pub use templates::*;
pub use validation::*;
pub use versions::*;

pub use duplicates::{Group, Member};
pub use editor::{Entry, Snapshot, Stamp};
pub use exchange::{Analysis, Imported, Issue, Policy};
pub use job::{Job, Progress};
pub use operations::Change;
pub use pages::{Card, Catalog, Details, Filter, Page, Sort, Stats, SummaryRow};

use rusqlite::{Connection, Row, TransactionBehavior};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use thiserror::Error;

use super::{StorageError, open_database};
use crate::core::{CoreError, Json, Timestamp};

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("operation cancelled")]
    Cancelled,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("line {0}: {1}")]
    Line(u64, String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("the example has changed since it was opened")]
    Conflict,
    #[error("opening studio database: {0:?}")]
    Open(StorageError),
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("invalid stored value at {0}")]
    Corrupt(String),
}

type Result<T> = std::result::Result<T, StoreError>;

/// On-disk storage scoped to a directory. Only the addressed example is loaded.
///
/// ```
/// use sft_dataset_studio::{core::Dataset, database::SqliteStore};
///
/// let directory = tempfile::tempdir()?;
/// let mut store = SqliteStore::open(directory.path())?;
/// let dataset = Dataset::new("Fixture");
/// store.create_dataset(&dataset)?;
/// let example = dataset.new_example();
/// store.create_example(&example)?;
/// assert_eq!(store.get_example(&dataset.id, &example.id)?, example);
/// assert_eq!(store.get_dataset(&dataset.id)?.example_count, Some(1));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct SqliteStore {
    db: Connection,
}

impl SqliteStore {
    /// The same directory and migrations used by the desktop storage check.
    pub fn open(directory: &Path) -> Result<Self> {
        let (db, _) = open_database(directory).map_err(StoreError::Open)?;
        pages::configure(&db)?;
        Ok(Self { db })
    }

    fn write<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}

fn encode<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string(value)?)
}

fn optional<T: Serialize>(value: &Option<T>) -> Result<Option<String>> {
    value.as_ref().map(encode).transpose()
}

fn decode<T: DeserializeOwned>(input: &str) -> Result<T> {
    let checked = Json::parse(input)?;
    Ok(serde_json::from_str(checked.as_str())?)
}

fn attribute<T: DeserializeOwned>(row: &Row<'_>, name: &str) -> Result<Option<T>> {
    row.get::<_, Option<String>>(name)?
        .as_deref()
        .map(decode)
        .transpose()
}

fn date(row: &Row<'_>, name: &str) -> Result<Option<Timestamp>> {
    row.get::<_, Option<String>>(name)?
        .map(Timestamp::try_from)
        .transpose()
        .map_err(|_| StoreError::Corrupt(name.into()))
}

fn changed(count: usize, entity: &'static str, id: &str) -> Result<()> {
    if count == 0 {
        return Err(CoreError::missing(entity, id).into());
    }
    Ok(())
}

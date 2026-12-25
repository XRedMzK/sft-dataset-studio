//! Application database and storage for the internal records.
mod migrations;
mod store;

pub use store::{Entry, Snapshot, SqliteStore, Stamp, StoreError};

use std::{fs, path::Path, time::Duration};

use rusqlite::{Connection, ErrorCode, OpenFlags};

const FILE_NAME: &str = "studio.sqlite3";

#[derive(Debug, PartialEq, Eq)]
pub enum StorageError {
    Busy,
    NewerSchema,
    InvalidDatabase,
    Unavailable,
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Self::InvalidDatabase,
            _ => Self::Unavailable,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct StorageInfo {
    pub file_name: &'static str,
    pub sqlite_version: &'static str,
    pub schema_version: u32,
}

fn open_database(directory: &Path) -> Result<(Connection, u32), StorageError> {
    fs::create_dir_all(directory).map_err(|_| StorageError::Unavailable)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut db = Connection::open_with_flags(directory.join(FILE_NAME), flags)?;
    db.busy_timeout(Duration::from_secs(2))?;
    let schema_version = migrations::prepare(&mut db)?;
    Ok((db, schema_version))
}

pub fn check_storage(directory: &Path) -> Result<StorageInfo, StorageError> {
    let (_db, schema_version) = open_database(directory)?;
    Ok(StorageInfo {
        file_name: FILE_NAME,
        sqlite_version: rusqlite::version(),
        schema_version,
    })
}

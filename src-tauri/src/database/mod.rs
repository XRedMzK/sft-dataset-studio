//! Application metadata only. Dataset files have a separate lifecycle.
mod migrations;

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

pub fn check_storage(directory: &Path) -> Result<StorageInfo, StorageError> {
    fs::create_dir_all(directory).map_err(|_| StorageError::Unavailable)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut db = Connection::open_with_flags(directory.join(FILE_NAME), flags)?;
    db.busy_timeout(Duration::from_secs(2))?;
    let schema_version = migrations::prepare(&mut db)?;
    Ok(StorageInfo {
        file_name: FILE_NAME,
        sqlite_version: rusqlite::version(),
        schema_version,
    })
}

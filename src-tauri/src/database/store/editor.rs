use super::{Result, SqliteStore, StoreError};
use crate::core::{Dataset, Example, Timestamp};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub dataset_id: String,
    pub dataset_name: String,
    pub id: String,
    pub sequence: i64,
}

#[derive(Debug, Serialize)]
pub struct Snapshot {
    // A JSON string keeps arbitrary numbers away from the JS IPC decoder.
    pub json: String,
    pub revision: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stamp {
    pub updated_at: Timestamp,
    pub revision: String,
}

pub(super) fn revision(db: &Connection, parent: &str, id: &str) -> Result<String> {
    db.query_row(
        "SELECT revision FROM examples WHERE dataset_id=?1 AND id=?2",
        [parent, id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(StoreError::Conflict)
}

impl SqliteStore {
    /// The switcher needs references, never the contents of other examples.
    pub fn editor_catalog(&self) -> Result<Vec<Entry>> {
        self.recent(None)
    }

    pub fn recent(&self, include: Option<(&str, &str)>) -> Result<Vec<Entry>> {
        let mut stmt = self.db.prepare(
            "SELECT e.dataset_id,d.name,e.id,e.sequence FROM examples e
             JOIN datasets d ON d.id=e.dataset_id
             WHERE e.sequence IN (SELECT sequence FROM examples ORDER BY sequence DESC LIMIT 50)
                OR (e.dataset_id=?1 AND e.id=?2)
             ORDER BY e.sequence DESC",
        )?;
        Ok(stmt
            .query_map([include.map(|v| v.0), include.map(|v| v.1)], |row| {
                Ok(Entry {
                    dataset_id: row.get(0)?,
                    dataset_name: row.get(1)?,
                    id: row.get(2)?,
                    sequence: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn open_draft(&self, parent: &str, id: &str) -> Result<Snapshot> {
        let tx = self.db.unchecked_transaction()?;
        let revision = revision(&tx, parent, id)?;
        let example = Self::read_example(&tx, parent, id)?;
        tx.commit()?;
        Ok(Snapshot {
            json: example.to_json()?,
            revision,
        })
    }

    /// The first example gets a local dataset only when the database has none.
    /// A conflict copy always receives a fresh identity, including after deletion.
    pub fn create_draft(
        &mut self,
        parent: Option<&str>,
        copy: Option<Example>,
    ) -> Result<Snapshot> {
        self.write(|db| {
            let existing = match parent {
                Some(id) => db
                    .query_row("SELECT id FROM datasets WHERE id=?1", [id], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()?,
                None => db
                    .query_row("SELECT id FROM datasets ORDER BY rowid LIMIT 1", [], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()?,
            };
            let mut dataset = Dataset::new("Мои примеры");
            if let Some(id) = existing {
                dataset.id = id;
            } else {
                if parent.is_some() && copy.is_none() {
                    return Err(StoreError::Conflict);
                }
                Self::insert_dataset(db, &dataset)?;
            }
            let mut example = dataset.new_example();
            if let Some(source) = copy {
                source.validate()?;
                example.tags = source.tags;
                example.meta = source.meta;
                example.extra = source.extra;
                example.turns = source.turns;
            }
            let json = example.to_json()?;
            Self::insert_example(db, &example)?;
            Ok(Snapshot {
                json,
                revision: revision(db, &dataset.id, &example.id)?,
            })
        })
    }

    pub fn save_draft(&mut self, example: &Example, expected: &str) -> Result<Stamp> {
        example.validate()?;
        self.write(|db| {
            // BEGIN IMMEDIATE covers the check and the complete M1 tree replacement.
            if expected.is_empty() || revision(db, &example.dataset_id, &example.id)? != expected {
                return Err(StoreError::Conflict);
            }
            let updated_at = Timestamp::now();
            Self::replace_example(db, example, &updated_at)?;
            let revision = revision(db, &example.dataset_id, &example.id)?;
            if revision.is_empty() || revision == expected {
                return Err(StoreError::Corrupt("examples.revision".into()));
            }
            Ok(Stamp {
                updated_at,
                revision,
            })
        })
    }
}

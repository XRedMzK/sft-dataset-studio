use super::{Result, SqliteStore, attribute, changed, date, decode, encode, optional};
use crate::core::{CoreError, Dataset, Timestamp};
use rusqlite::params;

impl SqliteStore {
    pub fn create_dataset(&mut self, dataset: &Dataset) -> Result<()> {
        dataset.validate()?;
        if dataset.example_count.unwrap_or(0) != 0 {
            return Err(CoreError::invalid("/example_count", "new dataset must be empty").into());
        }
        self.write(|db| Self::insert_dataset(db, dataset))
    }

    pub(super) fn insert_dataset(db: &rusqlite::Connection, dataset: &Dataset) -> Result<()> {
        db.execute("INSERT INTO datasets
                (id, schema_version, name, description, created_at, updated_at, example_count, tags, meta, extra)
                VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![dataset.id, dataset.schema_version, dataset.name, dataset.description,
                    dataset.created_at.as_ref().map(Timestamp::as_str),
                    dataset.updated_at.as_ref().map(Timestamp::as_str),
                    dataset.example_count.map(|_| 0), optional(&dataset.tags)?,
                    optional(&dataset.meta)?,encode(&dataset.extra)?])?;
        Ok(())
    }

    pub fn get_dataset(&self, id: &str) -> Result<Dataset> {
        Self::read_dataset(&self.db, id)
    }

    pub(super) fn read_dataset(db: &rusqlite::Connection, id: &str) -> Result<Dataset> {
        let mut stmt = db.prepare_cached("SELECT * FROM datasets WHERE id=?1")?;
        let mut rows = stmt.query([id])?;
        let row = rows
            .next()?
            .ok_or_else(|| CoreError::missing("dataset", id))?;
        let dataset = Dataset {
            id: row.get("id")?,
            schema_version: row.get("schema_version")?,
            name: row.get("name")?,
            description: row.get("description")?,
            example_count: row
                .get::<_, Option<i64>>("example_count")?
                .map(|n| n as u64),
            created_at: date(row, "created_at")?,
            updated_at: date(row, "updated_at")?,
            tags: attribute(row, "tags")?,
            meta: attribute(row, "meta")?,
            extra: decode(&row.get::<_, String>("extra")?)?,
        };
        dataset.validate()?;
        Ok(dataset)
    }

    /// The original creation time and the database-managed count are immutable here.
    pub fn update_dataset(&mut self, dataset: &Dataset) -> Result<()> {
        dataset.validate()?;
        self.write(|db| {
            let count = db.execute(
                "UPDATE datasets SET name=?2, description=?3, updated_at=?4,
                tags=?5, meta=?6, extra=?7 WHERE id=?1",
                params![
                    dataset.id,
                    dataset.name,
                    dataset.description,
                    Timestamp::now().as_str(),
                    optional(&dataset.tags)?,
                    optional(&dataset.meta)?,
                    encode(&dataset.extra)?
                ],
            )?;
            changed(count, "dataset", &dataset.id)
        })
    }

    pub fn delete_dataset(&mut self, id: &str) -> Result<()> {
        self.write(|db| {
            db.execute("DELETE FROM picked WHERE dataset=?1", [id])?;
            changed(
                db.execute("DELETE FROM datasets WHERE id=?1", [id])?,
                "dataset",
                id,
            )
        })
    }

    pub fn dataset_ids(&self, offset: u32, limit: u32) -> Result<Vec<String>> {
        let mut stmt = self
            .db
            .prepare("SELECT id FROM datasets ORDER BY id LIMIT ?1 OFFSET ?2")?;
        Ok(stmt
            .query_map([limit, offset], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

use super::{Result, SqliteStore, attribute, changed, date, decode, encode, optional, turns};
use crate::core::{CoreError, Example, Timestamp};
use rusqlite::{Connection, params};

pub(super) fn touch_dataset(db: &Connection, id: &str, delta: i32, now: &Timestamp) -> Result<()> {
    let count = db.execute(
        "UPDATE datasets SET updated_at=?2,
        example_count=coalesce(example_count,0)+?3 WHERE id=?1",
        params![id, now.as_str(), delta],
    )?;
    changed(count, "dataset", id)
}

impl SqliteStore {
    pub fn create_example(&mut self, example: &Example) -> Result<()> {
        example.validate()?;
        self.write(|db| Self::insert_example(db, example))
    }

    pub(super) fn insert_example(db: &Connection, example: &Example) -> Result<()> {
        touch_dataset(db, &example.dataset_id, 1, &Timestamp::now())?;
        Self::insert_record(db, example)
    }
    pub(super) fn insert_record(db: &Connection, example: &Example) -> Result<()> {
        db.prepare_cached(
            "INSERT INTO examples
                (dataset_id, id, schema_version, created_at, updated_at, tags, meta, extra)
                VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        )?
        .execute(params![
            example.dataset_id,
            example.id,
            example.schema_version,
            example.created_at.as_ref().map(Timestamp::as_str),
            example.updated_at.as_ref().map(Timestamp::as_str),
            optional(&example.tags)?,
            optional(&example.meta)?,
            encode(&example.extra)?
        ])?;
        turns::insert(db, example)
    }

    /// The header, turns and blocks come from one consistent read snapshot.
    pub fn get_example(&self, dataset_id: &str, id: &str) -> Result<Example> {
        let tx = self.db.unchecked_transaction()?;
        let example = Self::read_example(&tx, dataset_id, id)?;
        tx.commit()?;
        Ok(example)
    }

    pub(super) fn read_example(db: &Connection, dataset_id: &str, id: &str) -> Result<Example> {
        let mut example = {
            let mut stmt =
                db.prepare_cached("SELECT * FROM examples WHERE dataset_id=?1 AND id=?2")?;
            let mut rows = stmt.query([dataset_id, id])?;
            let row = rows
                .next()?
                .ok_or_else(|| CoreError::missing("example", id))?;
            Example {
                dataset_id: row.get("dataset_id")?,
                id: row.get("id")?,
                schema_version: row.get("schema_version")?,
                created_at: date(row, "created_at")?,
                updated_at: date(row, "updated_at")?,
                tags: attribute(row, "tags")?,
                meta: attribute(row, "meta")?,
                extra: decode(&row.get::<_, String>("extra")?)?,
                turns: Vec::new(),
            }
        };
        example.turns = turns::load(db, dataset_id, id)?;
        example.validate()?;
        Ok(example)
    }

    /// Replace the addressed example only. Cascades clear obsolete child rows.
    pub fn update_example(&mut self, example: &Example) -> Result<()> {
        example.validate()?;
        self.write(|db| Self::replace_example(db, example, &Timestamp::now()))
    }

    pub(super) fn replace_example(
        db: &Connection,
        example: &Example,
        now: &Timestamp,
    ) -> Result<()> {
        let count = db.execute(
            "UPDATE examples SET updated_at=?3, tags=?4, meta=?5, extra=?6
                WHERE dataset_id=?1 AND id=?2",
            params![
                example.dataset_id,
                example.id,
                now.as_str(),
                optional(&example.tags)?,
                optional(&example.meta)?,
                encode(&example.extra)?
            ],
        )?;
        changed(count, "example", &example.id)?;
        db.execute(
            "DELETE FROM turns WHERE dataset_id=?1 AND example_id=?2",
            [&example.dataset_id, &example.id],
        )?;
        turns::insert(db, example)?;
        touch_dataset(db, &example.dataset_id, 0, now)
    }

    pub fn delete_example(&mut self, dataset_id: &str, id: &str) -> Result<()> {
        self.write(|db| {
            let count = db.execute(
                "DELETE FROM examples WHERE dataset_id=?1 AND id=?2",
                [dataset_id, id],
            )?;
            changed(count, "example", id)?;
            touch_dataset(db, dataset_id, -1, &Timestamp::now())
        })
    }

    pub fn example_ids(&self, dataset_id: &str, offset: u32, limit: u32) -> Result<Vec<String>> {
        let mut stmt = self.db.prepare(
            "SELECT id FROM examples WHERE dataset_id=?1
            ORDER BY sequence LIMIT ?2 OFFSET ?3",
        )?;
        Ok(stmt
            .query_map(params![dataset_id, limit, offset], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

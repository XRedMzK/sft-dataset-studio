use super::{Job, Result, SqliteStore, StoreError, operations::recount};
use crate::core::Example;
use rusqlite::params;
use serde::Serialize;
use serde_json::value::RawValue;
use std::collections::{BTreeMap, BTreeSet};

// Sort object keys recursively without constructing a floating-point JSON DOM.
// Equality is conservative: numbers retain their spelling, and text is exact.
fn canonical(input: &str, out: &mut String) -> Result<()> {
    match input.trim().as_bytes().first() {
        Some(b'{') => {
            out.push('{');
            let fields: BTreeMap<String, &RawValue> = serde_json::from_str(input)?;
            for (i, (key, value)) in fields.into_iter().enumerate() {
                if i > 0 {
                    out.push(',')
                }
                out.push_str(&serde_json::to_string(&key)?);
                out.push(':');
                canonical(value.get(), out)?;
            }
            out.push('}');
        }
        Some(b'[') => {
            out.push('[');
            let items: Vec<&RawValue> = serde_json::from_str(input)?;
            for (i, item) in items.into_iter().enumerate() {
                if i > 0 {
                    out.push(',')
                }
                canonical(item.get(), out)?;
            }
            out.push(']');
        }
        Some(b'"') => out.push_str(&serde_json::to_string(&serde_json::from_str::<String>(
            input,
        )?)?),
        _ => out.push_str(input.trim()),
    }
    Ok(())
}

pub(super) fn content(mut e: Example) -> Result<String> {
    for turn in &mut e.turns {
        turn.id.clear();
        for block in &mut turn.blocks {
            block.id.clear()
        }
    }
    let raw = serde_json::to_string(&(e.turns, e.extra))?;
    let mut out = String::with_capacity(raw.len());
    canonical(&raw, &mut out)?;
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub dataset: String,
    pub name: String,
    pub id: String,
    pub sequence: i64,
}
#[derive(Debug, Serialize)]
pub struct Group {
    pub key: i64,
    pub count: i64,
    pub items: Vec<Member>,
}

impl SqliteStore {
    pub fn find_duplicates(&mut self, source: &str, other: Option<&str>, job: &Job) -> Result<i64> {
        if Some(source) == other {
            return Err(StoreError::Invalid("sameTarget"));
        }
        let tx = self.db.transaction()?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS temp.match_keys;DROP TABLE IF EXISTS temp.members;
            CREATE TEMP TABLE match_keys(g INTEGER PRIMARY KEY,content TEXT NOT NULL UNIQUE,
                n INTEGER DEFAULT 1, origins INTEGER NOT NULL);
            CREATE TEMP TABLE members(g INTEGER,dataset TEXT,id TEXT,rev TEXT,PRIMARY KEY(g,dataset,id)) WITHOUT ROWID;",
        )?;
        let mut total = 0;
        for ds in [Some(source), other].into_iter().flatten() {
            total += Self::read_dataset(&tx, ds)?.example_count.unwrap_or(0) as i64;
        }
        let mut n = 0;
        for ds in [Some(source), other].into_iter().flatten() {
            let mut cursor = tx.prepare(
                "SELECT id,revision FROM examples WHERE dataset_id=?1 ORDER BY sequence",
            )?;
            let mut rows = cursor.query([ds])?;
            let mut groups = tx.prepare(
                "INSERT INTO match_keys(content,origins) VALUES(?1,?2)
              ON CONFLICT(content) DO UPDATE SET n=n+1,origins=origins|excluded.origins RETURNING g",
            )?;
            let mut link = tx.prepare("INSERT INTO members VALUES(?1,?2,?3,?4)")?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let rev: String = row.get(1)?;
                let key = content(Self::read_example(&tx, ds, &id)?)?;
                let g: i64 = groups
                    .query_row(params![key, if ds == source { 1 } else { 2 }], |r| r.get(0))?;
                link.execute(params![g, ds, id, rev])?;
                n += 1;
                job.tick(n, total)?;
            }
        }
        tx.execute(
            "DELETE FROM match_keys WHERE n<2 OR origins<>?1",
            [if other.is_some() { 3 } else { 1 }],
        )?;
        let count = tx.query_row("SELECT count(*) FROM match_keys", [], |r| r.get(0))?;
        job.check()?;
        tx.commit()?;
        Ok(count)
    }

    pub fn group(&self, index: u32, offset: u32) -> Result<Group> {
        let (key, count) = self.db.query_row(
            "SELECT g,n FROM match_keys ORDER BY g LIMIT 1 OFFSET ?1",
            [index],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let items = self
            .db
            .prepare(
                "SELECT m.dataset,d.name,m.id,e.sequence FROM members m
           JOIN datasets d ON d.id=m.dataset JOIN examples e ON e.dataset_id=m.dataset AND e.id=m.id
           WHERE m.g=?1 ORDER BY m.dataset,m.id LIMIT 20 OFFSET ?2",
            )?
            .query_map(params![key, offset], |r| {
                Ok(Member {
                    dataset: r.get(0)?,
                    name: r.get(1)?,
                    id: r.get(2)?,
                    sequence: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Group { key, count, items })
    }

    pub fn keep_duplicate(&mut self, key: i64, dataset: &str, id: &str, job: &Job) -> Result<i64> {
        self.write(|db| {
            let count: i64 = db.query_row("SELECT n FROM match_keys WHERE g=?1", [key], |r| r.get(0))?;
            let good: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM members WHERE g=?1 AND dataset=?2 AND id=?3) AND
              NOT EXISTS(SELECT 1 FROM members m LEFT JOIN examples e ON e.dataset_id=m.dataset AND e.id=m.id
              WHERE m.g=?1 AND m.rev IS NOT e.revision)",
                params![key, dataset, id],
                |r| r.get(0),
            )?;
            if !good {
                return Err(StoreError::Conflict);
            }
            let mut touched = BTreeSet::new();
            let mut n = 0;
            {
                let mut stmt = db.prepare("SELECT dataset,id FROM members WHERE g=?1 AND NOT(dataset=?2 AND id=?3)")?;
                let mut rows = stmt.query(params![key, dataset, id])?;
                while let Some(row) = rows.next()? {
                    let d: String = row.get(0)?;
                    let example: String = row.get(1)?;
                    db.prepare_cached("DELETE FROM examples WHERE dataset_id=?1 AND id=?2")?
                         .execute([&d, &example])?;
                    db.execute("DELETE FROM picked WHERE dataset=?1 AND id=?2", [&d, &example])?;
                    touched.insert(d);
                    n += 1;
                    job.tick(n, count - 1)?;
                }
            }
            if n + 1 != count {
                return Err(StoreError::Conflict);
            }
            for d in touched {
                recount(db, &d)?
            }
            db.execute("DELETE FROM members WHERE g=?1", [key])?;
            db.execute("DELETE FROM match_keys WHERE g=?1", [key])?;
            job.check()?;
            Ok(n)
        })
    }

    pub fn clear_scan(&self) -> Result<()> {
        self.db.execute_batch("DROP TABLE IF EXISTS temp.members; DROP TABLE IF EXISTS temp.match_keys; DROP TABLE IF EXISTS temp.issues;")?;
        Ok(())
    }
}

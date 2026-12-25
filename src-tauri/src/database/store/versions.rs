//! Immutable, ordered snapshots. Content is shared at the granularity of one v1 example.
use super::{Job, Result, SqliteStore, StoreError, encode, optional};
use crate::core::{Dataset, Example, Timestamp};
use rusqlite::{Connection, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct Version {
    pub id: String,
    pub title: String,
    pub description: String,
    pub created: String,
    pub size: i64,
    pub source: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub added: i64,
    pub removed: i64,
    pub changed: i64,
    pub moved: i64,
    pub before: String,
    pub after: String,
    pub items: Vec<(String, String)>,
    pub total: i64,
}

fn read(db: &Connection, dataset: &str, id: &str) -> Result<(Dataset, i64)> {
    let (json, n): (String, i64) = db.query_row(
        "SELECT header,size FROM snapshots WHERE dataset=?1 AND id=?2",
        [dataset, id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let h = Dataset::from_json(&json)?;
    if h.id != dataset || h.example_count.is_some_and(|k| k != n as u64) {
        return Err(StoreError::Invalid("snapshot"));
    }
    Ok((h, n))
}
fn seal(
    db: &Connection,
    d: &Dataset,
    size: i64,
    id: &str,
    title: &str,
    description: &str,
    source: Option<&str>,
) -> Result<()> {
    if title.trim().is_empty() {
        return Err(StoreError::Invalid("name"));
    }
    if d.example_count.is_some_and(|n| n != size as u64) {
        return Err(StoreError::Invalid("snapshot"));
    }
    db.execute(
        "INSERT INTO snapshots(id,dataset,title,description,created,source,header,size)
 VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            id,
            d.id,
            title.trim(),
            description,
            Timestamp::now().as_str(),
            source,
            d.to_json()?,
            size
        ],
    )?;
    Ok(())
}
fn capture(
    db: &Connection,
    dataset: &str,
    title: &str,
    description: &str,
    job: &Job,
) -> Result<String> {
    let data = SqliteStore::read_dataset(db, dataset)?;
    let version = Uuid::new_v4().to_string();
    let mut records =
        db.prepare("SELECT id FROM examples WHERE dataset_id=?1 ORDER BY sequence")?;
    let mut save = db.prepare("INSERT OR IGNORE INTO snapshot_objects VALUES(?1,?2)")?;
    let mut verify = db.prepare("SELECT body=?2 FROM snapshot_objects WHERE digest=?1")?;
    let mut add = db.prepare("INSERT INTO snapshot_entries VALUES(?1,?2,?3,?4)")?;
    let mut n = 0;
    for row in records.query_map([dataset], |r| r.get::<_, String>(0))? {
        job.check()?;
        let id = row?;
        let body = SqliteStore::read_example(db, dataset, &id)?.to_json()?;
        let digest = Sha256::digest(body.as_bytes());
        if save.execute(params![&digest[..], body])? == 0
            && !verify.query_row(params![&digest[..], body], |r| r.get::<_, bool>(0))?
        {
            return Err(StoreError::Invalid("snapshot"));
        }
        add.execute(params![version, n, id, &digest[..]])?;
        n += 1;
        job.tick(n, data.example_count.unwrap_or_default() as i64)?;
    }
    seal(db, &data, n, &version, title, description, None)?;
    job.check()?;
    Ok(version)
}
fn branch(
    db: &Connection,
    data: &Dataset,
    count: i64,
    source: &str,
    title: &str,
    note: &str,
    job: &Job,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    let inserted=db.execute("INSERT INTO snapshot_entries SELECT ?1,pos,example,digest FROM snapshot_entries WHERE version=?2", [&id,source])?;
    if inserted as i64 != count {
        return Err(StoreError::Invalid("snapshot"));
    }
    seal(db, data, count, &id, title, note, Some(source))?;
    job.check()?;
    Ok(id)
}
impl SqliteStore {
    pub fn versions(&self, dataset: &str) -> Result<Vec<Version>> {
        let mut q=self.db.prepare("SELECT id,title,description,created,size,source FROM snapshots WHERE dataset=?1 ORDER BY rowid DESC")?;
        Ok(q.query_map([dataset], |r| {
            Ok(Version {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                created: r.get(3)?,
                size: r.get(4)?,
                source: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }
    pub fn snapshot(
        &mut self,
        dataset: &str,
        title: &str,
        note: &str,
        source: Option<&str>,
        job: &Job,
    ) -> Result<String> {
        self.write(|db| {
            job.check()?;
            if let Some(v) = source {
                let (header, size) = read(db, dataset, v)?;
                branch(db, &header, size, v, title, note, job)
            } else {
                capture(db, dataset, title, note, job)
            }
        })
    }
    pub fn compare_versions(
        &self,
        dataset: &str,
        left: &str,
        right: &str,
        offset: u32,
        job: &Job,
    ) -> Result<Comparison> {
        job.check()?;
        let tx = self.db.unchecked_transaction()?;
        let mut diff = Comparison {
            added: 0,
            removed: 0,
            changed: 0,
            moved: 0,
            items: vec![],
            total: 0,
            before: read(&tx, dataset, left)?.0.to_json()?,
            after: read(&tx, dataset, right)?.0.to_json()?,
        };
        let mut q = tx.prepare(
            "SELECT a.example, a.pos, b.pos, a.digest IS NOT b.digest
             FROM snapshot_entries a LEFT JOIN snapshot_entries b
               ON b.version=?2 AND b.example=a.example
             WHERE a.version=?1 AND (a.pos IS NOT b.pos OR a.digest IS NOT b.digest)
             UNION ALL
             SELECT b.example,NULL,b.pos,1 FROM snapshot_entries b
             WHERE b.version=?2 AND NOT EXISTS (
                 SELECT 1 FROM snapshot_entries a WHERE a.version=?1 AND a.example=b.example
             ) ORDER BY 1",
        )?;
        let mut rows = q.query([left, right])?;
        while let Some(row) = rows.next()? {
            job.check()?;
            let kind = match (row.get::<_, Option<i64>>(1)?, row.get::<_, Option<i64>>(2)?) {
                (None, _) => {
                    diff.added += 1;
                    "added"
                }
                (_, None) => {
                    diff.removed += 1;
                    "removed"
                }
                (Some(a), Some(b)) => {
                    let changed = row.get::<_, bool>(3)?;
                    diff.changed += i64::from(changed);
                    diff.moved += i64::from(a != b);
                    if changed && a != b {
                        "both"
                    } else if changed {
                        "changed"
                    } else {
                        "moved"
                    }
                }
            };
            if diff.total >= offset as i64 && diff.items.len() < 40 {
                diff.items.push((row.get(0)?, kind.into()))
            }
            diff.total += 1;
        }
        Ok(diff)
    }
    pub fn restore_version(&mut self, dataset: &str, source: &str, job: &Job) -> Result<String> {
        self.write(|db| {
            let (mut h, count) = read(db, dataset, source)?;
            let backup = capture(
                db,
                dataset,
                "Перед восстановлением",
                "Автоматический снимок текущего состояния",
                job,
            )?;
            job.report(0, count)?;
            db.execute("DELETE FROM picked WHERE dataset=?1", [dataset])?;
            db.execute("DELETE FROM examples WHERE dataset_id=?1", [dataset])?;
            let mut q = db.prepare(
                "SELECT e.pos,e.example,e.digest,o.body FROM snapshot_entries e
                 JOIN snapshot_objects o USING(digest) WHERE version=?1 ORDER BY pos",
            )?;
            let mut rows = q.query([source])?;
            let mut n = 0;
            while let Some(row) = rows.next()? {
                job.check()?;
                let body: String = row.get(3)?;
                let e = Example::from_json(&body)?;
                if row.get::<_, i64>(0)? != n
                    || e.dataset_id != dataset
                    || e.id != row.get::<_, String>(1)?
                    || Sha256::digest(body.as_bytes())[..] != row.get::<_, Vec<u8>>(2)?
                {
                    return Err(StoreError::Invalid("snapshot"));
                }
                Self::insert_record(db, &e)?;
                n += 1;
                job.tick(n, count)?;
            }
            if n != count {
                return Err(StoreError::Invalid("snapshot"));
            }
            h.updated_at = Some(Timestamp::now());
            h.example_count = Some(count as u64);
            db.execute(
                "UPDATE datasets SET name=?2,description=?3,created_at=?4,updated_at=?5,
                 example_count=?6,tags=?7,meta=?8,extra=?9 WHERE id=?1",
                params![
                    dataset,
                    h.name,
                    h.description,
                    h.created_at.as_ref().map(Timestamp::as_str),
                    h.updated_at.as_ref().map(Timestamp::as_str),
                    count,
                    optional(&h.tags)?,
                    optional(&h.meta)?,
                    encode(&h.extra)?
                ],
            )?;
            let note = format!("Состояние до восстановления · {backup}");
            branch(db, &h, count, source, "Восстановлено", &note, job)
        })
    }
}

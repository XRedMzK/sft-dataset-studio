use super::{Result, SqliteStore, StoreError, attribute, changed};
use crate::core::{Dataset, Json, Object};
use rusqlite::{Connection, functions::FunctionFlags, params};
use serde::{Deserialize, Serialize};

pub(super) fn configure(db: &Connection) -> Result<()> {
    // All per-window indexes are private to the connection. Spill to disk.
    db.execute_batch(
        "PRAGMA temp_store=FILE; PRAGMA temp.cache_size=-2048;
        CREATE TEMP TABLE picked(dataset TEXT, id TEXT, revision TEXT NOT NULL,
            sequence INTEGER NOT NULL, PRIMARY KEY(dataset,id)) WITHOUT ROWID;
        CREATE INDEX temp.picked_by_position ON picked(dataset,sequence);",
    )?;
    db.set_prepared_statement_cache_capacity(32);
    db.create_scalar_function(
        "studio_contains",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let text = ctx.get::<String>(0)?;
            Ok(text.to_lowercase().contains(&ctx.get::<String>(1)?))
        },
    )?;
    Ok(())
}

pub(super) fn object(value: &str) -> Result<Object> {
    let checked = Json::parse(value)?;
    Ok(serde_json::from_str(checked.as_str())?)
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub name: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub meta: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub meta: Option<String>,
    pub count: i64,
    pub created: Option<String>,
    pub updated: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Catalog {
    pub items: Vec<Card>,
    pub total: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filter {
    pub search: String,
    pub tag: String,
    pub meta: String,
    pub sort: Sort,
}
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    First,
    Last,
    Id,
    Updated,
}
#[derive(Debug, Serialize)]
pub struct SummaryRow {
    pub id: String,
    pub sequence: i64,
    pub preview: String,
    pub tags: Vec<String>,
    pub meta: bool,
    pub updated: Option<String>,
    pub selected: bool,
}
#[derive(Debug, Serialize)]
pub struct Page {
    pub items: Vec<SummaryRow>,
    pub total: i64,
    pub selected: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub examples: i64,
    pub turns: i64,
    pub blocks: i64,
    pub users: i64,
    pub assistants: i64,
    pub thinking: i64,
    pub calls: i64,
    pub results: i64,
    pub synthetic: i64,
    pub metadata: i64,
    pub tagged: i64,
}

pub(super) fn require(db: &Connection, dataset: &str) -> Result<()> {
    let found: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM datasets WHERE id=?1)",
        [dataset],
        |r| r.get(0),
    )?;
    changed(usize::from(found), "dataset", dataset)
}

pub(super) fn selected(db: &Connection, dataset: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT count(*) FROM picked WHERE dataset=?1",
        [dataset],
        |r| r.get(0),
    )?)
}

pub(super) fn check_selected(db: &Connection, dataset: &str) -> Result<i64> {
    let n = selected(db, dataset)?;
    if n == 0 {
        return Err(StoreError::Invalid("emptySelection"));
    }
    let stale: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM picked p LEFT JOIN examples e
       ON e.dataset_id=p.dataset AND e.id=p.id WHERE p.dataset=?1 AND e.revision IS NOT p.revision)",
        [dataset],
        |r| r.get(0),
    )?;
    if stale {
        return Err(StoreError::Conflict);
    }
    Ok(n)
}

pub(super) const FILTER: &str = " FROM examples e WHERE e.dataset_id=?1
 AND (?2='' OR studio_contains(e.id,?2) OR EXISTS(
   SELECT 1 FROM blocks b WHERE b.dataset_id=e.dataset_id AND b.example_id=e.id
   AND (studio_contains(b.data,?2) OR EXISTS(
        SELECT 1 FROM json_tree(b.data) j
        WHERE (j.type='text' AND studio_contains(j.atom,?2))
           OR (typeof(j.key)='text' AND studio_contains(j.key,?2))))))
 AND (?3='' OR EXISTS(SELECT 1 FROM json_each(e.tags) WHERE value=?3))
 AND (?4='' OR (e.meta IS NOT NULL AND studio_contains(e.meta,?4)))";

impl SqliteStore {
    pub fn destinations(&self) -> Result<Vec<(String, String)>> {
        Ok(self
            .db
            .prepare("SELECT id,name FROM datasets ORDER BY rowid DESC")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn card(&self, id: &str) -> Result<Card> {
        let d = self.get_dataset(id)?;
        Ok(Card {
            id: d.id,
            name: d.name,
            description: d.description,
            tags: d.tags,
            meta: super::optional(&d.meta)?,
            count: d.example_count.unwrap_or(0) as i64,
            created: d.created_at.map(|t| t.as_str().into()),
            updated: d.updated_at.map(|t| t.as_str().into()),
        })
    }
    pub fn catalog(&self, offset: u32, limit: u32) -> Result<Catalog> {
        let tx = self.db.unchecked_transaction()?;
        let total = tx.query_row("SELECT count(*) FROM datasets", [], |r| r.get(0))?;
        let mut items = Vec::new();
        {
            let mut stmt = tx.prepare(
                "SELECT id,name,description,tags,meta,coalesce(example_count,0),created_at,updated_at
                FROM datasets ORDER BY rowid DESC LIMIT ?1 OFFSET ?2",
            )?;
            let mut rows = stmt.query([limit.clamp(1, 100), offset])?;
            while let Some(r) = rows.next()? {
                items.push(Card {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    tags: attribute(r, "tags")?,
                    meta: r.get(4)?,
                    count: r.get(5)?,
                    created: r.get(6)?,
                    updated: r.get(7)?,
                });
            }
        }
        tx.commit()?;
        Ok(Catalog { items, total })
    }
    pub fn set_details(&mut self, id: Option<&str>, fields: Details) -> Result<String> {
        if fields.name.trim().is_empty() {
            return Err(StoreError::Invalid("name"));
        }
        let mut d = if let Some(id) = id {
            self.get_dataset(id)?
        } else {
            Dataset::new(&fields.name)
        };
        d.name = fields.name;
        d.description = fields.description;
        d.tags = fields.tags;
        d.meta = fields.meta.as_deref().map(object).transpose()?;
        if id.is_some() {
            self.update_dataset(&d)?
        } else {
            self.create_dataset(&d)?
        }
        Ok(d.id)
    }

    pub fn page(&self, dataset: &str, filter: &Filter, offset: u32, limit: u32) -> Result<Page> {
        let tx = self.db.unchecked_transaction()?;
        require(&tx, dataset)?;
        let search = filter.search.to_lowercase();
        let meta = filter.meta.to_lowercase();
        let total = if search.is_empty() && filter.tag.is_empty() && meta.is_empty() {
            tx.query_row(
                "SELECT coalesce(example_count,0) FROM datasets WHERE id=?1",
                [dataset],
                |r| r.get(0),
            )?
        } else {
            tx.query_row(
                &format!("SELECT count(*){FILTER}"),
                params![dataset, search, filter.tag, meta],
                |r| r.get(0),
            )?
        };
        let order = match filter.sort {
            Sort::First => "e.sequence",
            Sort::Last => "e.sequence DESC",
            Sort::Id => "e.id",
            Sort::Updated => "julianday(e.updated_at) DESC, e.sequence DESC",
        };
        let sql = format!(
            "SELECT e.id,e.sequence,e.tags,e.meta IS NOT NULL,e.updated_at,
           EXISTS(SELECT 1 FROM picked p WHERE p.dataset=e.dataset_id AND p.id=e.id),
           coalesce((SELECT substr(CASE WHEN b.version='1' AND b.kind IN ('text','context','summary','thinking')
               THEN json_extract(b.data,'$.text') ELSE b.kind END,1,160)
              FROM turns t JOIN blocks b USING(dataset_id,example_id)
              WHERE t.dataset_id=e.dataset_id AND t.example_id=e.id AND b.turn_id=t.id
              ORDER BY t.position,b.position LIMIT 1),'')
           {FILTER} ORDER BY {order} LIMIT ?5 OFFSET ?6"
        );
        let mut items = Vec::new();
        {
            let mut stmt = tx.prepare_cached(&sql)?;
            let mut rows = stmt.query(params![
                dataset,
                search,
                filter.tag,
                meta,
                limit.clamp(1, 100),
                offset
            ])?;
            while let Some(r) = rows.next()? {
                items.push(SummaryRow {
                    id: r.get(0)?,
                    sequence: r.get(1)?,
                    tags: attribute(r, "tags")?.unwrap_or_default(),
                    meta: r.get(3)?,
                    updated: r.get(4)?,
                    selected: r.get(5)?,
                    preview: r.get(6)?,
                });
            }
        }
        let selected = selected(&tx, dataset)?;
        tx.commit()?;
        Ok(Page {
            items,
            total,
            selected,
        })
    }

    /// Keep the set and revision tokens on disk, even for "select all matches".
    pub fn select(
        &mut self,
        dataset: &str,
        ids: Option<&[String]>,
        filter: Option<&Filter>,
        on: bool,
    ) -> Result<i64> {
        self.write(|db| {
            require(db, dataset)?;
            if let Some(ids) = ids {
                if ids.len() > 100 {
                    return Err(StoreError::Invalid("pageSize"));
                }
                for id in ids {
                    if on {
                        changed(
                            db.execute(
                                "INSERT OR REPLACE INTO picked SELECT dataset_id,id,revision,sequence FROM examples
                        WHERE dataset_id=?1 AND id=?2",
                                [dataset, id],
                            )?,
                            "example",
                            id,
                        )?;
                    } else {
                        db.execute("DELETE FROM picked WHERE dataset=?1 AND id=?2", [dataset, id])?;
                    }
                }
            } else if on {
                let f = filter.ok_or(StoreError::Invalid("filter"))?;
                let sql = format!(
                    "INSERT OR REPLACE INTO picked SELECT e.dataset_id,e.id,e.revision,e.sequence{FILTER}"
                );
                db.execute(&sql, params![dataset, f.search.to_lowercase(), f.tag, f.meta.to_lowercase()])?;
            } else {
                db.execute("DELETE FROM picked WHERE dataset=?1", [dataset])?;
            }
            selected(db, dataset)
        })
    }

    pub fn statistics(&self, dataset: &str) -> Result<Stats> {
        let tx = self.db.unchecked_transaction()?;
        require(&tx, dataset)?;
        let (examples, metadata, tagged) = tx.query_row(
            "SELECT count(*), count(meta),
            count(*) FILTER(WHERE json_array_length(tags)>0) FROM examples WHERE dataset_id=?1",
            [dataset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let (turns, users, assistants) = tx.query_row(
            "SELECT count(*), count(*) FILTER(WHERE role='user'),
            count(*) FILTER(WHERE role='assistant') FROM turns WHERE dataset_id=?1",
            [dataset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let (blocks, thinking, calls, results, synthetic) = tx.query_row(
            "SELECT count(*),
            count(*) FILTER(WHERE version='1' AND kind='thinking'),
            count(*) FILTER(WHERE version='1' AND kind='tool_call'),
            count(*) FILTER(WHERE version='1' AND kind='tool_result'),
            count(*) FILTER(WHERE version='1' AND kind='thinking' AND json_extract(data,'$.provenance.origin')='synthetic')
            FROM blocks WHERE dataset_id=?1",
            [dataset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        tx.commit()?;
        Ok(Stats {
            examples,
            turns,
            blocks,
            users,
            assistants,
            thinking,
            calls,
            results,
            synthetic,
            metadata,
            tagged,
        })
    }
}

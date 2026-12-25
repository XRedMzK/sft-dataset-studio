use super::{
    Job, Result, SqliteStore, StoreError, changed, optional,
    pages::{check_selected, object, require},
};
use crate::core::{Object, Timestamp};
use rusqlite::{Connection, params};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Change {
    Delete,
    RenameKey { from: String, to: String },
    Duplicate,
    Copy { target: String },
    Move { target: String },
    AddTag { tag: String },
    RemoveTag { tag: String },
    Metadata { patch: String, remove: Vec<String> },
}

pub(super) fn recount(db: &Connection, dataset: &str) -> Result<()> {
    let rows = db.execute(
        "UPDATE datasets SET updated_at=?2,
         example_count=(SELECT count(*) FROM examples WHERE dataset_id=?1) WHERE id=?1",
        params![dataset, Timestamp::now().as_str()],
    )?;
    changed(rows, "dataset", dataset)
}

fn destination<'a>(db: &Connection, dataset: &str, change: &'a Change) -> Result<Option<&'a str>> {
    match change {
        Change::RenameKey { from, to } => {
            if from.trim().is_empty() || to.trim().is_empty() || from == to {
                return Err(StoreError::Invalid("key"));
            }
            let collision:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM picked p JOIN examples e ON e.id=p.id AND e.dataset_id=p.dataset
               WHERE p.dataset=?1 AND EXISTS(SELECT 1 FROM json_each(e.meta) WHERE key=?2)
               AND EXISTS(SELECT 1 FROM json_each(e.meta) WHERE key=?3))",params![dataset,from,to],|r|r.get(0))?;
            if collision {
                return Err(StoreError::Invalid("keyCollision"));
            }
            Ok(None)
        }
        Change::Move { target } | Change::Copy { target } => {
            if target == dataset {
                return Err(StoreError::Invalid("sameTarget"));
            }
            require(db, target)?;
            let collision: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM picked p JOIN examples e
                 ON e.id=p.id AND e.dataset_id=?2 WHERE p.dataset=?1)",
                [dataset, target],
                |r| r.get(0),
            )?;
            if collision {
                return Err(StoreError::Invalid("collision"));
            }
            Ok(Some(target))
        }
        Change::AddTag { tag } | Change::RemoveTag { tag } if tag.trim().is_empty() => {
            Err(StoreError::Invalid("emptyTag"))
        }
        _ => Ok(None),
    }
}
impl SqliteStore {
    pub fn preview_selection(
        &self,
        dataset: &str,
        change: &Change,
        expected: i64,
    ) -> Result<Vec<String>> {
        let tx = self.db.unchecked_transaction()?;
        if expected != check_selected(&tx, dataset)? {
            return Err(StoreError::Conflict);
        }
        destination(&tx, dataset, change)?;
        if let Change::Metadata { patch, .. } = change {
            object(patch)?;
        }
        let ids = tx
            .prepare("SELECT id FROM picked WHERE dataset=?1 ORDER BY sequence LIMIT 5")?
            .query_map([dataset], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        tx.commit()?;
        Ok(ids)
    }
    pub fn duplicate_dataset(&mut self, source: &str, job: &Job) -> Result<String> {
        self.write(|db| {
            let mut d = Self::read_dataset(db, source)?;
            d.id = Uuid::new_v4().to_string();
            d.name.push_str(" · копия");
            d.created_at = Some(Timestamp::now());
            d.updated_at = d.created_at.clone();
            Self::insert_dataset(db, &d)?;
            let total = d.example_count.unwrap_or(0) as i64;
            let mut stmt =
                db.prepare("SELECT id FROM examples WHERE dataset_id=?1 ORDER BY sequence")?;
            let mut rows = stmt.query([source])?;
            let mut n = 0;
            while let Some(row) = rows.next()? {
                let mut e = Self::read_example(db, source, &row.get::<_, String>(0)?)?;
                e.dataset_id.clone_from(&d.id);
                Self::insert_record(db, &e)?;
                n += 1;
                job.tick(n, total)?;
            }
            recount(db, &d.id)?;
            job.check()?;
            Ok(d.id)
        })
    }

    /// The selection is a stable work list, independent of rows being moved or deleted.
    pub fn apply_selection(
        &mut self,
        dataset: &str,
        change: &Change,
        expected: i64,
        job: &Job,
    ) -> Result<i64> {
        self.write(|db| {
            let total = check_selected(db, dataset)?;
            if expected != total {
                return Err(StoreError::Conflict);
            }
            let target = destination(db, dataset, change)?;
            let patch = match change {
                Change::Metadata { patch, .. } => object(patch)?,
                _ => Object::new(),
            };
            let mut ids = db.prepare("SELECT id FROM picked WHERE dataset=?1 ORDER BY sequence")?;
            let mut rows = ids.query([dataset])?;
            let mut n = 0;
            while let Some(row) = rows.next()? {
                job.check()?;
                let id: String = row.get(0)?;
                match change {
                    Change::Delete => {}
                    Change::Duplicate | Change::Copy { .. } | Change::Move { .. } => {
                        let mut e = Self::read_example(db, dataset, &id)?;
                        if let Some(target) = target {
                            e.dataset_id = target.into()
                        } else {
                            e.id = Uuid::new_v4().to_string();
                            e.created_at = Some(Timestamp::now());
                            e.updated_at = e.created_at.clone();
                        }
                        Self::insert_record(db, &e)?;
                    }
                    Change::AddTag { .. } | Change::RemoveTag { .. } | Change::Metadata { .. } | Change::RenameKey{..} => {
                        let mut stmt = db.prepare_cached("SELECT tags,meta FROM examples WHERE dataset_id=?1 AND id=?2")?;
                        let mut current = stmt.query([dataset, &id])?;
                        let row = current.next()?.ok_or(StoreError::Conflict)?;
                        let mut tags: Option<Vec<String>> = super::attribute(row, "tags")?;
                        let mut meta: Option<Object> = super::attribute(row, "meta")?;
                        match change {
                            Change::AddTag { tag } => {
                                let tags = tags.get_or_insert_default();
                                if !tags.contains(tag) {
                                    tags.push(tag.clone())
                                }
                            }
                            Change::RemoveTag { tag } => {
                                if let Some(items) = &mut tags {
                                    items.retain(|v| v != tag)
                                }
                            }
                            Change::RenameKey {from,to}=>{
                                if let Some(fields)=&mut meta && let Some(value)=fields.remove(from){
                                    if fields.insert(to.clone(),value).is_some(){return Err(StoreError::Invalid("keyCollision"))}
                                }else{
                                    n+=1;
                                    job.tick(n,total)?;
                                    continue;
                                }
                            }
                            Change::Metadata { remove, .. } => {
                                if let Some(fields) = &mut meta {
                                    for key in remove {
                                        fields.remove(key);
                                    }
                                }
                                if !patch.is_empty() {
                                    meta.get_or_insert_default().extend(patch.clone())
                                }
                            }
                            _ => unreachable!(),
                        }
                        db.prepare_cached("UPDATE examples SET tags=?3,meta=?4,updated_at=?5 WHERE dataset_id=?1 AND id=?2")?
                            .execute(params![dataset, id, optional(&tags)?, optional(&meta)?, Timestamp::now().as_str()])?;
                    }
                }
                if matches!(change, Change::Delete | Change::Move { .. }) {
                    let deleted = db.prepare_cached("DELETE FROM examples WHERE dataset_id=?1 AND id=?2")?
                         .execute([dataset, &id])?;
                    changed(deleted, "example", &id)?;
                }
                n += 1;
                job.tick(n, total)?;
            }
            drop(rows);
            if !matches!(change, Change::Copy { .. }) {
                recount(db, dataset)?
            }
            if let Some(target) = target {
                recount(db, target)?
            }
            db.execute("DELETE FROM picked WHERE dataset=?1", [dataset])?;
            job.check()?;
            Ok(n)
        })
    }
}

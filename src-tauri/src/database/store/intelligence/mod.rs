mod remote;
mod scan;
mod similarity;
use super::{
    Job, Result, SqliteStore, StoreError, encode,
    generation::{self, GenerationSession},
    pages,
};
use crate::{
    core::{Example, Timestamp},
    intelligence::{Evidence, Settings},
};
use StoreError::{Conflict, Invalid};
pub(super) use remote::Assessment;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn now() -> String {
    Timestamp::now().as_str().into()
}
fn uid() -> String {
    Uuid::new_v4().to_string()
}
fn value(s: String) -> Result<Value> {
    Ok(serde_json::from_str(&s)?)
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum IntelligenceCommand {
    History {
        dataset: String,
        offset: u32,
    },
    Scan {
        dataset: String,
        snapshot: Option<String>,
        settings: Settings,
    },
    Report {
        run: String,
    },
    Rows {
        run: String,
        filter: Selection,
        offset: u32,
    },
    Detail {
        run: String,
        example: String,
    },
    Pairs {
        run: String,
        method: String,
        field: String,
        review: Option<String>,
        offset: u32,
    },
    Decide {
        run: String,
        code: String,
        decision: String,
    },
    Handoff {
        run: String,
        filter: Selection,
        confirmed: bool,
    },
    Preview {
        run: String,
        filter: Selection,
        options: remote::Options,
    },
    Inspect {
        token: String,
        index: u32,
    },
    Assess {
        token: String,
        confirmed: bool,
    },
    Reviews {
        run: String,
        offset: u32,
    },
    Results {
        run: String,
        review: String,
        offset: u32,
    },
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Selection {
    key: String,
    category: String,
    ids: Vec<String>,
}
impl Selection {
    fn prepare(&self, db: &Connection, run: &str) -> Result<i64> {
        if self.ids.len() > 5000 {
            return Err(Invalid("qualitySize"));
        }
        let (column, label) = self.key.split_once(':').unwrap_or((&self.key, ""));
        if matches!(column, "category" | "task" | "length") {
            if label.is_empty() || label.contains(':') {
                return Err(Invalid("qualitySettings"));
            }
        } else if self.key.contains(':') {
            return Err(Invalid("qualitySettings"));
        }
        let predicate = match column {
            "" => "1",
            "weak" => "weak",
            "repeated" => "repeated",
            "long" => "json_extract(evidence,'$.chars')>json_extract(r.settings,'$.long')",
            "pending" => "pending",
            "thinking" => "thinking",
            "complex" => "complexity='complex'",
            "multi" => "multi",
            "agent" => "agent",
            "chains" => "calls>0 OR json_extract(evidence,'$.tools')",
            "category" => "category=:label",
            "length" => "length=:label",
            "task" => "task=:label",
            "errors" => "errors>0",
            _ => return Err(Invalid("qualitySettings")),
        };
        db.execute_batch("DROP TABLE IF EXISTS temp.quality_pick;CREATE TEMP TABLE quality_pick(pos INTEGER PRIMARY KEY,id INTEGER UNIQUE);")?;
        db.execute(&format!("INSERT INTO quality_pick(id) SELECT q.id FROM quality_rows q JOIN quality_runs r ON r.id=q.run WHERE q.run=:run AND (:category='' OR q.category=:category) AND (:ids='[]' OR q.example IN (SELECT value FROM json_each(:ids))) AND :label IS NOT NULL AND ({predicate}) ORDER BY q.score,q.id"),
    rusqlite::named_params!{":run":run,":category":self.category,":ids":encode(&self.ids)?,":label":label})?;
        let total: i64 = db.query_row("SELECT count(*) FROM quality_pick", [], |r| r.get(0))?;
        if !self.ids.is_empty() && total != self.ids.len() as i64 {
            return Err(Conflict);
        }
        Ok(total)
    }
}
fn current(db: &Connection, run: &str) -> Result<String> {
    let dataset: String = db
        .query_row(
            "SELECT dataset FROM quality_runs WHERE id=?1 AND snapshot IS NULL",
            [run],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Conflict)?;
    let stale:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM quality_pick p JOIN quality_rows q ON q.id=p.id LEFT JOIN examples e ON e.dataset_id=?1 AND e.id=q.example WHERE q.revision IS NOT e.revision)",[&dataset],|r|r.get(0))?;
    if stale {
        return Err(Conflict);
    }
    Ok(dataset)
}
fn history(store: &SqliteStore, dataset: &str, offset: u32) -> Result<Value> {
    let db = &store.db;
    pages::require(db, dataset)?;
    let total: i64 = db.query_row(
        "SELECT count(*) FROM quality_runs WHERE dataset=?1",
        [dataset],
        |r| r.get(0),
    )?;
    let mut q=db.prepare("SELECT id,title,created,snapshot,json_extract(summary,'$.counts.examples'),json_extract(summary,'$.counts.errors'),json_extract(summary,'$.means.overall.value') FROM quality_runs WHERE dataset=?1 ORDER BY rowid DESC LIMIT 20 OFFSET ?2")?;
    let rows=q.query_map(params![dataset,offset],|r|Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"created":r.get::<_,String>(2)?,"snapshot":r.get::<_,Option<String>>(3)?,"examples":r.get::<_,i64>(4)?,"errors":r.get::<_,i64>(5)?,"overall":r.get::<_,Option<f64>>(6)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(
        json!({"total":total,"items":rows,"versions":store.versions(dataset)?,"defaults":Settings::default(),"categories":crate::intelligence::CATEGORIES}),
    )
}
fn report(db: &Connection, run: &str) -> Result<Value> {
    let mut out=db.query_row("SELECT dataset,title,created,snapshot,settings,summary FROM quality_runs WHERE id=?1",[run],|r|Ok(json!({"id":run,"dataset":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"created":r.get::<_,String>(2)?,"snapshot":r.get::<_,Option<String>>(3)?,"settings":r.get::<_,String>(4)?,"summary":r.get::<_,String>(5)?})))?;
    for key in ["settings", "summary"] {
        out[key] = serde_json::from_str(out[key].as_str().ok_or(Conflict)?)?;
    }
    let mut q = db.prepare("SELECT code,decision FROM quality_decisions WHERE run=?1")?;
    out["decisions"] = json!(
        q.query_map([run], |r| Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?
        )))?
        .collect::<rusqlite::Result<std::collections::BTreeMap<_, _>>>()?
    );
    let stale:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM quality_runs r WHERE r.id=?1 AND snapshot IS NULL AND
 (json_extract(summary,'$.counts.examples')!=(SELECT count(*) FROM examples WHERE dataset_id=r.dataset) OR
 EXISTS(SELECT 1 FROM quality_rows q LEFT JOIN examples e ON e.dataset_id=r.dataset AND e.id=q.example WHERE q.run=r.id AND e.revision IS NOT q.revision)))",[run],|r|r.get(0))?;
    out["stale"] = json!(stale);
    Ok(out)
}
fn rows(db: &Connection, run: &str, filter: Selection, offset: u32) -> Result<Value> {
    let tx = db.unchecked_transaction()?;
    let total = filter.prepare(&tx, run)?;
    let mut q=tx.prepare("SELECT q.example,q.category,q.task,q.complexity,q.length,q.thinking,q.weak,q.score,q.errors,q.repeated,q.pending,q.preview,json_extract(q.evidence,'$.method'),e.revision IS NOT q.revision,e.sequence FROM quality_pick p JOIN quality_rows q ON p.id=q.id JOIN quality_runs r ON q.run=r.id LEFT JOIN examples e ON e.id=q.example AND r.dataset=e.dataset_id WHERE p.pos>?1 ORDER BY p.pos LIMIT 30")?;
    let mut list = Vec::new();
    let mut it = q.query([offset])?;
    while let Some(r) = it.next()? {
        list.push(json!({"example":r.get::<_,String>(0)?,"category":r.get::<_,String>(1)?,"task":r.get::<_,String>(2)?,"complexity":r.get::<_,String>(3)?,"length":r.get::<_,String>(4)?,"thinking":r.get::<_,bool>(5)?,"weak":r.get::<_,bool>(6)?,"score":r.get::<_,u32>(7)?,"errors":r.get::<_,u32>(8)?,"repeated":r.get::<_,bool>(9)?,"pending":r.get::<_,bool>(10)?,"preview":value(r.get(11)?)?,"method":r.get::<_,String>(12)?,"stale":r.get::<_,bool>(13)?,"sequence":r.get::<_,Option<i64>>(14)?}));
    }
    drop(it);
    drop(q);
    tx.commit()?;
    Ok(json!({"items":list,"total":total}))
}
fn detail(db: &Connection, run: &str, example: &str) -> Result<Value> {
    let (s,created,category,repeated,preview):(String,String,String,bool,String)=db.query_row("SELECT evidence,created,category,repeated,preview FROM quality_rows q JOIN quality_runs r ON q.run=r.id WHERE q.run=?1 AND example=?2",[run,example],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    let ev: Evidence = serde_json::from_str(&s)?;
    Ok(
        json!({"example":example,"preview":value(preview)?,"evidence":ev,"scores":ev.scores(repeated,&created),"classification":{"category":category,"method":ev.method,"timestamp":created,"model_id":null,"provider":null,"confidence":null}}),
    )
}
fn pairs(
    db: &Connection,
    run: &str,
    method: &str,
    field: &str,
    review: Option<&str>,
    offset: u32,
) -> Result<Value> {
    let predicate = " FROM quality_pairs p WHERE p.run=?1 AND (?2='' OR p.method=?2) AND (?3='' OR p.field=?3) AND (?4 IS NULL OR p.review=?4)";
    let total: i64 = db.query_row(
        &format!("SELECT count(*){predicate}"),
        params![run, method, field, review],
        |r| r.get(0),
    )?;
    let mut q=db.prepare(&format!("SELECT l.example,l.preview,r.example,r.preview,m.method,m.field,m.similarity,m.review,v.model FROM (SELECT *{predicate} ORDER BY p.rowid LIMIT 30 OFFSET ?5) m JOIN quality_rows l ON l.id=m.a JOIN quality_rows r ON r.id=m.b LEFT JOIN quality_reviews v ON m.review=v.id"))?;
    let mut rows = q.query(params![run, method, field, review, offset])?;
    let mut list = Vec::new();
    while let Some(r) = rows.next()? {
        list.push(json!({"a":r.get::<_,String>(0)?,"left":value(r.get(1)?)?,"b":r.get::<_,String>(2)?,"right":value(r.get(3)?)?,"method":r.get::<_,String>(4)?,"field":r.get::<_,String>(5)?,"similarity":r.get::<_,f64>(6)?,"review":r.get::<_,Option<String>>(7)?,"model":r.get::<_,Option<String>>(8)?}));
    }
    Ok(json!({"items":list,"total":total}))
}
fn decide(db: &Connection, run: &str, code: &str, decision: &str, job: &Job) -> Result<Value> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM quality_runs r,json_each(r.summary,'$.recommendations') j
         WHERE r.id=?1 AND json_extract(j.value,'$.code')=?2)",
        [run, code],
        |r| r.get(0),
    )?;
    if !matches!(decision, "accepted" | "rejected") || !exists {
        return Err(Invalid("invalid"));
    }
    db.execute(
        "INSERT INTO quality_decisions VALUES(?1,?2,?3,?4)
         ON CONFLICT(run,code) DO UPDATE SET decision=excluded.decision,updated=excluded.updated",
        params![run, code, decision, now()],
    )?;
    job.check()?;
    Ok(json!(true))
}

// Replace only the temporary M3 selection. M6 still requires its own preview and consent.
fn handoff(
    db: &Connection,
    run: &str,
    filter: Selection,
    confirmed: bool,
    job: &Job,
) -> Result<Value> {
    if !confirmed {
        return Err(Invalid("expired"));
    }
    let n = filter.prepare(db, run)?;
    if n == 0 {
        return Err(Invalid("emptySelection"));
    }
    let dataset = current(db, run)?;
    db.execute("DELETE FROM picked WHERE dataset=?1", [&dataset])?;
    let selected = db.execute(
        "INSERT INTO picked SELECT e.dataset_id,e.id,e.revision,e.sequence
         FROM quality_pick p JOIN quality_rows q ON q.id=p.id
         JOIN examples e ON e.dataset_id=?1 AND e.id=q.example AND e.revision=q.revision",
        [&dataset],
    )?;
    if selected as i64 != n {
        return Err(Conflict);
    }
    job.check()?;
    Ok(json!({"dataset":dataset,"selected":n}))
}

impl GenerationSession {
    pub fn intelligence(
        &mut self,
        store: &mut SqliteStore,
        cmd: IntelligenceCommand,
        job: &Job,
    ) -> Result<Value> {
        use IntelligenceCommand::*;
        job.check()?;
        match cmd {
            Scan {
                dataset,
                snapshot,
                settings,
            } => {
                self.check_text(&encode(&settings)?)?;
                scan::scan(store, &dataset, snapshot.as_deref(), settings, job)
            }
            Preview {
                run,
                filter,
                options,
            } => {
                self.assessment = None;
                let plan = store.interruptible(job, |store| {
                    remote::prepare(&store.db, run, filter, options)
                })?;
                let view = plan.inspect(&store.db, 0)?;
                self.assessment = Some(plan);
                Ok(view)
            }
            Inspect { token, index } => self
                .assessment
                .as_ref()
                .filter(|p| p.token == token)
                .ok_or(Invalid("expired"))?
                .inspect(&store.db, index),
            Assess { token, confirmed } => {
                let plan = self
                    .assessment
                    .take()
                    .filter(|p| confirmed && p.token == token)
                    .ok_or(Invalid("expired"))?;
                remote::assess(self, store, plan, job)
            }
            History { dataset, offset } => {
                store.interruptible(job, |s| history(s, &dataset, offset))
            }
            Report { run } => store.interruptible(job, |s| report(&s.db, &run)),
            Rows {
                run,
                filter,
                offset,
            } => store.interruptible(job, |s| rows(&s.db, &run, filter, offset)),
            Detail { run, example } => store.interruptible(job, |s| detail(&s.db, &run, &example)),
            Pairs {
                run,
                method,
                field,
                review,
                offset,
            } => store.interruptible(job, |s| {
                pairs(&s.db, &run, &method, &field, review.as_deref(), offset)
            }),
            Reviews { run, offset } => {
                store.interruptible(job, |s| remote::reviews(&s.db, &run, offset))
            }
            Results {
                run,
                review,
                offset,
            } => store.interruptible(job, |s| remote::results(&s.db, &run, &review, offset)),
            Decide {
                run,
                code,
                decision,
            } => store.interruptible(job, |s| {
                s.write(|db| decide(db, &run, &code, &decision, job))
            }),
            Handoff {
                run,
                filter,
                confirmed,
            } => store.interruptible(job, |s| {
                s.write(|db| handoff(db, &run, filter, confirmed, job))
            }),
        }
    }
}

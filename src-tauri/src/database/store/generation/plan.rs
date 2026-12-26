use super::*;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Selection {
    Single {
        id: String,
    },
    Selected,
    All,
    Filter {
        search: String,
        tag: String,
        meta: String,
    },
    Retry {
        run: String,
    },
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub batch: u32,
    pub parallel: usize,
    pub rpm: u32,
    pub retries: u32,
    pub stop_on_error: bool,
    pub max_requests: u32,
    pub budget_micros: u64,
    pub per_request_micros: u64,
}
impl Limits {
    pub fn cap(&self) -> Result<u32> {
        if !(1..=1000).contains(&self.batch)
            || !(1..=32).contains(&self.parallel)
            || self.retries > 6
            || self.rpm > 60_000
            || self.max_requests == 0
            || self.max_requests > 10_000_000
            || self.budget_micros > 9_007_199_254_740_991
            || self.per_request_micros > 9_007_199_254_740_991
            || (self.budget_micros == 0) != (self.per_request_micros == 0)
        {
            return Err(Invalid("limits"));
        }
        if self.budget_micros == 0 {
            return Ok(self.max_requests);
        }
        let n = self.budget_micros / self.per_request_micros;
        if n == 0 {
            return Err(Invalid("limits"));
        }
        Ok(n.min(self.max_requests as u64) as u32)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub dataset: String,
    pub provider: String,
    pub template: String,
    pub version: u32,
    pub selection: Selection,
    pub include: Include,
    pub refine: Option<i64>,
    pub candidates: u32,
    pub limits: Limits,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Config {
    pub provider: Provider,
    pub prompt: Prompt,
    pub include: Include,
    pub limits: Limits,
    pub candidates: u32,
    pub refine: Option<i64>,
    pub retry: Option<String>,
}
pub(super) struct Plan {
    pub token: String,
    pub dataset: String,
    pub config: Config,
    pub examples: u32,
    pub total: u32,
    draft: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Input {
    pub source: Source,
    pub fields: std::collections::BTreeSet<String>,
    pub sha256: String,
}
pub(super) fn prepare(store: &mut SqliteStore, s: Spec) -> Result<Plan> {
    let db = store.db.unchecked_transaction()?;
    let dataset = &s.dataset;
    pages::require(&db, dataset)?;
    let provider = catalog::provider(&db, &s.provider)?;
    let prompt = catalog::prompt(&db, &s.template, s.version)?;
    s.limits.cap()?;
    if !(1..=8).contains(&s.candidates) {
        return Err(Invalid("limits"));
    }
    db.execute_batch("DROP TABLE IF EXISTS temp.ai_selection;
       CREATE TEMP TABLE ai_selection(pos INTEGER PRIMARY KEY,example TEXT UNIQUE,revision TEXT,copies INTEGER);")?;
    let select = "INSERT INTO ai_selection(example,revision,copies) SELECT e.id,e.revision,1";
    let rows = format!("{select} FROM examples e WHERE e.dataset_id=?1");
    let mut retry = None;
    let count = match &s.selection {
        Selection::Single { id } => db.execute(&format!("{rows} AND e.id=?2"), [dataset, id])?,
        Selection::Selected => {
            pages::check_selected(&db, dataset)?;
            db.execute(
                "INSERT INTO ai_selection(example,revision,copies)
                SELECT id,revision,1 FROM picked WHERE dataset=?1 ORDER BY sequence",
                [dataset],
            )?
        }
        Selection::All => db.execute(&format!("{rows} ORDER BY e.sequence"), [dataset])?,
        Selection::Filter { search, tag, meta } => {
            if search.trim().is_empty() && tag.trim().is_empty() && meta.trim().is_empty() {
                return Err(Invalid("filter"));
            }
            db.execute(
                &format!("{select}{} ORDER BY e.sequence", pages::FILTER),
                params![dataset, search.to_lowercase(), tag, meta.to_lowercase()],
            )?
        }
        Selection::Retry { run } => {
            retry = Some(run.clone());
            db.execute("INSERT INTO ai_selection(example,revision,copies)
              SELECT i.example,i.revision,count(*) FROM ai_items i JOIN ai_runs r ON r.id=i.run
              WHERE i.run=?1 AND r.dataset=?2 AND r.status!='running' AND i.state IN ('failed','queued')
              GROUP BY i.example ORDER BY min(i.id)",[run,dataset])?
        }
    };
    if count == 0 {
        return Err(Invalid("emptySelection"));
    }
    if retry.is_none() {
        db.execute("UPDATE ai_selection SET copies=?1", [s.candidates])?;
    }
    let total = db.query_row("SELECT sum(copies) FROM ai_selection", [], |r| r.get(0))?;
    let draft = if let Some(id) = s.refine {
        if prompt.task != Task::Refinement || count != 1 {
            return Err(Invalid("noSynthetic"));
        }
        let (config,text):(String,String)=db.query_row("SELECT r.config,coalesce(i.edited,json_extract(i.result,'$.text'))
          FROM ai_items i JOIN ai_runs r ON r.id=i.run JOIN ai_selection s ON s.example=i.example AND s.revision=i.revision
          WHERE i.id=?1 AND r.dataset=?2 AND i.state='pending'",params![id,dataset],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(Conflict)?;
        if !matches!(
            decode::<Config>(&config)?.prompt.task,
            Task::Thinking | Task::Refinement
        ) {
            return Err(Invalid("noSynthetic"));
        }
        Some(text)
    } else {
        None
    };
    if let Some(block) = &s.include.block
        && (count != 1
            || prompt.task != Task::Refinement
            || block.len() > 1024
            || sensitive(block, None))
    {
        return Err(Invalid("noSynthetic"));
    }
    db.commit()?;
    Ok(Plan {
        token: uid(),
        dataset: s.dataset,
        examples: count as u32,
        total,
        draft,
        config: Config {
            provider,
            prompt,
            limits: s.limits,
            include: s.include,
            refine: s.refine,
            candidates: s.candidates,
            retry,
        },
    })
}
impl Plan {
    pub fn request(&self, db: &SqliteStore, example: &str, rev: &str) -> Result<(Input, Value)> {
        let tx = db.db.unchecked_transaction()?;
        if editor::revision(&tx, &self.dataset, example)? != rev {
            return Err(Conflict);
        }
        let fields = Fields::read(&SqliteStore::read_example(&tx, &self.dataset, example)?);
        tx.commit()?;
        let req = self
            .config
            .prompt
            .render(
                &self.config.provider,
                &fields,
                &self.config.include,
                self.draft.as_deref(),
            )
            .map_err(Invalid)?;
        let bytes = serde_json::to_vec(&req.body)?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err(Invalid("line_limit"));
        }
        let input = Input {
            source: fields.source,
            fields: req.fields,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        };
        Ok((input, req.body))
    }
    pub fn inspect(&self, db: &SqliteStore, index: u32) -> Result<Value> {
        if index >= self.examples {
            return Err(Invalid("expired"));
        }
        let (example, rev, copies): (String, String, u32) = db.db.query_row(
            "SELECT example,revision,copies FROM ai_selection WHERE pos=?1",
            [index + 1],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let p = &self.config.provider;
        let mut v = json!({"token":self.token,"index":index,"example":example,"copies":copies,"examples":self.examples,"total":self.total,
              "cap":self.config.limits.cap()?,"url":p.route(false).map_err(Invalid)?,"local":local(&p.validate().map_err(Invalid)?)});
        match self.request(db, &example, &rev) {
            Ok((input, body)) => {
                v["body"] = body;
                v["fields"] = json!(input.fields);
            }
            Err(Invalid(code)) => v["error"] = json!(code),
            Err(Conflict) => v["error"] = json!("conflict"),
            Err(e) => return Err(e),
        }
        Ok(v)
    }
    pub fn enqueue(&self, db: &mut SqliteStore, run: &str, job: &Job) -> Result<()> {
        db.interruptible(job,|db| db.write(|db|{
            let stale:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM ai_selection s LEFT JOIN examples e
                ON e.dataset_id=?1 AND e.id=s.example WHERE e.revision IS NOT s.revision)",[&self.dataset],|r|r.get(0))?;
            if stale{return Err(Conflict)}
            db.execute("INSERT INTO ai_runs(id,dataset,started,status,config,total,examples) VALUES(?1,?2,?3,'running',?4,?5,?6)",
                params![run,self.dataset,Timestamp::now().as_str(),encode(&self.config)?,self.total,self.examples])?;
            let n=db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<8)
                INSERT INTO ai_items(run,example,revision)
                SELECT ?1,s.example,s.revision FROM ai_selection s CROSS JOIN n WHERE i<=s.copies ORDER BY s.pos,i",[run])?;
            if n!=self.total as usize {return Err(Conflict)}
            job.check()
        }))
    }
}

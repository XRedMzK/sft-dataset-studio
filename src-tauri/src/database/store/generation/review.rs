use super::*;
use crate::core::{
    Block, Content, Example, Generation, Json, Provenance, ReviewStatus, Role, Scope, Text,
    Thinking, Turn,
};
use plan::{Config, Input};
use std::collections::HashSet;

pub(super) fn summary(db: &Connection, run: &str) -> Result<Value> {
    let mut q=db.prepare_cached("SELECT dataset,started,finished,status,config,total,examples,attempts FROM ai_runs WHERE id=?1")?;
    let mut rows = q.query([run])?;
    let r = rows.next()?.ok_or(Conflict)?;
    let config: Config = decode(&r.get::<_, String>(4)?)?;
    let (processed, errors, queued, pending, done_examples): (u32, u32, u32, u32, u32) = db
        .query_row(
            "SELECT count(*) FILTER(WHERE state!='queued'),count(*) FILTER(WHERE state='failed'),
            count(*) FILTER(WHERE state='queued'),count(*) FILTER(WHERE state='pending'),
            count(DISTINCT example) FILTER(WHERE state!='queued') FROM ai_items WHERE run=?1",
            [run],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    Ok(
        json!({"id":run,"dataset":r.get::<_,String>(0)?,"started":r.get::<_,String>(1)?,"finished":r.get::<_,Option<String>>(2)?,
        "status":r.get::<_,String>(3)?,"config":config,"total":r.get::<_,u32>(5)?,"examples":r.get::<_,u32>(6)?,"attempts":r.get::<_,u32>(7)?,
        "processed":processed,"errors":errors,"queued":queued,"pending":pending,"done_examples":done_examples}),
    )
}
pub(super) fn history(db: &Connection, dataset: &str, offset: u32) -> Result<Value> {
    match runner::lease(db) {
        Ok(_) | Err(Invalid("busy")) => (),
        Err(e) => return Err(e),
    }
    let tx = db.unchecked_transaction()?;
    let total: u32 = tx.query_row(
        "SELECT count(*) FROM ai_runs WHERE dataset=?1",
        [dataset],
        |r| r.get(0),
    )?;
    let ids = tx
        .prepare("SELECT id FROM ai_runs WHERE dataset=?1 ORDER BY rowid DESC LIMIT 20 OFFSET ?2")?
        .query_map(params![dataset, offset], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let items = ids
        .iter()
        .map(|id| summary(&tx, id))
        .collect::<Result<Vec<_>>>()?;
    tx.commit()?;
    Ok(json!({"total":total,"items":items}))
}
pub(super) fn items(db: &Connection, run: &str, offset: u32) -> Result<Value> {
    let tx = db.unchecked_transaction()?;
    let info = summary(&tx, run)?;
    let items=tx.prepare("SELECT i.id,i.example,i.state,i.error,i.attempts,i.duration_ms,i.edit_version,
        e.revision IS NOT i.revision FROM ai_items i JOIN ai_runs r ON i.run=r.id
        LEFT JOIN examples e ON e.dataset_id=r.dataset AND e.id=i.example
        WHERE i.run=?1 ORDER BY i.id LIMIT 30 OFFSET ?2")?
        .query_map(params![run,offset],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"example":r.get::<_,String>(1)?,
            "state":r.get::<_,String>(2)?,"error":r.get::<_,Option<String>>(3)?,"attempts":r.get::<_,u32>(4)?,
            "duration_ms":r.get::<_,Option<i64>>(5)?,"version":r.get::<_,u32>(6)?,"stale":r.get::<_,bool>(7)?})))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tx.commit()?;
    Ok(json!({"run":info,"items":items}))
}

#[derive(Deserialize)]
pub struct Choice {
    id: i64,
    version: u32,
}
pub(super) struct Approval {
    pub token: String,
    choices: Vec<Choice>,
}
struct Candidate {
    id: i64,
    config: Config,
    dataset: String,
    example: String,
    rev: String,
    state: String,
    input: Input,
    output: Output,
    generated: Timestamp,
    duration: i64,
    edit: Option<String>,
    version: u32,
}
impl Candidate {
    fn load(db: &Connection, id: i64) -> Result<Self> {
        let mut q=db.prepare_cached("SELECT r.config,r.dataset,i.example,i.revision,i.state,i.input,i.result,
            i.generated_at,i.duration_ms,i.edited,i.edit_version FROM ai_items i JOIN ai_runs r ON r.id=i.run
            WHERE i.id=?1 AND i.result IS NOT NULL")?;
        let mut rows = q.query([id])?;
        let r = rows.next()?.ok_or(Conflict)?;
        Ok(Self {
            id,
            config: decode(&r.get::<_, String>(0)?)?,
            dataset: r.get(1)?,
            example: r.get(2)?,
            rev: r.get(3)?,
            state: r.get(4)?,
            input: decode(&r.get::<_, String>(5)?)?,
            output: decode(&r.get::<_, String>(6)?)?,
            generated: Timestamp::try_from(r.get::<_, String>(7)?).map_err(|_| Conflict)?,
            duration: r.get(8)?,
            edit: r.get(9)?,
            version: r.get(10)?,
        })
    }
    fn check(&self, db: &Connection, choice: &Choice) -> Result<()> {
        if self.state != "pending"
            || choice.version != self.version
            || editor::revision(db, &self.dataset, &self.example)? != self.rev
        {
            return Err(Conflict);
        }
        Ok(())
    }
    fn text(&self) -> &str {
        self.edit.as_deref().unwrap_or(&self.output.text)
    }
    fn provenance(&self, status: ReviewStatus) -> Result<Provenance> {
        let p = &self.config.provider;
        let t = &self.config.prompt;
        let mut extra = json!({"prompt_template_id":t.id,"prompt_template_version":t.version,"generation_task":t.task,
            "input_fields":self.input.fields,"request_sha256":self.input.sha256,"edited":self.edit.is_some(),
            "provider_id":p.id,"api":p.api});
        if let Some(id) = self.config.refine {
            extra["refined_candidate"] = json!(id)
        }
        Ok(Provenance::Synthetic(Box::new(Generation {
            provider: p.name.clone(),
            model_id: p.model_id.clone(),
            source_example_id: self.example.clone(),
            generated_at: self.generated.clone(),
            review_status: status,
            parameters: decode(&encode(&p.parameters())?)?,
            extra: decode(&encode(&extra)?)?,
        })))
    }
    fn value(&self) -> Result<Value> {
        let status = match self.state.as_str() {
            "pending" => ReviewStatus::Pending,
            "approved" => ReviewStatus::Approved,
            "rejected" => ReviewStatus::Rejected,
            _ => return Err(Conflict),
        };
        Ok(
            json!({"id":self.id,"state":self.state,"version":self.version,"example":self.example,
            "source":self.input.source,"text":self.text(),"original":self.output.text,
            "tokens":self.output.tokens,"usd":self.output.usd,"duration_ms":self.duration,
            "provenance":self.provenance(status)?}),
        )
    }
    fn apply(&self, db: &Connection) -> Result<String> {
        let mut e = SqliteStore::read_example(db, &self.dataset, &self.example)?;
        let provenance = self.provenance(ReviewStatus::Approved)?;
        let text = self.text();
        let now = Timestamp::now();
        match self.config.prompt.task {
            Task::Thinking | Task::Refinement => {
                let mut thinking = Thinking::new(text, Some(provenance));
                thinking.channel = Some("analysis".into());
                let turn = e
                    .turns
                    .iter_mut()
                    .find(|t| {
                        Some(&t.id) == self.input.source.target.as_ref()
                            && t.scope == Scope::Main
                            && t.role == Some(Role::Assistant)
                    })
                    .ok_or(Conflict)?;
                let index = turn
                    .blocks
                    .iter()
                    .position(|b| matches!(b.content, Content::Text(_)))
                    .ok_or(Conflict)?;
                turn.blocks
                    .insert(index, Block::new(Content::Thinking(thinking)));
            }
            task => {
                let mut data = Text::new(text);
                data.extra
                    .insert("provenance".into(), Json::parse(&encode(&provenance)?)?);
                if task == Task::Answer {
                    // A separate example keeps the original response and all its
                    // attached reasoning/tool links wholly intact.
                    let user = e
                        .turns
                        .iter()
                        .rposition(|t| t.scope == Scope::Main && t.role == Some(Role::User))
                        .ok_or(Conflict)?;
                    e.turns.truncate(user + 1);
                    let mut turn = Turn::new(Scope::Main, Some(Role::Assistant));
                    turn.blocks.push(Block::new(Content::Text(data)));
                    e.turns.push(turn);
                    e.id = uid();
                    e.created_at = Some(now.clone());
                    e.updated_at = Some(now);
                    e.validate()?;
                    SqliteStore::insert_example(db, &e)?;
                    return Ok(e.id);
                }
                let block = Block::new(match task {
                    Task::Summary => Content::Summary(data),
                    Task::Instruction => Content::Text(data),
                    _ => Content::Context(data),
                });
                system(&mut e).blocks.push(block);
            }
        }
        e.validate()?;
        SqliteStore::replace_example(db, &e, &now)?;
        // A selection held by the manager should not silently point to a stale revision.
        db.execute(
            "DELETE FROM picked WHERE dataset=?1 AND id=?2",
            [&e.dataset_id, &e.id],
        )?;
        Ok(e.id)
    }
}
fn system(e: &mut Example) -> &mut Turn {
    let i = e
        .turns
        .iter()
        .position(|t| t.scope == Scope::Main)
        .unwrap_or(e.turns.len());
    if !e.turns.get(i).is_some_and(|t| t.role == Some(Role::System)) {
        e.turns
            .insert(i, Turn::new(Scope::Main, Some(Role::System)))
    }
    &mut e.turns[i]
}
pub(super) fn candidate(db: &Connection, id: i64) -> Result<Value> {
    Candidate::load(db, id)?.value()
}
pub(super) fn change(
    db: &Connection,
    id: i64,
    version: u32,
    text: Option<String>,
) -> Result<Value> {
    if text
        .as_ref()
        .is_some_and(|s| s.trim().is_empty() || s.len() > 1_048_576 || s.contains('\0'))
    {
        return Err(Invalid("invalid"));
    }
    if db.execute(
        "UPDATE ai_items SET edited=coalesce(?3,edited),edit_version=edit_version+1,
        state=CASE WHEN ?3 IS NULL THEN 'rejected' ELSE 'pending' END
        WHERE id=?1 AND edit_version=?2 AND state='pending'",
        params![id, version, text],
    )? != 1
    {
        return Err(Conflict);
    }
    candidate(db, id)
}
pub(super) fn prepare(db: &Connection, choices: Vec<Choice>) -> Result<(Value, Approval)> {
    if choices.is_empty() || choices.len() > 30 {
        return Err(Invalid("emptySelection"));
    }
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let mut bytes = 0;
    for choice in &choices {
        let c = Candidate::load(db, choice.id)?;
        c.check(db, choice)?;
        if !seen.insert((c.dataset.clone(), c.example.clone())) {
            return Err(Invalid("alternatives"));
        }
        let value = c.value()?;
        bytes += encode(&value)?.len();
        if bytes > 16 * 1024 * 1024 {
            return Err(Invalid("reviewSize"));
        }
        items.push(value);
    }
    let token = uid();
    Ok((
        json!({"token":token,"items":items}),
        Approval { token, choices },
    ))
}
pub(super) fn accept(db: &mut SqliteStore, approval: Approval, job: &Job) -> Result<Value> {
    db.write(|db| {
        let mut ids = Vec::new();
        for choice in approval.choices {
            job.check()?;
            let c = Candidate::load(db, choice.id)?;
            c.check(db, &choice)?;
            ids.push(c.apply(db)?);
            db.execute(
                "UPDATE ai_items SET state='approved' WHERE id=?1",
                [choice.id],
            )?;
        }
        job.check()?;
        Ok(json!(ids))
    })
}

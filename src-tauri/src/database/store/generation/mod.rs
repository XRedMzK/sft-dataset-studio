pub(super) mod catalog;
mod plan;
mod review;
pub(super) mod runner;

use super::{Job, Result, SqliteStore, StoreError, decode, editor, encode, pages};
use crate::{ai::*, core::Timestamp};
use StoreError::{Conflict, Invalid};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Default)]
pub struct GenerationSession {
    keys: HashMap<String, Secret>,
    plan: Option<plan::Plan>,
    pub(super) assessment: Option<super::intelligence::Assessment>,
    review: Option<review::Approval>,
    ephemeral: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum GenerationCommand {
    Catalog,
    Provider {
        config: Provider,
        key: Option<String>,
        clear: bool,
    },
    Remove {
        id: String,
    },
    Discover {
        config: Provider,
        key: Option<String>,
    },
    Probe {
        id: String,
        models: bool,
    },
    Prompt {
        template: Prompt,
    },
    Version {
        id: String,
        version: u32,
    },
    Preview {
        spec: Box<plan::Spec>,
    },
    Inspect {
        token: String,
        index: u32,
    },
    Start {
        token: String,
        confirmed: bool,
    },
    History {
        dataset: String,
        offset: u32,
    },
    Items {
        run: String,
        offset: u32,
    },
    Candidate {
        id: i64,
    },
    Edit {
        id: i64,
        version: u32,
        text: String,
    },
    Reject {
        id: i64,
        version: u32,
    },
    Review {
        items: Vec<review::Choice>,
    },
    Accept {
        token: String,
        confirmed: bool,
    },
}
fn uid() -> String {
    Uuid::new_v4().to_string()
}
pub(super) fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?)
}

impl GenerationSession {
    /// Headless clients and tests can explicitly opt out of OS credential access.
    pub fn ephemeral() -> Self {
        Self {
            ephemeral: true,
            ..Self::default()
        }
    }

    pub fn execute(
        &mut self,
        db: &mut SqliteStore,
        cmd: GenerationCommand,
        job: &Job,
    ) -> Result<Value> {
        use GenerationCommand::*;
        job.check()?;
        match cmd {
            Catalog => catalog::list(&db.db),
            Provider { config, key, clear } => {
                self.plan = None;
                self.save(db, config, key.map(Secret::new), clear)
            }
            Remove { id } => {
                self.plan = None;
                self.remove(db, &id)
            }
            Discover { mut config, key } => {
                let _lock = runner::lease(&db.db)?;
                // No stored credential is ever reused for an unsaved URL.
                config.model_id = "discovery".into();
                config.name = "discovery".into();
                config.extra.clear();
                let key = key.map(Secret::new);
                if key.as_ref().is_some_and(|k| {
                    k.len() > 8192
                        || !k.bytes().all(|b| b.is_ascii_graphic())
                        || config.endpoint.contains(k.as_str())
                }) {
                    return Err(Invalid("secret"));
                }
                let client = Transport::new(config, key).map_err(Invalid)?;
                runtime()?.block_on(async {
                    tokio::select! {
                        _=runner::cancelled(job)=>Err(StoreError::Cancelled),
                        result=client.models()=>result.map(|v|json!(v)).map_err(|e|Invalid(e.code))
                    }
                })
            }
            Probe { id, models } => {
                let _lock = runner::lease(&db.db)?;
                let client = self.client(&db.db, &id)?;
                runtime()?.block_on(async {
                    tokio::select! {
                        _=runner::cancelled(job)=>Err(StoreError::Cancelled),
                        value=async {
                            if models {client.models().await.map(|v|json!(v))}
                            else {client.generate(client.provider.body("Connection test","Reply OK")).await.map(|v|json!(v))}
                        }=>value.map_err(|e|Invalid(e.code))
                    }
                })
            }
            Prompt { template } => {
                self.plan = None;
                self.check_text(&encode(&template)?)?;
                catalog::save_prompt(db, template)
            }
            Version { id, version } => Ok(json!(catalog::prompt(&db.db, &id, version)?)),
            Preview { spec } => {
                self.plan = None;
                let plan = db.interruptible(job, |db| plan::prepare(db, *spec))?;
                let output = plan.inspect(db, 0)?;
                self.plan = Some(plan);
                Ok(output)
            }
            Inspect { token, index } => self
                .plan
                .as_ref()
                .filter(|p| p.token == token)
                .ok_or(Invalid("expired"))?
                .inspect(db, index),
            Start { token, confirmed } => {
                let plan = self
                    .plan
                    .take()
                    .filter(|p| p.token == token && confirmed)
                    .ok_or(Invalid("expired"))?;
                let _lock = runner::lease(&db.db)?;
                let client = self.client(&db.db, &plan.config.provider.id)?;
                if client.provider != plan.config.provider {
                    return Err(Conflict);
                }
                runtime()?.block_on(runner::run(db, plan, client, job))
            }
            History { dataset, offset } => review::history(&db.db, &dataset, offset),
            Items { run, offset } => review::items(&db.db, &run, offset),
            Candidate { id } => review::candidate(&db.db, id),
            Edit { id, version, text } => {
                self.check_text(&text)?;
                review::change(&db.db, id, version, Some(text))
            }
            Reject { id, version } => review::change(&db.db, id, version, None),
            Review { items } => {
                self.review = None;
                let (preview, approval) = review::prepare(&db.db, items)?;
                self.review = Some(approval);
                Ok(preview)
            }
            Accept { token, confirmed } => {
                let approval = self
                    .review
                    .take()
                    .filter(|a| a.token == token && confirmed)
                    .ok_or(Invalid("expired"))?;
                db.interruptible(job, |db| review::accept(db, approval, job))
            }
        }
    }
}

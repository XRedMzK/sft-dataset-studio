use super::{Job, Result, SqliteStore};
use crate::{
    core::{Content, Provenance, ReviewStatus},
    tokenizer::{TokenizerAdapter, TokenizerInfo},
    validator,
};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Default, Debug, Serialize)]
pub struct Lengths {
    pub count: i64,
    pub mean: f64,
    pub median: f64,
    pub max: i64,
}
#[derive(Default, Debug, Serialize)]
pub struct AdvancedStats {
    pub examples: i64,
    pub turns: i64,
    pub blocks: i64,
    pub mean_turns: f64,
    pub mean_blocks: f64,
    pub max_turns: i64,
    pub max_blocks: i64,
    pub thinking: i64,
    pub synthetic: i64,
    pub approved: i64,
    pub rejected: i64,
    pub calls: i64,
    pub results: i64,
    pub unique_tools: i64,
    pub broken_links: i64,
    pub lengths: Lengths,
    pub tokens: Option<i64>,
    pub tokenizer: Option<TokenizerInfo>,
}
#[derive(Debug, Serialize)]
pub struct Distribution {
    pub total: i64,
    pub items: Vec<Bucket>,
}
#[derive(Debug, Serialize)]
pub struct Bucket {
    pub label: String,
    pub count: i64,
    pub lengths: Option<Lengths>,
}

// Indexed order statistics. Store one integer length per turn on disk.
fn lengths(db: &Connection, role: Option<&str>) -> Result<Lengths> {
    let (where_sql, arg) = if let Some(role) = role {
        ("WHERE role=?1", role)
    } else {
        ("WHERE ?1 IS NOT NULL", "")
    };
    let (count, mean, max): (i64, f64, i64) = db.query_row(
        &format!(
            "SELECT count(*),coalesce(avg(n),0),coalesce(max(n),0) FROM m5_lengths {where_sql}"
        ),
        [arg],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if count == 0 {
        return Ok(Lengths::default());
    }
    let median=db.query_row(&format!("SELECT avg(n) FROM (SELECT n FROM m5_lengths {where_sql} ORDER BY n LIMIT ?2 OFFSET ?3)"),
 params![arg,2-count%2,(count-1)/2],|r|r.get(0))?;
    Ok(Lengths {
        count,
        mean,
        median,
        max,
    })
}
impl SqliteStore {
    pub fn advanced_statistics(
        &mut self,
        dataset: &str,
        tokenizer: Option<&dyn TokenizerAdapter>,
        job: &Job,
    ) -> Result<AdvancedStats> {
        let db = self.db.transaction()?;
        let header = Self::read_dataset(&db, dataset)?;
        db.execute_batch("DROP TABLE IF EXISTS temp.m5_bins; DROP TABLE IF EXISTS temp.m5_lengths;
       CREATE TEMP TABLE m5_bins(metric TEXT,label TEXT,n INTEGER,PRIMARY KEY(metric,label)) WITHOUT ROWID;
       CREATE TEMP TABLE m5_lengths(role TEXT,n INTEGER);")?;
        let mut s = AdvancedStats {
            tokens: tokenizer.map(|_| 0),
            tokenizer: tokenizer.map(|t| t.metadata()),
            ..Default::default()
        };
        {
            let mut bin = db.prepare(
                "INSERT INTO m5_bins VALUES(?1,?2,1) ON CONFLICT(metric,label) DO UPDATE SET n=n+1",
            )?;
            let mut add = |metric: &str, label: &str| bin.execute([metric, label]);
            let mut message = db.prepare("INSERT INTO m5_lengths VALUES(?1,?2)")?;
            let mut q =
                db.prepare("SELECT id FROM examples WHERE dataset_id=?1 ORDER BY sequence")?;
            let mut rows = q.query([dataset])?;
            while let Some(row) = rows.next()? {
                job.check()?;
                let e = Self::read_example(&db, dataset, &row.get::<_, String>(0)?)?;
                s.examples += 1;
                s.max_turns = s.max_turns.max(e.turns.len() as i64);
                s.turns += e.turns.len() as i64;
                let blocks = e.blocks().count() as i64;
                s.max_blocks = s.max_blocks.max(blocks);
                s.blocks += blocks;
                s.broken_links += validator::broken_links(&e) as i64;
                if let Some(fields) = &e.meta {
                    for key in fields.keys() {
                        add("metadata", key)?;
                    }
                }
                for tag in e.tags.iter().flatten() {
                    add("tags", tag)?;
                }
                for t in &e.turns {
                    let role = t.role.clone().map(String::from).unwrap_or_default();
                    add("roles", &role)?;
                    let mut size = 0_i64;
                    for b in &t.blocks {
                        let text = match &b.content {
                            Content::Text(v) | Content::Summary(v) | Content::Context(v) => &v.text,
                            Content::Thinking(v) => {
                                s.thinking += 1;
                                let origin = match &v.provenance {
                                    Some(Provenance::Recorded { .. }) => "recorded",
                                    Some(Provenance::Manual { .. }) => "manual",
                                    Some(Provenance::Synthetic(g)) => {
                                        s.synthetic += 1;
                                        s.approved +=
                                            i64::from(g.review_status == ReviewStatus::Approved);
                                        s.rejected +=
                                            i64::from(g.review_status == ReviewStatus::Rejected);
                                        "synthetic"
                                    }
                                    Some(Provenance::Other { origin, .. }) => origin.as_str(),
                                    None => "",
                                };
                                add("origins", origin)?;
                                add("channels", v.channel.as_deref().unwrap_or_default())?;
                                &v.text
                            }
                            Content::ToolCall(v) => {
                                s.calls += 1;
                                add("tools", &v.name)?;
                                continue;
                            }
                            Content::ToolResult(_) => {
                                s.results += 1;
                                continue;
                            }
                            Content::Opaque { .. } => continue,
                        };
                        size += text.chars().count() as i64;
                        if let (Some(a), Some(n)) = (tokenizer, &mut s.tokens) {
                            *n += a.count_tokens(text) as i64;
                        }
                    }
                    message.execute(params![role, size])?;
                }
                job.tick(s.examples, header.example_count.unwrap_or(0) as i64)?;
            }
        }
        db.execute_batch(
            "CREATE INDEX temp.length_all ON m5_lengths(n);
      CREATE INDEX temp.length_role ON m5_lengths(role,n);
      CREATE INDEX temp.distributions ON m5_bins(metric,n DESC,label);",
        )?;
        s.lengths = lengths(&db, None)?;
        s.unique_tools = db.query_row(
            "SELECT count(*) FROM m5_bins WHERE metric='tools'",
            [],
            |r| r.get(0),
        )?;
        if s.examples > 0 {
            s.mean_turns = s.turns as f64 / s.examples as f64;
            s.mean_blocks = s.blocks as f64 / s.examples as f64;
        }
        job.check()?;
        db.commit()?;
        Ok(s)
    }
    pub fn distribution(&self, metric: &str, offset: u32) -> Result<Distribution> {
        let db = &self.db;
        let total = db.query_row(
            "SELECT count(*) FROM m5_bins WHERE metric=?1",
            [metric],
            |r| r.get(0),
        )?;
        let mut stmt = db.prepare(
            "SELECT label,n FROM m5_bins WHERE metric=?1 ORDER BY n DESC,label LIMIT 40 OFFSET ?2",
        )?;
        let mut rows = stmt.query(params![metric, offset])?;
        let mut items = Vec::new();
        while let Some(row) = rows.next()? {
            let label: String = row.get(0)?;
            let lengths = if metric == "roles" {
                Some(lengths(db, Some(&label))?)
            } else {
                None
            };
            items.push(Bucket {
                label,
                count: row.get(1)?,
                lengths,
            });
        }
        Ok(Distribution { total, items })
    }
}

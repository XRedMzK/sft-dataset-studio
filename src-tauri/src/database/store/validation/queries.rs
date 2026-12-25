use super::super::pages::selected;
use super::{Report, Result, SqliteStore, last, require_run};
use crate::validator::Diagnostic;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Debug)]
pub struct ReportState {
    pub report: Option<Report>,
    pub stale: bool,
    pub selected: i64,
}
#[derive(Default, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueSort {
    #[default]
    Severity,
    Code,
    Position,
}
#[derive(Default, Debug, Deserialize)]
#[serde(default)]
pub struct IssueFilter {
    pub level: String,
    pub category: String,
    pub search: String,
    pub sort: IssueSort,
    pub grouped: bool,
}
#[derive(Serialize, Debug)]
pub struct IssueRow {
    pub n: i64,
    pub sequence: i64,
    pub revision: Option<String>,
    pub issue: Diagnostic,
}
#[derive(Serialize, Debug)]
pub struct IssuePage {
    pub total: usize,
    pub items: Vec<IssueRow>,
}

const FILTER: &str = " FROM audit.findings i WHERE i.dataset=?1
 AND (?2='' OR i.level=?2) AND (?3='' OR i.category=?3)
 AND (?4='' OR studio_contains(i.payload,?4))";

impl SqliteStore {
    pub fn validation_state(&self, dataset: &str) -> Result<ReportState> {
        self.reports(|db| {
            let d = Self::read_dataset(db, dataset)?;
            let report = last(db, dataset)?;
            let stale = if let Some(r) = &report {
                let revisions_changed = "SELECT EXISTS(SELECT 1 FROM audit.records r
                    LEFT JOIN examples e ON e.dataset_id=r.dataset AND e.id=r.id
                    WHERE r.dataset=?1 AND e.revision IS NOT r.revision)";
                let count_changed = r.scope == super::ValidationScope::All
                    && d.example_count
                        .is_some_and(|n| n != r.stats.examples as u64);
                r.validator_version != crate::validator::VERSION
                    || r.dataset_updated.as_deref() != d.updated_at.as_ref().map(|t| t.as_str())
                    || r.name != d.name
                    || count_changed
                    || db.query_row(revisions_changed, [dataset], |r| r.get(0))?
            } else {
                false
            };
            Ok(ReportState {
                report,
                stale,
                selected: selected(db, dataset)?,
            })
        })
    }

    pub fn validation_issues(
        &self,
        dataset: &str,
        run: &str,
        filter: &IssueFilter,
        offset: u32,
    ) -> Result<IssuePage> {
        self.reports(|db| {
            let report = require_run(db, dataset, run)?;
            let search = filter.search.to_lowercase();
            let args = params![dataset, filter.level, filter.category, search];
            let total =
                if search.is_empty() && filter.level.is_empty() && filter.category.is_empty() {
                    report.errors + report.warnings + report.infos
                } else {
                    db.query_row(&format!("SELECT count(*){FILTER}"), args, |r| {
                        r.get::<_, i64>(0)
                    })? as usize
                };
            let order = match filter.sort {
                IssueSort::Severity => {
                    "CASE i.level WHEN 'error' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END"
                }
                IssueSort::Code => "i.code",
                IssueSort::Position => "i.seq",
            };
            let group = if filter.grouped { "i.seq," } else { "" };
            // Sort integer keys rather than the potentially long JSON payloads.
            let sql = format!(
                "WITH page AS MATERIALIZED (SELECT i.n{FILTER}
                ORDER BY {group}{order},i.seq,i.n LIMIT 40 OFFSET ?5)
                SELECT i.n,i.seq,r.revision,i.payload FROM page
                JOIN audit.findings i ON i.n=page.n
                LEFT JOIN audit.records r ON r.dataset=i.dataset AND r.id=i.id
                ORDER BY {group}{order},i.seq,i.n"
            );
            let mut query = db.prepare(&sql)?;
            let mut rows = query.query(params![
                dataset,
                filter.level,
                filter.category,
                search,
                offset
            ])?;
            let mut items = Vec::new();
            while let Some(r) = rows.next()? {
                items.push(IssueRow {
                    n: r.get(0)?,
                    sequence: r.get(1)?,
                    revision: r.get(2)?,
                    issue: serde_json::from_str(&r.get::<_, String>(3)?)?,
                });
            }
            Ok(IssuePage { total, items })
        })
    }
}

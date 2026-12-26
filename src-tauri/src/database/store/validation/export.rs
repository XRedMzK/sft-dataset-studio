use super::{Job, Report, Result, SqliteStore, StoreError, require_run};
use crate::{exporter::atomic, validator::Diagnostic};
use rusqlite::Connection;
use serde::Deserialize;
use std::{
    io::{self, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Csv,
}
impl ReportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}
impl SqliteStore {
    pub fn export_validation(
        &self,
        dataset: &str,
        run: &str,
        format: ReportFormat,
        path: &Path,
        job: &Job,
    ) -> Result<i64> {
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case(format.extension()))
        {
            return Err(StoreError::Invalid("reportExtension"));
        }
        // Finish the SQLite snapshot before publishing the synchronized temporary file.
        atomic(path, job, |out| {
            self.reports(|db| {
                let report = require_run(db, dataset, run)?;
                match format {
                    ReportFormat::Json => json(db, &report, job, out),
                    ReportFormat::Csv => csv(db, &report, job, out),
                }
            })
        })
    }
}

fn rows(
    db: &Connection,
    r: &Report,
    job: &Job,
    mut output: impl FnMut(i64, String) -> Result<()>,
) -> Result<i64> {
    let total = (r.errors + r.warnings + r.infos) as i64;
    let mut stmt =
        db.prepare("SELECT payload FROM audit.findings WHERE dataset=?1 ORDER BY seq,n")?;
    let mut rows = stmt.query([&r.dataset_id])?;
    let mut n = 0;
    while let Some(row) = rows.next()? {
        job.check()?;
        output(n, row.get(0)?)?;
        n += 1;
        job.tick(n, total)?;
    }
    if n != total {
        return Err(StoreError::Invalid("reportStorage"));
    }
    Ok(n)
}
fn json(db: &Connection, r: &Report, job: &Job, out: &mut impl Write) -> Result<i64> {
    out.write_all(b"{\"report\":")?;
    serde_json::to_writer(&mut *out, r)?;
    out.write_all(b",\"issues\":[")?;
    let n = rows(db, r, job, |i, payload| {
        if i != 0 {
            out.write_all(b",")?;
        }
        out.write_all(payload.as_bytes())?;
        Ok(())
    })?;
    out.write_all(b"]}\n")?;
    Ok(n)
}

// Spreadsheet programs can interpret quoted cells as formulae.
fn cell(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}
fn csv(db: &Connection, r: &Report, job: &Job, out: &mut impl Write) -> Result<i64> {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(out);
    writer
        .write_record([
            "record",
            "validator_version",
            "profile",
            "started_at",
            "finished_at",
            "dataset_id",
            "dataset",
            "examples",
            "errors",
            "warnings",
            "infos",
            "example_id",
            "turn_id",
            "block_id",
            "pointer",
            "code",
            "category",
            "level",
            "title",
            "description",
            "suggestion",
        ])
        .map_err(io::Error::other)?;
    let profile = serde_json::to_string(&r.profile)?;
    let mut record = |d: Option<&Diagnostic>| -> Result<()> {
        let mut line = vec![
            if d.is_some() {
                "issue".into()
            } else {
                "report".into()
            },
            r.validator_version.clone(),
            profile.clone(),
            r.started_at.clone(),
            r.finished_at.clone(),
            cell(&r.dataset_id),
            cell(&r.name),
            r.stats.examples.to_string(),
            r.errors.to_string(),
            r.warnings.to_string(),
            r.infos.to_string(),
        ];
        if let Some(d) = d {
            line.extend(
                [
                    d.example_id.as_deref().unwrap_or_default(),
                    d.turn_id.as_deref().unwrap_or_default(),
                    d.block_id.as_deref().unwrap_or_default(),
                    &d.pointer,
                    &d.code,
                    &d.category,
                    d.level.as_str(),
                    &d.title,
                    &d.description,
                    &d.suggestion,
                ]
                .map(cell),
            )
        } else {
            line.resize(21, String::new())
        }
        writer.write_record(line).map_err(io::Error::other)?;
        Ok(())
    };
    record(None)?;
    let n = rows(db, r, job, |_, payload| {
        record(Some(&serde_json::from_str(&payload)?))
    })?;
    writer.flush()?;
    Ok(n)
}

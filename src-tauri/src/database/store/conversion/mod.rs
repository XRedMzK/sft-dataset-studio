//! Preflight creates a private spool. Publication only consumes that exact
//! projection, after authorization and a second check of the source.
mod stream;
use super::{
    Imported, Job, Policy, Result, SqliteStore, StoreError, exchange::same_file,
    pages::check_selected,
};
use crate::{
    core::{Dataset, Example, Object},
    exporter::{atomic, write_line},
    formats::{FormatAdapter, FormatError, Kind, LossReport, Profile, Strategy},
};
use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

impl From<FormatError> for StoreError {
    fn from(e: FormatError) -> Self {
        match e {
            FormatError::Field(k) => Self::Invalid(k),
            FormatError::Core(e) => Self::Core(e),
            FormatError::Json(e) => Self::Json(e),
        }
    }
}

#[derive(Serialize, Debug)]
pub struct Sample {
    before: String,
    after: String,
}
#[derive(Serialize, Debug)]
pub struct Preview {
    pub token: String,
    pub source: Kind,
    pub target: Kind,
    pub records: i64,
    pub report: LossReport,
    pub samples: Vec<Sample>,
}
enum Origin {
    File(PathBuf),
    Library { dataset: String, selection: bool },
}
pub struct ConversionPlan {
    preview: Preview,
    origin: Origin,
    digest: [u8; 32],
    staged: NamedTempFile,
    checksum: [u8; 32],
}
struct Stage {
    file: NamedTempFile,
    hash: Sha256,
}
impl Write for Stage {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let used = self.file.write(data)?;
        self.hash.update(&data[..used]);
        Ok(used)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}
struct Writer<'a> {
    out: BufWriter<Stage>,
    profile: &'a Profile,
    mode: Strategy,
    info: Preview,
}
fn sample(s: &str) -> String {
    let mut chars = s.chars();
    let mut text: String = chars.by_ref().take(2400).collect();
    if chars.next().is_some() {
        text.push('…')
    }
    text
}
impl<'a> Writer<'a> {
    fn new(profile: &'a Profile, mode: Strategy) -> Result<Self> {
        profile.capabilities()?;
        Ok(Self {
            out: BufWriter::new(Stage {
                file: NamedTempFile::new()?,
                hash: Sha256::new(),
            }),
            profile,
            mode,
            info: Preview {
                token: Uuid::new_v4().to_string(),
                source: Kind::Native,
                target: profile.kind,
                records: 0,
                report: LossReport::default(),
                samples: Vec::new(),
            },
        })
    }
    fn header(&mut self, d: &Dataset) -> Result<()> {
        if self.profile.kind == Kind::Native {
            write_line(&mut self.out, d.to_json()?, 1)?
        }
        Ok(())
    }
    fn item(&mut self, d: &Dataset, e: &Example, raw: Option<&str>) -> Result<()> {
        if e.dataset_id != d.id {
            return Err(StoreError::Invalid("dataset_id"));
        }
        let row = self
            .profile
            .export(e, (self.info.records == 0).then_some(d), self.mode)?;
        self.info.report.merge(row.report);
        self.info.records += 1;
        if self.info.samples.len() < 2 {
            let before = if let Some(raw) = raw {
                sample(raw)
            } else {
                sample(&e.to_json()?)
            };
            let after = if self.mode == Strategy::Extended && self.profile.kind != Kind::Native {
                let mut visible: Object = serde_json::from_str(&row.json)?;
                visible.remove(crate::formats::EXT);
                sample(&serde_json::to_string_pretty(&visible)?)
            } else {
                sample(&row.json)
            };
            self.info.samples.push(Sample { before, after });
        }
        write_line(
            &mut self.out,
            row.json,
            self.info.records as u64 + u64::from(self.profile.kind == Kind::Native),
        )
    }
    fn finish(
        mut self,
        mut d: Dataset,
        origin: Origin,
        digest: [u8; 32],
    ) -> Result<ConversionPlan> {
        if d.example_count
            .is_some_and(|n| n != self.info.records as u64)
        {
            return Err(StoreError::Invalid("exampleCount"));
        }
        if self.info.records == 0 {
            d.example_count = Some(0)
        }
        self.info.report.header(&d, self.profile.kind, self.mode);
        self.out.flush()?;
        let stage = self.out.into_inner().map_err(|e| e.into_error())?;
        Ok(ConversionPlan {
            preview: self.info,
            origin,
            digest,
            staged: stage.file,
            checksum: stage.hash.finalize().into(),
        })
    }
}

// Include the header, order, scoped IDs and example revisions in the
// approval. The second pass reads only these columns, inside a consistent view.
fn library(
    db: &Connection,
    dataset: &str,
    selection: bool,
    mut writer: Option<&mut Writer>,
    job: &Job,
) -> Result<(Dataset, [u8; 32])> {
    let tx = db.unchecked_transaction()?;
    let mut d = SqliteStore::read_dataset(&tx, dataset)?;
    let total = if selection {
        check_selected(&tx, dataset)?
    } else {
        d.example_count.unwrap_or(0) as i64
    };
    d.example_count = Some(total as u64);
    if let Some(w) = writer.as_mut() {
        w.header(&d)?
    }
    let mut hash = Sha256::new();
    hash.update(d.to_json()?);
    let sql = if selection {
        "SELECT id, revision FROM picked WHERE dataset=?1 ORDER BY sequence"
    } else {
        "SELECT id, revision FROM examples WHERE dataset_id=?1 ORDER BY sequence"
    };
    let mut done = 0;
    job.tick(0, total)?;
    {
        let mut stmt = tx.prepare(sql)?;
        let mut rows = stmt.query([dataset])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            hash.update((id.len() as u64).to_le_bytes());
            hash.update(id.as_bytes());
            let revision: String = row.get(1)?;
            hash.update((revision.len() as u64).to_le_bytes());
            hash.update(revision.as_bytes());
            if let Some(w) = writer.as_mut() {
                let e = SqliteStore::read_example(&tx, dataset, &id)?;
                w.item(&d, &e, None)?;
            }
            done += 1;
            job.tick(done, total)?;
        }
    }
    if done != total {
        return Err(StoreError::Invalid("exampleCount"));
    }
    tx.commit()?;
    Ok((d, hash.finalize().into()))
}

impl SqliteStore {
    pub fn prepare_conversion(
        &self,
        dataset: &str,
        selection: bool,
        output: &Profile,
        mode: Strategy,
        job: &Job,
    ) -> Result<ConversionPlan> {
        let mut w = Writer::new(output, mode)?;
        let (d, hash) = library(&self.db, dataset, selection, Some(&mut w), job)?;
        w.finish(
            d,
            Origin::Library {
                dataset: dataset.into(),
                selection,
            },
            hash,
        )
    }
    pub fn prepare_file(
        &self,
        path: &Path,
        input: Option<&Profile>,
        output: &Profile,
        mode: Strategy,
        job: &Job,
    ) -> Result<ConversionPlan> {
        let mut w = Writer::new(output, mode)?;
        let mut d = Dataset::new(
            path.file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Import"),
        );
        d.example_count = None;
        let tx = self.db.unchecked_transaction()?;
        tx.execute_batch("CREATE TEMP TABLE conversion_ids(id TEXT PRIMARY KEY) WITHOUT ROWID")?;
        let mut p = input.cloned();
        let hash = stream::scan(path, job, |n, raw| {
            let mut add = || -> Result<()> {
                if p.is_none() {
                    let obj: Object = serde_json::from_str(raw)?;
                    p = Some(Profile::detect(&obj)?)
                }
                let profile = p.as_ref().ok_or(StoreError::Invalid("unknownFormat"))?;
                w.info.source = profile.kind;
                if n == 1 && profile.kind == Kind::Native {
                    d = Dataset::from_json(raw)?;
                    return w.header(&d);
                }
                let record = profile.import(raw, &d)?;
                if let Some(header) = record.header {
                    if n != 1 {
                        return Err(StoreError::Invalid("unexpectedHeader"));
                    }
                    d = header
                }
                if n == 1 {
                    w.header(&d)?
                }
                let e = record.example;
                if tx
                    .prepare_cached("INSERT OR IGNORE INTO conversion_ids VALUES(?1)")?
                    .execute([&e.id])?
                    == 0
                {
                    return Err(StoreError::Invalid("duplicate_id"));
                }
                w.info.report.merge(record.report);
                w.item(&d, &e, Some(raw))
            };
            add().map_err(|err| match err {
                StoreError::Invalid(k) => StoreError::Line(n, k.into()),
                StoreError::Json(_) => StoreError::Line(n, "invalid_json".into()),
                StoreError::Core(e) => {
                    StoreError::Line(n, e.to_string().chars().take(180).collect())
                }
                e => e,
            })
        })?;
        tx.rollback()?; // discard the on-disk uniqueness index
        job.check()?;
        w.finish(d, Origin::File(path.into()), hash)
    }
}
impl ConversionPlan {
    pub fn preview(&self) -> &Preview {
        &self.preview
    }
    fn check(&self, db: &SqliteStore, confirmed: bool, job: &Job) -> Result<()> {
        self.preview.report.authorize(confirmed)?;
        let hash = match &self.origin {
            Origin::Library { dataset, selection } => {
                library(&db.db, dataset, *selection, None, job)?.1
            }
            Origin::File(path) => stream::chunks(path, job, |_| Ok(()))?,
        };
        if hash != self.digest {
            return Err(StoreError::Invalid("fileChanged"));
        }
        job.check()
    }
    pub fn publish(
        &self,
        db: &SqliteStore,
        path: &Path,
        array: bool,
        confirmed: bool,
        job: &Job,
    ) -> Result<i64> {
        if array && self.preview.target == Kind::Native {
            return Err(StoreError::Invalid("nativeArray"));
        }
        if db.db.path().is_some_and(|p| {
            same_file(Path::new(p), path)
                || ["-wal", "-shm", "-journal"]
                    .iter()
                    .any(|suffix| same_file(Path::new(&format!("{p}{suffix}")), path))
        }) {
            return Err(StoreError::Invalid("databasePath"));
        }
        if matches!(&self.origin,Origin::File(src) if same_file(src,path))
            || same_file(self.staged.path(), path)
        {
            return Err(StoreError::Invalid("sameFile"));
        }
        self.check(db, confirmed, job)?;
        atomic(path, job, |out| {
            let total = self.preview.records + i64::from(self.preview.target == Kind::Native);
            let mut input = BufReader::new(self.staged.reopen()?);
            let mut checksum = Sha256::new();
            if array {
                out.write_all(b"[\n")?
            }
            let mut bytes = Vec::new();
            for index in 0..total {
                bytes.clear();
                input
                    .by_ref()
                    .take(crate::importer::LINE_LIMIT as u64 + 1)
                    .read_until(b'\n', &mut bytes)?;
                checksum.update(&bytes);
                if bytes.last() != Some(&b'\n') {
                    return Err(StoreError::Invalid("fileChanged"));
                }
                if array && index != 0 {
                    out.write_all(b",")?
                }
                out.write_all(&bytes)?;
                job.tick(index + 1, total)?;
            }
            if !input.fill_buf()?.is_empty() || checksum.finalize()[..] != self.checksum {
                return Err(StoreError::Invalid("fileChanged"));
            }
            if array {
                out.write_all(b"]\n")?
            }
            Ok(self.preview.records)
        })
    }
    pub fn import_new(&self, db: &mut SqliteStore, confirmed: bool, job: &Job) -> Result<Imported> {
        if self.preview.target != Kind::Native || !matches!(self.origin, Origin::File(_)) {
            return Err(StoreError::Invalid("sourceSchema"));
        }
        self.check(db, confirmed, job)?;
        db.import_jsonl(
            self.staged.path(),
            Some(self.checksum),
            None,
            Policy::Skip,
            job,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modified_spool_cannot_be_published_or_imported() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = SqliteStore::open(dir.path()).unwrap();
        let job = Job::default();
        let input = dir.path().join("input");
        let out = dir.path().join("out");
        std::fs::write(&input, r#"{"messages":[],"id":"one"}"#).unwrap();
        let plan = db
            .prepare_file(
                &input,
                None,
                &Profile::new(Kind::Native),
                Strategy::Strict,
                &job,
            )
            .unwrap();
        let body = std::fs::read_to_string(plan.staged.path())
            .unwrap()
            .replace(r#""one""#, r#""two""#);
        std::fs::write(plan.staged.path(), body).unwrap();
        assert!(matches!(
            plan.publish(&db, &out, false, false, &job),
            Err(StoreError::Invalid("fileChanged"))
        ));
        assert!(!out.exists());
        assert!(matches!(
            plan.import_new(&mut db, false, &job),
            Err(StoreError::Invalid("fileChanged"))
        ));
        assert!(db.destinations().unwrap().is_empty())
    }
}

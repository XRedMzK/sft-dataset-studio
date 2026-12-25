//! Native Studio v1 framing. A physical line has a hard byte limit even on
//! malformed input. Excess bytes are digested and discarded up to the next LF.
use crate::{
    core::{CoreError, Dataset, Example},
    database::{Job, StoreError},
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::Path,
};

pub const LINE_LIMIT: usize = 8 * 1024 * 1024;
type Result<T> = std::result::Result<T, StoreError>;

pub(crate) enum Record {
    Header(Dataset),
    Item(Example),
}
pub(crate) struct Problem {
    pub code: &'static str,
    pub message: String,
}

impl Problem {
    pub fn new(code: &'static str, msg: impl ToString) -> Self {
        Self {
            code,
            message: msg.to_string().chars().take(400).collect(),
        }
    }
}
impl From<CoreError> for Problem {
    fn from(e: CoreError) -> Self {
        let code = match &e {
            CoreError::UnsupportedVersion(_) => "schema_version",
            CoreError::DuplicateId { .. } => "duplicate_child",
            CoreError::Invalid { reason, .. } if reason == "missing field" => "missing_field",
            CoreError::Invalid { reason, .. } if reason.contains("duplicate object key") => {
                "duplicate_key"
            }
            CoreError::Invalid { path, .. } if path == "/record" => "record_type",
            CoreError::Invalid { reason, .. } if reason.contains(" at line ") => "invalid_json",
            _ => "structure",
        };
        Self::new(code, e)
    }
}
pub(crate) struct Line {
    pub number: i64,
    pub offset: i64,
    pub content: std::result::Result<Record, Problem>,
}

fn decode(bytes: &[u8], number: i64) -> std::result::Result<Record, Problem> {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    if bytes.len() > LINE_LIMIT {
        return Err(Problem::new(
            "line_limit",
            format!("Лимит 8 МиБ, байт {}", LINE_LIMIT + 1),
        ));
    }
    let s = std::str::from_utf8(bytes).map_err(|e| {
        Problem::new(
            "utf8",
            format!("Некорректный UTF-8, байт {}", 1 + e.valid_up_to()),
        )
    })?;
    if number == 1 {
        Ok(Record::Header(Dataset::from_json(
            s.trim_start_matches('\u{feff}'),
        )?))
    } else {
        Ok(Record::Item(Example::from_json(s)?))
    }
}

pub(crate) fn scan(
    path: &Path,
    job: &Job,
    mut process: impl FnMut(Line) -> Result<()>,
) -> Result<[u8; 32]> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(StoreError::Invalid("file"));
    }
    let total = metadata.len() as i64;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut digest = Sha256::new();
    let mut buf = Vec::new();
    let (mut offset, mut number) = (0, 0);
    job.tick(0, total)?;
    loop {
        buf.clear();
        let start = offset;
        loop {
            job.check()?;
            let slice = reader.fill_buf()?;
            if slice.is_empty() {
                break;
            }
            let end = slice.iter().position(|b| *b == b'\n');
            let bytes = end.unwrap_or(slice.len());
            let used = bytes + usize::from(end.is_some());
            digest.update(&slice[..used]);
            let take = bytes.min(LINE_LIMIT + 2 - buf.len());
            buf.extend_from_slice(&slice[..take]);
            reader.consume(used);
            offset += used as i64;
            if end.is_some() {
                break;
            }
        }
        if offset == start {
            break;
        }
        number += 1;
        process(Line {
            number,
            offset: start,
            content: decode(&buf, number),
        })?;
        if number % 256 == 0 || offset >= total {
            job.report(offset, total)?
        }
    }
    if number == 0 {
        process(Line {
            number: 1,
            offset: 0,
            content: Err(Problem::new("missing_header", "Нет заголовка корпуса")),
        })?;
    }
    job.check()?;
    Ok(digest.finalize().into())
}

pub(crate) fn line_preview(path: &Path, offset: u64) -> Result<String> {
    use std::io::Read;
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    BufReader::new(file)
        .take((LINE_LIMIT + 1) as u64)
        .read_until(b'\n', &mut bytes)?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if bytes.len() > LINE_LIMIT {
        text.push('…')
    }
    Ok(text)
}

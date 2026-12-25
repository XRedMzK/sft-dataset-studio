//! Frame a JSON array or a series of objects, limiting even malformed records.
//! Delimiters in strings are data. The adapter checks syntax and duplicate keys.
use super::{Job, Path, Result, Sha256, StoreError};
use crate::importer::LINE_LIMIT;
use sha2::Digest;
use std::{fs::File, io::Read};

pub(super) fn chunks(
    path: &Path,
    job: &Job,
    mut read: impl FnMut(&[u8]) -> Result<()>,
) -> Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let meta = f.metadata()?;
    if !meta.is_file() {
        return Err(StoreError::Invalid("file"));
    }
    let total = meta.len() as i64;
    let mut done = 0;
    let mut digest = Sha256::new();
    let mut buf = vec![0; 65536];
    job.tick(0, total)?;
    loop {
        job.check()?;
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
        read(&buf[..n])?;
        done += n as i64;
        if done % 1_048_576 == 0 || done >= total {
            job.report(done, total)?
        }
    }
    Ok(digest.finalize().into())
}

#[derive(PartialEq)]
enum State {
    Start,
    First,
    Next,
    Separator,
    End,
    Lines,
    NewLine,
}
pub(super) fn scan(
    path: &Path,
    job: &Job,
    mut row: impl FnMut(u64, &str) -> Result<()>,
) -> Result<[u8; 32]> {
    use State::*;
    let mut state = Start;
    let mut buf = Vec::new();
    let (mut depth, mut quoted, mut escape, mut number) = (0usize, false, false, 1);
    let mut first = true;
    let hash = chunks(path, job, |bytes| {
        let bytes = if first {
            first = false;
            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)
        } else {
            bytes
        };
        for &c in bytes {
            let err = |why: &str| StoreError::Line(number, why.into());
            if depth == 0 {
                if matches!(c, b' ' | b'\t' | b'\r' | b'\n') {
                    if c == b'\n' && state == Lines {
                        state = NewLine
                    }
                    continue;
                }
                match (&state, c) {
                    (Start, b'[') => {
                        state = First;
                        continue;
                    }
                    (First | Separator, b']') => {
                        state = End;
                        continue;
                    }
                    (Separator, b',') => {
                        state = Next;
                        continue;
                    }
                    (Start | NewLine, b'{') => state = Lines,
                    (First | Next, b'{') => state = Separator,
                    _ => return Err(err("invalid_json")),
                }
            }
            if buf.len() >= LINE_LIMIT {
                return Err(err("line_limit"));
            }
            buf.push(c);
            if escape {
                escape = false
            } else if quoted && c == b'\\' {
                escape = true
            } else if c == b'"' {
                quoted = !quoted
            } else if !quoted {
                match c {
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    job.check()?;
                    row(number, std::str::from_utf8(&buf).map_err(|_| err("utf8"))?)?;
                    buf.clear();
                    number += 1;
                }
            }
        }
        Ok(())
    })?;
    if depth != 0 || !matches!(state, End | Lines | NewLine) || number == 1 {
        return Err(StoreError::Line(number, "invalid_json".into()));
    }
    Ok(hash)
}

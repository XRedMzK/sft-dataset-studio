//! Atomic publication of a single, fully written JSONL file.
use crate::{
    database::{Job, StoreError},
    importer::LINE_LIMIT,
};
use std::{
    io::{BufWriter, Write},
    path::Path,
};
use tempfile::NamedTempFile;

type Result<T> = std::result::Result<T, StoreError>;

pub(crate) fn write_line(out: &mut impl Write, mut json: String, number: u64) -> Result<()> {
    // RawValue can contain formatting whitespace. Literal control characters
    // inside JSON strings are already escaped, so no string value is changed.
    json.retain(|c| c != '\n' && c != '\r');
    if json.len() > LINE_LIMIT {
        return Err(StoreError::Line(number, "line_limit".into()));
    }
    out.write_all(json.as_bytes())?;
    out.write_all(b"\n")?;
    Ok(())
}

pub(crate) fn atomic<T>(
    path: &Path,
    job: &Job,
    write: impl FnOnce(&mut BufWriter<&mut std::fs::File>) -> Result<T>,
) -> Result<T> {
    let mut temp = NamedTempFile::new_in(path.parent().ok_or(StoreError::Invalid("file"))?)?;
    let result = {
        let mut writer = BufWriter::with_capacity(64 * 1024, temp.as_file_mut());
        let result = write(&mut writer)?;
        writer.flush()?;
        result
    };
    temp.as_file().sync_all()?;
    let closed = temp.into_temp_path();
    job.check()?;
    closed.persist(path).map_err(|e| StoreError::Io(e.error))?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failure_after_partial_write_leaves_target_and_no_temp() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("old.jsonl");
        std::fs::write(&path, "old").unwrap();
        let result: Result<()> = atomic(&path, &Job::default(), |out| {
            out.write_all(b"partial")?;
            Err(std::io::Error::other("simulated write failure").into())
        });
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "old");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}

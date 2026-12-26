//! Representative links, indexed on disk. Exact groups form a star rather than a clique.
use super::*;
use crate::intelligence::{Texts, normalize};
use std::collections::BTreeSet;

pub fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch("DROP TABLE IF EXISTS temp.qi_keys; DROP TABLE IF EXISTS temp.qi_bands;
 DROP TABLE IF EXISTS temp.qi_text; DROP TABLE IF EXISTS temp.qi_phrase;
 CREATE TEMP TABLE qi_keys(k BLOB PRIMARY KEY,first INTEGER) WITHOUT ROWID;
 CREATE TEMP TABLE qi_bands(field TEXT,k INTEGER,doc INTEGER,PRIMARY KEY(field,k,doc)) WITHOUT ROWID;
 CREATE TEMP TABLE qi_text(field TEXT,doc INTEGER,t TEXT,PRIMARY KEY(field,doc)) WITHOUT ROWID;
 CREATE TEMP TABLE qi_phrase(phrase TEXT PRIMARY KEY,n INTEGER) WITHOUT ROWID;")?;
    Ok(())
}
pub fn cleanup(db: &Connection) -> Result<()> {
    db.execute_batch("DROP TABLE temp.qi_keys; DROP TABLE temp.qi_bands; DROP TABLE temp.qi_text; DROP TABLE temp.qi_phrase;")?;
    Ok(())
}
pub fn link(
    db: &Connection,
    run: &str,
    a: i64,
    b: i64,
    method: &str,
    field: &str,
    sim: f64,
) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO quality_pairs(run,a,b,method,field,similarity) VALUES(?1,?2,?3,?4,?5,?6)",
    )?
    .execute(params![run, a, b, method, field, sim])?;
    Ok(())
}
fn key(db: &Connection, run: &str, id: i64, method: &str, field: &str, text: &str) -> Result<bool> {
    if text.is_empty() {
        return Ok(false);
    }
    let hash = Sha256::new()
        .chain_update(method)
        .chain_update(field)
        .chain_update(text)
        .finalize();
    let changed = db
        .prepare_cached("INSERT OR IGNORE INTO qi_keys VALUES(?1,?2)")?
        .execute(params![&hash[..], id])?;
    if changed == 0 {
        let first = db
            .prepare_cached("SELECT first FROM qi_keys WHERE k=?1")?
            .query_row([&hash[..]], |r| r.get(0))?;
        link(db, run, first, id, method, field, 1.)?;
        return Ok(true);
    }
    Ok(false)
}
fn grams(s: &str) -> Vec<u64> {
    let mut v: Vec<_> = s.chars().take(4096).map(|c| c as u64).collect();
    if v.len() < 3 {
        return Vec::new();
    }
    for i in 0..v.len() - 2 {
        v[i] = (v[i] << 42) | (v[i + 1] << 21) | v[i + 2];
    }
    v.truncate(v.len() - 2);
    v.sort_unstable();
    v.dedup();
    v
}
fn jaccard(a: &[u64], b: &[u64]) -> f64 {
    let (mut i, mut j, mut common) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => {
                common += 1;
                i += 1;
                j += 1
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    common as f64 / (a.len() + b.len() - common).max(1) as f64
}
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn bands(g: &[u64]) -> [i64; 6] {
    std::array::from_fn(|band| {
        let min = |n: usize| {
            g.iter()
                .map(|k| mix(k ^ mix(n as u64)))
                .min()
                .unwrap_or_default()
        };
        (mix(min(2 * band)) ^ min(2 * band + 1) ^ mix(band as u64)) as i64
    })
}
fn near(
    db: &Connection,
    run: &str,
    id: i64,
    field: &str,
    text: &str,
    threshold: f64,
    small: bool,
) -> Result<()> {
    let excerpt: String = text.chars().take(4096).collect();
    let g = grams(&excerpt);
    if g.len() < 3 || (!small && g.len() < 10) {
        return Ok(());
    }
    let mut candidates = BTreeSet::new();
    if small {
        let mut q = db.prepare_cached("SELECT doc FROM qi_text WHERE field=?1")?;
        for row in q.query_map([field], |r| r.get::<_, i64>(0))? {
            candidates.insert(row?);
        }
    } else {
        let mut q = db.prepare_cached(
            "SELECT doc FROM qi_bands WHERE field=?1 AND k=?2 ORDER BY doc DESC LIMIT 4",
        )?;
        let mut save = db.prepare_cached("INSERT OR IGNORE INTO qi_bands VALUES(?1,?2,?3)")?;
        for k in bands(&g) {
            for row in q.query_map(params![field, k], |r| r.get::<_, i64>(0))? {
                candidates.insert(row?);
            }
            save.execute(params![field, k, id])?;
        }
    }
    let mut best = (0, 0.);
    let mut read = db.prepare_cached("SELECT t FROM qi_text WHERE field=?1 AND doc=?2")?;
    for candidate in candidates {
        let prev: String = read.query_row(params![field, candidate], |r| r.get(0))?;
        let similarity = jaccard(&g, &grams(&prev));
        if similarity > best.1 {
            best = (candidate, similarity)
        }
    }
    if best.1 >= threshold {
        link(db, run, best.0, id, "ngram", field, best.1)?
    }
    db.prepare_cached("INSERT INTO qi_text VALUES(?1,?2,?3)")?
        .execute(params![field, id, excerpt])?;
    Ok(())
}
pub fn record(
    db: &Connection,
    run: &str,
    id: i64,
    exact: &str,
    texts: &Texts,
    threshold: f64,
    small: bool,
) -> Result<()> {
    key(db, run, id, "exact", "dialogue", exact)?;
    for (field, raw) in [
        ("user", &texts.user),
        ("answer", &texts.answer),
        ("thinking", &texts.thinking),
        ("dialogue", &texts.dialogue),
    ] {
        if raw.trim().is_empty() {
            continue;
        }
        let text = normalize(raw);
        if field == "user" || field == "answer" {
            let tokens: Vec<_> = text.split_whitespace().take(4096).collect();
            let mut phrase = db.prepare_cached(
                "INSERT INTO qi_phrase VALUES(?1,1) ON CONFLICT(phrase) DO UPDATE SET n=n+1",
            )?;
            for w in tokens.windows(3) {
                if w.iter().all(|s| s.len() <= 80) {
                    phrase.execute([w.join(" ")])?;
                }
            }
            if tokens.len() >= 3 && text.chars().any(|c| c.is_numeric()) {
                let pattern = tokens
                    .iter()
                    .map(|t| {
                        if t.chars().any(|c| c.is_numeric()) {
                            "#"
                        } else {
                            t
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                key(db, run, id, "template", field, &pattern)?;
            }
        }
        if !key(db, run, id, "normalized", field, &text)? {
            near(db, run, id, field, &text, threshold, small)?;
        }
    }
    Ok(())
}
pub fn phrases(db: &Connection) -> Result<Vec<(String, i64)>> {
    let mut q =
        db.prepare("SELECT phrase,n FROM qi_phrase WHERE n>1 ORDER BY n DESC,phrase LIMIT 30")?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

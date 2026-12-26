use super::super::duplicates;
use super::*;
use crate::intelligence::{self, Analysis, Corpus, DIMENSIONS};
use std::collections::BTreeMap;

pub fn scan(
    store: &mut SqliteStore,
    dataset: &str,
    snapshot: Option<&str>,
    settings: Settings,
    job: &Job,
) -> Result<Value> {
    if !settings.valid() || crate::ai::sensitive(&encode(&settings)?, None) {
        return Err(Invalid("qualitySettings"));
    }
    let run = uid();
    let created = now();
    store.interruptible(job, |store| {
        store.write(|db| build(db, dataset, snapshot, settings, job, &run, &created))
    })?;
    report(&store.db, &run)
}
fn build(
    db: &Connection,
    dataset: &str,
    snapshot: Option<&str>,
    settings: Settings,
    job: &Job,
    run: &str,
    created: &str,
) -> Result<()> {
    let (title, total): (String, i64) = if let Some(id) = snapshot {
        db.query_row(
            "SELECT title,size FROM snapshots WHERE id=?1 AND dataset=?2",
            params![id, dataset],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Invalid("snapshot"))?
    } else {
        pages::require(db, dataset)?;
        (
            "Текущее состояние".into(),
            db.query_row(
                "SELECT count(*) FROM examples WHERE dataset_id=?1",
                [dataset],
                |r| r.get(0),
            )?,
        )
    };
    db.execute(
        "INSERT INTO quality_runs VALUES(?1,?2,?3,?4,?5,?6,'{}')",
        params![run, dataset, snapshot, title, created, encode(&settings)?],
    )?;
    similarity::prepare(db)?;
    job.report(0, total * 2)?;
    let mut corpus = Corpus::default();
    {
        let sql = if snapshot.is_some() {
            "SELECT s.example,NULL,o.body,s.digest FROM snapshot_entries s JOIN snapshot_objects o ON o.digest=s.digest WHERE s.version=?1 ORDER BY s.pos"
        } else {
            "SELECT id,revision,NULL,NULL FROM examples WHERE dataset_id=?1 ORDER BY sequence"
        };
        let mut query = db.prepare(sql)?;
        let mut rows = query.query([snapshot.unwrap_or(dataset)])?;
        let mut insert=db.prepare("INSERT INTO quality_rows(run,example,revision,category,task,complexity,length,thinking,multi,agent,calls,pending,errors,score,weak,preview,evidence) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,0,?14,?15)")?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let rev: Option<String> = row.get(1)?;
            let example = if snapshot.is_some() {
                let text: String = row.get(2)?;
                let digest: Vec<u8> = row.get(3)?;
                if Sha256::digest(text.as_bytes())[..] != digest {
                    return Err(Invalid("snapshot"));
                }
                let e = Example::from_json(&text)?;
                if e.id != id || e.dataset_id != dataset {
                    return Err(Invalid("snapshot"));
                }
                e
            } else {
                SqliteStore::read_example(db, dataset, &id)?
            };
            let Analysis {
                category,
                task,
                complexity,
                length,
                multi,
                agent,
                thinking,
                pending,
                calls,
                evidence,
                texts,
            } = intelligence::analyze(&example, &settings, &mut corpus);
            let preview = json!({"user":excerpt(&texts.user),"answer":excerpt(&texts.answer),"thinking":excerpt(&texts.thinking)});
            let idx = insert.insert(params![
                run,
                id,
                rev,
                category,
                task,
                complexity,
                length,
                thinking,
                multi,
                agent,
                calls as i64,
                pending,
                evidence.errors as i64,
                encode(&preview)?,
                encode(&evidence)?
            ])?;
            let exact = duplicates::content(example)?;
            similarity::record(
                db,
                run,
                idx,
                &exact,
                &texts,
                settings.similarity,
                total <= 256,
            )?;
            count += 1;
            job.tick(count, total * 2)?;
        }
        if count != total {
            return Err(Invalid("snapshot"));
        }
    }
    let phrases = similarity::phrases(db)?;
    similarity::cleanup(db)?;
    db.execute("UPDATE quality_rows SET repeated=1 WHERE run=?1 AND id IN (
      SELECT a FROM quality_pairs WHERE run=?1 AND (method='exact' OR (method='normalized' AND field='answer'))
      UNION SELECT b FROM quality_pairs WHERE run=?1 AND (method='exact' OR (method='normalized' AND field='answer')))",[run])?;
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for (k, n) in [
        ("examples", total as u64),
        ("turns", corpus.turns),
        ("calls", corpus.calls),
        (
            "tools",
            corpus.bins.get("tools").map_or(0, |m| m.len() as u64),
        ),
        ("chains", corpus.tool_examples),
        ("valid", corpus.valid_chains),
        ("errors", corpus.errors),
        ("warnings", corpus.warnings),
        ("thoughts", corpus.thinking),
        ("syntheticThinking", corpus.synthetic_thinking),
        ("approved", corpus.approved),
        ("thinkingChars", corpus.thinking_chars),
        ("weak", 0),
        ("repeated", 0),
        ("pending", 0),
        ("long", 0),
        ("thinking", 0),
        ("agent", 0),
        ("multi", 0),
        ("complex", 0),
        ("exact", 0),
        ("normalized", 0),
        ("ngram", 0),
        ("template", 0),
    ] {
        counts.insert(k.into(), n);
    }
    let mut sums = [0_u64; 8];
    let mut samples = [0_u64; 8];
    {
        let mut q=db.prepare("SELECT id,evidence,repeated,thinking,multi,agent,complexity='complex',pending FROM quality_rows WHERE run=?1 ORDER BY id")?;
        let mut rows = q.query([run])?;
        let mut write = db.prepare("UPDATE quality_rows SET weak=?2,score=?3 WHERE id=?1")?;
        let mut pos = total;
        while let Some(row) = rows.next()? {
            let ev: Evidence = serde_json::from_str(&row.get::<_, String>(1)?)?;
            let scores = ev.values(row.get(2)?);
            for (n, v) in scores.iter().enumerate() {
                if let Some(value) = v {
                    sums[n] += *value as u64;
                    samples[n] += 1
                }
            }
            let score = scores[7].unwrap_or_default();
            let weak = score < settings.weak as u32 || ev.errors > 0 || scores[1] == Some(0);
            for (k, v) in [
                ("repeated", row.get(2)?),
                ("thinking", row.get(3)?),
                ("multi", row.get(4)?),
                ("agent", row.get(5)?),
                ("complex", row.get(6)?),
                ("pending", row.get(7)?),
                ("long", ev.chars > settings.long),
                ("weak", weak),
            ] {
                if v {
                    *counts.entry(k.into()).or_default() += 1;
                }
            }
            write.execute(params![row.get::<_, i64>(0)?, weak, score])?;
            pos += 1;
            job.tick(pos, total * 2)?;
        }
        let mut groups =
            db.prepare("SELECT method,count(*) FROM quality_pairs WHERE run=?1 GROUP BY method")?;
        for pair in groups.query_map([run], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)? as u64))
        })? {
            let (k, n) = pair?;
            counts.insert(k, n);
        }
    }
    let mut means = BTreeMap::new();
    for (i, key) in DIMENSIONS.iter().enumerate() {
        means.insert(
            *key,
            json!({"value":ratio(sums[i],samples[i]),"n":samples[i]}),
        );
    }
    let mut recs = Vec::new();
    for (key, reason, action, effect, source) in [
        (
            "weak",
            "Есть ошибки M4, нет ответа или итоговый балл ниже порога",
            "Сверьте задание и ответ",
            "Список примеров для ручной правки",
            "M4 + local",
        ),
        (
            "repeated",
            "Найдены совпавшие ответы или точные дубли",
            "Сравните исходные задания и варианты",
            "Отделение шаблонных ответов от оправданных повторов",
            "M3 + normalized",
        ),
        (
            "pending",
            "Синтетические Thinking ожидают проверки",
            "Сопоставьте объяснения с готовыми ответами",
            "Меньше блоков с неизвестным результатом проверки",
            "provenance",
        ),
        (
            "long",
            "Длина текста выше заданного предела",
            "Проверьте лимит контекста и границы диалога",
            "Список записей с риском обрезки",
            "Unicode",
        ),
        (
            "chains",
            "В выборке вызовов представлен один инструмент",
            "Оцените необходимость других инструментов",
            "Проверка разнообразия сценариев",
            "tools",
        ),
    ] {
        let n = counts[key];
        if n > 0 && (key != "chains" || (n >= 2 && counts["tools"] == 1)) {
            recs.push(json!({"code":key,"key":key,"count":n,"source":source,"reason":reason,"action":action,"effect":effect}));
        }
    }
    let mut targets = Vec::new();
    let mut axes = settings
        .names()
        .into_iter()
        .map(|k| format!("category:{k}"))
        .collect::<Vec<_>>();
    axes.extend(intelligence::TASKS.iter().map(|k| format!("task:{k}")));
    axes.extend(intelligence::LENGTHS.iter().map(|k| format!("length:{k}")));
    axes.extend(["complex", "multi", "agent", "thinking"].map(str::to_owned));
    for key in axes {
        let n = if let Some((axis, k)) = key.split_once(':') {
            corpus
                .bins
                .get(axis)
                .and_then(|m| m.get(k))
                .copied()
                .unwrap_or(0)
        } else {
            counts[&key]
        };
        let actual = ratio(n, total as u64).map(|f| 100. * f);
        let goal = settings.targets.get(&key);
        let delta = actual.zip(goal).map(|(a, b)| a - b);
        targets.push(json!({"key":key,"count":n,"actual":actual,"target":goal,"delta":delta}));
        if let Some(diff) = delta.filter(|d| d.abs() > 0.000001) {
            let action = if diff < 0. {
                "Рассмотрите дополнительные примеры этой группы"
            } else {
                "Проверьте повторы и долю других групп"
            };
            recs.push(json!({"code":format!("target:{key}"),"key":key,"count":n,"source":"target","reason":format!("{key} · отклонение {diff:+.2} п. п."),"action":action,"effect":"Приближение доли к выбранной цели"}));
        }
    }
    let mut omitted = BTreeMap::new();
    for (k, bins) in &mut corpus.bins {
        if bins.len() > 100 {
            let mut list = std::mem::take(bins).into_iter().collect::<Vec<_>>();
            list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            omitted.insert(k.clone(), list.len() - 100);
            bins.extend(list.into_iter().take(100));
        }
    }
    let summary = json!({"counts":counts,"means":means,"bins":corpus.bins,"omitted":omitted,"phrases":phrases,"balance":targets,"recommendations":recs,"engine":env!("CARGO_PKG_VERSION")});
    db.execute(
        "UPDATE quality_runs SET summary=?1 WHERE id=?2",
        params![encode(&summary)?, run],
    )?;
    job.check()
}
fn ratio(n: u64, d: u64) -> Option<f64> {
    if d == 0 {
        return None;
    }
    Some(n as f64 / d as f64)
}
fn excerpt(text: &str) -> String {
    let mut out: String = text.chars().take(220).collect();
    if out.len() != text.len() {
        out.push('…')
    }
    out
}

use super::*;
use plan::Plan;
use std::{
    fs::{File, OpenOptions},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{task::JoinSet, time::sleep};

// A process crash releases the OS lock. Only the next holder can declare an
// unfinished run interrupted. Never leave a SQLite write transaction over HTTP.
pub(in crate::database::store) fn lease(db: &Connection) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(Path::new(db.path().ok_or(Invalid("failed"))?).with_extension("generation.lock"))?;
    file.try_lock().map_err(|_| Invalid("busy"))?;
    db.execute(
        "UPDATE ai_runs SET status='interrupted',finished=?1 WHERE status='running'",
        [Timestamp::now().as_str()],
    )?;
    db.execute(
        "UPDATE quality_reviews SET status='interrupted' WHERE status='running'",
        [],
    )?;
    Ok(file)
}
pub(in crate::database::store) async fn cancelled(job: &Job) {
    while job.check().is_ok() {
        sleep(Duration::from_millis(25)).await
    }
}

struct Work {
    id: i64,
    example: String,
    rev: String,
    attempts: u32,
    started: Option<Instant>,
    ready: Instant,
}
impl Work {
    fn finish(&self, db: &Connection, out: std::result::Result<Output, &str>) -> Result<()> {
        let (state, result, error) = match out {
            Ok(v) => ("pending", Some(encode(&v)?), None),
            Err(code) => ("failed", None, Some(code)),
        };
        let duration = self
            .started
            .map(|s| s.elapsed().as_millis() as i64)
            .unwrap_or(0);
        if db.execute(
            "UPDATE ai_items SET state=?2,result=?3,error=?4,duration_ms=?5,generated_at=?6
                  WHERE id=?1 AND state='queued'",
            params![
                self.id,
                state,
                result,
                error,
                duration,
                Timestamp::now().as_str()
            ],
        )? != 1
        {
            return Err(Conflict);
        }
        Ok(())
    }
}
fn batch(db: &Connection, run: &str, size: u32) -> Result<Vec<Work>> {
    let mut q=db.prepare_cached("SELECT id,example,revision FROM ai_items WHERE run=?1 AND state='queued' ORDER BY id LIMIT ?2")?;
    Ok(q.query_map(params![run, size], |r| {
        Ok(Work {
            id: r.get(0)?,
            example: r.get(1)?,
            rev: r.get(2)?,
            attempts: 0,
            started: None,
            ready: Instant::now(),
        })
    })?
    .collect::<rusqlite::Result<_>>()?)
}

pub(super) async fn run(
    db: &mut SqliteStore,
    plan: Plan,
    client: Transport,
    job: &Job,
) -> Result<Value> {
    let run = uid();
    if client.unsafe_text(&encode(&plan.config)?) {
        return Err(Invalid("secret"));
    }
    plan.enqueue(db, &run, job)?;
    let result = tokio::select! {
        biased;
        _=cancelled(job)=>Ok("cancelled"),
        result=dispatch(db,&plan,Arc::new(client),job,&run)=>result,
    };
    let status = match result {
        Ok(s) => s,
        Err(StoreError::Cancelled) => "cancelled",
        Err(_) => "interrupted",
    };
    db.db.execute(
        "UPDATE ai_runs SET status=?2,finished=?3 WHERE id=?1",
        params![run, status, Timestamp::now().as_str()],
    )?;
    if status == "interrupted" {
        result?;
    }
    review::summary(&db.db, &run)
}

async fn dispatch(
    store: &mut SqliteStore,
    plan: &Plan,
    client: Arc<Transport>,
    job: &Job,
    run: &str,
) -> Result<&'static str> {
    let db = &store.db;
    let limits = &plan.config.limits;
    let mut cap = limits.cap()?;
    let mut remaining = limits.budget_micros;
    let interval = if limits.rpm == 0 {
        Duration::ZERO
    } else {
        Duration::from_nanos(60_000_000_000_u64.div_ceil(limits.rpm as u64))
    };
    let mut next = Instant::now();
    let (mut done, mut attempts, mut failed) = (0, 0, false);
    let total = plan.total as i64;
    job.report(0, total)?;
    while done < total {
        let mut queue = batch(db, run, limits.batch)?;
        if queue.is_empty() {
            return Err(Conflict);
        }
        let mut active = JoinSet::new();
        while !queue.is_empty() || !active.is_empty() {
            job.check()?;
            let available = active.len() < limits.parallel && attempts < cap;
            let earliest = queue
                .iter()
                .enumerate()
                .min_by_key(|(_, w)| w.ready)
                .filter(|_| available)
                .map(|(i, w)| (i, next.max(w.ready)));
            if let Some((index, at)) = earliest
                && at <= Instant::now()
            {
                let mut w = queue.remove(index);
                let request = plan
                    .request(store, &w.example, &w.rev)
                    .and_then(|(input, body)| {
                        let input = encode(&input)?;
                        if client.unsafe_text(&input) || client.unsafe_text(&encode(&body)?) {
                            return Err(Invalid("secret"));
                        }
                        Ok((input, body))
                    });
                let (input, body) = match request {
                    Ok(v) => v,
                    Err(e) => {
                        let code = match e {
                            Invalid(s) => s,
                            Conflict => "conflict",
                            StoreError::Core(_) => "invalid",
                            _ => return Err(e),
                        };
                        w.finish(db, Err(code))?;
                        done += 1;
                        failed = true;
                        job.report(done, total)?;
                        if limits.stop_on_error {
                            return Ok("stopped");
                        }
                        continue;
                    }
                };
                job.check()?;
                // Persist the reservation and the request manifest together before I/O.
                // A cancellation or crash need not leave a response to audit an attempt.
                let tx = db.unchecked_transaction()?;
                if tx.execute(
                    "UPDATE ai_items SET attempts=attempts+1,input=?2 WHERE id=?1 AND state='queued'",
                    params![w.id, input],
                )? != 1
                {
                    return Err(Conflict);
                }
                tx.execute("UPDATE ai_runs SET attempts=attempts+1 WHERE id=?1", [run])?;
                tx.commit()?;
                attempts += 1;
                remaining = remaining.saturating_sub(limits.per_request_micros);
                w.attempts += 1;
                w.started.get_or_insert_with(Instant::now);
                next = Instant::now() + interval;
                let http = client.clone();
                active.spawn(async move {
                    let result = http.generate(body).await;
                    (w, result)
                });
                // Start I/O before preparing another item on the single-thread runtime.
                tokio::task::yield_now().await;
                continue;
            }
            if earliest.is_none() && active.is_empty() {
                return Ok("budget");
            }
            let delay = earliest
                .map(|(_, at)| at.saturating_duration_since(Instant::now()))
                .unwrap_or(Duration::MAX);
            let joined = tokio::select! {
                _ = sleep(delay), if earliest.is_some() => continue,
                result = active.join_next(), if !active.is_empty() => result,
            };
            let (mut w, result) = joined
                .ok_or(Invalid("failed"))?
                .map_err(|_| Invalid("failed"))?;
            let error = result.is_err();
            match result {
                Err(e)
                    if e.retry
                        && e.wait <= 600
                        && w.attempts <= limits.retries
                        && attempts < cap =>
                {
                    let backoff = Duration::from_millis(250 << (w.attempts - 1));
                    w.ready = Instant::now() + backoff.max(Duration::from_secs(e.wait));
                    if e.code == "rateLimit" {
                        next = next.max(w.ready)
                    }
                    queue.push(w);
                    continue;
                }
                Err(e) => w.finish(db, Err(e.code))?,
                Ok(out) => {
                    if let Some(cost) = out.usd
                        && limits.per_request_micros != 0
                    {
                        // Never refund reservations for failed or timed-out attempts.
                        let billed = (cost * 1_000_000.0).ceil() as u64;
                        remaining = remaining
                            .saturating_sub(billed.saturating_sub(limits.per_request_micros));
                        let affordable = attempts as u64 + remaining / limits.per_request_micros;
                        cap = affordable.min(cap as u64) as u32;
                    }
                    w.finish(db, Ok(out))?
                }
            }
            done += 1;
            failed |= error;
            job.report(done, total)?;
            if error && limits.stop_on_error {
                return Ok("stopped");
            }
        }
        if attempts >= cap && done < total {
            return Ok("budget");
        }
    }
    Ok(if failed { "partial" } else { "completed" })
}

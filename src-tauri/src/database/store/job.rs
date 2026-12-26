use super::{Result, SqliteStore, StoreError};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    pub done: i64,
    pub total: i64,
}

#[derive(Default, Clone)]
pub struct Job {
    stop: Arc<AtomicBool>,
    report: Option<Arc<dyn Fn(Progress) + Send + Sync>>,
}

impl Job {
    pub fn new(report: impl Fn(Progress) + Send + Sync + 'static) -> Self {
        Self::default().with_report(report)
    }
    pub fn with_report(&self, report: impl Fn(Progress) + Send + Sync + 'static) -> Self {
        Self {
            stop: self.stop.clone(),
            report: Some(Arc::new(report)),
        }
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            Err(StoreError::Cancelled)
        } else {
            Ok(())
        }
    }
    pub fn tick(&self, done: i64, total: i64) -> Result<()> {
        if done % 256 == 0 || done == total || done == 1 {
            return self.report(done, total);
        }
        self.check()
    }
    pub fn report(&self, done: i64, total: i64) -> Result<()> {
        if let Some(f) = &self.report {
            f(Progress { done, total })
        }
        self.check()
    }
}
impl SqliteStore {
    /// Also interrupt a long SQL statement between per-record checkpoints.
    pub fn interruptible<T>(
        &mut self,
        job: &Job,
        run: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        job.check()?;
        let stop = job.stop.clone();
        self.db
            .progress_handler(5000, Some(move || stop.load(Ordering::Relaxed)))?;
        let result = run(self);
        self.db.progress_handler(0, None::<fn() -> bool>)?;
        if result.is_err() {
            job.check()?;
        }
        result
    }
}

//! The two native hosts reserve the request identifier before scheduling the
//! worker. Cancellation must also reach queued work, independent of backend.
use crate::{Failure, Result, SearchControl, SearchProgress};
use serde_json::{json, Value};
use std::{
    collections::{hash_map::Entry, HashMap},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

#[derive(Default)]
pub struct Registry(Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>);

pub struct Job {
    id: String,
    jobs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    stop: Arc<AtomicBool>,
}

pub fn ipc(field: &str, reason: impl ToString) -> Failure {
    Failure::new("ipc", field, reason.to_string())
}

impl Registry {
    pub fn begin(&self, id: String) -> Result<Job> {
        let mut jobs = self.0.lock().map_err(|e| ipc("registry", e))?;
        let Entry::Vacant(slot) = jobs.entry(id.clone()) else {
            return Err(ipc("id", format!("job {id} is already active")));
        };
        let stop = Arc::new(AtomicBool::new(false));
        slot.insert(stop.clone());
        Ok(Job {
            id,
            jobs: self.0.clone(),
            stop,
        })
    }

    pub fn cancel(&self, id: &str) -> Result<Value> {
        let jobs = self.0.lock().map_err(|e| ipc("registry", e))?;
        let token = jobs.get(id);
        if let Some(stop) = token {
            stop.store(true, Ordering::Release);
        }
        Ok(json!({"id":id,"found":token.is_some()}))
    }
}

impl Job {
    pub fn run(
        self,
        notify: impl Fn(Value) -> Result<()> + Sync,
        execute: impl FnOnce(&SearchControl<'_>) -> Result<Value>,
    ) -> Result<Value> {
        let failed = Mutex::new(None);
        let report = |p: SearchProgress| {
            if let Err(e) = notify(json!({"id":self.id,"progress":p})) {
                self.stop.store(true, Ordering::Release);
                failed.lock().expect("progress failure").get_or_insert(e);
            }
        };
        let result = execute(&SearchControl {
            cancelled: &self.stop,
            progress: &report,
        })?;
        if let Some(reason) = failed.into_inner().map_err(|e| ipc("progress", e))? {
            return Err(reason);
        }
        Ok(result)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.jobs
            .lock()
            .expect("native job registry")
            .remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reservation_cancels_before_dispatch_and_expires_after_return() {
        let registry = Registry::default();
        let job = registry.begin("x".into()).unwrap();
        assert_eq!(registry.begin("x".into()).err().unwrap().field, "id");
        assert_eq!(registry.cancel("x").unwrap()["found"], true);
        let err = job
            .run(
                |_| Ok(()),
                |ctrl| {
                    assert!(ctrl.cancelled.load(Ordering::Acquire));
                    Err(ipc("example", "task failed"))
                },
            )
            .unwrap_err();
        assert_eq!(err.field, "example");
        assert_eq!(registry.cancel("x").unwrap()["found"], false);
        let job = registry.begin("x".into()).unwrap();
        let err = job
            .run(
                |event| {
                    assert_eq!(event["id"], "x");
                    Err(ipc("progress", "closed"))
                },
                |ctrl| {
                    assert!(!ctrl.cancelled.load(Ordering::Acquire));
                    (ctrl.progress)(SearchProgress::default());
                    assert!(ctrl.cancelled.load(Ordering::Acquire));
                    Ok(Value::Null)
                },
            )
            .unwrap_err();
        assert_eq!(err.field, "progress");
    }
}

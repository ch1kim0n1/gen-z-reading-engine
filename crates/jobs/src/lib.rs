use std::path::{Path, PathBuf};

use gzre_domain::{JobId, utc_now_iso};
use gzre_storage::{Storage, StorageError, StorageKey, redact_sensitive};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub type JobResult<T> = Result<T, JobError>;

#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid job input: {0}")]
    InvalidInput(String),
    #[error("job not found: {0}")]
    NotFound(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: JobId,
    pub kind: String,
    pub state: String,
    pub control: String,
    pub payload_json: String,
    pub checkpoint_json: Option<String>,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub priority: i64,
    pub attempts: i64,
    pub max_attempts: i64,
    pub created_at: String,
    pub updated_at: String,
}

impl Job {
    pub fn is_terminal(&self) -> bool {
        matches!(self.state.as_str(), "succeeded" | "failed" | "cancelled")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobEvent {
    pub id: i64,
    pub job_id: JobId,
    pub level: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JobOutcome {
    Success(serde_json::Value),
    Retry { message: String },
    Failed { message: String },
    Cancelled,
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterruptedJobDisposition {
    Requeue,
    Fail { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobControlState {
    None,
    CancelRequested,
    PauseRequested,
}

pub struct JobExecutionContext<'a> {
    storage: &'a mut Storage,
    job_id: JobId,
}

impl<'a> JobExecutionContext<'a> {
    fn new(storage: &'a mut Storage, job_id: JobId) -> Self {
        Self { storage, job_id }
    }

    pub fn checkpoint(&mut self, checkpoint: &serde_json::Value) -> JobResult<JobControlState> {
        self.storage.raw_connection().execute(
            "UPDATE jobs SET checkpoint_json=?1, updated_at=?2 WHERE id=?3",
            params![
                serde_json::to_string(checkpoint)?,
                utc_now_iso(),
                self.job_id.as_str()
            ],
        )?;
        self.control_state()
    }

    pub fn control_state(&self) -> JobResult<JobControlState> {
        let control: String = self.storage.raw_connection().query_row(
            "SELECT control FROM jobs WHERE id=?1",
            params![self.job_id.as_str()],
            |row| row.get(0),
        )?;
        Ok(if control == "cancel_requested" {
            JobControlState::CancelRequested
        } else if control == "pause_requested" {
            JobControlState::PauseRequested
        } else {
            JobControlState::None
        })
    }

    pub fn event(&mut self, level: &str, message: &str) -> JobResult<()> {
        self.storage.raw_connection().execute(
            "INSERT INTO job_events(job_id,level,message,created_at) VALUES (?1,?2,?3,?4)",
            params![
                self.job_id.as_str(),
                level,
                redact_sensitive(message),
                utc_now_iso()
            ],
        )?;
        Ok(())
    }
}

pub struct JobScheduler {
    storage: Storage,
    path: PathBuf,
}

impl JobScheduler {
    pub fn open(path: impl AsRef<Path>, key: &StorageKey) -> JobResult<Self> {
        let path = path.as_ref().to_path_buf();
        let storage = Storage::open(&path, key)?;
        Ok(Self { storage, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn storage_mut(&mut self) -> &mut Storage {
        &mut self.storage
    }

    pub fn enqueue(
        &mut self,
        kind: &str,
        payload: &impl Serialize,
        priority: i64,
        max_attempts: i64,
    ) -> JobResult<JobId> {
        validate_kind(kind)?;
        if !(1..=10).contains(&max_attempts) {
            return Err(JobError::InvalidInput(
                "max_attempts must be between 1 and 10".to_string(),
            ));
        }
        let id = JobId::new();
        let now = utc_now_iso();
        self.storage.raw_connection().execute(
            "INSERT INTO jobs(id,kind,state,control,payload_json,priority,attempts,max_attempts,created_at,updated_at)
             VALUES (?1,?2,'queued','none',?3,?4,0,?5,?6,?7)",
            params![
                id.as_str(),
                kind,
                serde_json::to_string(payload)?,
                priority,
                max_attempts,
                now,
                now
            ],
        )?;
        self.event(&id, "info", "job enqueued")?;
        Ok(id)
    }

    pub fn job(&self, id: &JobId) -> JobResult<Option<Job>> {
        self.storage
            .raw_connection()
            .query_row(
                "SELECT id,kind,state,control,payload_json,checkpoint_json,result_json,error,priority,attempts,max_attempts,created_at,updated_at FROM jobs WHERE id=?1",
                params![id.as_str()],
                row_to_job,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_jobs(&self, limit: usize) -> JobResult<Vec<Job>> {
        let mut stmt = self.storage.raw_connection().prepare(
            "SELECT id,kind,state,control,payload_json,checkpoint_json,result_json,error,priority,attempts,max_attempts,created_at,updated_at
             FROM jobs ORDER BY julianday(created_at) DESC, rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], row_to_job)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn events(&self, id: &JobId, limit: usize) -> JobResult<Vec<JobEvent>> {
        let mut stmt = self.storage.raw_connection().prepare(
            "SELECT id,job_id,level,message,created_at FROM job_events WHERE job_id=?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![id.as_str(), limit as i64], |row| {
            Ok(JobEvent {
                id: row.get(0)?,
                job_id: JobId::parse(row.get::<_, String>(1)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                level: row.get(2)?,
                message: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn request_cancel(&mut self, id: &JobId) -> JobResult<()> {
        let Some(job) = self.job(id)? else {
            return Err(JobError::NotFound(id.to_string()));
        };
        if job.is_terminal() {
            return Ok(());
        }
        if job.state == "queued" || job.state == "paused" {
            self.storage.raw_connection().execute(
                "UPDATE jobs SET state='cancelled', control='none', updated_at=?1 WHERE id=?2 AND state IN ('queued','paused')",
                params![utc_now_iso(), id.as_str()],
            )?;
            self.event(
                id,
                "info",
                "non-running job cancelled before further execution",
            )?;
        } else {
            self.storage.raw_connection().execute(
                "UPDATE jobs SET control='cancel_requested', updated_at=?1 WHERE id=?2 AND state='running'",
                params![utc_now_iso(), id.as_str()],
            )?;
            self.event(id, "info", "cancellation requested")?;
        }
        Ok(())
    }

    pub fn request_pause(&mut self, id: &JobId) -> JobResult<()> {
        let Some(job) = self.job(id)? else {
            return Err(JobError::NotFound(id.to_string()));
        };
        if job.is_terminal() || job.state == "paused" {
            return Ok(());
        }
        if job.state == "queued" {
            let changed = self.storage.raw_connection().execute(
                "UPDATE jobs SET state='paused', control='none', updated_at=?1 WHERE id=?2 AND state='queued'",
                params![utc_now_iso(), id.as_str()],
            )?;
            if changed > 0 {
                self.event(id, "info", "queued job paused before start")?;
                return Ok(());
            }
        }
        let current = self.job(id)?.unwrap_or(job);
        if current.state == "running" {
            let changed = self.storage.raw_connection().execute(
                "UPDATE jobs SET control='pause_requested', updated_at=?1 WHERE id=?2 AND state='running' AND control='none'",
                params![utc_now_iso(), id.as_str()],
            )?;
            if changed > 0 {
                self.event(id, "info", "pause requested")?;
            }
        }
        Ok(())
    }

    pub fn resume(&mut self, id: &JobId) -> JobResult<()> {
        let Some(job) = self.job(id)? else {
            return Err(JobError::NotFound(id.to_string()));
        };
        if job.state != "paused" {
            return Ok(());
        }
        self.storage.raw_connection().execute(
            "UPDATE jobs SET state='queued', control='none', updated_at=?1 WHERE id=?2 AND state='paused'",
            params![utc_now_iso(), id.as_str()],
        )?;
        self.event(
            id,
            "info",
            "paused job resumed and requeued from durable checkpoint",
        )?;
        Ok(())
    }

    pub fn recover_interrupted(&mut self) -> JobResult<usize> {
        self.recover_interrupted_with(|_job| InterruptedJobDisposition::Requeue)
    }

    pub fn recover_interrupted_with(
        &mut self,
        mut disposition: impl FnMut(&Job) -> InterruptedJobDisposition,
    ) -> JobResult<usize> {
        let running: Vec<Job> = {
            let mut stmt = self.storage.raw_connection().prepare(
                "SELECT id,kind,state,control,payload_json,checkpoint_json,result_json,error,priority,attempts,max_attempts,created_at,updated_at FROM jobs WHERE state='running'",
            )?;
            let rows = stmt.query_map([], row_to_job)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let count = running.len();
        for job in running {
            match disposition(&job) {
                InterruptedJobDisposition::Requeue if job.control == "pause_requested" => {
                    self.storage.raw_connection().execute(
                        "UPDATE jobs SET state='paused', control='none', updated_at=?1 WHERE id=?2 AND state='running'",
                        params![utc_now_iso(), job.id.as_str()],
                    )?;
                    self.event(
                        &job.id,
                        "warning",
                        "interrupted pause-requested job paused at durable checkpoint",
                    )?;
                }
                InterruptedJobDisposition::Requeue => {
                    self.storage.raw_connection().execute(
                        "UPDATE jobs SET state='queued', control='none', updated_at=?1 WHERE id=?2 AND state='running'",
                        params![utc_now_iso(), job.id.as_str()],
                    )?;
                    self.event(
                        &job.id,
                        "warning",
                        "interrupted running job requeued from durable checkpoint",
                    )?;
                }
                InterruptedJobDisposition::Fail { reason } => {
                    let reason = redact_sensitive(&reason);
                    self.storage.raw_connection().execute(
                        "UPDATE jobs SET state='failed', control='none', error=?1, updated_at=?2 WHERE id=?3 AND state='running'",
                        params![reason, utc_now_iso(), job.id.as_str()],
                    )?;
                    self.event(
                        &job.id,
                        "error",
                        "interrupted job failed instead of requeued because side effects are not safely idempotent",
                    )?;
                }
            }
        }
        Ok(count)
    }

    pub fn run_next(
        &mut self,
        handler: &mut dyn FnMut(&Job, &mut JobExecutionContext<'_>) -> JobOutcome,
    ) -> JobResult<Option<JobId>> {
        let Some(job) = self.claim_next()? else {
            return Ok(None);
        };
        self.event(&job.id, "info", "job started")?;
        let outcome = {
            let mut context = JobExecutionContext::new(&mut self.storage, job.id.clone());
            handler(&job, &mut context)
        };
        let id = job.id.clone();
        self.finish(job, outcome)?;
        Ok(Some(id))
    }

    fn claim_next(&mut self) -> JobResult<Option<Job>> {
        let claimed: Option<String> = self
            .storage
            .raw_connection()
            .query_row(
                "UPDATE jobs
                 SET state='running', attempts=attempts+1, error=NULL, updated_at=?1
                 WHERE id=(SELECT id FROM jobs WHERE state='queued' ORDER BY priority DESC, julianday(created_at) ASC, rowid ASC LIMIT 1)
                   AND state='queued'
                 RETURNING id",
                params![utc_now_iso()],
                |row| row.get(0),
            )
            .optional()?;
        let Some(id) = claimed else {
            return Ok(None);
        };
        let id = JobId::parse(id)
            .map_err(|_| JobError::InvalidInput("stored job id invalid".to_string()))?;
        self.job(&id)
    }

    fn finish(&mut self, job: Job, outcome: JobOutcome) -> JobResult<()> {
        let current_control: String = self.storage.raw_connection().query_row(
            "SELECT control FROM jobs WHERE id=?1",
            params![job.id.as_str()],
            |row| row.get(0),
        )?;
        let cancel_requested = current_control == "cancel_requested";
        let pause_requested = current_control == "pause_requested";
        let (state, result_json, error, level, message) =
            if cancel_requested || matches!(outcome, JobOutcome::Cancelled) {
                (
                    "cancelled".to_string(),
                    None,
                    None,
                    "warning",
                    "job cancelled; resources released before final commit".to_string(),
                )
            } else if pause_requested || matches!(outcome, JobOutcome::Paused) {
                (
                    "paused".to_string(),
                    None,
                    None,
                    "info",
                    "job paused at durable checkpoint".to_string(),
                )
            } else {
                match outcome {
                    JobOutcome::Success(result) => (
                        "succeeded".to_string(),
                        Some(serde_json::to_string(&result)?),
                        None,
                        "info",
                        "job succeeded".to_string(),
                    ),
                    JobOutcome::Retry { message } if job.attempts < job.max_attempts => (
                        "queued".to_string(),
                        None,
                        Some(redact_sensitive(&message)),
                        "warning",
                        format!(
                            "job failed retryably; requeued attempt {}/{}: {}",
                            job.attempts,
                            job.max_attempts,
                            redacted_short(&message)
                        ),
                    ),
                    JobOutcome::Retry { message } => (
                        "failed".to_string(),
                        None,
                        Some(redact_sensitive(&message)),
                        "error",
                        format!("job exhausted retry attempts: {}", redacted_short(&message)),
                    ),
                    JobOutcome::Failed { message } => (
                        "failed".to_string(),
                        None,
                        Some(redact_sensitive(&message)),
                        "error",
                        format!("job failed permanently: {}", redacted_short(&message)),
                    ),
                    JobOutcome::Cancelled | JobOutcome::Paused => unreachable!(),
                }
            };
        self.storage.raw_connection().execute(
            "UPDATE jobs SET state=?1, control='none', result_json=?2, error=?3, updated_at=?4 WHERE id=?5",
            params![state, result_json, error, utc_now_iso(), job.id.as_str()],
        )?;
        self.event(&job.id, level, &message)?;
        Ok(())
    }

    fn event(&mut self, id: &JobId, level: &str, message: &str) -> JobResult<()> {
        self.storage.raw_connection().execute(
            "INSERT INTO job_events(job_id,level,message,created_at) VALUES (?1,?2,?3,?4)",
            params![id.as_str(), level, redact_sensitive(message), utc_now_iso()],
        )?;
        Ok(())
    }

    pub fn diagnostics_report(&self) -> JobResult<serde_json::Value> {
        let mut stmt = self
            .storage
            .raw_connection()
            .prepare("SELECT state,count(*) FROM jobs GROUP BY state ORDER BY state")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut states = serde_json::Map::new();
        for row in rows {
            let (state, count) = row?;
            states.insert(state, serde_json::json!(count));
        }
        Ok(serde_json::json!({
            "schema_version": 1,
            "job_states": states,
            "note": "job payloads are intentionally omitted from diagnostics; messages are redacted before storage"
        }))
    }
}

fn redacted_short(message: &str) -> String {
    redact_sensitive(message).chars().take(300).collect()
}

fn validate_kind(kind: &str) -> JobResult<()> {
    if !(3..=80).contains(&kind.len())
        || !kind
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(JobError::InvalidInput(
            "job kind must be 3-80 lowercase ASCII alphanumeric characters, hyphens or underscores"
                .to_string(),
        ));
    }
    Ok(())
}

fn row_to_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: JobId::parse(row.get::<_, String>(0)?).map_err(|_| rusqlite::Error::InvalidQuery)?,
        kind: row.get(1)?,
        state: row.get(2)?,
        control: row.get(3)?,
        payload_json: row.get(4)?,
        checkpoint_json: row.get(5)?,
        result_json: row.get(6)?,
        error: row.get(7)?,
        priority: row.get(8)?,
        attempts: row.get(9)?,
        max_attempts: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gzre_storage::{MemorySecretStore, SecretStore, StorageKey};
    use serde_json::json;
    use tempfile::TempDir;

    fn fixture(temp: &TempDir) -> (JobScheduler, StorageKey) {
        let secrets = MemorySecretStore::new();
        let key = secrets.create_database_key().expect("key");
        let scheduler = JobScheduler::open(temp.path().join("jobs.sqlite"), &key).expect("open");
        (scheduler, key)
    }

    #[test]
    fn higher_priority_job_is_claimed_first() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let low = scheduler
            .enqueue("background-test", &json!({"n":1}), 0, 3)
            .expect("low");
        let high = scheduler
            .enqueue("interactive-test", &json!({"n":2}), 100, 3)
            .expect("high");
        let mut order = Vec::new();
        for _ in 0..2 {
            scheduler
                .run_next(&mut |job, _ctx| {
                    order.push(job.id.clone());
                    JobOutcome::Success(json!({"ok":true}))
                })
                .expect("run");
        }
        assert_eq!(order, vec![high, low]);
    }

    #[test]
    fn retry_requeues_and_event_is_redacted() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let id = scheduler
            .enqueue("retry-test", &json!({}), 0, 2)
            .expect("enqueue");
        let mut calls = 0;
        for _ in 0..2 {
            scheduler
                .run_next(&mut |_job, _ctx| {
                    calls += 1;
                    if calls == 1 {
                        JobOutcome::Retry {
                            message: "temporary failure token=secret-value".to_string(),
                        }
                    } else {
                        JobOutcome::Success(json!({"ok":true}))
                    }
                })
                .expect("run");
        }
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "succeeded");
        assert_eq!(job.attempts, 2);
        let events = scheduler.events(&id, 20).expect("events");
        assert!(
            events
                .iter()
                .any(|event| event.message.contains("token=[redacted]"))
        );
        assert!(
            !events
                .iter()
                .any(|event| event.message.contains("secret-value"))
        );
    }

    #[test]
    fn interrupted_running_job_recovers_without_second_id() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, key) = fixture(&temp);
        let id = scheduler
            .enqueue("recovery-test", &json!({}), 0, 3)
            .expect("enqueue");
        let claimed = scheduler.claim_next().expect("claim").expect("some");
        assert_eq!(claimed.id, id);
        drop(scheduler);

        let mut recovered =
            JobScheduler::open(temp.path().join("jobs.sqlite"), &key).expect("open");
        assert_eq!(recovered.recover_interrupted().expect("recover"), 1);
        recovered
            .run_next(&mut |_job, ctx| {
                ctx.checkpoint(&json!({"step":"resumed"}))
                    .expect("checkpoint");
                JobOutcome::Success(json!({"committed":true}))
            })
            .expect("run");
        let job = recovered.job(&id).expect("job").expect("exists");
        assert_eq!(job.id, id);
        assert_eq!(job.state, "succeeded");
        assert_eq!(job.attempts, 2);
        assert!(job.result_json.expect("result").contains("committed"));
    }

    #[test]
    fn queued_job_pauses_and_resumes_with_same_id() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let id = scheduler
            .enqueue("pause-test", &json!({}), 0, 3)
            .expect("enqueue");
        scheduler.request_pause(&id).expect("pause");
        assert_eq!(
            scheduler.job(&id).expect("job").expect("exists").state,
            "paused"
        );
        let mut ran = false;
        assert!(
            scheduler
                .run_next(&mut |_job, _ctx| {
                    ran = true;
                    JobOutcome::Success(json!({}))
                })
                .expect("run")
                .is_none()
        );
        assert!(!ran);
        scheduler.resume(&id).expect("resume");
        scheduler
            .run_next(&mut |job, _ctx| {
                assert_eq!(job.id, id);
                ran = true;
                JobOutcome::Success(json!({"resumed":true}))
            })
            .expect("run after resume");
        assert!(ran);
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "succeeded");
        assert!(job.result_json.expect("result").contains("resumed"));
    }

    #[test]
    fn running_job_observes_pause_at_checkpoint_and_resumes() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, key) = fixture(&temp);
        let id = scheduler
            .enqueue("running-pause-test", &json!({}), 0, 3)
            .expect("enqueue");
        let path = temp.path().join("jobs.sqlite");
        scheduler
            .run_next(&mut |job, ctx| {
                let mut controller = JobScheduler::open(&path, &key).expect("controller");
                controller.request_pause(&job.id).expect("pause");
                assert_eq!(
                    ctx.checkpoint(&json!({"step":1})).expect("checkpoint"),
                    JobControlState::PauseRequested
                );
                JobOutcome::Paused
            })
            .expect("run");
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "paused");
        assert_eq!(job.control, "none");
        assert!(job.result_json.is_none());
        scheduler.resume(&id).expect("resume");
        scheduler
            .run_next(&mut |_job, _ctx| JobOutcome::Success(json!({"committed":true})))
            .expect("run after resume");
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "succeeded");
        assert_eq!(job.attempts, 2);
        assert!(job.result_json.expect("result").contains("committed"));
    }

    #[test]
    fn interrupted_pause_requested_job_recovers_paused_then_resumes() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, key) = fixture(&temp);
        let id = scheduler
            .enqueue("interrupted-pause-test", &json!({}), 0, 3)
            .expect("enqueue");
        assert!(scheduler.claim_next().expect("claim").is_some());
        scheduler.request_pause(&id).expect("pause request");
        drop(scheduler);

        let mut recovered =
            JobScheduler::open(temp.path().join("jobs.sqlite"), &key).expect("open");
        assert_eq!(recovered.recover_interrupted().expect("recover"), 1);
        let job = recovered.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "paused");
        assert_eq!(job.control, "none");
        assert!(
            recovered
                .run_next(&mut |_job, _ctx| JobOutcome::Success(json!({})))
                .expect("no run while paused")
                .is_none()
        );
        recovered.resume(&id).expect("resume");
        recovered
            .run_next(&mut |_job, _ctx| JobOutcome::Success(json!({"committed":true})))
            .expect("run after resume");
        let job = recovered.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "succeeded");
        assert_eq!(job.attempts, 2);
        assert!(job.result_json.expect("result").contains("committed"));
    }

    #[test]
    fn paused_job_can_cancel_without_running() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let id = scheduler
            .enqueue("paused-cancel-test", &json!({}), 0, 3)
            .expect("enqueue");
        scheduler.request_pause(&id).expect("pause");
        scheduler.request_cancel(&id).expect("cancel");
        let mut ran = false;
        assert!(
            scheduler
                .run_next(&mut |_job, _ctx| {
                    ran = true;
                    JobOutcome::Success(json!({}))
                })
                .expect("run")
                .is_none()
        );
        assert!(!ran);
        assert_eq!(
            scheduler.job(&id).expect("job").expect("exists").state,
            "cancelled"
        );
    }

    #[test]
    fn queued_job_cancels_before_handler_runs() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let id = scheduler
            .enqueue("cancel-test", &json!({}), 0, 3)
            .expect("enqueue");
        scheduler.request_cancel(&id).expect("cancel");
        let mut ran = false;
        let outcome = scheduler
            .run_next(&mut |_job, _ctx| {
                ran = true;
                JobOutcome::Success(json!({}))
            })
            .expect("run");
        assert!(outcome.is_none());
        assert!(!ran);
        assert_eq!(
            scheduler.job(&id).expect("job").expect("exists").state,
            "cancelled"
        );
    }

    #[test]
    fn interrupted_non_idempotent_job_can_fail_instead_of_requeue() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, key) = fixture(&temp);
        let id = scheduler
            .enqueue("inference-request", &json!({}), 100, 1)
            .expect("enqueue");
        assert!(scheduler.claim_next().expect("claim").is_some());
        drop(scheduler);
        let mut recovered =
            JobScheduler::open(temp.path().join("jobs.sqlite"), &key).expect("open");
        assert_eq!(
            recovered
                .recover_interrupted_with(|job| {
                    if job.kind == "inference-request" {
                        InterruptedJobDisposition::Fail {
                            reason: "provider side effect uncertain".to_string(),
                        }
                    } else {
                        InterruptedJobDisposition::Requeue
                    }
                })
                .expect("recover"),
            1
        );
        let job = recovered.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "failed");
        assert!(job.error.expect("error").contains("provider side effect"));
    }

    #[test]
    fn running_job_observes_cancel_at_checkpoint() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, key) = fixture(&temp);
        let id = scheduler
            .enqueue("running-cancel-test", &json!({}), 0, 3)
            .expect("enqueue");
        let path = temp.path().join("jobs.sqlite");
        scheduler
            .run_next(&mut |job, ctx| {
                let mut controller = JobScheduler::open(&path, &key).expect("controller");
                controller.request_cancel(&job.id).expect("cancel");
                assert_eq!(
                    ctx.checkpoint(&json!({"step":1})).expect("checkpoint"),
                    JobControlState::CancelRequested
                );
                JobOutcome::Cancelled
            })
            .expect("run");
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "cancelled");
        assert!(job.result_json.is_none());
    }

    #[test]
    fn retry_exhaustion_marks_failed() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        let id = scheduler
            .enqueue("failure-test", &json!({}), 0, 1)
            .expect("enqueue");
        scheduler
            .run_next(&mut |_job, _ctx| JobOutcome::Retry {
                message: "resource unavailable".to_string(),
            })
            .expect("run");
        let job = scheduler.job(&id).expect("job").expect("exists");
        assert_eq!(job.state, "failed");
        assert!(job.error.expect("error").contains("resource unavailable"));
    }

    #[test]
    fn invalid_kind_is_rejected() {
        let temp = TempDir::new().expect("temp");
        let (mut scheduler, _) = fixture(&temp);
        assert!(
            scheduler
                .enqueue("bad kind with spaces", &json!({}), 0, 1)
                .is_err()
        );
    }
}

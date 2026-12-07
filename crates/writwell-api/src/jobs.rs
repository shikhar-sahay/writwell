use crate::{
    Error,
    auth::{Secret, secret},
    lock,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::Semaphore;
use writwell_contract::{CompiledContract, compile};
use writwell_evidence::{Bundle, Checkpoint, TrustedKey, decode, verify};
use writwell_verification::{
    model::{Bounds, Model},
    replay::{Mode, analyze},
    search::{check, reproduce},
};

const RETENTION: Duration = Duration::from_secs(600);
const CAPACITY: usize = 6;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Input {
    VerifyEvidence {
        bundle: String,
        key: String,
        checkpoint: Option<String>,
    },
    Replay {
        bundle: String,
        key: String,
        checkpoint: Option<String>,
        contract: String,
        mode: ReplayMode,
    },
    ValidateScenario {
        scenario: String,
    },
    CheckScenario {
        scenario: String,
        bounds: Option<Bounds>,
    },
    Reproduce {
        counterexample: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReplayMode {
    Baseline,
    Independent,
    Sequential,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Queued,
    Running,
    CancelRequested,
    Cancelled,
    Completed,
    Failed,
}

#[derive(Serialize)]
struct Job {
    id: Secret,
    #[serde(skip)]
    owner: Secret,
    #[serde(skip)]
    updated: Instant,
    status: Status,
    result: Option<Value>,
    error: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Jobs {
    records: Arc<Mutex<BTreeMap<Secret, Job>>>,
    workers: Arc<Semaphore>,
}

impl Jobs {
    pub(crate) fn new() -> Self {
        Self {
            records: Arc::new(Mutex::new(BTreeMap::new())),
            workers: Arc::new(Semaphore::new(2)),
        }
    }

    pub(crate) fn submit(&self, owner: Secret, input: Input) -> Result<Value, Error> {
        let id = secret()?;
        let mut records = lock(&self.records)?;
        records.retain(|_, job| {
            matches!(
                job.status,
                Status::Queued | Status::Running | Status::CancelRequested
            ) || job.updated.elapsed() < RETENTION
        });
        if records.len() >= CAPACITY {
            let oldest = records
                .values()
                .filter(|job| {
                    !matches!(
                        job.status,
                        Status::Queued | Status::Running | Status::CancelRequested
                    )
                })
                .min_by_key(|job| job.updated)
                .map(|job| job.id)
                .ok_or(Error::Busy)?;
            records.remove(&oldest);
        }
        let job = Job {
            id,
            owner,
            updated: Instant::now(),
            status: Status::Queued,
            result: None,
            error: None,
        };
        let response = json!(job);
        records.insert(id, job);
        let store = self.clone();
        tokio::spawn(async move {
            store.run(id, input).await;
        });
        Ok(response)
    }

    async fn run(self, id: Secret, input: Input) {
        let Ok(_permit) = self.workers.acquire().await else {
            return;
        };
        if let Ok(mut records) = lock(&self.records) {
            let Some(job) = records.get_mut(&id) else {
                return;
            };
            if job.status != Status::Queued {
                return;
            }
            job.status = Status::Running;
            job.updated = Instant::now();
        } else {
            return;
        }
        let result = tokio::task::spawn_blocking(move || execute(input))
            .await
            .unwrap_or_else(|_| Err("analysis worker failed".into()));
        if let Ok(mut records) = lock(&self.records)
            && let Some(job) = records.get_mut(&id)
        {
            job.updated = Instant::now();
            if job.status == Status::CancelRequested {
                job.status = Status::Cancelled;
                return;
            }
            match result {
                Ok(value) => {
                    job.status = Status::Completed;
                    job.result = Some(value);
                }
                Err(error) => {
                    job.status = Status::Failed;
                    job.error = Some(error);
                }
            }
        }
    }

    pub(crate) fn get(&self, owner: Secret, id: Secret) -> Result<Value, Error> {
        let records = lock(&self.records)?;
        let job = records
            .get(&id)
            .filter(|job| job.owner == owner && job.updated.elapsed() < RETENTION)
            .ok_or(Error::NotFound)?;
        Ok(json!(job))
    }

    pub(crate) fn cancel(&self, owner: Secret, id: Secret) -> Result<Value, Error> {
        let mut records = lock(&self.records)?;
        let job = records
            .get_mut(&id)
            .filter(|job| job.owner == owner)
            .ok_or(Error::NotFound)?;
        job.status = match job.status {
            Status::Queued => Status::Cancelled,
            Status::Running => Status::CancelRequested,
            _ => return Err(Error::Conflict),
        };
        job.updated = Instant::now();
        Ok(json!(job))
    }

    pub(crate) fn invalidate(&self, owner: Secret) -> Result<(), Error> {
        let mut records = lock(&self.records)?;
        records.retain(|_, job| {
            job.owner != owner || matches!(job.status, Status::Running | Status::CancelRequested)
        });
        for job in records.values_mut().filter(|job| job.owner == owner) {
            job.status = Status::CancelRequested;
        }
        Ok(())
    }
}

pub(crate) fn compile_contract(source: &str) -> Result<CompiledContract, Value> {
    compile(source.as_bytes()).map_err(|error| json!(error))
}

fn evidence(
    bundle: &str,
    key: &str,
    checkpoint: Option<&str>,
) -> Result<(Bundle, TrustedKey, Option<Checkpoint>), String> {
    let bundle = Bundle::parse(bundle.as_bytes()).map_err(|error| error.to_string())?;
    let key = decode(key.as_bytes(), 4096, 100).map_err(|error| error.to_string())?;
    let checkpoint = checkpoint
        .map(|value| decode(value.as_bytes(), 4096, 100))
        .transpose()
        .map_err(|error| error.to_string())?;
    Ok((bundle, key, checkpoint))
}

fn execute(input: Input) -> Result<Value, String> {
    match input {
        Input::VerifyEvidence {
            bundle,
            key,
            checkpoint,
        } => {
            let (bundle, key, checkpoint) = evidence(&bundle, &key, checkpoint.as_deref())?;
            match verify(&bundle, &key, checkpoint.as_ref()) {
                Ok(report) => Ok(json!(report)),
                Err(error) => Ok(
                    json!({"coverage":if error == writwell_evidence::Error::Unsupported {"unsupported"} else {"invalid"},
                    "error":error,"message":error.to_string()}),
                ),
            }
        }
        Input::Replay {
            bundle,
            key,
            checkpoint,
            contract,
            mode,
        } => {
            let (bundle, key, checkpoint) = evidence(&bundle, &key, checkpoint.as_deref())?;
            let contract = compile_contract(&contract).map_err(|error| error.to_string())?;
            let mode = match mode {
                ReplayMode::Baseline => Mode::Baseline,
                ReplayMode::Independent => Mode::Independent,
                ReplayMode::Sequential => Mode::Sequential,
            };
            analyze(&bundle, &key, checkpoint.as_ref(), &contract, mode)
                .map(|report| json!(report))
                .map_err(|error| error.to_string())
        }
        Input::ValidateScenario { scenario } => {
            let model = Model::parse(scenario.as_bytes())?;
            Ok(
                json!({"status":"valid_scenario","identity":model.identity(),"contract":model.contract_digest(),"bounds":model.bounds()}),
            )
        }
        Input::CheckScenario { scenario, bounds } => {
            let model = Model::parse(scenario.as_bytes())?;
            let report = check(&model, bounds.unwrap_or_else(|| model.bounds()))?;
            Ok(json!(report))
        }
        Input::Reproduce { counterexample } => reproduce(counterexample.as_bytes())
            .map(|artifact| json!({"status":"reproduced","counterexample":artifact})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Input {
        Input::CheckScenario {
            scenario: include_str!("../../../verification/examples/sensitive-transfer.json").into(),
            bounds: None,
        }
    }

    #[tokio::test]
    async fn jobs_enforce_capacity_and_session_ownership() {
        let jobs = Jobs::new();
        let owner = secret().unwrap();
        let first = jobs.submit(owner, example()).unwrap();
        let id = first["id"].as_str().unwrap().parse().unwrap();
        assert!(jobs.get(secret().unwrap(), id).is_err());
        for _ in 1..CAPACITY {
            jobs.submit(owner, example()).unwrap();
        }
        assert!(matches!(jobs.submit(owner, example()), Err(Error::Busy)));
        let cancelled = jobs.cancel(owner, id).unwrap();
        assert_eq!(cancelled["status"], "cancelled");
    }
}

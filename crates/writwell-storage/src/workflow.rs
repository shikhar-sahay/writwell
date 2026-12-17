use crate::{
    Authority, StorageError,
    evidence::Journal,
    request::change_one,
    session::{State, expire, from_sql_time, next, touch},
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use writwell_contract::{WorkflowAction, WorkflowState};
use writwell_core::{Timestamp, WorkflowId};
use writwell_evidence::{Bytes, Event, hash};

#[derive(Serialize)]
pub(crate) struct Workflow {
    pub(crate) id: WorkflowId,
    pub(crate) status: WorkflowState,
    pub(crate) revision: i64,
    updated_at: i64,
}

impl Workflow {
    pub(crate) fn load(connection: &Connection) -> Result<Option<Self>, StorageError> {
        let row = connection
            .query_row(
                "SELECT id,status,revision,updated_at FROM workflows WHERE singleton=1",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get(2)?,
                        row.get(3)?,
                    ))
                },
            )
            .optional()?;
        row.map(|(id, status, revision, updated_at)| {
            Ok(Self {
                id: id.parse().map_err(|_| StorageError::Corrupt)?,
                status: serde_json::from_value(json!(status)).map_err(|_| StorageError::Corrupt)?,
                revision,
                updated_at,
            })
        })
        .transpose()
    }

    pub(crate) fn commitment(&self) -> Bytes<32> {
        hash(
            "writwell.evidence.workflow-identity.v1",
            self.id.to_string().as_bytes(),
        )
    }

    pub(crate) fn witness(
        &self,
    ) -> Result<(Bytes<32>, WorkflowState, u64, Timestamp), StorageError> {
        Ok((
            self.commitment(),
            self.status,
            self.revision
                .try_into()
                .map_err(|_| StorageError::Corrupt)?,
            from_sql_time(self.updated_at)?,
        ))
    }

    fn append(
        &self,
        tx: &Transaction<'_>,
        journal: &Journal,
        policy: &State,
    ) -> Result<(), StorageError> {
        let (identity, status, revision, at) = self.witness()?;
        journal.append(
            tx,
            at,
            Event::WorkflowV1 {
                identity,
                status,
                revision,
                state: policy.evidence()?,
            },
        )
    }

    pub(crate) fn configure(
        tx: &Transaction<'_>,
        journal: &Journal,
        id: &WorkflowId,
        policy: &State,
    ) -> Result<(), StorageError> {
        change_one(tx.execute(
            "INSERT INTO workflows SELECT 1,?1,id,'configured',0,?2 FROM sessions WHERE singleton=1",
            params![id.to_string(), policy.created],
        )?)?;
        Self::load(tx)?
            .ok_or(StorageError::Corrupt)?
            .append(tx, journal, policy)
    }

    fn change(
        &mut self,
        tx: &Transaction<'_>,
        journal: &Journal,
        policy: &State,
        target: WorkflowState,
    ) -> Result<(), StorageError> {
        let encoded = json!(target);
        let revision = next(self.revision)?;
        change_one(tx.execute(
            "UPDATE workflows SET status=?1,revision=?2,updated_at=?3 WHERE singleton=1 AND revision=?4",
            params![encoded.as_str().ok_or(StorageError::State)?, revision, policy.last_seen, self.revision],
        )?)?;
        self.status = target;
        self.revision = revision;
        self.updated_at = policy.last_seen;
        self.append(tx, journal, policy)
    }

    pub(crate) fn expire(
        tx: &Transaction<'_>,
        journal: &Journal,
        policy: &State,
    ) -> Result<(), StorageError> {
        if let Some(mut current) = Self::load(tx)?
            && current.status.allows_expiry()
        {
            current.change(tx, journal, policy, WorkflowState::Expired)?;
        }
        Ok(())
    }
}

impl Authority {
    pub fn transition_workflow(
        &mut self,
        id: &WorkflowId,
        expected_revision: i64,
        action: WorkflowAction,
        at: Timestamp,
    ) -> Result<Value, StorageError> {
        if self
            .registry
            .as_ref()
            .is_some_and(|registry| registry.bound.is_none())
        {
            return Err(StorageError::State);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let policy = touch(&tx, &self.context, &self.journal, at)?;
        let current = Workflow::load(&tx)?
            .filter(|state| &state.id == id && state.revision == expected_revision);
        let Some((target, mut current)) =
            current.and_then(|state| Some((state.status.apply(action)?, state)))
        else {
            tx.commit()?;
            return Err(StorageError::State);
        };
        if policy.last_seen >= policy.expires || policy.terminated.is_some() {
            tx.commit()?;
            return Err(StorageError::State);
        }
        current.change(&tx, &self.journal, &policy, target)?;
        if matches!(target, WorkflowState::Paused | WorkflowState::Terminated) {
            expire(&tx, &self.journal, policy.last_seen, true)?;
        }
        tx.commit()?;
        Ok(json!(current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Capture, Context, Database};
    use std::sync::Arc;
    use writwell_contract::compile;

    #[test]
    fn failed_lifecycle_receipt_rolls_back_termination_and_revision() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("private").join("state.sqlite");
        let context = Context {
            contract: Arc::new(
                compile(include_bytes!(
                    "../../../contracts/examples/local-read.yaml"
                ))
                .unwrap(),
            ),
            session: "session".parse().unwrap(),
            configuration: [4; 32],
            approval_seconds: 10,
            max_records: 100,
        };
        let id = "workflow".parse().unwrap();
        let db = Database::initialize(&path).unwrap();
        let mut owner = Authority::initialize_bound(
            db,
            context.clone(),
            Timestamp(1),
            Capture::EvidenceOnly,
            Some(&id),
        )
        .unwrap();
        owner
            .transition_workflow(&id, 0, WorkflowAction::Create, Timestamp(2))
            .unwrap();
        owner
            .transition_workflow(&id, 1, WorkflowAction::Activate, Timestamp(3))
            .unwrap();
        let head = owner.evidence_bundle().unwrap().manifest.head;
        owner
            .db
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_evidence BEFORE INSERT ON main.evidence_receipts
            BEGIN SELECT RAISE(ABORT,'synthetic lifecycle rollback'); END;",
            )
            .unwrap();
        assert!(
            owner
                .transition_workflow(&id, 2, WorkflowAction::Terminate, Timestamp(4))
                .is_err()
        );
        assert_eq!(owner.evidence_bundle().unwrap().manifest.head, head);
        drop(owner);
        let db = Database::open(&path).unwrap();
        let mut owner = Authority::open_bound(db, context, Some(&id)).unwrap();
        let after = owner.status(Timestamp(4)).unwrap();
        assert_eq!(after["workflow"]["status"], "active");
        assert_eq!(after["workflow"]["revision"], 2);
        owner
            .transition_workflow(&id, 2, WorkflowAction::Terminate, Timestamp(4))
            .unwrap();
        assert_eq!(
            owner.status(Timestamp(4)).unwrap()["workflow"]["status"],
            "terminated"
        );
    }
}

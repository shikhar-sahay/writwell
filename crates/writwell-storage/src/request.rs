use crate::{
    Authority, StorageError,
    evidence::{Journal, bytes},
    session::{State, from_sql_time, load, sql_at, touch},
    workflow::Workflow,
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use writwell_contract::{ReasonCode, Verdict, evaluate, reservation_counters};
use writwell_core::{Request, RequestId, Timestamp};
use writwell_evidence::{
    ApprovalChange, Authorization as EvidenceAuthorization, Bytes, Capture, Disposition, Event,
    Execution, RequestEvidence, canonical, hash,
};

pub struct Input<'a> {
    pub request: &'a Request,
    pub exposed_tool: &'a str,
    pub fingerprint: &'a str,
    pub arguments: &'a Value,
}

impl Input<'_> {
    pub(crate) fn digest(&self) -> Result<[u8; 32], StorageError> {
        let mut canonical = json!({
            "selector": self.request.selector, "flow":self.request.flow, "name":self.exposed_tool,
            "schema":self.fingerprint, "arguments":self.arguments,
        });
        canonical.sort_all_objects();
        let mut digest = Sha256::new();
        digest.update(b"writwell.durable-request.v1\0");
        digest.update(serde_json::to_vec(&canonical).map_err(|_| StorageError::State)?);
        Ok(digest.finalize().into())
    }
}

#[derive(Debug)]
pub enum Authorization {
    Pending { id: String, expires: i64 },
    Denied(ReasonCode),
    ApprovalUnavailable,
    ManagementDenied,
    WorkflowInactive(writwell_contract::WorkflowState),
    Duplicate,
    Reserved(Reservation),
}

/// An owned proof that SQLite committed an authorization reservation.
#[derive(Debug)]
pub struct Reservation {
    id: String,
    revision: i64,
    workflow_revision: Option<i64>,
    server_epoch: Option<(writwell_core::ServerId, u64)>,
    consumed: u32,
    pub(crate) scoped: bool,
}

impl Reservation {
    pub(crate) fn scoped(id: String, consumed: u32) -> Self {
        Self {
            id,
            revision: 0,
            workflow_revision: None,
            server_epoch: None,
            consumed,
            scoped: true,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn consumed(&self) -> u32 {
        self.consumed
    }
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Success,
    ToolError,
    ProtocolError,
    TimedOut,
    CancelledUnknown,
    ConnectionUnknown,
    StoppedBeforeSend,
}

impl Outcome {
    pub(crate) fn evidence(self) -> Execution {
        match self {
            Self::Success => Execution::Success,
            Self::ToolError => Execution::ToolError,
            Self::ProtocolError => Execution::ProtocolError,
            Self::TimedOut => Execution::TimedOut,
            Self::CancelledUnknown => Execution::CancelledUnknown,
            Self::ConnectionUnknown => Execution::ConnectionUnknown,
            Self::StoppedBeforeSend => Execution::StoppedBeforeSend,
        }
    }

    fn phase(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::ToolError => "tool_error",
            Self::ProtocolError => "protocol_error",
            Self::TimedOut => "timed_out",
            Self::CancelledUnknown => "cancelled_unknown",
            Self::ConnectionUnknown => "connection_unknown",
            Self::StoppedBeforeSend => "stopped_before_send",
        }
    }
}

struct Existing {
    id: String,
    approval: String,
    expires: Option<i64>,
    revision: Option<i64>,
}

impl Authority {
    pub fn authorize(
        &mut self,
        input: Input<'_>,
        at: Timestamp,
    ) -> Result<Authorization, StorageError> {
        if self.contexts.is_some() {
            return Err(StorageError::Incompatible);
        }
        let digest = input.digest()?;
        let now = sql_at(at)?;
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, &self.journal, at)?;
        let workflow = Workflow::load(&tx)?;
        let record = Record {
            session: self.context.session.to_string(),
            digest,
            now,
            workflow_revision: workflow.as_ref().map(|state| state.revision),
            server_epoch: self.registry.as_ref().and_then(|registry| {
                let server = &input.request.selector.server;
                registry
                    .enabled_epoch(server)
                    .map(|epoch| (server.clone(), epoch))
            }),
            input,
        };
        if let Some(registry) = &self.registry {
            let evidence = record.evidence(self.journal.capture)?;
            if record.server_epoch.is_none() {
                self.journal.append(
                    &tx,
                    at,
                    Event::ManagementDeniedV1 {
                        request: Box::new(evidence),
                        revision: registry.revision,
                    },
                )?;
                tx.commit()?;
                return Ok(Authorization::ManagementDenied);
            }
            if !registry.checks_pin(&evidence) {
                return Err(StorageError::Incompatible);
            }
        }
        if let Some(workflow) = &workflow
            && !workflow.status.permits_dispatch()
        {
            self.journal.append(
                &tx,
                at,
                Event::WorkflowDeniedV1 {
                    status: workflow.status,
                    revision: workflow
                        .revision
                        .try_into()
                        .map_err(|_| StorageError::Corrupt)?,
                    request: Box::new(record.evidence(self.journal.capture)?),
                },
            )?;
            tx.commit()?;
            return Ok(Authorization::WorkflowInactive(workflow.status));
        }
        let decision = evaluate(
            &self.context.contract,
            &state.snapshot(&self.context)?,
            record.input.request,
            at,
        );
        let conflicting_id = tx
            .query_row(
                "SELECT 1 FROM requests WHERE id=?1 AND digest<>?2",
                params![record.input.request.id.to_string(), digest.as_slice()],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        let existing = tx.query_row(
            "SELECT id,approval,approval_expires,revision FROM requests WHERE session_id=?1 AND digest=?2",
            params![self.context.session.to_string(),digest.as_slice()], |row| Ok(Existing {
                id:row.get(0)?, approval:row.get(1)?, expires:row.get(2)?, revision:row.get(3)?,
            }),
        ).optional()?;
        let max_records = self.context.max_records;
        let request_evidence = record.evidence(self.journal.capture)?;
        let before = state.evidence()?;
        if conflicting_id {
            self.journal.append(
                &tx,
                at,
                Event::Authorization(Box::new(EvidenceAuthorization {
                    request: request_evidence,
                    verdict: decision.verdict(),
                    reason: decision.reason(),
                    disposition: Disposition::ConflictingIdentity,
                    before,
                    after: before,
                    approval: None,
                    reservation: None,
                })),
            )?;
            tx.commit()?;
            return Err(StorageError::State);
        }
        let result = match decision.verdict() {
            Verdict::Deny => {
                if existing.is_none() {
                    let reason = json!(decision.reason());
                    record.insert(
                        &tx,
                        max_records,
                        NewRecord {
                            approval: "none",
                            expires: None,
                            phase: "rejected",
                            revision: None,
                            reason: reason.as_str(),
                        },
                    )?;
                }
                Authorization::Denied(decision.reason())
            }
            Verdict::ApprovalRequired => match existing {
                Some(existing) if existing.approval == "pending" => Authorization::Pending {
                    id: existing.id,
                    expires: existing.expires.ok_or(StorageError::Corrupt)?,
                },
                Some(existing)
                    if existing.approval == "approved"
                        && existing.expires.is_some_and(|expiry| expiry > now) =>
                {
                    Authorization::Reserved(reserve(
                        &tx,
                        &state,
                        &record,
                        &self.journal,
                        Some(&existing),
                        max_records,
                    )?)
                }
                Some(_) => Authorization::ApprovalUnavailable,
                None => {
                    let ttl: i64 = self
                        .context
                        .approval_seconds
                        .try_into()
                        .map_err(|_| StorageError::Limits)?;
                    let expires = state
                        .expires
                        .min(now.checked_add(ttl).ok_or(StorageError::Limits)?);
                    if expires <= now {
                        return Err(StorageError::Limits);
                    }
                    record.insert(
                        &tx,
                        max_records,
                        NewRecord {
                            approval: "pending",
                            expires: Some(expires),
                            phase: "unreserved",
                            revision: None,
                            reason: Some("approval_required"),
                        },
                    )?;
                    let id = record.input.request.id.to_string();
                    event(
                        &tx,
                        &self.journal,
                        &id,
                        ApprovalChange::Pending,
                        "gateway",
                        now,
                    )?;
                    Authorization::Pending { id, expires }
                }
            },
            Verdict::Allow if existing.is_some() => Authorization::Duplicate,
            Verdict::Allow => Authorization::Reserved(reserve(
                &tx,
                &state,
                &record,
                &self.journal,
                None,
                max_records,
            )?),
        };
        let (disposition, approval, reservation) = match &result {
            Authorization::WorkflowInactive(_) | Authorization::ManagementDenied => {
                return Err(StorageError::State);
            }
            Authorization::Denied(_) => (Disposition::Denied, None, None),
            Authorization::ApprovalUnavailable => (Disposition::ApprovalUnavailable, None, None),
            Authorization::Duplicate => (Disposition::Duplicate, None, None),
            Authorization::Pending { id, .. } => (Disposition::Pending, Some(parse_id(id)?), None),
            Authorization::Reserved(reservation) => {
                let id = parse_id(reservation.id())?;
                let approval =
                    (decision.verdict() == Verdict::ApprovalRequired).then(|| id.clone());
                (Disposition::Reserved, approval, Some(id))
            }
        };
        self.journal.append(
            &tx,
            at,
            Event::Authorization(Box::new(EvidenceAuthorization {
                request: request_evidence,
                verdict: decision.verdict(),
                reason: decision.reason(),
                disposition,
                before,
                after: load(&tx, &self.context)?.evidence()?,
                approval,
                reservation,
            })),
        )?;
        tx.commit()?;
        Ok(result)
    }

    pub fn attempt(
        &mut self,
        reservation: &Reservation,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        if reservation.scoped {
            return self.context_execution(reservation.id(), Execution::Attempted, at);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, &self.journal, at)?;
        let workflow = Workflow::load(&tx)?;
        if state.terminated.is_some()
            || state.expires <= state.last_seen
            || state.revision != reservation.revision
            || workflow
                .as_ref()
                .is_some_and(|state| !state.status.permits_dispatch())
            || workflow.map(|state| state.revision) != reservation.workflow_revision
            || reservation
                .server_epoch
                .as_ref()
                .is_some_and(|(server, epoch)| {
                    self.registry
                        .as_ref()
                        .and_then(|registry| registry.enabled_epoch(server))
                        != Some(*epoch)
                })
        {
            tx.commit()?;
            return Err(StorageError::State);
        }
        change_one(tx.execute(
            "UPDATE requests SET phase='attempted',updated_at=?1 WHERE id=?2 AND revision=?3 AND phase='reserved'",
            params![state.last_seen, reservation.id, reservation.revision],
        )?)?;
        execution(
            &tx,
            &self.journal,
            reservation.id(),
            at,
            Execution::Attempted,
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn finish(
        &mut self,
        id: &str,
        outcome: Outcome,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        if self.contexts.is_some() {
            return self.context_execution(id, outcome.evidence(), at);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, &self.journal, at)?;
        let expected = if matches!(outcome, Outcome::StoppedBeforeSend) {
            "reserved"
        } else {
            "attempted"
        };
        change_one(tx.execute(
            "UPDATE requests SET phase=?1,updated_at=?2 WHERE id=?3 AND phase=?4",
            params![outcome.phase(), state.last_seen, id, expected],
        )?)?;
        execution(&tx, &self.journal, id, at, outcome.evidence())?;
        tx.commit()?;
        Ok(())
    }

    pub fn recover(&mut self, at: Timestamp) -> Result<usize, StorageError> {
        if self.contexts.is_some() {
            return self.recover_contexts(at);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, &self.journal, at)?;
        let ids = {
            let mut query = tx.prepare(
                "SELECT id FROM requests WHERE phase IN ('reserved','attempted') ORDER BY id",
            )?;
            query
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        let count = tx.execute(
            "UPDATE requests SET phase='recovered_unknown',reason='unfinished_at_restart',updated_at=?1
             WHERE phase IN ('reserved','attempted')", [state.last_seen],
        )?;
        if ids.len() != count {
            return Err(StorageError::Corrupt);
        }
        for id in ids {
            execution(&tx, &self.journal, &id, at, Execution::RecoveredUnknown)?;
        }
        tx.commit()?;
        Ok(count)
    }
}

struct Record<'a> {
    input: Input<'a>,
    session: String,
    digest: [u8; 32],
    now: i64,
    workflow_revision: Option<i64>,
    server_epoch: Option<(writwell_core::ServerId, u64)>,
}

struct NewRecord<'a> {
    approval: &'a str,
    expires: Option<i64>,
    phase: &'a str,
    revision: Option<i64>,
    reason: Option<&'a str>,
}

impl Record<'_> {
    fn evidence(&self, capture: Capture) -> Result<RequestEvidence, StorageError> {
        let request = self.input.request;
        Ok(RequestEvidence {
            id: request.id.clone(),
            commitment: Bytes(self.digest),
            server: request.selector.server.clone(),
            tool: request.selector.tool.clone(),
            action: request.selector.action.clone(),
            resource_commitment: hash(
                "writwell.evidence.resource.v1",
                &canonical(&request.selector.resource)?,
            ),
            schema: self.input.fingerprint.parse()?,
            metadata: (capture == Capture::AuthorizationMetadata).then(|| request.clone()),
        })
    }

    fn insert(
        &self,
        tx: &Transaction<'_>,
        max_records: u32,
        state: NewRecord<'_>,
    ) -> Result<(), StorageError> {
        let count: u32 = tx.query_row("SELECT count(*) FROM requests", [], |row| row.get(0))?;
        if count >= max_records {
            return Err(StorageError::Limits);
        }
        let names: Vec<_> = self
            .input
            .arguments
            .as_object()
            .ok_or(StorageError::State)?
            .keys()
            .collect();
        let review =
            json!({"selector":self.input.request.selector,"exposed_tool":self.input.exposed_tool});
        tx.execute(
            "INSERT INTO requests(id,session_id,digest,selector,flow,argument_names,fingerprint,
                                  created_at,updated_at,approval,approval_expires,phase,revision,reason)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9,?10,?11,?12,?13)",
            params![self.input.request.id.to_string(), self.session, self.digest.as_slice(), review.to_string(),
                    json!(self.input.request.flow).to_string(), json!(names).to_string(),self.input.fingerprint,
                    self.now,state.approval,state.expires,state.phase,state.revision,state.reason],
        )?;
        Ok(())
    }
}

fn reserve(
    tx: &Transaction<'_>,
    state: &State,
    record: &Record<'_>,
    journal: &Journal,
    approval: Option<&Existing>,
    max_records: u32,
) -> Result<Reservation, StorageError> {
    let accounting = reservation_counters(
        state
            .revision
            .try_into()
            .map_err(|_| StorageError::Corrupt)?,
        state.consumed,
        state.classification,
        record.input.request,
    )
    .filter(|counters| counters.consumed <= state.budget)
    .ok_or(StorageError::Limits)?;
    let consumed = accounting.consumed;
    let revision = i64::try_from(accounting.revision).map_err(|_| StorageError::Limits)?;
    let confidentiality = accounting.confidentiality as u8;
    change_one(tx.execute(
        "UPDATE sessions SET consumed=?1,revision=?2,classification=?3 WHERE singleton=1 AND revision=?4 AND consumed=?5",
        params![consumed,revision,confidentiality,state.revision,state.consumed],
    )?)?;
    let id = match approval {
        Some(approval) => {
            if approval.revision.is_some() {
                return Err(StorageError::Corrupt);
            }
            change_one(tx.execute(
                "UPDATE requests SET approval='consumed',phase='reserved',revision=?1,updated_at=?2
                 WHERE id=?3 AND approval='approved' AND phase='unreserved' AND approval_expires>?2",
                params![revision,record.now,approval.id],
            )?)?;
            event(
                tx,
                journal,
                &approval.id,
                ApprovalChange::Consumed,
                "gateway",
                record.now,
            )?;
            approval.id.clone()
        }
        None => {
            record.insert(
                tx,
                max_records,
                NewRecord {
                    approval: "none",
                    expires: None,
                    phase: "reserved",
                    revision: Some(revision),
                    reason: Some("permission_matched"),
                },
            )?;
            record.input.request.id.to_string()
        }
    };
    Ok(Reservation {
        id,
        revision,
        workflow_revision: record.workflow_revision,
        server_epoch: record.server_epoch.clone(),
        consumed,
        scoped: false,
    })
}

pub(crate) fn event(
    tx: &Transaction<'_>,
    journal: &Journal,
    id: &str,
    change: ApprovalChange,
    actor: &str,
    now: i64,
) -> Result<(), StorageError> {
    let state = match change {
        ApprovalChange::Pending => "pending",
        ApprovalChange::Approved => "approved",
        ApprovalChange::Denied => "denied",
        ApprovalChange::Revoked => "revoked",
        ApprovalChange::Expired => "expired",
        ApprovalChange::Consumed => "consumed",
    };
    tx.execute(
        "INSERT INTO approval_events VALUES (?1,?2,?3,?4)",
        params![id, state, actor, now],
    )?;
    let (digest, expires): (Vec<u8>, i64) = tx.query_row(
        "SELECT digest,approval_expires FROM requests WHERE id=?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    journal.append(
        tx,
        from_sql_time(now)?,
        Event::Approval {
            request: parse_id(id)?,
            commitment: bytes(digest)?,
            change,
            expires_at: from_sql_time(expires)?,
        },
    )
}

fn execution(
    tx: &Transaction<'_>,
    journal: &Journal,
    id: &str,
    at: Timestamp,
    state: Execution,
) -> Result<(), StorageError> {
    let (digest, revision): (Vec<u8>, i64) = tx.query_row(
        "SELECT digest,revision FROM requests WHERE id=?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    journal.append(
        tx,
        at,
        Event::Execution {
            request: parse_id(id)?,
            commitment: bytes(digest)?,
            revision: revision.try_into().map_err(|_| StorageError::Corrupt)?,
            state,
        },
    )
}

fn parse_id(id: &str) -> Result<RequestId, StorageError> {
    id.parse().map_err(|_| StorageError::Corrupt)
}

pub(crate) fn change_one(affected: usize) -> Result<(), StorageError> {
    if affected == 1 {
        Ok(())
    } else {
        Err(StorageError::State)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Database, Entries, ReviewAction};
    use std::sync::Arc;
    use writwell_contract::compile;
    use writwell_core::{Classification, DataFlow, Selector};

    fn fixture(approval: bool) -> (tempfile::TempDir, Authority) {
        let path = tempfile::tempdir().unwrap();
        let filename = path.path().join("isolated").join("test.sqlite");
        let source = if approval {
            include_bytes!("../../../contracts/examples/approved-update.yaml").as_slice()
        } else {
            include_bytes!("../../../contracts/examples/local-read.yaml").as_slice()
        };
        let ctx = Context {
            contract: Arc::new(compile(source).unwrap()),
            session: "fixture".parse().unwrap(),
            configuration: [1; 32],
            max_records: 64,
            approval_seconds: 30,
        };
        let db = Database::initialize(&filename).unwrap();
        (path, Authority::initialize(db, ctx, Timestamp(1)).unwrap())
    }

    fn tool(id: &str, approval: bool) -> Request {
        Request {
            id: id.parse().unwrap(),
            selector: Selector {
                server: "project-fs".parse().unwrap(),
                tool: if approval {
                    "edit_file"
                } else {
                    "read_text_file"
                }
                .parse()
                .unwrap(),
                action: if approval { "update" } else { "read" }.parse().unwrap(),
                resource: "notes/overview.txt".parse().unwrap(),
            },
            flow: DataFlow::Local {
                classification: Classification::Restricted,
            },
        }
    }

    fn input<'a>(request: &'a Request, arguments: &'a Value) -> Input<'a> {
        Input {
            request,
            arguments,
            exposed_tool: "fixture",
            fingerprint: "1111111111111111111111111111111111111111111111111111111111111111",
        }
    }

    #[test]
    fn failed_consumption_journal_insert_rolls_back_budget_approval_and_intent() {
        let (_path, mut authority) = fixture(true);
        let request = tool("pending", true);
        let arguments = json!({"path":"notes/overview.txt","content":"test only"});
        assert!(matches!(
            authority
                .authorize(input(&request, &arguments), Timestamp(2))
                .unwrap(),
            Authorization::Pending { .. }
        ));
        let entry = authority
            .show(Entries::Approvals, &request.id, Timestamp(2))
            .unwrap();
        authority
            .review(
                &request.id,
                entry["digest"].as_str().unwrap(),
                ReviewAction::Approve,
                Timestamp(2),
            )
            .unwrap();
        authority
            .db
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_consumption
            BEFORE INSERT ON main.approval_events WHEN NEW.state='consumed'
            BEGIN SELECT RAISE(ABORT,'synthetic transaction failure'); END;",
            )
            .unwrap();
        assert!(
            authority
                .authorize(input(&request, &arguments), Timestamp(3))
                .is_err()
        );
        assert_eq!(authority.status(Timestamp(3)).unwrap()["consumed"], 0);
        assert_eq!(
            authority.status(Timestamp(3)).unwrap()["confidentiality"],
            "public"
        );
        assert_eq!(
            authority
                .show(Entries::Approvals, &request.id, Timestamp(3))
                .unwrap()["approval"],
            "approved"
        );
        assert_eq!(
            authority
                .list(Entries::Executions, 0, Timestamp(3))
                .unwrap()["entries"],
            json!([])
        );
        authority
            .db
            .conn
            .execute_batch("DROP TRIGGER fail_consumption")
            .unwrap();
        assert!(matches!(
            authority
                .authorize(input(&request, &arguments), Timestamp(4))
                .unwrap(),
            Authorization::Reserved(_)
        ));
    }

    #[test]
    fn required_receipt_and_head_failures_roll_back_live_transitions() {
        let (_path, mut authority) = fixture(false);
        let request = tool("first", false);
        let arguments = json!({"secret":"synthetic only"});
        let head = authority.evidence_bundle().unwrap().manifest.head;
        for (table, operation) in [("evidence_receipts", "INSERT"), ("evidence_head", "UPDATE")] {
            authority
                .db
                .conn
                .execute_batch(&format!(
                    "CREATE TEMP TRIGGER fail_evidence BEFORE {operation} ON main.{table}
                 BEGIN SELECT RAISE(ABORT,'synthetic evidence failure'); END;"
                ))
                .unwrap();
            assert!(
                authority
                    .authorize(input(&request, &arguments), Timestamp(2))
                    .is_err()
            );
            assert_eq!(authority.evidence_bundle().unwrap().manifest.head, head);
            assert_eq!(authority.status(Timestamp(2)).unwrap()["consumed"], 0);
            authority
                .db
                .conn
                .execute_batch("DROP TRIGGER fail_evidence")
                .unwrap();
        }
        let Authorization::Reserved(reservation) = authority
            .authorize(input(&request, &arguments), Timestamp(3))
            .unwrap()
        else {
            panic!("reservation required");
        };
        authority.attempt(&reservation, Timestamp(3)).unwrap();
        authority
            .db
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_result BEFORE INSERT ON main.evidence_receipts
             BEGIN SELECT RAISE(ABORT,'synthetic evidence failure'); END;",
            )
            .unwrap();
        assert!(
            authority
                .finish(reservation.id(), Outcome::Success, Timestamp(4))
                .is_err()
        );
        assert!(authority.recover(Timestamp(4)).is_err());
        assert_eq!(authority.status(Timestamp(4)).unwrap()["incomplete"], 1);
        authority
            .db
            .conn
            .execute_batch("DROP TRIGGER fail_result")
            .unwrap();
        assert_eq!(authority.recover(Timestamp(5)).unwrap(), 1);
        let bundle = authority.evidence_bundle().unwrap();
        let encoded = serde_json::to_string(&bundle).unwrap();
        assert!(!encoded.contains("synthetic only") && !encoded.contains("notes/overview.txt"));
        assert!(matches!(
            bundle.receipts.last().unwrap().event,
            Event::Execution {
                state: Execution::RecoveredUnknown,
                ..
            }
        ));
    }

    #[test]
    fn reopening_rejects_missing_mismatched_keys_and_corrupt_receipts() {
        for blocker in ["missing", "mismatched", "receipt", "head"] {
            let (directory, authority) = fixture(false);
            let context = authority.context.clone();
            let key = directory.path().join("isolated/.writwell-signing-key");
            let db = authority.db.path.clone();
            match blocker {
                "missing" => std::fs::remove_file(&key).unwrap(),
                "mismatched" => std::fs::write(&key, [42; 32]).unwrap(),
                "receipt" => {
                    authority
                        .db
                        .conn
                        .execute("UPDATE evidence_receipts SET receipt=x'7b7d'", [])
                        .unwrap();
                }
                _ => {
                    authority
                        .db
                        .conn
                        .execute("UPDATE evidence_head SET commitment=zeroblob(32)", [])
                        .unwrap();
                }
            }
            drop(authority);
            assert!(
                Authority::open(Database::open(&db).unwrap(), context).is_err(),
                "{blocker}"
            );
        }
    }

    #[test]
    fn altered_operational_approval_cannot_disagree_with_signed_journal() {
        let (_directory, mut authority) = fixture(true);
        let request = tool("approval", true);
        assert!(matches!(
            authority
                .authorize(input(&request, &json!({"synthetic": true})), Timestamp(2))
                .unwrap(),
            Authorization::Pending { .. }
        ));
        authority
            .db
            .conn
            .execute(
                "UPDATE requests SET approval='approved' WHERE id='approval'",
                [],
            )
            .unwrap();
        let path = authority.db.path.clone();
        let context = authority.context.clone();
        drop(authority);
        assert!(matches!(
            Authority::open(Database::open(&path).unwrap(), context),
            Err(StorageError::Corrupt)
        ));
    }

    #[test]
    fn failed_reconciliation_rolls_back_and_can_run_once_after_reopen() {
        let (_path, mut authority) = fixture(false);
        for (id, payload) in [("first", "one"), ("second", "two")] {
            let request = tool(id, false);
            assert!(matches!(
                authority
                    .authorize(input(&request, &json!({"value":payload})), Timestamp(2))
                    .unwrap(),
                Authorization::Reserved(_)
            ));
        }
        authority
            .db
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_recovery
            BEFORE UPDATE ON main.requests WHEN OLD.id='second' AND NEW.phase='recovered_unknown'
            BEGIN SELECT RAISE(ABORT,'synthetic reconciliation failure'); END;",
            )
            .unwrap();
        assert!(authority.recover(Timestamp(3)).is_err());
        let state = authority.status(Timestamp(3)).unwrap();
        assert_eq!(state["incomplete"], 2);
        assert_eq!(state["unknown"], 0);
        assert_eq!(state["consumed"], 2);
        authority
            .db
            .conn
            .execute_batch("DROP TRIGGER fail_recovery")
            .unwrap();
        assert_eq!(authority.recover(Timestamp(4)).unwrap(), 2);
        assert_eq!(authority.recover(Timestamp(4)).unwrap(), 0);
        assert_eq!(authority.status(Timestamp(4)).unwrap()["unknown"], 2);
    }
}

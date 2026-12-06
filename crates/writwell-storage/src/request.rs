use crate::{
    Authority, StorageError,
    session::{State, next, sql_at, touch},
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use writwell_contract::{ReasonCode, Verdict, evaluate};
use writwell_core::{Request, Timestamp};

pub struct Input<'a> {
    pub request: &'a Request,
    pub exposed_tool: &'a str,
    pub fingerprint: &'a str,
    pub arguments: &'a Value,
}

impl Input<'_> {
    fn digest(&self) -> Result<[u8; 32], StorageError> {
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
    Duplicate,
    Reserved(Reservation),
}

/// An owned proof that SQLite committed an authorization reservation.
#[derive(Debug)]
pub struct Reservation {
    id: String,
    revision: i64,
    consumed: u32,
}

impl Reservation {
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
        let digest = input.digest()?;
        let now = sql_at(at)?;
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        let decision = evaluate(
            &self.context.contract,
            &state.snapshot(&self.context)?,
            input.request,
            at,
        );
        let conflicting_id = tx
            .query_row(
                "SELECT 1 FROM requests WHERE id=?1 AND digest<>?2",
                params![input.request.id.to_string(), digest.as_slice()],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if conflicting_id {
            return Err(StorageError::State);
        }
        let existing = tx.query_row(
            "SELECT id,approval,approval_expires,revision FROM requests WHERE session_id=?1 AND digest=?2",
            params![self.context.session.to_string(),digest.as_slice()], |row| Ok(Existing {
                id:row.get(0)?, approval:row.get(1)?, expires:row.get(2)?, revision:row.get(3)?,
            }),
        ).optional()?;
        let record = Record {
            input,
            session: self.context.session.to_string(),
            digest,
            now,
        };
        let max_records = self.context.max_records;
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
                    event(&tx, &id, "pending", "gateway", now)?;
                    Authorization::Pending { id, expires }
                }
            },
            Verdict::Allow if existing.is_some() => Authorization::Duplicate,
            Verdict::Allow => {
                Authorization::Reserved(reserve(&tx, &state, &record, None, max_records)?)
            }
        };
        tx.commit()?;
        Ok(result)
    }

    pub fn attempt(
        &mut self,
        reservation: &Reservation,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        if state.terminated.is_some()
            || state.expires <= state.last_seen
            || state.revision != reservation.revision
        {
            tx.commit()?;
            return Err(StorageError::State);
        }
        change_one(tx.execute(
            "UPDATE requests SET phase='attempted',updated_at=?1 WHERE id=?2 AND revision=?3 AND phase='reserved'",
            params![state.last_seen, reservation.id, reservation.revision],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    pub fn finish(
        &mut self,
        id: &str,
        outcome: Outcome,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        let expected = if matches!(outcome, Outcome::StoppedBeforeSend) {
            "reserved"
        } else {
            "attempted"
        };
        change_one(tx.execute(
            "UPDATE requests SET phase=?1,updated_at=?2 WHERE id=?3 AND phase=?4",
            params![outcome.phase(), state.last_seen, id, expected],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    pub fn recover(&mut self, at: Timestamp) -> Result<usize, StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        let count = tx.execute(
            "UPDATE requests SET phase='recovered_unknown',reason='unfinished_at_restart',updated_at=?1
             WHERE phase IN ('reserved','attempted')", [state.last_seen],
        )?;
        tx.commit()?;
        Ok(count)
    }
}

struct Record<'a> {
    input: Input<'a>,
    session: String,
    digest: [u8; 32],
    now: i64,
}

struct NewRecord<'a> {
    approval: &'a str,
    expires: Option<i64>,
    phase: &'a str,
    revision: Option<i64>,
    reason: Option<&'a str>,
}

impl Record<'_> {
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
    approval: Option<&Existing>,
    max_records: u32,
) -> Result<Reservation, StorageError> {
    let consumed = state
        .consumed
        .checked_add(1)
        .filter(|value| *value <= state.budget)
        .ok_or(StorageError::Limits)?;
    let revision = next(state.revision)?;
    let confidentiality = state
        .classification
        .max(record.input.request.flow.classification()) as u8;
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
            event(tx, &approval.id, "consumed", "gateway", record.now)?;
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
        consumed,
    })
}

pub(crate) fn event(
    tx: &Transaction<'_>,
    id: &str,
    state: &str,
    actor: &str,
    now: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO approval_events VALUES (?1,?2,?3,?4)",
        params![id, state, actor, now],
    )?;
    Ok(())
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

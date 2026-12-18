use crate::{StorageError, evidence::bytes, session::State};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;
use writwell_core::RequestId;
use writwell_evidence::{ApprovalChange, Bytes, Event, Execution, Receipt};

#[derive(Default)]
struct Record {
    approval: Option<(&'static str, u64)>,
    execution: Option<(&'static str, u64)>,
    commitment: Option<Bytes<32>>,
}

pub(crate) fn verify(
    connection: &Connection,
    state: &State,
    receipts: &[Receipt],
) -> Result<(), StorageError> {
    let mut records: BTreeMap<&RequestId, Record> = BTreeMap::new();
    let mut signed_state = None;
    for receipt in receipts {
        match &receipt.event {
            Event::Activation { state, .. }
            | Event::Session { state, .. }
            | Event::WorkflowV1 { state, .. } => {
                signed_state = Some(*state);
            }
            Event::WorkflowDeniedV1 { .. }
            | Event::ManagementV1 { .. }
            | Event::ManagementDeniedV1 { .. }
            | Event::ContextV1 { .. } => {}
            Event::Authorization(authorization) => {
                signed_state = Some(authorization.after);
                if let Some(id) = &authorization.reservation {
                    let record = records.entry(id).or_default();
                    record.execution = Some(("reserved", authorization.after.revision));
                    record.commitment = Some(authorization.request.commitment);
                }
            }
            Event::Approval {
                request,
                commitment,
                change,
                expires_at,
            } => {
                let record = records.entry(request).or_default();
                record.commitment = Some(*commitment);
                record.approval = Some((approval_phase(*change), expires_at.0));
            }
            Event::Execution {
                request,
                commitment,
                revision,
                state,
            } => {
                let record = records.entry(request).or_default();
                record.commitment = Some(*commitment);
                record.execution = Some((execution_phase(*state), *revision));
            }
        }
    }
    let mut signed = signed_state.ok_or(StorageError::Corrupt)?;
    let current = state.evidence()?;
    if signed.as_of > current.as_of
        || receipts
            .last()
            .is_some_and(|last| last.body.at > current.as_of)
    {
        return Err(StorageError::Corrupt);
    }
    // Status/preflight reads may advance the clock without changing authorization state.
    signed.as_of = current.as_of;
    if signed != current {
        return Err(StorageError::Corrupt);
    }
    let mut query = connection.prepare(
        "SELECT digest,approval,approval_expires,phase,revision FROM requests WHERE id=?1",
    )?;
    for (id, expected) in records {
        let (digest, approval, expires, phase, revision): (
            Vec<u8>,
            String,
            Option<i64>,
            String,
            Option<i64>,
        ) = query.query_row(params![id.to_string()], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?;
        if Some(bytes(digest)?) != expected.commitment
            || expected.approval.is_some_and(|(name, at)| {
                approval != name || expires.and_then(|value| u64::try_from(value).ok()) != Some(at)
            })
            || expected.execution.is_some_and(|(name, value)| {
                phase != name
                    || revision.and_then(|revision| u64::try_from(revision).ok()) != Some(value)
            })
        {
            return Err(StorageError::Corrupt);
        }
    }
    Ok(())
}

fn approval_phase(change: ApprovalChange) -> &'static str {
    match change {
        ApprovalChange::Pending => "pending",
        ApprovalChange::Approved => "approved",
        ApprovalChange::Denied => "denied",
        ApprovalChange::Revoked => "revoked",
        ApprovalChange::Expired => "expired",
        ApprovalChange::Consumed => "consumed",
    }
}

fn execution_phase(state: Execution) -> &'static str {
    match state {
        Execution::Attempted => "attempted",
        Execution::Success => "success",
        Execution::ToolError => "tool_error",
        Execution::ProtocolError => "protocol_error",
        Execution::TimedOut => "timed_out",
        Execution::CancelledUnknown => "cancelled_unknown",
        Execution::ConnectionUnknown => "connection_unknown",
        Execution::StoppedBeforeSend => "stopped_before_send",
        Execution::RecoveredUnknown => "recovered_unknown",
    }
}

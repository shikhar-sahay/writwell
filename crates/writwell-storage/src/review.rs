use crate::{Authority, StorageError, request::event, session::touch, workflow::Workflow};
use rusqlite::{OptionalExtension, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use writwell_core::{RequestId, Timestamp};
use writwell_evidence::ApprovalChange;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewAction {
    Approve,
    Deny,
    Revoke,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Entries {
    Approvals,
    Executions,
    Requests,
}

impl Entries {
    fn filter(self) -> &'static str {
        match self {
            Self::Approvals => "r.approval<>'none'",
            Self::Executions => "r.revision IS NOT NULL",
            Self::Requests => "1=1",
        }
    }
}

const SELECT: &str = "SELECT r.id,r.session_id,s.contract,lower(hex(s.configuration)),lower(hex(r.digest)),
 r.selector,r.flow,r.argument_names,r.fingerprint,r.approval,r.approval_expires,r.phase,r.revision,r.reason,r.created_at,r.updated_at
 FROM requests r JOIN sessions s ON s.id=r.session_id";

impl Authority {
    pub fn list(
        &mut self,
        entries: Entries,
        offset: u32,
        now: Timestamp,
    ) -> Result<Value, StorageError> {
        self.list_filtered(entries, offset, None, now)
    }

    pub fn list_filtered(
        &mut self,
        entries: Entries,
        offset: u32,
        status: Option<&str>,
        now: Timestamp,
    ) -> Result<Value, StorageError> {
        if status.is_some_and(|value| {
            !matches!(
                value,
                "pending" | "approved" | "consumed" | "denied" | "revoked" | "expired"
            )
        }) {
            return Err(StorageError::State);
        }
        if offset > self.context.max_records {
            return Err(StorageError::Limits);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        touch(&tx, &self.context, &self.journal, now)?;
        let values = {
            let mut query = tx.prepare(&format!(
                "{SELECT} WHERE {} AND (?2 IS NULL OR r.approval=?2) ORDER BY r.created_at DESC,r.id LIMIT 15 OFFSET ?1",
                entries.filter()
            ))?;
            query
                .query_map(params![offset, status], entry)?
                .collect::<Result<Vec<_>, _>>()?
        };
        tx.commit()?;
        let next = (values.len() == 15).then_some(offset + 15);
        Ok(json!({"entries": values, "next_offset": next}))
    }

    pub fn show(
        &mut self,
        entries: Entries,
        id: &RequestId,
        now: Timestamp,
    ) -> Result<Value, StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let session = touch(&tx, &self.context, &self.journal, now)?;
        let value = tx
            .query_row(
                &format!("{SELECT} WHERE {} AND r.id=?1", entries.filter()),
                [id.to_string()],
                entry,
            )
            .optional()?;
        let history = {
            let mut query = tx.prepare(
                "SELECT state,actor,at FROM approval_events WHERE request_id=?1 ORDER BY at,rowid",
            )?;
            query.query_map([id.to_string()], |row| Ok(json!({
                "state":row.get::<_,String>(0)?, "actor":row.get::<_,String>(1)?, "at":row.get::<_,i64>(2)?,
            })))?.collect::<Result<Vec<_>,_>>()?
        };
        tx.commit()?;
        let mut value = value.ok_or(StorageError::State)?;
        value["events"] = json!(history);
        value["session_revision"] = json!(session.revision);
        Ok(value)
    }

    pub fn review(
        &mut self,
        id: &RequestId,
        digest: &str,
        action: ReviewAction,
        now: Timestamp,
    ) -> Result<Value, StorageError> {
        self.review_bound(id, digest, action, None, now)
    }

    pub fn review_bound(
        &mut self,
        id: &RequestId,
        digest: &str,
        action: ReviewAction,
        expected_revision: Option<i64>,
        now: Timestamp,
    ) -> Result<Value, StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let session = touch(&tx, &self.context, &self.journal, now)?;
        if expected_revision.is_some_and(|expected| expected != session.revision)
            || Workflow::load(&tx)?.is_some_and(|state| !state.status.permits_dispatch())
        {
            tx.commit()?;
            return Err(StorageError::State);
        }
        let (from, to, change) = match action {
            ReviewAction::Approve => ("pending", "approved", ApprovalChange::Approved),
            ReviewAction::Deny => ("pending", "denied", ApprovalChange::Denied),
            ReviewAction::Revoke => ("approved", "revoked", ApprovalChange::Revoked),
        };
        let affected = tx.execute(
            "UPDATE requests SET approval=?1,updated_at=?2 WHERE id=?3 AND lower(hex(digest))=?4
               AND approval=?5 AND approval_expires>?2 AND phase='unreserved'",
            params![to, session.last_seen, id.to_string(), digest, from],
        )?;
        if affected == 1 {
            event(
                &tx,
                &self.journal,
                &id.to_string(),
                change,
                "operator",
                session.last_seen,
            )?;
        }
        // Commit observed expiry even when the requested review transition was unavailable.
        tx.commit()?;
        if affected != 1 {
            return Err(StorageError::State);
        }
        Ok(json!({"id": id, "approval": to}))
    }
}

fn entry(row: &Row<'_>) -> rusqlite::Result<Value> {
    let decode = |column: usize| -> rusqlite::Result<Value> {
        let text: String = row.get(column)?;
        serde_json::from_str(&text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                column,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
    };
    let approval: String = row.get(9)?;
    Ok(json!({
        "id":row.get::<_,String>(0)?, "session":row.get::<_,String>(1)?, "contract":row.get::<_,String>(2)?,
        "configuration":row.get::<_,String>(3)?, "digest":row.get::<_,String>(4)?,
        "binding":decode(5)?, "flow":decode(6)?, "argument_names":decode(7)?, "fingerprint":row.get::<_,String>(8)?,
        "approval_rule":(approval!="none").then_some("exact_selector_approval"), "approval":approval,
        "approval_expires":row.get::<_,Option<i64>>(10)?, "phase":row.get::<_,String>(11)?,
        "revision":row.get::<_,Option<i64>>(12)?, "reason":row.get::<_,Option<String>>(13)?,
        "created_at":row.get::<_,i64>(14)?, "updated_at":row.get::<_,i64>(15)?,
    }))
}

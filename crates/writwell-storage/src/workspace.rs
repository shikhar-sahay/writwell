use crate::{Authority, StorageError, evidence::read_head};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use writwell_contract::Verdict;
use writwell_core::{RequestId, SessionId, Timestamp};
use writwell_evidence::{Checkpoint, Execution, MAX_RECEIPT_BYTES, MAX_RECEIPTS, Receipt, decode};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Activation,
    Session,
    Authorization,
    Approval,
    Execution,
    WorkflowV1,
    WorkflowDeniedV1,
    ManagementV1,
    ManagementDeniedV1,
    ContextV1,
}

impl EventKind {
    fn name(self) -> &'static str {
        match self {
            Self::Activation => "activation",
            Self::Session => "session",
            Self::Authorization => "authorization",
            Self::Approval => "approval",
            Self::Execution => "execution",
            Self::WorkflowV1 => "workflow_v1",
            Self::WorkflowDeniedV1 => "workflow_denied_v1",
            Self::ManagementV1 => "management_v1",
            Self::ManagementDeniedV1 => "management_denied_v1",
            Self::ContextV1 => "context_v1",
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptQuery {
    #[serde(default)]
    pub after: u32,
    pub through: Option<u32>,
    pub kind: Option<EventKind>,
    pub request: Option<RequestId>,
    pub session: Option<SessionId>,
    pub verdict: Option<Verdict>,
    pub outcome: Option<Execution>,
    pub from: Option<u64>,
    pub until: Option<u64>,
}

impl Authority {
    pub fn workstation_status(&mut self, now: Timestamp) -> Result<Value, StorageError> {
        let session = self.status(now)?;
        let db = &self.db.conn;
        let head = read_head(db)?;
        let (observed, rejected): (u32, u32) = db.query_row(
            "SELECT count(CASE WHEN phase='success' THEN 1 END), count(CASE WHEN phase='rejected' THEN 1 END) FROM requests",
            [], |row| Ok((row.get(0)?,row.get(1)?)),
        )?;
        let first: Vec<u8> = db.query_row(
            "SELECT receipt FROM evidence_receipts WHERE sequence=1",
            [],
            |row| row.get(0),
        )?;
        let first: Receipt = decode(&first, MAX_RECEIPT_BYTES, 150)?;
        let first_confidential = if session.get("workflow").is_some() {
            db.query_row(
                "SELECT id FROM requests WHERE revision IS NOT NULL
                 AND json_extract(flow,'$.classification') IN ('confidential','restricted')
                 ORDER BY revision LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        } else {
            None
        };
        let contexts = self.contexts.as_ref().map(|context| {
            use writwell_evidence::contexts::{Lifecycle, Phase};
            let active = |session: &writwell_evidence::contexts::Session| {
                session.status == Lifecycle::Active && now < session.expires_at
            };
            let sessions = context.sessions.values().filter(|session| active(session)).count();
            let workflows = context.workflows.values().filter(|workflow| {
                workflow.status == Lifecycle::Active && context.sessions.get(&workflow.session).is_some_and(active)
            }).count();
            let pending = context.requests.values().filter(|request| {
                request.phase == Phase::Pending && now < request.expires_at
                    && context.sessions.get(&request.binding.session).is_some_and(active)
            }).count();
            json!({"active_sessions":sessions,"active_workflows":workflows,"unexpired_pending_requests":pending})
        });
        Ok(json!({
            "session":session,
            "context_counts":contexts,
            "first_confidential_reservation":first_confidential, "observed_success":observed, "rejected_records":rejected,
            "evidence":{"head":head,"chain":self.journal.id,"key":self.public_key(),"activation":first.event,"capture":self.journal.capture},
            "storage":{"status":"ready","schema":crate::database::VERSION,"sqlite":crate::sqlite_version()},
            "observed_at":now,
        }))
    }

    pub fn receipts(&self, query: &ReceiptQuery) -> Result<Value, StorageError> {
        let sql_time = |value: Option<u64>| {
            value
                .map(i64::try_from)
                .transpose()
                .map_err(|_| StorageError::Limits)
        };
        let from = sql_time(query.from)?;
        let until = sql_time(query.until)?;
        if matches!((from,until), (Some(start),Some(end)) if start > end) {
            return Err(StorageError::Limits);
        }
        if query.after > MAX_RECEIPTS as u32
            || query
                .through
                .is_some_and(|to| to <= query.after || to > MAX_RECEIPTS as u32)
        {
            return Err(StorageError::Limits);
        }
        // Gateway ownership serializes this query with evidence mutations.
        let head = read_head(&self.db.conn)?;
        let through = query
            .through
            .unwrap_or(head.sequence as u32)
            .min(head.sequence as u32);
        let field = |value: Value| value.as_str().map(str::to_owned);
        let verdict = field(json!(query.verdict));
        let outcome = field(json!(query.outcome));
        let mut statement = self.db.conn.prepare(
            "SELECT receipt FROM evidence_receipts WHERE sequence>?1 AND sequence<=?2
             AND (?3 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.event.kind')=?3)
             AND (?4 IS NULL OR coalesce(json_extract(CAST(receipt AS TEXT),'$.event.request.id'),
                 json_extract(CAST(receipt AS TEXT),'$.event.request'))=?4)
             AND (?5 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.body.context.session')=?5)
             AND (?6 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.event.verdict')=?6)
             AND (?7 IS NULL OR (json_extract(CAST(receipt AS TEXT),'$.event.kind')='execution'
                AND json_extract(CAST(receipt AS TEXT),'$.event.state')=?7))
             AND (?8 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.body.at')>=?8)
             AND (?9 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.body.at')<=?9)
             ORDER BY sequence LIMIT 9",
        )?;
        let rows = statement.query_map(
            params![
                query.after,
                through,
                query.kind.map(EventKind::name),
                query.request.as_ref().map(ToString::to_string),
                query.session.as_ref().map(ToString::to_string),
                verdict,
                outcome,
                from,
                until
            ],
            |row| row.get::<_, Vec<u8>>(0),
        )?;
        let mut receipts = Vec::new();
        for raw in rows {
            receipts.push(decode::<Receipt>(&raw?, MAX_RECEIPT_BYTES, 150)?);
        }
        let has_more = receipts.len() > 8;
        receipts.truncate(8);
        let next = receipts
            .last()
            .filter(|_| has_more)
            .map(|last| last.body.sequence);
        Ok(json!({"receipts":receipts,"head":head,"through":through,"next":next}))
    }

    pub fn workstation_checkpoint(&self, now: Timestamp) -> Result<Checkpoint, StorageError> {
        self.journal.head_checkpoint(&self.db.conn, now)
    }
}

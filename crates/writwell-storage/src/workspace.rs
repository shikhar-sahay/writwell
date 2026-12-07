use crate::{Authority, StorageError, evidence::read_head};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use writwell_core::{RequestId, Timestamp};
use writwell_evidence::{Checkpoint, MAX_RECEIPT_BYTES, MAX_RECEIPTS, Receipt, decode};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Activation,
    Session,
    Authorization,
    Approval,
    Execution,
}

impl EventKind {
    fn name(self) -> &'static str {
        match self {
            Self::Activation => "activation",
            Self::Session => "session",
            Self::Authorization => "authorization",
            Self::Approval => "approval",
            Self::Execution => "execution",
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
        Ok(json!({
            "session":session, "observed_success":observed, "rejected_records":rejected,
            "evidence":{"head":head,"chain":self.journal.id,"key":self.public_key(),"activation":first.event,"capture":self.journal.capture},
            "storage":{"status":"ready","schema":2,"sqlite":crate::sqlite_version()},
            "observed_at":now,
        }))
    }

    pub fn workstation_contract(&self) -> Result<Value, StorageError> {
        let canonical: Value = serde_json::from_slice(self.context.contract.canonical_json())
            .map_err(|_| StorageError::Corrupt)?;
        Ok(
            json!({"compiled":canonical,"digest":self.context.contract.digest(),"session":self.context.session}),
        )
    }

    pub fn receipts(&self, query: &ReceiptQuery) -> Result<Value, StorageError> {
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
        let mut statement = self.db.conn.prepare(
            "SELECT receipt FROM evidence_receipts WHERE sequence>?1 AND sequence<=?2
             AND (?3 IS NULL OR json_extract(CAST(receipt AS TEXT),'$.event.kind')=?3)
             AND (?4 IS NULL OR coalesce(json_extract(CAST(receipt AS TEXT),'$.event.request.id'),
                 json_extract(CAST(receipt AS TEXT),'$.event.request'))=?4)
             ORDER BY sequence LIMIT 9",
        )?;
        let rows = statement.query_map(
            params![
                query.after,
                through,
                query.kind.map(EventKind::name),
                query.request.as_ref().map(ToString::to_string)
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

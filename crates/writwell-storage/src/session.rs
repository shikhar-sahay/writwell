use crate::{Database, StorageError};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;
use writwell_contract::{CompiledContract, SessionCheckpoint, SessionSnapshot};
use writwell_core::{Classification, SessionId, Timestamp};

#[derive(Clone)]
pub struct Context {
    pub contract: Arc<CompiledContract>,
    pub session: SessionId,
    pub configuration: [u8; 32],
    pub approval_seconds: u64,
    pub max_records: u32,
}

pub struct Authority {
    pub(crate) db: Database,
    pub(crate) context: Context,
}

#[derive(Serialize)]
pub(crate) struct State {
    pub(crate) created: i64,
    pub(crate) expires: i64,
    pub(crate) last_seen: i64,
    pub(crate) revision: i64,
    pub(crate) budget: u32,
    pub(crate) consumed: u32,
    pub(crate) classification: Classification,
    pub(crate) terminated: Option<i64>,
}

impl Authority {
    pub fn initialize(
        mut db: Database,
        context: Context,
        at: Timestamp,
    ) -> Result<Self, StorageError> {
        let start = SessionSnapshot::initial(&context.contract, context.session.clone(), at)
            .map_err(|_| StorageError::Limits)?;
        let transaction = db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO sessions(singleton,id,contract,configuration,created_at,expires_at,last_seen,budget)
               VALUES (1,?1,?2,?3,?4,?5,?4,?6)",
            params![context.session.to_string(), context.contract.digest().to_string(), context.configuration.as_slice(),
                sql_at(at)?, sql_at(start.expires_at())?, context.contract.policy().session().budget().max_dispatches()],
        )?;
        transaction.commit()?;
        Self::open(db, context)
    }

    pub fn open(db: Database, context: Context) -> Result<Self, StorageError> {
        let state = load(&db.conn, &context)?;
        state.snapshot(&context)?;
        let (records, recorded, largest, minimum_class, maximum_class): (u32, u32, i64, i64, i64) = db.conn.query_row(
            "WITH labels AS (SELECT revision, CASE WHEN revision IS NULL THEN NULL
              ELSE CASE json_extract(flow,'$.classification') WHEN 'public' THEN 0 WHEN 'internal' THEN 1
                   WHEN 'confidential' THEN 2 WHEN 'restricted' THEN 3 ELSE -1 END END AS class FROM requests)
              SELECT count(*),count(revision),coalesce(max(revision),0),coalesce(min(class),0),coalesce(max(class),0) FROM labels",
            [], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?)),
        )?;
        if state.consumed != recorded
            || largest > state.revision
            || records > context.max_records
            || minimum_class < 0
            || maximum_class != i64::from(state.classification as u8)
        {
            return Err(StorageError::Corrupt);
        }
        Ok(Self { db, context })
    }

    pub fn verifier(&self) -> Result<Option<[u8; 32]>, StorageError> {
        let key: Option<Vec<u8>> = self
            .db
            .conn
            .query_row(
                "SELECT verifier FROM authority WHERE singleton=1 AND role='operator'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        key.map(|key| key.try_into().map_err(|_| StorageError::Corrupt))
            .transpose()
    }

    pub fn set_verifier(&mut self, key: [u8; 32], rotate: bool) -> Result<(), StorageError> {
        let transaction = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let affected = if rotate {
            transaction.execute(
                "UPDATE authority SET verifier=?1 WHERE singleton=1 AND role='operator'",
                [key.as_slice()],
            )?
        } else {
            transaction.execute(
                "INSERT INTO authority VALUES(1,'operator',?1)",
                [key.as_slice()],
            )?
        };
        if affected != 1 {
            return Err(StorageError::State);
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn status(&mut self, at: Timestamp) -> Result<Value, StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        let status = if state.terminated.is_some() {
            "terminated"
        } else if state.last_seen >= state.expires {
            "expired"
        } else {
            "active"
        };
        let incomplete: u32 = tx.query_row(
            "SELECT count(*) FROM requests WHERE phase IN ('reserved','attempted')",
            [],
            |row| row.get(0),
        )?;
        let unknown: u32 = tx.query_row("SELECT count(*) FROM requests WHERE phase IN ('protocol_error','timed_out','cancelled_unknown','connection_unknown','recovered_unknown')", [], |row| row.get(0))?;
        let pending: u32 = tx.query_row(
            "SELECT count(*) FROM requests WHERE approval='pending'",
            [],
            |row| row.get(0),
        )?;
        let result = json!({
            "session": self.context.session, "contract": self.context.contract.digest(),
            "status": status, "revision": state.revision, "expires_at": state.expires,
            "consumed": state.consumed, "budget": state.budget, "remaining": state.budget - state.consumed,
            "confidentiality": state.classification, "pending": pending, "incomplete": incomplete, "unknown": unknown,
        });
        tx.commit()?;
        Ok(result)
    }

    pub fn terminate(&mut self, at: Timestamp) -> Result<(), StorageError> {
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, at)?;
        if state.terminated.is_some() || state.expires <= sql_at(at)? {
            tx.commit()?;
            return Err(StorageError::State);
        }
        tx.execute(
            "UPDATE sessions SET terminated_at=?1,revision=?2 WHERE singleton=1",
            params![sql_at(at)?, next(state.revision)?],
        )?;
        expire(&tx, sql_at(at)?, true)?;
        tx.commit()?;
        Ok(())
    }
}

impl State {
    pub(crate) fn snapshot(&self, context: &Context) -> Result<SessionSnapshot, StorageError> {
        SessionSnapshot::restore(
            &context.contract,
            context.session.clone(),
            from_sql_time(self.created)?,
            SessionCheckpoint {
                time: from_sql_time(self.last_seen)?,
                revision: self
                    .revision
                    .try_into()
                    .map_err(|_| StorageError::Corrupt)?,
                consumed: self.consumed,
                confidentiality: self.classification,
                terminated_at: self.terminated.map(from_sql_time).transpose()?,
            },
        )
        .filter(|snapshot| sql_at(snapshot.expires_at()).ok() == Some(self.expires))
        .ok_or(StorageError::Corrupt)
    }
}

type SessionRow = (
    String,
    String,
    Vec<u8>,
    i64,
    i64,
    i64,
    i64,
    u32,
    u32,
    u8,
    Option<i64>,
);

pub(crate) fn load(connection: &Connection, context: &Context) -> Result<State, StorageError> {
    let (id, contract, settings, created, expires, last_seen, revision, budget, consumed, label, terminated): SessionRow =
        connection.query_row(
            "SELECT id,contract,configuration,created_at,expires_at,last_seen,revision,budget,consumed,classification,terminated_at
               FROM sessions WHERE singleton=1", [], |row| Ok((
                row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?,
                row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?, row.get(10)?,
            )),
        )?;
    if id != context.session.to_string()
        || contract != context.contract.digest().to_string()
        || settings != context.configuration
        || budget
            != context
                .contract
                .policy()
                .session()
                .budget()
                .max_dispatches()
    {
        return Err(StorageError::Incompatible);
    }
    let classification = match label {
        0 => Classification::Public,
        1 => Classification::Internal,
        2 => Classification::Confidential,
        3 => Classification::Restricted,
        _ => return Err(StorageError::Corrupt),
    };
    Ok(State {
        created,
        expires,
        last_seen,
        revision,
        budget,
        consumed,
        classification,
        terminated,
    })
}

pub(crate) fn touch(
    tx: &Transaction<'_>,
    context: &Context,
    at: Timestamp,
) -> Result<State, StorageError> {
    let mut state = load(tx, context)?;
    let now = sql_at(at)?;
    if now < state.last_seen {
        return Err(StorageError::Clock);
    }
    if state.last_seen < state.expires && now >= state.expires && state.terminated.is_none() {
        state.revision = next(state.revision)?;
    }
    state.last_seen = now;
    tx.execute(
        "UPDATE sessions SET last_seen=?1,revision=?2 WHERE singleton=1",
        params![state.last_seen, state.revision],
    )?;
    expire(tx, now, state.terminated.is_some() || now >= state.expires)?;
    Ok(state)
}

fn expire(tx: &Transaction<'_>, now: i64, inactive: bool) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO approval_events SELECT id,'expired','gateway',?1 FROM requests
         WHERE approval IN ('pending','approved') AND (?2 OR approval_expires<=?1)",
        params![now, inactive],
    )?;
    tx.execute(
        "UPDATE requests SET approval='expired',updated_at=?1 WHERE approval IN ('pending','approved')
         AND (?2 OR approval_expires<=?1)", params![now, inactive],
    )?;
    Ok(())
}

pub(crate) fn next(value: i64) -> Result<i64, StorageError> {
    value.checked_add(1).ok_or(StorageError::Limits)
}

pub(crate) fn sql_at(time: Timestamp) -> Result<i64, StorageError> {
    time.0.try_into().map_err(|_| StorageError::Limits)
}

fn from_sql_time(time: i64) -> Result<Timestamp, StorageError> {
    time.try_into()
        .map(Timestamp)
        .map_err(|_| StorageError::Corrupt)
}

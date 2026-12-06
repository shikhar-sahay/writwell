use crate::{CompiledContract, Decision, ReasonCode, Verdict, decision::inactive_reason, evaluate};
use serde::Serialize;
use std::{
    collections::{HashMap, hash_map::Entry},
    error::Error,
    fmt,
    num::NonZeroUsize,
    sync::{Arc, Mutex, MutexGuard},
};
use writwell_core::{Classification, ContractDigest, Request, RequestId, SessionId, Timestamp};

/// An immutable input to pure policy evaluation at a particular revision.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SessionSnapshot {
    pub(crate) id: SessionId,
    pub(crate) contract_digest: ContractDigest,
    pub(crate) created_at: Timestamp,
    pub(crate) expires_at: Timestamp,
    pub(crate) as_of: Timestamp,
    pub(crate) revision: u64,
    pub(crate) reserved_dispatches: u32,
    pub(crate) confidentiality: Classification,
    pub(crate) terminated_at: Option<Timestamp>,
}

/// Pure accounting for a reservation already authorized by the caller's policy and approval checks.
pub struct ReservationCounters {
    pub revision: u64,
    pub consumed: u32,
    pub confidentiality: Classification,
}

pub fn reservation_counters(
    revision: u64,
    consumed: u32,
    confidentiality: Classification,
    request: &Request,
) -> Option<ReservationCounters> {
    Some(ReservationCounters {
        revision: revision.checked_add(1)?,
        consumed: consumed.checked_add(1)?,
        confidentiality: confidentiality.max(request.flow.classification()),
    })
}

pub struct SessionCheckpoint {
    pub time: Timestamp,
    pub revision: u64,
    pub consumed: u32,
    pub confidentiality: Classification,
    pub terminated_at: Option<Timestamp>,
}

impl SessionSnapshot {
    /// Derive the initial snapshot for offline evaluation. Mutation uses a registered session.
    pub fn initial(
        contract: &CompiledContract,
        id: SessionId,
        created_at: Timestamp,
    ) -> Result<Self, SessionError> {
        let expires_at = created_at
            .0
            .checked_add(u64::from(
                contract.policy().session().max_duration_seconds(),
            ))
            .map(Timestamp)
            .ok_or(SessionError::TimestampOverflow)?;
        Ok(Self {
            id,
            contract_digest: contract.digest(),
            created_at,
            expires_at,
            as_of: created_at,
            revision: 0,
            reserved_dispatches: 0,
            confidentiality: Classification::Public,
            terminated_at: None,
        })
    }

    /// Rebuild a policy input from a validated durable checkpoint.
    pub fn restore(
        contract: &CompiledContract,
        id: SessionId,
        created_at: Timestamp,
        checkpoint: SessionCheckpoint,
    ) -> Option<Self> {
        let initial = Self::initial(contract, id, created_at).ok()?;
        if checkpoint.time < created_at
            || checkpoint.revision < u64::from(checkpoint.consumed)
            || checkpoint.consumed > contract.policy().session().budget().max_dispatches()
            || checkpoint.terminated_at.is_some_and(|at| {
                at < created_at || at > checkpoint.time || at >= initial.expires_at
            })
        {
            return None;
        }
        Some(Self {
            as_of: checkpoint.time,
            revision: checkpoint.revision,
            reserved_dispatches: checkpoint.consumed,
            confidentiality: checkpoint.confidentiality,
            terminated_at: checkpoint.terminated_at,
            ..initial
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn reserved_dispatches(&self) -> u32 {
        self.reserved_dispatches
    }

    pub fn confidentiality(&self) -> Classification {
        self.confidentiality
    }

    pub fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    pub fn terminated_at(&self) -> Option<Timestamp> {
        self.terminated_at
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionError {
    TimestampOverflow,
    StateUnavailable,
    SessionIdInUse,
    StoreFull,
    StaleRevision,
    DuplicateRequest,
    ConflictingRequestId,
    ArithmeticOverflow,
    Inactive(ReasonCode),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimestampOverflow => f.write_str("session expiry exceeds the timestamp range"),
            Self::StateUnavailable => f.write_str("session state is unavailable"),
            Self::SessionIdInUse => f.write_str("session identifier is already registered"),
            Self::StoreFull => f.write_str("session store is at capacity"),
            Self::StaleRevision => f.write_str("session revision is stale"),
            Self::DuplicateRequest => f.write_str("request already reserved budget"),
            Self::ConflictingRequestId => {
                f.write_str("request identifier is bound to another request")
            }
            Self::ArithmeticOverflow => f.write_str("session counter overflow"),
            Self::Inactive(reason) => write!(f, "session cannot transition ({reason:?})"),
        }
    }
}

impl Error for SessionError {}

/// Single-process session registry. Identities remain registered after expiry or termination.
pub struct SessionStore {
    sessions: Mutex<HashMap<SessionId, Arc<Session>>>,
    capacity: NonZeroUsize,
}

impl SessionStore {
    pub fn new(capacity: NonZeroUsize) -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            capacity,
        }
    }

    pub fn create(
        &self,
        contract: Arc<CompiledContract>,
        id: SessionId,
        created_at: Timestamp,
    ) -> Result<Arc<Session>, SessionError> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| SessionError::StateUnavailable)?;
        let at_capacity = sessions.len() >= self.capacity.get();
        let entry = match sessions.entry(id.clone()) {
            Entry::Occupied(_) => return Err(SessionError::SessionIdInUse),
            Entry::Vacant(entry) if !at_capacity => entry,
            Entry::Vacant(_) => return Err(SessionError::StoreFull),
        };
        let snapshot = SessionSnapshot::initial(&contract, id, created_at)?;
        let session = Arc::new(Session {
            contract,
            state: Mutex::new(SessionState {
                snapshot,
                requests: HashMap::new(),
            }),
        });
        entry.insert(Arc::clone(&session));
        Ok(session)
    }

    pub fn get(&self, id: &SessionId) -> Result<Option<Arc<Session>>, SessionError> {
        let sessions = self
            .sessions
            .lock()
            .map_err(|_| SessionError::StateUnavailable)?;
        Ok(sessions.get(id).cloned())
    }
}

pub struct Session {
    contract: Arc<CompiledContract>,
    state: Mutex<SessionState>,
}

struct SessionState {
    snapshot: SessionSnapshot,
    requests: HashMap<RequestId, Request>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Reservation {
    pub contract_digest: ContractDigest,
    pub session_id: SessionId,
    pub request_id: RequestId,
    pub session_revision: u64,
    pub reserved_at: Timestamp,
}

#[derive(Debug, Eq, PartialEq)]
pub enum ReservationOutcome {
    Reserved(Reservation),
    Rejected(Decision),
}

impl Session {
    pub fn snapshot(&self) -> Result<SessionSnapshot, SessionError> {
        Ok(self.lock()?.snapshot.clone())
    }

    /// Compare state, evaluate and reserve a dispatch slot as one state transition.
    pub fn reserve(
        &self,
        request: &Request,
        expected_revision: u64,
        at: Timestamp,
    ) -> Result<ReservationOutcome, SessionError> {
        let mut state = self.lock()?;
        if let Some(previous) = state.requests.get(&request.id) {
            return Err(if previous == request {
                SessionError::DuplicateRequest
            } else {
                SessionError::ConflictingRequestId
            });
        }
        if state.snapshot.revision != expected_revision {
            return Err(SessionError::StaleRevision);
        }

        observe_expiration(&mut state.snapshot, at)?;
        let decision = evaluate(&self.contract, &state.snapshot, request, at);
        if decision.verdict() != Verdict::Allow {
            return Ok(ReservationOutcome::Rejected(decision));
        }

        let snapshot = &state.snapshot;
        let accounting = reservation_counters(
            snapshot.revision,
            snapshot.reserved_dispatches,
            snapshot.confidentiality,
            request,
        )
        .ok_or(SessionError::ArithmeticOverflow)?;
        let session_revision = accounting.revision;
        let reservation = Reservation {
            contract_digest: snapshot.contract_digest,
            session_id: snapshot.id.clone(),
            request_id: request.id.clone(),
            session_revision,
            reserved_at: at,
        };
        state.requests.insert(request.id.clone(), request.clone());
        state.snapshot.reserved_dispatches = accounting.consumed;
        state.snapshot.revision = session_revision;
        state.snapshot.as_of = at;
        state.snapshot.confidentiality = accounting.confidentiality;
        Ok(ReservationOutcome::Reserved(reservation))
    }

    pub fn terminate(
        &self,
        expected_revision: u64,
        at: Timestamp,
    ) -> Result<SessionSnapshot, SessionError> {
        let mut state = self.lock()?;
        let snapshot = &mut state.snapshot;
        if snapshot.revision != expected_revision {
            return Err(SessionError::StaleRevision);
        }
        observe_expiration(snapshot, at)?;
        if let Some(reason) = inactive_reason(snapshot, at) {
            return Err(SessionError::Inactive(reason));
        }
        snapshot.revision = next_revision(snapshot)?;
        snapshot.as_of = at;
        snapshot.terminated_at = Some(at);
        Ok(snapshot.clone())
    }

    fn lock(&self) -> Result<MutexGuard<'_, SessionState>, SessionError> {
        self.state
            .lock()
            .map_err(|_| SessionError::StateUnavailable)
    }
}

fn observe_expiration(snapshot: &mut SessionSnapshot, at: Timestamp) -> Result<(), SessionError> {
    if snapshot.terminated_at.is_none()
        && snapshot.as_of < snapshot.expires_at
        && at >= snapshot.expires_at
    {
        snapshot.revision = next_revision(snapshot)?;
        snapshot.as_of = snapshot.expires_at;
    }
    Ok(())
}

fn next_revision(snapshot: &SessionSnapshot) -> Result<u64, SessionError> {
    snapshot
        .revision
        .checked_add(1)
        .ok_or(SessionError::ArithmeticOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile;
    use writwell_core::{DataFlow, Selector};

    #[test]
    fn revision_overflow_preserves_entire_state() {
        let contract = Arc::new(
            compile(include_bytes!(
                "../../../contracts/examples/local-read.yaml"
            ))
            .unwrap(),
        );
        let store = SessionStore::new(NonZeroUsize::MIN);
        let session = store
            .create(contract, "test".parse().unwrap(), Timestamp(0))
            .unwrap();
        session.lock().unwrap().snapshot.revision = u64::MAX;
        let original = session.snapshot().unwrap();
        let request = Request {
            id: "request".parse().unwrap(),
            selector: Selector {
                server: "project-fs".parse().unwrap(),
                tool: "read_text_file".parse().unwrap(),
                action: "read".parse().unwrap(),
                resource: "notes/overview.txt".parse().unwrap(),
            },
            flow: DataFlow::Local {
                classification: Classification::Restricted,
            },
        };
        assert_eq!(
            session.reserve(&request, u64::MAX, Timestamp(1)),
            Err(SessionError::ArithmeticOverflow),
        );
        assert_eq!(
            session.terminate(u64::MAX, Timestamp(1)),
            Err(SessionError::ArithmeticOverflow),
        );
        assert_eq!(session.snapshot().unwrap(), original);
        assert!(session.lock().unwrap().requests.is_empty());
    }
}

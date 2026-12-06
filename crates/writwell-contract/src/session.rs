use crate::CompiledContract;
use serde::Serialize;
use std::{error::Error, fmt};
use writwell_core::{Classification, ContractDigest, SessionId, Timestamp};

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

impl SessionSnapshot {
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
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimestampOverflow => f.write_str("session expiry exceeds the timestamp range"),
        }
    }
}

impl Error for SessionError {}

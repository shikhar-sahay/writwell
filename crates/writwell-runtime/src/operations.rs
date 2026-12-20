//! Local process observations. This module has no dispatch or authority interface.

use crate::upstream::UpstreamError;
use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    time::Instant,
};
use writwell_storage::StorageError;

const RECENT_EVENTS: usize = 32;
// JSON clients can represent every counter exactly.
const MAX_COUNTER: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Category {
    Starting,
    AuthorityOpened,
    ListenerBound,
    Ready,
    Draining,
    Stopped,
    ShutdownFailure,
    InvalidConfiguration,
    OwnershipConflict,
    StatePermissions,
    StorageFailure,
    SigningFailure,
    AuthenticationRequired,
    AuthorizationDenied,
    ApprovalRequired,
    ApprovalReviewed,
    RevocationCommitted,
    ConfigurationValidated,
    ConfigurationSelected,
    BudgetExhausted,
    ResourceLimit,
    SchemaMismatch,
    ExecutableIdentityMismatch,
    UpstreamStartupFailure,
    EndpointAdmissionFailure,
    TlsTrustFailure,
    UpstreamAuthenticationFailure,
    UpstreamConnectionFailure,
    ProtocolIncompatibility,
    RequestTimeout,
    ResponseValidationFailure,
    ReservationCommitted,
    DispatchAttempted,
    OutcomeRecorded,
    AmbiguousOutcome,
    RecoveredUnknown,
    EvidenceFailure,
    Unclassified,
}

impl From<UpstreamError> for Category {
    fn from(error: UpstreamError) -> Self {
        match error {
            UpstreamError::Startup | UpstreamError::ExecutableInput => Self::UpstreamStartupFailure,
            UpstreamError::ExecutableIdentity => Self::ExecutableIdentityMismatch,
            UpstreamError::Endpoint => Self::EndpointAdmissionFailure,
            UpstreamError::Credential => Self::UpstreamAuthenticationFailure,
            UpstreamError::TlsTrust => Self::TlsTrustFailure,
            UpstreamError::Timeout => Self::RequestTimeout,
            UpstreamError::Protocol | UpstreamError::RemoteError | UpstreamError::InputRequired => {
                Self::ProtocolIncompatibility
            }
            UpstreamError::Exited | UpstreamError::Transport => Self::UpstreamConnectionFailure,
            UpstreamError::Shutdown => Self::ShutdownFailure,
        }
    }
}

impl From<&StorageError> for Category {
    fn from(error: &StorageError) -> Self {
        match error {
            StorageError::Owned => Self::OwnershipConflict,
            StorageError::UnsafePath => Self::StatePermissions,
            StorageError::Incompatible => Self::InvalidConfiguration,
            StorageError::Signing => Self::SigningFailure,
            StorageError::Evidence(_) | StorageError::EvidencePersistence => Self::EvidenceFailure,
            StorageError::Limits => Self::ResourceLimit,
            StorageError::Io(_)
            | StorageError::Sql(_)
            | StorageError::Durability
            | StorageError::Corrupt => Self::StorageFailure,
            StorageError::Clock | StorageError::State => Self::Unclassified,
        }
    }
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct Event {
    category: Category,
    uptime_seconds: u64,
}

#[derive(Default, Serialize)]
pub(crate) struct DurationSummary {
    samples: u32,
    total_millis: u64,
    max_millis: u32,
}

#[derive(Serialize)]
pub(crate) struct Operations {
    #[serde(skip)]
    started: Instant,
    counters: BTreeMap<Category, u32>,
    recent: VecDeque<Event>,
    attempted_dispatch_duration: DurationSummary,
}

impl Default for Operations {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            counters: BTreeMap::new(),
            recent: VecDeque::new(),
            attempted_dispatch_duration: DurationSummary::default(),
        }
    }
}

impl Operations {
    pub(crate) fn uptime(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub(crate) fn record(&mut self, category: Category, count: u32) -> Event {
        let seen = self.counters.entry(category).or_default();
        *seen = seen.saturating_add(count);
        let event = Event {
            category,
            uptime_seconds: self.uptime(),
        };
        if self.recent.len() == RECENT_EVENTS {
            self.recent.pop_front();
        }
        self.recent.push_back(event);
        event
    }

    pub(crate) fn dispatch_duration(&mut self, millis: u128) {
        let summary = &mut self.attempted_dispatch_duration;
        if summary.samples < MAX_COUNTER {
            let millis = u32::try_from(millis).unwrap_or(u32::MAX);
            summary.samples += 1;
            summary.total_millis = summary
                .total_millis
                .saturating_add(u64::from(millis))
                .min((1 << 53) - 1);
            summary.max_millis = summary.max_millis.max(millis);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_only_bounded_allowlisted_observations() {
        let mut operations = Operations::default();
        operations.record(Category::OwnershipConflict, 1);
        for _ in 0..100 {
            operations.record(Category::AuthorizationDenied, 1);
        }
        operations.dispatch_duration(15);
        operations.dispatch_duration(25);
        let encoded = serde_json::to_value(operations).unwrap();
        assert_eq!(encoded["counters"]["ownership_conflict"], 1);
        assert_eq!(encoded["counters"]["authorization_denied"], 100);
        assert_eq!(encoded["recent"].as_array().unwrap().len(), RECENT_EVENTS);
        assert!(encoded["recent"].as_array().unwrap().iter().all(|event| {
            event.as_object().unwrap().len() == 2 && event["category"] == "authorization_denied"
        }));
        assert_eq!(encoded["attempted_dispatch_duration"]["total_millis"], 40);
        assert_eq!(encoded["attempted_dispatch_duration"]["max_millis"], 25);
    }
}

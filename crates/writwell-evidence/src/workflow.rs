use crate::{
    ApprovalChange, Bytes, Disposition, Error, Event, Execution, PolicyState, Receipt,
    SessionChange,
};
use std::collections::BTreeMap;
use writwell_contract::{Verdict, WorkflowState, reservation_counters};
use writwell_core::{Classification, RequestId, Timestamp};

#[derive(Clone, Copy)]
struct Approval {
    commitment: Bytes<32>,
    lifecycle: u64,
    expiry: Timestamp,
    change: ApprovalChange,
}

#[derive(Clone, Copy)]
struct Attempt {
    commitment: Bytes<32>,
    lifecycle: u64,
    revision: u64,
    outcome: Option<Execution>,
}

pub(crate) struct WorkflowHistory {
    policy: PolicyState,
    lifecycle: Option<(Bytes<32>, WorkflowState, u64, Timestamp)>,
    grants: BTreeMap<RequestId, Approval>,
    adjacent_grant: Option<(RequestId, ApprovalChange)>,
    attempts: BTreeMap<RequestId, Attempt>,
}

impl WorkflowHistory {
    pub(crate) fn new(policy: PolicyState, at: Timestamp) -> Result<Self, Error> {
        if policy.created_at != at
            || policy.as_of != at
            || policy.expires_at <= at
            || policy.revision != 0
            || policy.budget == 0
            || policy.consumed != 0
            || policy.confidentiality != Classification::Public
            || policy.terminated_at.is_some()
        {
            return Err(Error::Context);
        }
        Ok(Self {
            policy,
            lifecycle: None,
            grants: BTreeMap::new(),
            adjacent_grant: None,
            attempts: BTreeMap::new(),
        })
    }

    pub(crate) fn witness(&self) -> Option<(Bytes<32>, WorkflowState, u64, Timestamp)> {
        self.lifecycle
    }

    pub(crate) fn accept(
        &mut self,
        receipt: &Receipt,
        administrative_expiry: bool,
    ) -> Result<(), Error> {
        self.check(receipt, administrative_expiry)
            .ok_or(Error::Context)
    }

    fn check(&mut self, receipt: &Receipt, administrative_expiry: bool) -> Option<()> {
        let at = receipt.body.at;
        let before = PolicyState {
            as_of: at,
            ..self.policy
        };
        if self.adjacent_grant.is_some() && !matches!(receipt.event, Event::Authorization(_)) {
            return None;
        }
        if let Event::WorkflowV1 {
            identity,
            status,
            revision,
            state,
        } = &receipt.event
        {
            let valid = match self.lifecycle {
                None => {
                    receipt.body.sequence == 2
                        && *status == WorkflowState::Configured
                        && *revision == 0
                        && at == before.created_at
                }
                Some((old_id, old_status, old_revision, _)) => {
                    *identity == old_id
                        && old_status.can_transition_to(*status)
                        && old_revision.checked_add(1) == Some(*revision)
                }
            };
            if !valid
                || *state != before
                || (*status == WorkflowState::Expired) != (at >= before.expires_at)
            {
                return None;
            }
            self.lifecycle = Some((*identity, *status, *revision, at));
            return Some(());
        }
        let (_, status, lifecycle, _) = self.lifecycle?;
        let active = status.permits_dispatch() && at < before.expires_at;
        match &receipt.event {
            Event::WorkflowDeniedV1 {
                status: denied,
                revision,
                ..
            } => {
                if active
                    || *denied != status
                    || *revision != lifecycle
                    || (at >= before.expires_at && status.allows_expiry())
                {
                    return None;
                }
            }
            Event::Session { change, state } => {
                let expected = match change {
                    SessionChange::Expired
                        if at >= before.expires_at && self.policy.as_of < before.expires_at =>
                    {
                        PolicyState {
                            revision: before.revision.checked_add(1)?,
                            ..before
                        }
                    }
                    SessionChange::OperatorEnrolled | SessionChange::OperatorCredentialRotated
                        if at < before.expires_at || self.policy.as_of >= before.expires_at =>
                    {
                        before
                    }
                    _ => return None,
                };
                if expected != *state {
                    return None;
                }
                self.policy = *state;
            }
            Event::Authorization(event) => {
                if !active || event.before != before {
                    return None;
                }
                let previous = self.adjacent_grant.as_ref();
                if let Some((approval, _)) = previous
                    && event.approval.as_ref() != Some(approval)
                {
                    return None;
                }
                if let Some(approval) = &event.approval {
                    let grant = self.grants.get(approval)?;
                    if grant.commitment != event.request.commitment
                        || grant.lifecycle != lifecycle
                        || at >= grant.expiry
                        || event.verdict != Verdict::ApprovalRequired
                        || (grant.change == ApprovalChange::Pending
                            && event.disposition != Disposition::Pending)
                        || (grant.change == ApprovalChange::Consumed
                            && event.disposition != Disposition::Reserved)
                        || !matches!(
                            grant.change,
                            ApprovalChange::Pending | ApprovalChange::Consumed
                        )
                        || (grant.change == ApprovalChange::Consumed && previous.is_none())
                    {
                        return None;
                    }
                } else if event.disposition == Disposition::Pending
                    || (event.disposition == Disposition::Reserved
                        && event.verdict == Verdict::ApprovalRequired)
                {
                    return None;
                }
                let mut accepted_reservation = None;
                let expected = if event.disposition == Disposition::Reserved {
                    let id = event.reservation.as_ref()?;
                    if !matches!(event.verdict, Verdict::Allow | Verdict::ApprovalRequired)
                        || event.approval.as_ref().unwrap_or(&event.request.id) != id
                    {
                        return None;
                    }
                    let revision = before.revision.checked_add(1)?;
                    let consumed = before.consumed.checked_add(1)?;
                    let confidentiality = if let Some(request) = &event.request.metadata {
                        reservation_counters(
                            before.revision,
                            before.consumed,
                            before.confidentiality,
                            request,
                        )?
                        .confidentiality
                    } else {
                        event.after.confidentiality
                    };
                    if consumed > before.budget
                        || confidentiality < before.confidentiality
                        || self.attempts.contains_key(id)
                    {
                        return None;
                    }
                    accepted_reservation = Some((
                        id.clone(),
                        Attempt {
                            commitment: event.request.commitment,
                            lifecycle,
                            revision,
                            outcome: None,
                        },
                    ));
                    PolicyState {
                        revision,
                        consumed,
                        confidentiality,
                        ..before
                    }
                } else {
                    if event.reservation.is_some() {
                        return None;
                    }
                    before
                };
                if expected != event.after {
                    return None;
                }
                if let Some((id, reservation)) = accepted_reservation {
                    self.attempts.insert(id, reservation);
                }
                self.adjacent_grant = None;
                self.policy = event.after;
            }
            Event::Approval {
                request,
                commitment,
                change,
                expires_at,
            } => {
                let prior = self.grants.get(request);
                if *expires_at > before.expires_at
                    || prior.is_some_and(|grant| {
                        grant.commitment != *commitment || grant.expiry != *expires_at
                    })
                {
                    return None;
                }
                let valid = match (prior.map(|grant| grant.change), change) {
                    (None, ApprovalChange::Pending)
                    | (
                        Some(ApprovalChange::Pending),
                        ApprovalChange::Approved | ApprovalChange::Denied,
                    )
                    | (
                        Some(ApprovalChange::Approved),
                        ApprovalChange::Consumed | ApprovalChange::Revoked,
                    ) => {
                        active
                            && at < *expires_at
                            && prior.is_none_or(|grant| grant.lifecycle == lifecycle)
                    }
                    (
                        Some(ApprovalChange::Pending | ApprovalChange::Approved),
                        ApprovalChange::Expired,
                    ) => !active || at >= *expires_at || administrative_expiry,
                    _ => false,
                };
                if !valid {
                    return None;
                }
                if matches!(change, ApprovalChange::Pending | ApprovalChange::Consumed) {
                    self.adjacent_grant = Some((request.clone(), *change));
                }
                self.grants.insert(
                    request.clone(),
                    Approval {
                        commitment: *commitment,
                        lifecycle,
                        expiry: *expires_at,
                        change: *change,
                    },
                );
            }
            Event::Execution {
                request,
                commitment,
                revision,
                state,
            } => {
                let attempt = self.attempts.get_mut(request)?;
                if attempt.commitment != *commitment || attempt.revision != *revision {
                    return None;
                }
                let valid = match state {
                    Execution::Attempted => {
                        active
                            && attempt.lifecycle == lifecycle
                            && before.revision == *revision
                            && attempt.outcome.is_none()
                    }
                    Execution::StoppedBeforeSend => attempt.outcome.is_none(),
                    Execution::RecoveredUnknown => {
                        matches!(attempt.outcome, None | Some(Execution::Attempted))
                    }
                    _ => attempt.outcome == Some(Execution::Attempted),
                };
                if !valid {
                    return None;
                }
                attempt.outcome = Some(*state);
            }
            Event::ManagementV1 { .. } | Event::ManagementDeniedV1 { .. } => {}
            _ => return None,
        }
        Some(())
    }
}

use crate::{CompiledContract, SessionSnapshot};
use serde::{Deserialize, Serialize};
use writwell_core::{
    Classification, ContractDigest, DataFlow, Request, Selector, SessionId, Timestamp,
};

const CHALLENGE_TTL_SECONDS: u64 = 300;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Allow,
    Deny,
    ApprovalRequired,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasonCode {
    PermissionMatched,
    ExplicitDeny,
    DefaultDeny,
    ContractMismatch,
    SessionTerminated,
    SessionExpired,
    EvaluationTimeBeforeState,
    UnknownDestination,
    ProhibitedTransfer,
    InsufficientClearance,
    BudgetExhausted,
    ApprovalRequired,
}

/// A stable rule reference within the challenge's bound contract.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleRef {
    Approval { selector: Selector },
}

/// A description of pending approval bound to exact evaluation inputs.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ApprovalChallenge {
    pub contract_digest: ContractDigest,
    pub session_id: SessionId,
    pub request: Request,
    pub rule: RuleRef,
    pub session_revision: u64,
    pub expires_at: Timestamp,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Decision {
    verdict: Verdict,
    reason: ReasonCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    challenge: Option<Box<ApprovalChallenge>>,
}

impl Decision {
    pub fn verdict(&self) -> Verdict {
        self.verdict
    }

    pub fn reason(&self) -> ReasonCode {
        self.reason
    }

    pub fn challenge(&self) -> Option<&ApprovalChallenge> {
        self.challenge.as_deref()
    }

    fn deny(reason: ReasonCode) -> Self {
        Self {
            verdict: Verdict::Deny,
            reason,
            challenge: None,
        }
    }
}

/// Evaluate exact policy inputs at the supplied time without mutating state.
pub fn evaluate(
    contract: &CompiledContract,
    state: &SessionSnapshot,
    request: &Request,
    at: Timestamp,
) -> Decision {
    let policy = contract.policy();
    let selector = &request.selector;
    if policy.denials.contains(selector) {
        return Decision::deny(ReasonCode::ExplicitDeny);
    }
    if !policy.permissions.contains(selector) {
        return Decision::deny(ReasonCode::DefaultDeny);
    }
    if state.contract_digest != contract.digest() {
        return Decision::deny(ReasonCode::ContractMismatch);
    }
    if let Some(reason) = inactive_reason(state, at) {
        return Decision::deny(reason);
    }

    if let DataFlow::Transfer { destination, .. } = &request.flow {
        let flow = &policy.information_flow;
        let classification = effective_classification(state, request);
        let Some(clearance) = flow.destinations.get(destination) else {
            return Decision::deny(ReasonCode::UnknownDestination);
        };
        if flow
            .deny
            .iter()
            .any(|rule| rule.to == *destination && classification >= rule.from)
        {
            return Decision::deny(ReasonCode::ProhibitedTransfer);
        }
        if classification > *clearance {
            return Decision::deny(ReasonCode::InsufficientClearance);
        }
    }

    if state.reserved_dispatches >= policy.session().budget().max_dispatches() {
        return Decision::deny(ReasonCode::BudgetExhausted);
    }
    if policy.approvals.contains(selector) {
        let expires_at =
            at.0.checked_add(CHALLENGE_TTL_SECONDS)
                .map_or(state.expires_at, |expiry| {
                    Timestamp(expiry).min(state.expires_at)
                });
        return Decision {
            verdict: Verdict::ApprovalRequired,
            reason: ReasonCode::ApprovalRequired,
            challenge: Some(Box::new(ApprovalChallenge {
                contract_digest: contract.digest(),
                session_id: state.id.clone(),
                request: request.clone(),
                rule: RuleRef::Approval {
                    selector: selector.clone(),
                },
                session_revision: state.revision,
                expires_at,
            })),
        };
    }
    Decision {
        verdict: Verdict::Allow,
        reason: ReasonCode::PermissionMatched,
        challenge: None,
    }
}

pub(crate) fn effective_classification(
    state: &SessionSnapshot,
    request: &Request,
) -> Classification {
    state.confidentiality.max(request.flow.classification())
}

pub(crate) fn inactive_reason(state: &SessionSnapshot, at: Timestamp) -> Option<ReasonCode> {
    if state.terminated_at.is_some() {
        Some(ReasonCode::SessionTerminated)
    } else if state.as_of >= state.expires_at || at >= state.expires_at {
        Some(ReasonCode::SessionExpired)
    } else if at < state.as_of {
        Some(ReasonCode::EvaluationTimeBeforeState)
    } else {
        None
    }
}

//! Deterministic authority state shared by the owner and historical verifier.
use crate::{
    Bytes, Error, Execution, RequestEvidence,
    management::{Digest, Registry, ServerStatus},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use writwell_contract::{ReasonCode, Verdict};
use writwell_core::{Classification, PrincipalId, RequestId, SessionId, Timestamp, WorkflowId};

pub const MAX_SESSIONS: usize = 8;
pub const MAX_WORKFLOWS: usize = 16;
pub const MAX_PRINCIPALS: usize = 16;
pub const MAX_LOGINS: usize = 32;
pub const MAX_RECORDS: usize = 96;
pub const MAX_BUDGET: u32 = 100_000;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    SecurityOperator,
    Auditor,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "role", rename_all = "snake_case", deny_unknown_fields)]
pub enum Actor {
    Owner,
    Scoped {
        login: Digest,
        principal: PrincipalId,
        revision: u64,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    Created,
    Active,
    Suspended,
    Terminated,
    Revoked,
}

impl Lifecycle {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Terminated | Self::Revoked)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Principal {
    pub role: Role,
    pub sessions: BTreeSet<SessionId>,
    pub revision: u64,
    pub revoked: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub principal: PrincipalId,
    pub verifier: Digest,
    pub revision: u64,
    pub expires_at: Timestamp,
    pub revoked: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub snapshot: Digest,
    pub verifier: Digest,
    pub policy: Digest,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub status: Lifecycle,
    pub revision: u64,
    pub used: u32,
    pub budget: u32,
    pub confidentiality: Classification,
    pub workflow: Option<WorkflowId>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Workflow {
    pub session: SessionId,
    pub status: Lifecycle,
    pub revision: u64,
    pub used: u32,
    pub budget: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub session: SessionId,
    pub workflow: Option<WorkflowId>,
    pub snapshot: Digest,
    pub server_revision: Digest,
    pub generation: u64,
    pub session_revision: u64,
    pub workflow_revision: Option<u64>,
    pub server_epoch: u64,
}

/// A checked invocation expires when its admitted transport generation is retired.
pub fn generation_matches(bound: u64, current: u64) -> bool {
    bound != 0 && bound == current
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
pub enum Phase {
    Pending,
    Approved { issuer: Actor },
    Revoked,
    Consumed { by: RequestId },
    Reserved { issuer: Option<Actor> },
    Attempted,
    Finished { outcome: Execution },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub binding: Binding,
    #[serde(default, skip_serializing_if = "Ingress::is_stdio")]
    pub ingress: Ingress,
    pub request: RequestEvidence,
    pub expires_at: Timestamp,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Denied,
    Inactive,
    Exhausted,
    Restricted,
    Pending,
    Reserved,
    Duplicate,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    CreateSession {
        id: SessionId,
        snapshot: Digest,
        verifier: Digest,
        budget: u32,
        expires_at: Timestamp,
    },
    SetSession {
        id: SessionId,
        status: Lifecycle,
    },
    CreateWorkflow {
        id: WorkflowId,
        session: SessionId,
        budget: u32,
    },
    SetWorkflow {
        id: WorkflowId,
        status: Lifecycle,
    },
    SetPrincipal {
        id: PrincipalId,
        role: Role,
        sessions: BTreeSet<SessionId>,
    },
    RevokePrincipal {
        id: PrincipalId,
    },
    OpenLogin {
        id: Digest,
        principal: PrincipalId,
        verifier: Digest,
        expires_at: Timestamp,
    },
    RevokeLogin {
        id: Digest,
    },
    Review {
        id: RequestId,
        commitment: Digest,
        approve: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ingress {
    #[default]
    Stdio,
    StreamableHttp,
}

impl Ingress {
    fn is_stdio(&self) -> bool {
        *self == Self::Stdio
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "transition", rename_all = "snake_case", deny_unknown_fields)]
pub enum Transition {
    Initialize {
        budget: u32,
    },
    Administration {
        expected: u64,
        actor: Actor,
        change: Change,
    },
    Evaluation {
        binding: Binding,
        #[serde(default, skip_serializing_if = "Ingress::is_stdio")]
        ingress: Ingress,
        request: Box<RequestEvidence>,
        verdict: Verdict,
        reason: ReasonCode,
        decision: Decision,
        classification: Classification,
        transfer: bool,
        expires_at: Timestamp,
        approved: Option<RequestId>,
    },
    Execution {
        id: RequestId,
        outcome: Execution,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub revision: u64,
    pub budget: u32,
    pub used: u32,
    pub confidentiality: Classification,
    pub sessions: BTreeMap<SessionId, Session>,
    pub workflows: BTreeMap<WorkflowId, Workflow>,
    pub principals: BTreeMap<PrincipalId, Principal>,
    pub logins: BTreeMap<Digest, Login>,
    pub requests: BTreeMap<RequestId, Record>,
}

impl State {
    pub fn new(budget: u32) -> Result<Self, Error> {
        if !(1..=MAX_BUDGET).contains(&budget) {
            return Err(Error::Limit);
        }
        Ok(Self {
            revision: 0,
            budget,
            used: 0,
            confidentiality: Classification::Public,
            sessions: BTreeMap::new(),
            workflows: BTreeMap::new(),
            principals: BTreeMap::new(),
            logins: BTreeMap::new(),
            requests: BTreeMap::new(),
        })
    }

    pub fn actor(&self, login: Digest, at: Timestamp) -> Option<Actor> {
        let session = self.logins.get(&login)?;
        let principal = self.principals.get(&session.principal)?;
        (!session.revoked
            && !principal.revoked
            && at < session.expires_at
            && session.revision == principal.revision)
            .then(|| Actor::Scoped {
                login,
                principal: session.principal.clone(),
                revision: session.revision,
            })
    }

    pub fn permits(&self, actor: &Actor, session: &SessionId, mutate: bool, at: Timestamp) -> bool {
        match actor {
            Actor::Owner => true,
            Actor::Scoped {
                login, principal, ..
            } => {
                self.actor(*login, at).as_ref() == Some(actor)
                    && self.principals.get(principal).is_some_and(|record| {
                        (!mutate || record.role == Role::SecurityOperator)
                            && record.sessions.contains(session)
                    })
            }
        }
    }

    pub fn binding(
        &self,
        session_id: &SessionId,
        server: &writwell_core::ServerId,
        generation: u64,
        registry: &Registry,
    ) -> Option<Binding> {
        let session = self.sessions.get(session_id)?;
        let snapshot = registry.snapshots.get(&session.snapshot)?;
        Some(Binding {
            session: session_id.clone(),
            workflow: session.workflow.clone(),
            snapshot: session.snapshot,
            server_revision: *snapshot.servers.get(server)?,
            generation,
            session_revision: session.revision,
            workflow_revision: session
                .workflow
                .as_ref()
                .and_then(|id| self.workflows.get(id))
                .map(|w| w.revision),
            server_epoch: registry.servers.get(server)?.epoch,
        })
    }

    pub fn active(
        &self,
        binding: &Binding,
        server: &writwell_core::ServerId,
        registry: &Registry,
        at: Timestamp,
    ) -> bool {
        if binding.generation == 0
            || self
                .binding(&binding.session, server, binding.generation, registry)
                .as_ref()
                != Some(binding)
        {
            return false;
        }
        self.sessions
            .get(&binding.session)
            .is_some_and(|s| s.status == Lifecycle::Active && at < s.expires_at)
            && binding.workflow.as_ref().is_none_or(|id| {
                self.workflows
                    .get(id)
                    .is_some_and(|w| w.status == Lifecycle::Active && w.session == binding.session)
            })
            && registry
                .servers
                .get(server)
                .is_some_and(|row| row.status == ServerStatus::Enabled)
            && registry
                .active_profile()
                .is_ok_and(|profile| profile.servers.get(server) == Some(&binding.server_revision))
    }

    pub fn deployment_blockers(
        &self,
        registry: &Registry,
        servers: &BTreeSet<writwell_core::ServerId>,
        at: Timestamp,
    ) -> Result<Vec<SessionId>, Error> {
        let mut blocked = Vec::new();
        for (id, session) in &self.sessions {
            if session.status.terminal() || session.expires_at <= at {
                continue;
            }
            let bound = registry
                .snapshots
                .get(&session.snapshot)
                .ok_or(Error::Context)?;
            if bound.servers.keys().any(|server| servers.contains(server)) {
                blocked.push(id.clone());
            }
        }
        Ok(blocked)
    }

    pub fn grant(
        &self,
        binding: &Binding,
        commitment: Digest,
        at: Timestamp,
    ) -> Option<(&RequestId, &Record)> {
        self.requests.iter().find(|(_, row)| {
            &row.binding == binding && row.request.commitment == commitment && at < row.expires_at
                && matches!(&row.phase, Phase::Approved { issuer } if self.permits(issuer, &binding.session, true, at))
        })
    }

    pub fn matching(&self, binding: &Binding, commitment: Digest) -> Option<(&RequestId, &Record)> {
        self.requests.iter().find(|(_, row)| {
            row.binding.session == binding.session
                && row.binding.workflow == binding.workflow
                && row.request.commitment == commitment
        })
    }

    pub fn exhausted(&self, binding: &Binding) -> bool {
        self.used >= self.budget
            || self
                .sessions
                .get(&binding.session)
                .is_none_or(|s| s.used >= s.budget)
            || binding
                .workflow
                .as_ref()
                .is_some_and(|id| self.workflows.get(id).is_none_or(|w| w.used >= w.budget))
    }

    pub fn apply(
        &mut self,
        event: &Transition,
        registry: &Registry,
        at: Timestamp,
    ) -> Result<(), Error> {
        match event {
            Transition::Initialize { .. } => Err(Error::Context),
            Transition::Administration {
                expected,
                actor,
                change,
            } => {
                if self.revision != *expected {
                    return Err(Error::Continuity);
                }
                let revision = expected.checked_add(1).ok_or(Error::Limit)?;
                self.admin(actor, change, revision, registry, at)?;
                self.revision = revision;
                Ok(())
            }
            Transition::Evaluation {
                binding,
                ingress,
                request,
                verdict,
                decision,
                classification,
                transfer,
                expires_at,
                approved,
                ..
            } => {
                let actual = self.binding(
                    &binding.session,
                    &request.server,
                    binding.generation,
                    registry,
                );
                let server = registry
                    .server_revisions
                    .get(&binding.server_revision)
                    .ok_or(Error::Context)?;
                let pinned = server.record.server == request.server
                    && server.record.pins.iter().any(|pin| {
                        pin.tool == request.tool
                            && pin.action == request.action
                            && pin.schema == request.schema
                            && pin.flow.classification() == *classification
                            && matches!(pin.flow, writwell_core::DataFlow::Transfer { .. })
                                == *transfer
                            && request
                                .metadata
                                .as_ref()
                                .is_none_or(|metadata| metadata.flow == pin.flow)
                    });
                if !pinned || actual.as_ref() != Some(binding) {
                    return Err(Error::Context);
                }
                let active = self.active(binding, &request.server, registry, at);
                let exhausted = self.exhausted(binding);
                let existing = self.matching(binding, request.commitment);
                let inhibited = *transfer && self.confidentiality > *classification;
                let applicable_grant = self.grant(binding, request.commitment, at);
                let expected = if !active {
                    Decision::Inactive
                } else if *verdict == Verdict::Deny {
                    Decision::Denied
                } else if inhibited {
                    Decision::Restricted
                } else if exhausted {
                    Decision::Exhausted
                } else if *verdict == Verdict::ApprovalRequired && applicable_grant.is_some() {
                    Decision::Reserved
                } else if existing.is_some() {
                    Decision::Duplicate
                } else if *verdict == Verdict::ApprovalRequired {
                    Decision::Pending
                } else {
                    Decision::Reserved
                };
                if *decision != expected {
                    return Err(Error::Context);
                }
                if !matches!(decision, Decision::Pending | Decision::Reserved) {
                    return if approved.is_none() {
                        Ok(())
                    } else {
                        Err(Error::Context)
                    };
                }
                let end = self.sessions[&binding.session].expires_at;
                if *expires_at <= at
                    || *expires_at > end
                    || self.requests.contains_key(&request.id)
                    || self.requests.len() >= MAX_RECORDS
                {
                    return Err(Error::Limit);
                }
                let mut issuer = None;
                if *decision == Decision::Reserved {
                    if (*verdict == Verdict::ApprovalRequired) != approved.is_some() {
                        return Err(Error::Context);
                    }
                    if let Some(grant) = approved {
                        if applicable_grant
                            .is_none_or(|(id, row)| id != grant || *expires_at > row.expires_at)
                        {
                            return Err(Error::Context);
                        }
                        let record = self.requests.get_mut(grant).ok_or(Error::Context)?;
                        let Phase::Approved {
                            issuer: approved_by,
                        } = &record.phase
                        else {
                            return Err(Error::Context);
                        };
                        issuer = Some(approved_by.clone());
                        record.phase = Phase::Consumed {
                            by: request.id.clone(),
                        };
                    }
                    self.used = self.used.checked_add(1).ok_or(Error::Limit)?;
                    self.confidentiality = self.confidentiality.max(*classification);
                    let session = self
                        .sessions
                        .get_mut(&binding.session)
                        .ok_or(Error::Context)?;
                    session.used += 1;
                    session.confidentiality = session.confidentiality.max(*classification);
                    if let Some(workflow) = &binding.workflow {
                        self.workflows.get_mut(workflow).ok_or(Error::Context)?.used += 1;
                    }
                } else if approved.is_some() {
                    return Err(Error::Context);
                }
                self.requests.insert(
                    request.id.clone(),
                    Record {
                        binding: binding.clone(),
                        ingress: *ingress,
                        request: request.as_ref().clone(),
                        expires_at: *expires_at,
                        phase: if *decision == Decision::Pending {
                            Phase::Pending
                        } else {
                            Phase::Reserved { issuer }
                        },
                    },
                );
                Ok(())
            }
            Transition::Execution { id, outcome } => {
                let row = self.requests.get(id).ok_or(Error::Context)?;
                let next = match (&row.phase, outcome) {
                    (Phase::Reserved { issuer }, Execution::Attempted)
                        if self.active(&row.binding, &row.request.server, registry, at)
                            && at < row.expires_at
                            && issuer.as_ref().is_none_or(|actor| {
                                self.permits(actor, &row.binding.session, true, at)
                            }) =>
                    {
                        Phase::Attempted
                    }
                    (
                        Phase::Reserved { .. },
                        Execution::RecoveredUnknown | Execution::StoppedBeforeSend,
                    )
                    | (
                        Phase::Attempted,
                        Execution::Success
                        | Execution::ToolError
                        | Execution::ProtocolError
                        | Execution::TimedOut
                        | Execution::CancelledUnknown
                        | Execution::ConnectionUnknown
                        | Execution::RecoveredUnknown,
                    ) => Phase::Finished { outcome: *outcome },
                    _ => return Err(Error::Context),
                };
                self.requests.get_mut(id).ok_or(Error::Context)?.phase = next;
                Ok(())
            }
        }
    }

    fn admin(
        &mut self,
        actor: &Actor,
        change: &Change,
        revision: u64,
        registry: &Registry,
        at: Timestamp,
    ) -> Result<(), Error> {
        let scope = match change {
            Change::CreateWorkflow { session, .. } => Some(session),
            Change::SetWorkflow { id, .. } => {
                Some(&self.workflows.get(id).ok_or(Error::Context)?.session)
            }
            Change::Review { id, .. } => {
                Some(&self.requests.get(id).ok_or(Error::Context)?.binding.session)
            }
            _ => None,
        };
        if !scope.map_or(*actor == Actor::Owner, |id| {
            self.permits(actor, id, true, at)
        }) {
            return Err(Error::Context);
        }
        match change {
            Change::CreateSession {
                id,
                snapshot,
                verifier,
                budget,
                expires_at,
            } => {
                let selected = registry.snapshots.get(snapshot).ok_or(Error::Context)?;
                registry.compatible(selected, true)?;
                let profile = registry.active_profile()?;
                if self.sessions.len() >= MAX_SESSIONS
                    || self.sessions.contains_key(id)
                    || self.sessions.values().any(|row| row.verifier == *verifier)
                    || !(1..=MAX_BUDGET).contains(budget)
                    || *expires_at <= at
                    || !registry.activated.contains(snapshot)
                    || selected.constraints != profile.constraints
                    || selected.servers != profile.servers
                {
                    return Err(Error::Context);
                }
                self.sessions.insert(
                    id.clone(),
                    Session {
                        snapshot: *snapshot,
                        verifier: *verifier,
                        policy: selected.policy,
                        created_at: at,
                        expires_at: *expires_at,
                        status: Lifecycle::Created,
                        revision,
                        used: 0,
                        budget: *budget,
                        confidentiality: Classification::Public,
                        workflow: None,
                    },
                );
            }
            Change::SetSession { id, status } => {
                let state = self.sessions.get_mut(id).ok_or(Error::Context)?;
                if at >= state.expires_at || !transitions(state.status, *status) {
                    return Err(Error::Context);
                }
                state.status = *status;
                state.revision = revision;
            }
            Change::CreateWorkflow {
                id,
                session,
                budget,
            } => {
                let row = self.sessions.get_mut(session).ok_or(Error::Context)?;
                if self.workflows.contains_key(id)
                    || self.workflows.len() >= MAX_WORKFLOWS
                    || *budget == 0
                    || *budget > row.budget
                    || row.status != Lifecycle::Active
                    || at >= row.expires_at
                    || row.workflow.as_ref().is_some_and(|id| {
                        self.workflows
                            .get(id)
                            .is_none_or(|old| !old.status.terminal())
                    })
                {
                    return Err(Error::Context);
                }
                row.workflow = Some(id.clone());
                row.revision = revision;
                self.workflows.insert(
                    id.clone(),
                    Workflow {
                        session: session.clone(),
                        status: Lifecycle::Created,
                        revision,
                        used: 0,
                        budget: *budget,
                    },
                );
            }
            Change::SetWorkflow { id, status } => {
                let flow = self.workflows.get_mut(id).ok_or(Error::Context)?;
                let session = self.sessions.get(&flow.session).ok_or(Error::Context)?;
                if session.workflow.as_ref() != Some(id)
                    || session.status != Lifecycle::Active
                    || at >= session.expires_at
                    || !transitions(flow.status, *status)
                {
                    return Err(Error::Context);
                }
                flow.status = *status;
                flow.revision = revision;
            }
            Change::SetPrincipal { id, role, sessions } => {
                if self
                    .principals
                    .get(id)
                    .map_or(self.principals.len() >= MAX_PRINCIPALS, |record| {
                        record.revoked
                    })
                    || sessions.len() > MAX_SESSIONS
                    || !sessions.iter().all(|id| self.sessions.contains_key(id))
                {
                    return Err(Error::Context);
                }
                self.principals.insert(
                    id.clone(),
                    Principal {
                        role: *role,
                        sessions: sessions.clone(),
                        revision,
                        revoked: false,
                    },
                );
            }
            Change::RevokePrincipal { id } => {
                let row = self
                    .principals
                    .get_mut(id)
                    .filter(|row| !row.revoked)
                    .ok_or(Error::Context)?;
                row.revoked = true;
                row.revision = revision;
            }
            Change::OpenLogin {
                id,
                principal,
                verifier,
                expires_at,
            } => {
                let owner = self
                    .principals
                    .get(principal)
                    .filter(|row| !row.revoked)
                    .ok_or(Error::Context)?;
                if self.logins.len() >= MAX_LOGINS
                    || self.logins.contains_key(id)
                    || self.logins.values().any(|row| row.verifier == *verifier)
                    || expires_at
                        .0
                        .checked_sub(at.0)
                        .is_none_or(|seconds| !(1..=3600).contains(&seconds))
                {
                    return Err(Error::Context);
                }
                self.logins.insert(
                    *id,
                    Login {
                        principal: principal.clone(),
                        verifier: *verifier,
                        revision: owner.revision,
                        expires_at: *expires_at,
                        revoked: false,
                    },
                );
            }
            Change::RevokeLogin { id } => {
                self.logins
                    .get_mut(id)
                    .filter(|row| !row.revoked)
                    .ok_or(Error::Context)?
                    .revoked = true;
            }
            Change::Review {
                id,
                commitment,
                approve,
            } => {
                let row = self.requests.get(id).ok_or(Error::Context)?;
                let valid = if *approve {
                    matches!(row.phase, Phase::Pending)
                } else {
                    matches!(row.phase, Phase::Pending | Phase::Approved { .. })
                };
                if !valid
                    || row.request.commitment != *commitment
                    || at >= row.expires_at
                    || !self.active(&row.binding, &row.request.server, registry, at)
                {
                    return Err(Error::Context);
                }
                self.requests.get_mut(id).ok_or(Error::Context)?.phase = if *approve {
                    Phase::Approved {
                        issuer: actor.clone(),
                    }
                } else {
                    Phase::Revoked
                };
            }
        }
        Ok(())
    }
}

fn transitions(previous: Lifecycle, next: Lifecycle) -> bool {
    matches!(
        (previous, next),
        (Lifecycle::Created | Lifecycle::Suspended, Lifecycle::Active)
            | (Lifecycle::Active, Lifecycle::Suspended)
            | (
                Lifecycle::Created | Lifecycle::Active | Lifecycle::Suspended,
                Lifecycle::Terminated | Lifecycle::Revoked
            )
    )
}

// Keep signature commitments distinct from the live request credential.
pub fn credential_digest(secret: Bytes<32>) -> Digest {
    crate::hash("writwell.context-credential.v1", &secret.0)
}

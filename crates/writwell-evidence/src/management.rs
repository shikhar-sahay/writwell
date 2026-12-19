//! Canonical management objects and transition rules shared by storage and offline verification.
use crate::{Bytes, Error, RequestEvidence, canonical, hash};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use writwell_core::{Action, ContractId, DataFlow, ServerId, ToolId};

pub type Digest = Bytes<32>;
pub const MAX_SERVER_REVISIONS: usize = 32;
pub const MAX_POLICIES: usize = 32;
pub const MAX_SNAPSHOTS: usize = 32;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub alias: String,
    pub tool: ToolId,
    pub action: Action,
    pub resource_argument: String,
    pub schema: Digest,
    pub flow: DataFlow,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerRevision {
    pub server: ServerId,
    pub launch: Digest,
    pub pins: Vec<Pin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteTransport>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RemoteTransport {
    StreamableHttp {
        protocol: HttpProtocol,
        endpoint: Digest,
        trust: EndpointTrust,
        credential_configured: bool,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum HttpProtocol {
    #[serde(rename = "2026-07-28")]
    Modern,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointTrust {
    LoopbackFixture,
    PlatformTls,
    ConfiguredCaTls,
}

impl ServerRevision {
    pub fn digest(&self) -> Result<Digest, Error> {
        if self.pins.is_empty()
            || self.pins.len() > 8
            || !self
                .pins
                .windows(2)
                .all(|pair| pair[0].alias < pair[1].alias)
            || self
                .pins
                .iter()
                .any(|pin| !valid_name(&pin.alias) || !valid_name(&pin.resource_argument))
            || self.remote.is_some()
                && self
                    .pins
                    .iter()
                    .any(|pin| !matches!(pin.flow, DataFlow::Transfer { .. }))
            || matches!(
                self.remote,
                Some(RemoteTransport::StreamableHttp {
                    trust: EndpointTrust::LoopbackFixture,
                    credential_configured: true,
                    ..
                })
            )
            || self.pins.iter().any(|pin| {
                self.pins
                    .iter()
                    .any(|other| other.tool == pin.tool && other.schema != pin.schema)
            })
        {
            return Err(Error::Context);
        }
        Ok(hash("writwell.server-revision.v1", &canonical(self)?))
    }
}

fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub server: ServerId,
    pub tool: ToolId,
    pub action: Action,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyRevision {
    pub id: ContractId,
    pub version: u32,
    pub digest: Digest,
    pub references: Vec<Reference>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub policy: Digest,
    pub servers: BTreeMap<ServerId, Digest>,
    pub constraints: Digest,
}

impl Snapshot {
    pub fn digest(&self) -> Result<Digest, Error> {
        if self.servers.is_empty() || self.servers.len() > 8 {
            return Err(Error::Context);
        }
        Ok(hash(
            "writwell.configuration-snapshot.v1",
            &canonical(self)?,
        ))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerStatus {
    Disabled,
    Enabled,
    Retired,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerState {
    pub status: ServerStatus,
    pub epoch: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredServer {
    pub record: ServerRevision,
    pub validated: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredPolicy {
    pub record: PolicyRevision,
    pub validated: bool,
    pub retired: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Initialize {
        profile: Snapshot,
    },
    AdmitServer {
        record: ServerRevision,
    },
    ValidateServer {
        digest: Digest,
    },
    SetServer {
        server: ServerId,
        status: ServerStatus,
    },
    AddPolicy {
        record: PolicyRevision,
    },
    ValidatePolicy {
        digest: Digest,
    },
    RetirePolicy {
        digest: Digest,
    },
    CreateSnapshot {
        snapshot: Snapshot,
    },
    Activate {
        digest: Digest,
        rollback: bool,
    },
    Bind {
        digest: Digest,
    },
    SelectDeployment {
        digest: Digest,
        rollback: bool,
    },
}

impl Change {
    pub fn invalidates_approvals(&self) -> bool {
        matches!(
            self,
            Self::SetServer {
                status: ServerStatus::Disabled | ServerStatus::Retired,
                ..
            }
        )
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub revision: u64,
    pub profile: Snapshot,
    pub servers: BTreeMap<ServerId, ServerState>,
    pub server_revisions: BTreeMap<Digest, RegisteredServer>,
    pub policies: BTreeMap<Digest, RegisteredPolicy>,
    pub snapshots: BTreeMap<Digest, Snapshot>,
    pub activated: BTreeSet<Digest>,
    pub default: Option<Digest>,
    pub bound: Option<Digest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<Digest>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    deployments: BTreeSet<Digest>,
}

impl Registry {
    pub fn first(profile: Snapshot) -> Result<Self, Error> {
        profile.digest()?;
        Ok(Self {
            revision: 0,
            profile,
            servers: BTreeMap::new(),
            server_revisions: BTreeMap::new(),
            policies: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            activated: BTreeSet::new(),
            default: None,
            bound: None,
            deployment: None,
            deployments: BTreeSet::new(),
        })
    }

    pub fn active_profile(&self) -> Result<&Snapshot, Error> {
        match self.deployment {
            Some(digest) => self.snapshots.get(&digest).ok_or(Error::Context),
            None => Ok(&self.profile),
        }
    }

    pub fn deployment_impact(&self, digest: Digest) -> Result<BTreeSet<ServerId>, Error> {
        let selected = self.snapshots.get(&digest).ok_or(Error::Context)?;
        self.compatible(selected, true)?;
        let current = self.active_profile()?;
        if selected.policy != self.profile.policy
            || selected.constraints != self.profile.constraints
            || !selected.servers.keys().eq(current.servers.keys())
        {
            return Err(Error::Context);
        }
        let mut changed = BTreeSet::new();
        for (id, revision) in &selected.servers {
            let previous = current.servers.get(id).ok_or(Error::Context)?;
            if previous == revision {
                continue;
            }
            let before = &self
                .server_revisions
                .get(previous)
                .ok_or(Error::Context)?
                .record;
            let after = &self
                .server_revisions
                .get(revision)
                .ok_or(Error::Context)?
                .record;
            if before.pins != after.pins
                || before.remote != after.remote
                || matches!(
                    after.remote,
                    None | Some(RemoteTransport::StreamableHttp {
                        trust: EndpointTrust::LoopbackFixture,
                        ..
                    })
                )
            {
                return Err(Error::Context);
            }
            changed.insert(id.clone());
        }
        if changed.is_empty() {
            return Err(Error::Context);
        }
        Ok(changed)
    }

    pub fn compatible(&self, snapshot: &Snapshot, require_enabled: bool) -> Result<(), Error> {
        snapshot.digest()?;
        let policy = self
            .policies
            .get(&snapshot.policy)
            .filter(|p| p.validated && !p.retired)
            .ok_or(Error::Context)?;
        let mut aliases = BTreeSet::new();
        for (id, digest) in &snapshot.servers {
            let record = self
                .server_revisions
                .get(digest)
                .filter(|revision| revision.validated && revision.record.server == *id)
                .ok_or(Error::Context)?;
            let state = self.servers.get(id).ok_or(Error::Context)?;
            if state.status == ServerStatus::Retired
                || require_enabled && state.status != ServerStatus::Enabled
                || record
                    .record
                    .pins
                    .iter()
                    .any(|pin| !aliases.insert(&pin.alias))
            {
                return Err(Error::Context);
            }
        }
        if policy.record.references.iter().any(|reference| {
            snapshot
                .servers
                .get(&reference.server)
                .and_then(|id| self.server_revisions.get(id))
                .is_none_or(|server| {
                    !server
                        .record
                        .pins
                        .iter()
                        .any(|pin| pin.tool == reference.tool && pin.action == reference.action)
                })
        }) {
            return Err(Error::Context);
        }
        Ok(())
    }

    pub fn apply(&mut self, expected: u64, change: &Change) -> Result<(), Error> {
        if self.revision != expected {
            return Err(Error::Continuity);
        }
        let next = self.revision.checked_add(1).ok_or(Error::Limit)?;
        match change {
            Change::Initialize { .. } => return Err(Error::Context),
            Change::AdmitServer { record } => {
                let digest = record.digest()?;
                if self.server_revisions.len() >= MAX_SERVER_REVISIONS
                    || self.server_revisions.contains_key(&digest)
                    || self
                        .servers
                        .get(&record.server)
                        .is_some_and(|state| state.status == ServerStatus::Retired)
                {
                    return Err(Error::Context);
                }
                self.servers
                    .entry(record.server.clone())
                    .or_insert(ServerState {
                        status: ServerStatus::Disabled,
                        epoch: 0,
                    });
                self.server_revisions.insert(
                    digest,
                    RegisteredServer {
                        record: record.clone(),
                        validated: false,
                    },
                );
            }
            Change::ValidateServer { digest } => {
                let record = self
                    .server_revisions
                    .get_mut(digest)
                    .ok_or(Error::Context)?;
                if self
                    .servers
                    .get(&record.record.server)
                    .is_none_or(|state| state.status == ServerStatus::Retired)
                {
                    return Err(Error::Context);
                }
                record.validated = true;
            }
            Change::SetServer { server, status } => {
                let state = self.servers.get_mut(server).ok_or(Error::Context)?;
                if state.status == *status
                    || state.status == ServerStatus::Retired
                    || *status == ServerStatus::Enabled
                        && !self
                            .server_revisions
                            .values()
                            .any(|row| row.validated && &row.record.server == server)
                {
                    return Err(Error::Context);
                }
                state.status = *status;
                state.epoch = next;
            }
            Change::AddPolicy { record } => {
                if self.policies.len() >= MAX_POLICIES
                    || record.version == 0
                    || record.references.len() > 24
                    || !record.references.windows(2).all(|pair| pair[0] < pair[1])
                    || self.policies.values().any(|row| {
                        row.record.id == record.id && row.record.version >= record.version
                    })
                    || self.policies.contains_key(&record.digest)
                {
                    return Err(Error::Context);
                }
                self.policies.insert(
                    record.digest,
                    RegisteredPolicy {
                        record: record.clone(),
                        validated: false,
                        retired: false,
                    },
                );
            }
            Change::ValidatePolicy { digest } => {
                let row = self
                    .policies
                    .get_mut(digest)
                    .filter(|row| !row.validated && !row.retired)
                    .ok_or(Error::Context)?;
                if row.record.references.iter().any(|item| {
                    !self.server_revisions.values().any(|server| {
                        server.record.server == item.server
                            && server
                                .record
                                .pins
                                .iter()
                                .any(|pin| pin.tool == item.tool && pin.action == item.action)
                    })
                }) {
                    return Err(Error::Context);
                }
                row.validated = true;
            }
            Change::RetirePolicy { digest } => {
                if self
                    .default
                    .and_then(|current| self.snapshots.get(&current))
                    .is_some_and(|snapshot| snapshot.policy == *digest)
                {
                    return Err(Error::Context);
                }
                let row = self
                    .policies
                    .get_mut(digest)
                    .filter(|row| !row.retired)
                    .ok_or(Error::Context)?;
                row.retired = true;
            }
            Change::CreateSnapshot { snapshot } => {
                self.compatible(snapshot, false)?;
                let digest = snapshot.digest()?;
                if self.snapshots.len() >= MAX_SNAPSHOTS || self.snapshots.contains_key(&digest) {
                    return Err(Error::Context);
                }
                self.snapshots.insert(digest, snapshot.clone());
            }
            Change::Activate { digest, rollback } => {
                let snapshot = self.snapshots.get(digest).ok_or(Error::Context)?;
                self.compatible(snapshot, true)?;
                if self.default == Some(*digest) || *rollback != self.activated.contains(digest) {
                    return Err(Error::Context);
                }
                self.default = Some(*digest);
                self.activated.insert(*digest);
            }
            Change::SelectDeployment { digest, rollback } => {
                self.deployment_impact(*digest)?;
                let historical =
                    *digest == self.profile.digest()? || self.deployments.contains(digest);
                if *rollback != historical {
                    return Err(Error::Context);
                }
                self.deployments.insert(*digest);
                self.deployment = Some(*digest);
                self.default = Some(*digest);
                self.activated.insert(*digest);
            }
            Change::Bind { digest } => {
                if self.bound.is_some()
                    || self.default != Some(*digest)
                    || self.snapshots.get(digest) != Some(&self.profile)
                {
                    return Err(Error::Context);
                }
                self.compatible(&self.profile, true)?;
                self.bound = Some(*digest);
            }
        }
        self.revision = next;
        Ok(())
    }

    pub fn enabled_epoch(&self, server: &ServerId) -> Option<u64> {
        let snapshot = self.snapshots.get(&self.bound?)?;
        let state = self.servers.get(server)?;
        (snapshot.servers.contains_key(server) && state.status == ServerStatus::Enabled)
            .then_some(state.epoch)
    }

    pub fn checks_pin(&self, request: &RequestEvidence) -> bool {
        self.bound
            .and_then(|digest| self.snapshots.get(&digest))
            .and_then(|snapshot| snapshot.servers.get(&request.server))
            .and_then(|digest| self.server_revisions.get(digest))
            .is_some_and(|server| {
                server.record.pins.iter().any(|pin| {
                    pin.tool == request.tool
                        && pin.action == request.action
                        && pin.schema == request.schema
                        && request
                            .metadata
                            .as_ref()
                            .is_none_or(|normalized| normalized.flow == pin.flow)
                })
            })
    }
}

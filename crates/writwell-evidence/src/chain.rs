use crate::management::{Change, Registry};
use crate::workflow::WorkflowHistory;
use crate::{
    Activation, Bytes, Capture, Context, Error, Event, MAX_BUNDLE_BYTES, MAX_RECEIPT_BYTES,
    MAX_RECEIPTS, VERSION, canonical, hash,
};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use writwell_contract::WorkflowState;
use writwell_core::Timestamp;
use writwell_core::{RequestId, ServerId};

const SIGNATURE: &str = "writwell.evidence.receipt-signature.v1";
const EVENT: &str = "writwell.evidence.event.v1";
const LINK: &str = "writwell.evidence.link.v1";
const GENESIS: &str = "writwell.evidence.genesis.v1";
const KEY: &str = "writwell.evidence.key-id.v1";
const CHECKPOINT: &str = "writwell.evidence.checkpoint.v1";
const MANIFEST: &str = "writwell.evidence.manifest.v1";
const ALGORITHM: &str = "ed25519+sha256";

pub struct Signer(SigningKey);

impl Signer {
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        Self(SigningKey::from_bytes(seed))
    }

    pub fn public(&self) -> TrustedKey {
        let public_key = Bytes(self.0.verifying_key().to_bytes());
        TrustedKey {
            version: VERSION,
            algorithm: ALGORITHM.into(),
            key_id: hash(KEY, &public_key.0),
            public_key,
        }
    }

    pub fn issue(&self, chain: &Chain, at: Timestamp, event: Event) -> Result<Receipt, Error> {
        self.extend(chain.id, &chain.context, chain.head, at, event)
    }

    /// Extend a previously verified persistent head within its owner's transaction.
    pub fn extend(
        &self,
        id: Bytes<32>,
        context: &Context,
        head: Head,
        at: Timestamp,
        event: Event,
    ) -> Result<Receipt, Error> {
        let body = ReceiptBody {
            version: VERSION,
            chain: id,
            sequence: head.sequence.checked_add(1).ok_or(Error::Limit)?,
            previous: head.commitment,
            at,
            key_id: self.public().key_id,
            context: context.clone(),
            event_commitment: hash(EVENT, &canonical(&event)?),
        };
        let receipt = Receipt {
            signature: self.sign(SIGNATURE, &body)?,
            body,
            event,
        };
        receipt.commitment()?;
        Ok(receipt)
    }

    pub fn checkpoint(&self, chain: &Chain, at: Timestamp) -> Result<Checkpoint, Error> {
        if self.public() != chain.trust || chain.last_time.is_none_or(|last| at < last) {
            return Err(Error::Checkpoint);
        }
        self.checkpoint_head(chain.id, chain.head, at)
    }

    /// Sign the authoritative head of an owner-validated chain.
    pub fn checkpoint_head(
        &self,
        id: Bytes<32>,
        head: Head,
        at: Timestamp,
    ) -> Result<Checkpoint, Error> {
        if !(1..=MAX_RECEIPTS as u64).contains(&head.sequence) {
            return Err(Error::Checkpoint);
        }
        let body = CheckpointBody {
            version: VERSION,
            algorithm: ALGORITHM.into(),
            chain: id,
            head,
            at,
            key_id: self.public().key_id,
        };
        Ok(Checkpoint {
            signature: self.sign(CHECKPOINT, &body)?,
            body,
        })
    }

    fn sign(&self, domain: &'static str, body: &impl Serialize) -> Result<Bytes<64>, Error> {
        let digest = hash(domain, &canonical(body)?);
        Ok(Bytes(self.0.sign(&digest.0).to_bytes()))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedKey {
    pub version: u16,
    pub algorithm: String,
    pub public_key: Bytes<32>,
    pub key_id: Bytes<32>,
}

impl TrustedKey {
    fn validated(&self) -> Result<VerifyingKey, Error> {
        if self.version != VERSION || self.algorithm != ALGORITHM {
            return Err(Error::Unsupported);
        }
        let key = VerifyingKey::from_bytes(&self.public_key.0).map_err(|_| Error::Key)?;
        if self.key_id != hash(KEY, &self.public_key.0) || key.is_weak() {
            return Err(Error::Key);
        }
        Ok(key)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub body: ReceiptBody,
    pub event: Event,
    pub signature: Bytes<64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptBody {
    pub version: u16,
    pub chain: Bytes<32>,
    pub sequence: u64,
    pub previous: Bytes<32>,
    pub at: Timestamp,
    pub key_id: Bytes<32>,
    pub context: Context,
    pub event_commitment: Bytes<32>,
}

impl Receipt {
    pub fn commitment(&self) -> Result<Bytes<32>, Error> {
        let encoded = canonical(self)?;
        if encoded.len() > MAX_RECEIPT_BYTES {
            return Err(Error::Limit);
        }
        Ok(hash(LINK, &encoded))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub sequence: u64,
    pub commitment: Bytes<32>,
}

pub struct Chain {
    id: Bytes<32>,
    context: Context,
    trust: TrustedKey,
    key: VerifyingKey,
    head: Head,
    last_time: Option<Timestamp>,
    capture: Option<Capture>,
    workflow: Option<WorkflowHistory>,
    managed: bool,
    registry: Option<Registry>,
    contexts: Option<crate::contexts::State>,
    reservation_servers: BTreeMap<RequestId, (ServerId, u64)>,
    approval_invalidation: bool,
}

impl Chain {
    pub fn new(id: Bytes<32>, context: Context, trust: TrustedKey) -> Result<Self, Error> {
        let key = trust.validated()?;
        let head = Head {
            sequence: 0,
            commitment: hash(GENESIS, &canonical(&(id, &context, trust.key_id))?),
        };
        Ok(Self {
            id,
            context,
            trust,
            key,
            head,
            last_time: None,
            capture: None,
            workflow: None,
            managed: false,
            registry: None,
            contexts: None,
            reservation_servers: BTreeMap::new(),
            approval_invalidation: false,
        })
    }

    pub fn head(&self) -> Head {
        self.head
    }

    pub fn management(&self) -> Option<&Registry> {
        self.registry.as_ref()
    }

    pub fn contexts(&self) -> Option<&crate::contexts::State> {
        self.contexts.as_ref()
    }

    pub fn is_managed(&self) -> bool {
        self.managed
    }

    fn check_management(&mut self, receipt: &Receipt) -> Result<(), Error> {
        if let Event::ManagementV1 { revision, change } = &receipt.event {
            if !self.managed {
                return Err(Error::Context);
            }
            if let Some(mut next) = self.registry.clone() {
                if let Change::SelectDeployment { digest, .. } = change.as_ref() {
                    let contexts = self.contexts.as_ref().ok_or(Error::Context)?;
                    let affected = next.deployment_impact(*digest)?;
                    if !contexts
                        .deployment_blockers(&next, &affected, receipt.body.at)?
                        .is_empty()
                    {
                        return Err(Error::Context);
                    }
                }
                next.apply(revision.checked_sub(1).ok_or(Error::Continuity)?, change)?;
                self.registry = Some(next);
            } else if let Change::Initialize { profile } = change.as_ref()
                && *revision == 0
                && profile.policy == self.context.contract
                && receipt.body.sequence == if self.is_workflow() { 3 } else { 2 }
            {
                self.registry = Some(Registry::first(profile.clone())?);
            } else {
                return Err(Error::Context);
            }
            self.approval_invalidation = change.invalidates_approvals();
            return Ok(());
        }
        if !self.managed {
            return if matches!(receipt.event, Event::ManagementDeniedV1 { .. }) {
                Err(Error::Context)
            } else {
                Ok(())
            };
        }
        let Some(registry) = &self.registry else {
            return if receipt.body.sequence == 2
                && self.is_workflow()
                && matches!(receipt.event, Event::WorkflowV1 { .. })
            {
                Ok(())
            } else {
                Err(Error::Context)
            };
        };
        match &receipt.event {
            Event::ManagementDeniedV1 { request, revision } => {
                if *revision != registry.revision
                    || registry.enabled_epoch(&request.server).is_some()
                {
                    return Err(Error::Context);
                }
            }
            Event::Authorization(auth) => {
                let epoch = registry
                    .enabled_epoch(&auth.request.server)
                    .ok_or(Error::Context)?;
                if !registry.checks_pin(&auth.request) {
                    return Err(Error::Context);
                }
                if let Some(id) = &auth.reservation {
                    if self.reservation_servers.contains_key(id) {
                        return Err(Error::Context);
                    }
                    self.reservation_servers
                        .insert(id.clone(), (auth.request.server.clone(), epoch));
                }
            }
            Event::Execution {
                request,
                state: crate::Execution::Attempted,
                ..
            } => {
                let (server, epoch) = self
                    .reservation_servers
                    .get(request)
                    .ok_or(Error::Context)?;
                if registry.enabled_epoch(server) != Some(*epoch) {
                    return Err(Error::Context);
                }
            }
            Event::WorkflowV1 {
                status: WorkflowState::Created | WorkflowState::Active,
                ..
            } if registry.bound.is_none() => return Err(Error::Context),
            _ => {}
        }
        if !matches!(
            receipt.event,
            Event::Approval {
                change: crate::ApprovalChange::Expired,
                ..
            }
        ) {
            self.approval_invalidation = false;
        }
        Ok(())
    }

    pub fn is_workflow(&self) -> bool {
        self.workflow.is_some()
    }

    pub fn workflow(&self) -> Option<(Bytes<32>, WorkflowState, u64, Timestamp)> {
        self.workflow.as_ref().and_then(WorkflowHistory::witness)
    }

    pub fn accept(&mut self, receipt: &Receipt) -> Result<(), Error> {
        let body = &receipt.body;
        if body.version != VERSION {
            return Err(Error::Unsupported);
        }
        if body.key_id != self.trust.key_id {
            return Err(Error::Key);
        }
        if body.chain != self.id
            || body.context != self.context
            || self.last_time.is_some_and(|last| body.at < last)
            || (body.sequence == 1) != matches!(receipt.event, Event::Activation { .. })
        {
            return Err(Error::Context);
        }
        if body.sequence != self.head.sequence.checked_add(1).ok_or(Error::Limit)?
            || body.previous != self.head.commitment
            || body.sequence > MAX_RECEIPTS as u64
        {
            return Err(Error::Continuity);
        }
        if body.event_commitment != hash(EVENT, &canonical(&receipt.event)?) {
            return Err(Error::Signature);
        }
        verify_signature(&self.key, SIGNATURE, body, receipt.signature)?;
        let request = match &receipt.event {
            Event::Authorization(event) => Some(&event.request),
            Event::ContextV1 { change } => match change.as_ref() {
                crate::contexts::Transition::Evaluation { request, .. } => Some(request.as_ref()),
                _ => None,
            },
            Event::WorkflowDeniedV1 { request, .. } | Event::ManagementDeniedV1 { request, .. } => {
                Some(request.as_ref())
            }
            _ => None,
        };
        if let Some(evidence) = request
            && let Some(request) = &evidence.metadata
            && (self.capture != Some(Capture::AuthorizationMetadata)
                || evidence.id != request.id
                || evidence.server != request.selector.server
                || evidence.tool != request.selector.tool
                || evidence.action != request.selector.action
                || evidence.resource_commitment
                    != hash(
                        "writwell.evidence.resource.v1",
                        &canonical(&request.selector.resource)?,
                    ))
        {
            return Err(Error::Context);
        }
        let commitment = receipt.commitment()?;
        if let Event::Activation {
            capture,
            activation,
            state,
        } = &receipt.event
        {
            if matches!(
                activation,
                Activation::WorkflowSessionV1 | Activation::ManagedWorkflowV1
            ) {
                self.workflow = Some(WorkflowHistory::new(*state, body.at)?);
            }
            self.managed = matches!(
                activation,
                Activation::ManagedSessionV1 | Activation::ManagedWorkflowV1
            );
            self.capture = Some(*capture);
        } else {
            if let Some(history) = self.workflow.as_mut() {
                history.accept(receipt, self.approval_invalidation)?;
            } else if matches!(
                receipt.event,
                Event::WorkflowV1 { .. } | Event::WorkflowDeniedV1 { .. }
            ) {
                return Err(Error::Context);
            }
            if let Event::ContextV1 { change } = &receipt.event {
                use crate::contexts::{State, Transition};
                let registry = self.registry.as_ref().ok_or(Error::Context)?;
                if self.workflow.is_some() {
                    return Err(Error::Context);
                }
                if let Some(current) = self.contexts.as_ref() {
                    let mut next = current.clone();
                    next.apply(change, registry, body.at)?;
                    self.contexts = Some(next);
                } else if let Transition::Initialize { budget } = change.as_ref()
                    && body.sequence == 3
                {
                    self.contexts = Some(State::new(*budget)?);
                } else {
                    return Err(Error::Context);
                }
            } else {
                if self.contexts.is_some()
                    && matches!(
                        receipt.event,
                        Event::Authorization(_)
                            | Event::ManagementDeniedV1 { .. }
                            | Event::Approval { .. }
                            | Event::Execution { .. }
                            | Event::WorkflowV1 { .. }
                            | Event::WorkflowDeniedV1 { .. }
                    )
                {
                    return Err(Error::Context);
                }
                self.check_management(receipt)?;
            }
        }
        self.head = Head {
            sequence: body.sequence,
            commitment,
        };
        self.last_time = Some(body.at);
        Ok(())
    }
}

fn verify_signature(
    key: &VerifyingKey,
    domain: &'static str,
    body: &impl Serialize,
    signature: Bytes<64>,
) -> Result<(), Error> {
    let digest = hash(domain, &canonical(body)?);
    key.verify_strict(&digest.0, &Signature::from_bytes(&signature.0))
        .map_err(|_| Error::Signature)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub body: CheckpointBody,
    pub signature: Bytes<64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckpointBody {
    pub version: u16,
    pub algorithm: String,
    pub chain: Bytes<32>,
    pub head: Head,
    pub at: Timestamp,
    pub key_id: Bytes<32>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u16,
    pub algorithm: String,
    pub chain: Bytes<32>,
    pub context: Context,
    pub first: u64,
    pub head: Head,
    pub key_id: Bytes<32>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub manifest: Manifest,
    pub manifest_commitment: Bytes<32>,
    pub key: TrustedKey,
    pub receipts: Vec<Receipt>,
}

impl Bundle {
    pub fn from_receipts(key: TrustedKey, receipts: Vec<Receipt>) -> Result<Self, Error> {
        let (Some(first), Some(last)) = (receipts.first(), receipts.last()) else {
            return Err(Error::Limit);
        };
        let manifest = Manifest {
            version: VERSION,
            algorithm: ALGORITHM.into(),
            chain: first.body.chain,
            context: first.body.context.clone(),
            first: first.body.sequence,
            head: Head {
                sequence: last.body.sequence,
                commitment: last.commitment()?,
            },
            key_id: key.key_id,
        };
        Ok(Self {
            manifest_commitment: hash(MANIFEST, &canonical(&manifest)?),
            manifest,
            key,
            receipts,
        })
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        crate::decode(bytes, MAX_BUNDLE_BYTES, MAX_RECEIPTS * 110 + 100)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    ValidUnanchored,
    ValidCheckpointAnchored,
    ValidPrefixIncompleteCheckpoint,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub format_valid: bool,
    pub signatures_valid: bool,
    pub chain_continuous: bool,
    pub trusted_key: bool,
    pub receipt_count: usize,
    pub first: u64,
    pub head: Head,
    pub coverage: Coverage,
    pub completeness_limit: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow: Option<WorkflowReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub management: Option<ManagementReport>,
}

#[derive(Debug, Serialize)]
pub struct ManagementReport {
    pub revision: u64,
    pub bound: Option<crate::management::Digest>,
    pub default: Option<crate::management::Digest>,
    pub pinned_references: Vec<crate::management::Reference>,
}

#[derive(Debug, Serialize)]
pub struct WorkflowReport {
    pub identity: Bytes<32>,
    pub status: WorkflowState,
    pub revision: u64,
    pub committed_at: Timestamp,
}

pub fn verify(
    bundle: &Bundle,
    trusted: &TrustedKey,
    checkpoint: Option<&Checkpoint>,
) -> Result<Report, Error> {
    let manifest = &bundle.manifest;
    if manifest.version != VERSION || manifest.algorithm != ALGORITHM {
        return Err(Error::Unsupported);
    }
    if bundle.receipts.is_empty() || bundle.receipts.len() > MAX_RECEIPTS {
        return Err(Error::Limit);
    }
    if &bundle.key != trusted || manifest.key_id != trusted.key_id {
        return Err(Error::Key);
    }
    if manifest.first != 1 || bundle.manifest_commitment != hash(MANIFEST, &canonical(manifest)?) {
        return Err(Error::Manifest);
    }
    let mut chain = Chain::new(manifest.chain, manifest.context.clone(), trusted.clone())?;
    for receipt in &bundle.receipts {
        chain.accept(receipt)?;
    }
    if manifest.head != chain.head {
        return Err(Error::Manifest);
    }
    let (coverage, completeness_limit) = match checkpoint {
        None => (
            Coverage::ValidUnanchored,
            "a valid prefix cannot establish completeness",
        ),
        Some(checkpoint) => {
            let body = &checkpoint.body;
            if body.version != VERSION || body.algorithm != ALGORITHM {
                return Err(Error::Unsupported);
            }
            if body.chain != manifest.chain
                || body.key_id != trusted.key_id
                || body.head.sequence == 0
            {
                return Err(Error::Checkpoint);
            }
            verify_signature(&chain.key, CHECKPOINT, body, checkpoint.signature)?;
            if body.head.sequence > chain.head.sequence {
                (
                    Coverage::ValidPrefixIncompleteCheckpoint,
                    "the evidence ends before the trusted checkpoint",
                )
            } else {
                let offset =
                    usize::try_from(body.head.sequence - 1).map_err(|_| Error::Checkpoint)?;
                let receipt = &bundle.receipts[offset];
                if receipt.commitment()? != body.head.commitment || body.at < receipt.body.at {
                    return Err(Error::Checkpoint);
                }
                (
                    Coverage::ValidCheckpointAnchored,
                    "coverage is established through the supplied checkpoint only",
                )
            }
        }
    };
    if chain.is_workflow()
        && chain.workflow().is_none()
        && coverage == Coverage::ValidCheckpointAnchored
    {
        return Err(Error::Context);
    }
    if chain.is_managed()
        && chain.management().is_none()
        && coverage == Coverage::ValidCheckpointAnchored
    {
        return Err(Error::Context);
    }
    Ok(Report {
        format_valid: true,
        signatures_valid: true,
        chain_continuous: true,
        trusted_key: true,
        receipt_count: bundle.receipts.len(),
        first: 1,
        head: chain.head,
        coverage,
        completeness_limit,
        management: chain.management().map(|state| ManagementReport {
            revision: state.revision,
            bound: state.bound,
            default: state.default,
            pinned_references: state
                .bound
                .and_then(|digest| state.snapshots.get(&digest))
                .into_iter()
                .flat_map(|snapshot| snapshot.servers.values())
                .filter_map(|revision| state.server_revisions.get(revision))
                .flat_map(|server| {
                    server
                        .record
                        .pins
                        .iter()
                        .map(|pin| crate::management::Reference {
                            server: server.record.server.clone(),
                            tool: pin.tool.clone(),
                            action: pin.action.clone(),
                        })
                })
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
        }),
        workflow: chain
            .workflow()
            .map(
                |(identity, status, revision, committed_at)| WorkflowReport {
                    identity,
                    status,
                    revision,
                    committed_at,
                },
            ),
    })
}

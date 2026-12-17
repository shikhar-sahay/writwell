use crate::yaml;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt::{self, Display},
    num::NonZeroU32,
};
use writwell_core::{Classification, ContractDigest, ContractId, DestinationId, Selector};

const SCHEMA: &str = "writwell.aec/v1alpha1";
const DIGEST_DOMAIN: &[u8] = b"writwell.compiled-aec.v1\0";
const MAX_DISPATCHES: u32 = 100_000;
const MAX_DURATION_SECONDS: u32 = 604_800;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum SchemaVersion {
    #[serde(rename = "writwell.aec/v1alpha1")]
    V1Alpha1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ExecutionBudget(NonZeroU32);

impl ExecutionBudget {
    pub fn max_dispatches(self) -> u32 {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct SessionConstraints {
    pub(crate) max_dispatches: ExecutionBudget,
    pub(crate) max_duration_seconds: u32,
}

impl SessionConstraints {
    pub fn budget(self) -> ExecutionBudget {
        self.max_dispatches
    }

    pub fn max_duration_seconds(self) -> u32 {
        self.max_duration_seconds
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ContractPolicy {
    api_version: SchemaVersion,
    id: ContractId,
    revision: NonZeroU32,
    objective: String,
    pub(crate) permissions: BTreeSet<Selector>,
    pub(crate) denials: BTreeSet<Selector>,
    pub(crate) approvals: BTreeSet<Selector>,
    pub(crate) session: SessionConstraints,
    pub(crate) information_flow: InformationFlow,
}

impl ContractPolicy {
    pub fn schema_version(&self) -> SchemaVersion {
        self.api_version
    }

    pub fn id(&self) -> &ContractId {
        &self.id
    }

    pub fn revision(&self) -> NonZeroU32 {
        self.revision
    }

    pub fn selectors(&self) -> impl Iterator<Item = &Selector> {
        self.permissions
            .iter()
            .chain(&self.denials)
            .chain(&self.approvals)
    }

    pub fn declares_destination(&self, destination: &DestinationId) -> bool {
        self.information_flow.destinations.contains_key(destination)
    }

    pub fn explicitly_denies(&self, selector: &Selector) -> bool {
        self.denials.contains(selector)
    }

    pub fn requires_approval(&self, selector: &Selector) -> bool {
        self.approvals.contains(selector)
    }

    pub fn permits_transfer(&self, destination: &DestinationId, label: Classification) -> bool {
        self.information_flow
            .destinations
            .get(destination)
            .is_some_and(|clearance| label <= *clearance)
            && !self
                .information_flow
                .deny
                .iter()
                .any(|rule| &rule.to == destination && label >= rule.from)
    }

    pub fn session(&self) -> SessionConstraints {
        self.session
    }
}

#[derive(Clone, Debug)]
pub struct CompiledContract {
    policy: ContractPolicy,
    canonical_json: Vec<u8>,
    digest: ContractDigest,
}

impl CompiledContract {
    pub fn policy(&self) -> &ContractPolicy {
        &self.policy
    }

    pub fn canonical_json(&self) -> &[u8] {
        &self.canonical_json
    }

    pub fn digest(&self) -> ContractDigest {
        self.digest
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct InformationFlow {
    pub(crate) destinations: BTreeMap<DestinationId, Classification>,
    pub(crate) deny: BTreeSet<FlowDenial>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FlowDenial {
    pub(crate) from: Classification,
    pub(crate) to: DestinationId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawContract {
    api_version: String,
    id: ContractId,
    revision: NonZeroU32,
    objective: String,
    permissions: Vec<Selector>,
    denials: Vec<Selector>,
    approvals: Vec<Selector>,
    session: RawSession,
    #[serde(default)]
    information_flow: RawInformationFlow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSession {
    max_dispatches: u32,
    #[serde(default = "default_duration")]
    max_duration_seconds: u32,
}

fn default_duration() -> u32 {
    3_600
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawInformationFlow {
    #[serde(default)]
    destinations: BTreeMap<DestinationId, Classification>,
    #[serde(default)]
    deny: Vec<FlowDenial>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationCode {
    InputLimit,
    InvalidUtf8,
    MalformedYaml,
    UnsupportedYaml,
    MultipleDocuments,
    DuplicateKey,
    InvalidShape,
    UnsupportedSchema,
    InvalidBudget,
    InvalidSessionConstraint,
    InvalidObjective,
    DuplicateRule,
    UnboundApproval,
    UnknownDestination,
    CanonicalEncoding,
}

#[derive(Debug, Serialize)]
pub struct ValidationError {
    pub code: ValidationCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
}

impl ValidationError {
    pub(crate) fn new(code: ValidationCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            line: None,
            column: None,
        }
    }
}

impl Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(f, "line {line}, column {column}: ")?;
        }
        f.write_str(&self.message)
    }
}

impl Error for ValidationError {}

/// Compile one bounded UTF-8 contract into immutable policy and a canonical identity.
pub fn compile(input: &[u8]) -> Result<CompiledContract, ValidationError> {
    let raw: RawContract = serde_json::from_value(yaml::decode(input)?)
        .map_err(|error| ValidationError::new(ValidationCode::InvalidShape, error.to_string()))?;
    let policy = raw.into_policy()?;
    let canonical_json = serde_json::to_vec(&policy).map_err(|error| {
        ValidationError::new(ValidationCode::CanonicalEncoding, error.to_string())
    })?;
    let mut hash = Sha256::new();
    hash.update(DIGEST_DOMAIN);
    hash.update(&canonical_json);
    let digest = ContractDigest::from_bytes(hash.finalize().into());
    Ok(CompiledContract {
        policy,
        canonical_json,
        digest,
    })
}

impl RawContract {
    fn into_policy(self) -> Result<ContractPolicy, ValidationError> {
        if self.api_version != SCHEMA {
            return Err(ValidationError::new(
                ValidationCode::UnsupportedSchema,
                "expected schema writwell.aec/v1alpha1",
            ));
        }

        if self.objective.trim().is_empty() || self.objective.len() > 1_024 {
            return Err(ValidationError::new(
                ValidationCode::InvalidObjective,
                "objective must contain 1 to 1024 UTF-8 bytes and non-whitespace text",
            ));
        }

        let max_dispatches = NonZeroU32::new(self.session.max_dispatches)
            .filter(|limit| limit.get() <= MAX_DISPATCHES)
            .ok_or_else(|| {
                ValidationError::new(
                    ValidationCode::InvalidBudget,
                    "max_dispatches must be in 1..=100000",
                )
            })?;
        if !(1..=MAX_DURATION_SECONDS).contains(&self.session.max_duration_seconds) {
            return Err(ValidationError::new(
                ValidationCode::InvalidSessionConstraint,
                "max_duration_seconds must be in 1..=604800",
            ));
        }

        let permissions = unique(self.permissions, "permissions")?;
        let denials = unique(self.denials, "denials")?;
        let approvals = unique(self.approvals, "approvals")?;
        if !approvals.is_subset(&permissions) {
            return Err(ValidationError::new(
                ValidationCode::UnboundApproval,
                "every approval must match an exact permission",
            ));
        }

        let destinations = self.information_flow.destinations;
        let deny = unique(self.information_flow.deny, "information_flow.deny")?;
        if deny.iter().any(|rule| !destinations.contains_key(&rule.to)) {
            return Err(ValidationError::new(
                ValidationCode::UnknownDestination,
                "every flow denial must reference a declared destination",
            ));
        }

        Ok(ContractPolicy {
            api_version: SchemaVersion::V1Alpha1,
            id: self.id,
            revision: self.revision,
            objective: self.objective,
            permissions,
            denials,
            approvals,
            session: SessionConstraints {
                max_dispatches: ExecutionBudget(max_dispatches),
                max_duration_seconds: self.session.max_duration_seconds,
            },
            information_flow: InformationFlow { destinations, deny },
        })
    }
}

fn unique<T: Ord>(values: Vec<T>, field: &str) -> Result<BTreeSet<T>, ValidationError> {
    let count = values.len();
    let unique: BTreeSet<_> = values.into_iter().collect();
    if unique.len() != count {
        return Err(ValidationError::new(
            ValidationCode::DuplicateRule,
            format!("duplicate rule in {field}"),
        ));
    }
    Ok(unique)
}

use crate::Bytes;
use serde::{Deserialize, Serialize};
use writwell_contract::{ReasonCode, Verdict, WorkflowState};
use writwell_core::{
    Action, Classification, Request, RequestId, ServerId, SessionId, Timestamp, ToolId,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub session: SessionId,
    pub contract: Bytes<32>,
    pub configuration: Bytes<32>,
    pub semantics: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Capture {
    EvidenceOnly,
    AuthorizationMetadata,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Activation {
    SessionCreated,
    WorkflowSessionV1,
    ManagedSessionV1,
    ManagedWorkflowV1,
    MigratedFromM3,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyState {
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    pub as_of: Timestamp,
    pub revision: u64,
    pub consumed: u32,
    pub budget: u32,
    pub confidentiality: Classification,
    pub terminated_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RequestEvidence {
    pub id: RequestId,
    pub commitment: Bytes<32>,
    pub server: ServerId,
    pub tool: ToolId,
    pub action: Action,
    pub resource_commitment: Bytes<32>,
    pub schema: Bytes<32>,
    pub metadata: Option<Request>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Denied,
    Pending,
    ApprovalUnavailable,
    Duplicate,
    ConflictingIdentity,
    Reserved,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Authorization {
    pub request: RequestEvidence,
    pub verdict: Verdict,
    pub reason: ReasonCode,
    pub disposition: Disposition,
    pub before: PolicyState,
    pub after: PolicyState,
    pub approval: Option<RequestId>,
    pub reservation: Option<RequestId>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalChange {
    Pending,
    Approved,
    Denied,
    Revoked,
    Expired,
    Consumed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionChange {
    Terminated,
    Expired,
    OperatorEnrolled,
    OperatorCredentialRotated,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Execution {
    Attempted,
    Success,
    ToolError,
    ProtocolError,
    TimedOut,
    CancelledUnknown,
    ConnectionUnknown,
    StoppedBeforeSend,
    RecoveredUnknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Activation {
        activation: Activation,
        capture: Capture,
        state: PolicyState,
    },
    Session {
        change: SessionChange,
        state: PolicyState,
    },
    Authorization(Box<Authorization>),
    ContextV1 {
        change: Box<crate::contexts::Transition>,
    },
    ManagementV1 {
        revision: u64,
        change: Box<crate::management::Change>,
    },
    ManagementDeniedV1 {
        request: Box<RequestEvidence>,
        revision: u64,
    },
    WorkflowV1 {
        identity: Bytes<32>,
        status: WorkflowState,
        revision: u64,
        state: PolicyState,
    },
    WorkflowDeniedV1 {
        status: WorkflowState,
        revision: u64,
        request: Box<RequestEvidence>,
    },
    Approval {
        request: RequestId,
        commitment: Bytes<32>,
        change: ApprovalChange,
        expires_at: Timestamp,
    },
    Execution {
        request: RequestId,
        commitment: Bytes<32>,
        revision: u64,
        state: Execution,
    },
}

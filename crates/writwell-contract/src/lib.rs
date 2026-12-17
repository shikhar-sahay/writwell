//! Agent Execution Contract compilation and authorization.

mod compile;
mod decision;
mod session;
mod workflow;
mod yaml;

pub use compile::{
    CompiledContract, ContractPolicy, ExecutionBudget, SchemaVersion, SessionConstraints,
    ValidationCode, ValidationError, compile,
};
pub use decision::{ApprovalChallenge, Decision, ReasonCode, RuleRef, Verdict, evaluate};
pub use session::{
    Reservation, ReservationCounters, ReservationOutcome, Session, SessionCheckpoint, SessionError,
    SessionSnapshot, SessionStore, reservation_counters,
};
pub use workflow::{WorkflowAction, WorkflowState};
pub use yaml::MAX_CONTRACT_BYTES;

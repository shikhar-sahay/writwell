//! Agent Execution Contract compilation and authorization.

mod compile;
mod decision;
mod session;
mod yaml;

pub use compile::{
    CompiledContract, ContractPolicy, ExecutionBudget, SchemaVersion, SessionConstraints,
    ValidationCode, ValidationError, compile,
};
pub use decision::{ApprovalChallenge, Decision, ReasonCode, RuleRef, Verdict, evaluate};
pub use session::{
    Reservation, ReservationOutcome, Session, SessionCheckpoint, SessionError, SessionSnapshot,
    SessionStore,
};
pub use yaml::MAX_CONTRACT_BYTES;

//! Trusted tool binding and stdio gateway lifecycle.

pub mod config;
mod durable;
mod management;
mod operator;
pub use management::CatalogReport;
pub use writwell_evidence::management as registry;
pub use writwell_storage::policy_record;

pub use operator::{OperatorCommand, initialize_operator, operator_call};
pub use writwell_contract::WorkflowAction;
pub use writwell_storage::{Capture, Entries, EventKind, ReceiptQuery, ReviewAction};
mod gateway;
mod schema;
mod upstream;

#[cfg(feature = "test-checkpoints")]
pub use gateway::{Checkpoint, serve_observed};
pub use gateway::{GatewayError, inspect, serve};

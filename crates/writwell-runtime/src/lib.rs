//! Trusted tool binding and stdio gateway lifecycle.

pub mod config;
mod deployment;
pub use deployment::Maintenance;
mod durable;
mod identity;
mod management;
mod operations;
mod operator;
pub use management::CatalogReport;
pub use writwell_evidence::management as registry;
pub use writwell_storage::policy_record;

pub use operator::{
    ContextEnrollment, OperatorCommand, ScopedOperatorCredential, initialize_operator,
    operator_call, provision_context_credential, provision_scoped_login,
};
pub use writwell_contract::WorkflowAction;
pub use writwell_evidence::contexts;
pub use writwell_storage::{Capture, Entries, EventKind, ReceiptQuery, ReviewAction};
mod gateway;
mod http_ingress;
mod http_upstream;
mod schema;
mod upstream;

#[cfg(feature = "test-checkpoints")]
pub use gateway::{Checkpoint, serve_observed};
pub use gateway::{GatewayError, http_health, inspect, serve, serve_http};

pub use writwell_mcp::strict_json as strict_operator_json;

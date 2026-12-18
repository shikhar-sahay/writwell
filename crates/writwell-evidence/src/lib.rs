//! Portable evidence formats and offline verification. This crate cannot dispatch tools.
mod chain;
pub mod contexts;
mod encoding;
mod event;
pub mod management;
mod workflow;

pub use chain::{
    Bundle, Chain, Checkpoint, Coverage, Head, Receipt, Report, Signer, TrustedKey, WorkflowReport,
    verify,
};
pub use encoding::{Bytes, Error, canonical, decode, hash};
pub use event::{
    Activation, ApprovalChange, Authorization, Capture, Context, Disposition, Event, Execution,
    PolicyState, RequestEvidence, SessionChange,
};

pub const VERSION: u16 = 1;
pub const SEMANTICS_VERSION: u16 = 1;
pub const MAX_RECEIPT_BYTES: usize = 4096;
pub const MAX_RECEIPTS: usize = 16_384;
pub const MAX_BUNDLE_BYTES: usize = MAX_RECEIPTS * MAX_RECEIPT_BYTES + 4096;

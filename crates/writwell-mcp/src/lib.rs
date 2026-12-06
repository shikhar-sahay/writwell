//! Bounded MCP 2026-07-28 JSON-RPC messages and stdio framing.

mod framing;
mod json;
mod rpc;

pub use framing::{FrameReader, write_frame};
pub use json::strict_json;
pub use rpc::*;

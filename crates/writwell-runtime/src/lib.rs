//! Trusted tool binding and stdio gateway lifecycle.

pub mod config;
mod gateway;
mod schema;
mod upstream;

pub use gateway::{GatewayError, inspect, serve};

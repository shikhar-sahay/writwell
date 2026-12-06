//! SQLite durability and exclusive ownership for Writwell authorization.

mod database;
mod files;

pub use database::{Database, StorageError, sqlite_version};
pub use files::{create_private_file, read_private_file};

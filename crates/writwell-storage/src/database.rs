use crate::files::{
    check_private_directory, create_private_directory, create_private_file, open_private,
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{error::Error, fmt, fs::File, io, path::Path, time::Duration};

const SCHEMA: &str = include_str!("schema.sql");
const APP_ID: i64 = 0x5752_4954;
const VERSION: i64 = 1;
const OWNER: &str = ".writwell-owner";

#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    Sql(rusqlite::Error),
    Owned,
    UnsafePath,
    Incompatible,
    Durability,
    Corrupt,
    Clock,
    Limits,
    State,
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Io(_) => "durable state files are unavailable",
            Self::Sql(_) => "durable SQLite operation failed",
            Self::Owned => "another gateway owns this authorization database",
            Self::UnsafePath => "durable state must use a private, regular local path",
            Self::Incompatible => {
                "durable authorization schema or security identity is incompatible"
            }
            Self::Durability => "required SQLite durability settings are unavailable",
            Self::Corrupt => "durable authorization state is inconsistent",
            Self::Clock => "trusted time precedes the durable session clock",
            Self::Limits => "durable authorization limit exhausted",
            Self::State => "durable authorization transition is not available",
        })
    }
}

impl Error for StorageError {}

impl From<io::Error> for StorageError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<rusqlite::Error> for StorageError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

pub struct Database {
    pub(crate) conn: Connection,
    _owner: File,
}

impl Database {
    pub fn initialize(path: &Path) -> Result<Self, StorageError> {
        let parent = state_directory(path)?;
        create_private_directory(parent)?;
        create_private_file(&parent.join(OWNER), b"")?;
        create_private_file(path, b"")?;
        let mut db = Self::acquire(path)?;
        let journal: String = db
            .conn
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        if journal != "wal" {
            return Err(StorageError::Durability);
        }
        db.configure()?;
        apply_migration(&mut db.conn, |_| Ok(()))?;
        db.verify_schema()?;
        Ok(db)
    }

    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let db = Self::acquire(path)?;
        db.configure()?;
        db.verify_schema()?;
        Ok(db)
    }

    fn acquire(path: &Path) -> Result<Self, StorageError> {
        let parent = state_directory(path)?;
        let owner = open_private(&parent.join(OWNER))?;
        owner.try_lock().map_err(|_| StorageError::Owned)?;
        open_private(path)?;
        for suffix in ["-wal", "-shm", "-journal"] {
            let companion = parent.join(format!(
                "{}{suffix}",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .ok_or(StorageError::UnsafePath)?
            ));
            match companion.symlink_metadata() {
                Ok(_) => {
                    open_private(&companion)?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_millis(300))?;
        Ok(Self {
            conn,
            _owner: owner,
        })
    }

    fn configure(&self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;",
        )?;
        let journal: String = self
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        if journal != "wal"
            || pragma(&self.conn, "synchronous")? != 2
            || pragma(&self.conn, "foreign_keys")? != 1
            || pragma(&self.conn, "trusted_schema")? != 0
        {
            return Err(StorageError::Durability);
        }
        let current = pragma(&self.conn, "page_count")?;
        if current > 32_768 || pragma(&self.conn, "max_page_count=32768")? != 32_768 {
            return Err(StorageError::Limits);
        }
        Ok(())
    }

    fn verify_schema(&self) -> Result<(), StorageError> {
        let checksum = migration_checksum();
        if pragma(&self.conn, "application_id")? != APP_ID
            || pragma(&self.conn, "user_version")? != VERSION
        {
            return Err(StorageError::Incompatible);
        }
        let stored: Option<Vec<u8>> = self.conn.query_row(
            "SELECT checksum FROM migrations WHERE version=?1 AND (SELECT count(*) FROM migrations)=1",
            [VERSION], |row| row.get(0),
        ).optional()?;
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(SCHEMA)?;
        if stored.as_deref() != Some(checksum.as_slice())
            || schema(&self.conn)? != schema(&expected)?
        {
            return Err(StorageError::Incompatible);
        }
        let integrity: String = self
            .conn
            .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
        let has_broken_fk = self.conn.prepare("PRAGMA foreign_key_check")?.exists([])?;
        if integrity != "ok" || has_broken_fk {
            return Err(StorageError::Corrupt);
        }
        Ok(())
    }
}

fn state_directory(path: &Path) -> Result<&Path, StorageError> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or(StorageError::UnsafePath)?;
    if name.is_empty()
        || name.starts_with('.')
        || !name.ends_with(".sqlite")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
    {
        return Err(StorageError::UnsafePath);
    }
    let parent = path
        .parent()
        .filter(|p| p.is_absolute())
        .ok_or(StorageError::UnsafePath)?;
    if let Some(ancestor) = parent.parent() {
        let resolved = ancestor.canonicalize()?;
        if !resolved.is_dir() {
            return Err(StorageError::UnsafePath);
        }
    }
    if parent.exists() {
        check_private_directory(parent)?;
    }
    Ok(parent)
}

fn apply_migration(
    connection: &mut Connection,
    before_commit: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if pragma(&transaction, "user_version")? != 0 || !schema(&transaction)?.is_empty() {
        return Err(StorageError::Incompatible);
    }
    transaction.execute_batch(SCHEMA)?;
    transaction.execute(
        "INSERT INTO migrations VALUES (?1,?2)",
        params![VERSION, migration_checksum().as_slice()],
    )?;
    transaction.pragma_update(None, "application_id", APP_ID)?;
    transaction.pragma_update(None, "user_version", VERSION)?;
    before_commit(&transaction)?;
    transaction.commit()?;
    Ok(())
}

fn pragma(connection: &Connection, static_pragma: &str) -> Result<i64, StorageError> {
    Ok(connection.query_row(&format!("PRAGMA {static_pragma}"), [], |row| row.get(0))?)
}

fn migration_checksum() -> [u8; 32] {
    Sha256::digest(SCHEMA.as_bytes()).into()
}

fn schema(connection: &Connection) -> Result<Vec<(String, String, String)>, StorageError> {
    let mut statement = connection.prepare(
        "SELECT type,name,sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name",
    )?;
    Ok(statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?)
}

pub fn sqlite_version() -> &'static str {
    rusqlite::version()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_is_explicit_and_reopening_is_exclusive() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("state").join("security.sqlite");
        assert!(Database::open(&path).is_err());
        let db = Database::initialize(&path).unwrap();
        assert!(matches!(Database::open(&path), Err(StorageError::Owned)));
        assert!(Database::initialize(&path).is_err());
        drop(db);
        assert!(Database::open(&path).is_ok());
    }

    #[test]
    fn interrupted_schema_transaction_rolls_back() {
        let mut connection = Connection::open_in_memory().unwrap();
        assert!(apply_migration(&mut connection, |_| Err(StorageError::State)).is_err());
        assert_eq!(pragma(&connection, "user_version").unwrap(), 0);
        assert!(schema(&connection).unwrap().is_empty());
        apply_migration(&mut connection, |_| Ok(())).unwrap();
        assert_eq!(pragma(&connection, "user_version").unwrap(), 1);
    }

    #[test]
    fn rejects_migration_drift_or_future_version() {
        for sql in [
            "CREATE TABLE extra (id INTEGER)",
            "PRAGMA user_version=99",
            "UPDATE migrations SET checksum=zeroblob(32)",
        ] {
            let temporary = tempfile::tempdir().unwrap();
            let path = temporary.path().join("state").join("security.sqlite");
            let db = Database::initialize(&path).unwrap();
            db.conn.execute_batch(sql).unwrap();
            drop(db);
            assert!(matches!(
                Database::open(&path),
                Err(StorageError::Incompatible)
            ));
        }
    }
}

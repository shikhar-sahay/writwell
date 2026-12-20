use crate::files::{
    check_private_directory, create_private_directory, create_private_file, open_private,
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    error::Error,
    fmt,
    fs::File,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const SCHEMA: &str = include_str!("schema.sql");
const APP_ID: i64 = 0x5752_4954;
const BASE_VERSION: i64 = 1;
const EVIDENCE_VERSION: i64 = 2;
const WORKFLOW_VERSION: i64 = 3;
const MANAGEMENT_VERSION: i64 = 4;
pub(crate) const VERSION: i64 = 5;
const CONTEXTS: &str = include_str!("contexts.sql");
const MANAGEMENT: &str = include_str!("management.sql");
const WORKFLOW: &str = include_str!("workflow.sql");
const EVIDENCE: &str = include_str!("evidence.sql");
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
    Signing,
    Evidence(writwell_evidence::Error),
    EvidencePersistence,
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
            Self::Signing => "required evidence signing identity is missing or invalid",
            Self::Evidence(_) => "signed evidence is unavailable or inconsistent",
            Self::EvidencePersistence => "required signed evidence could not be persisted",
        })
    }
}

impl Error for StorageError {}

impl From<writwell_evidence::Error> for StorageError {
    fn from(error: writwell_evidence::Error) -> Self {
        Self::Evidence(error)
    }
}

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
    pub(crate) path: PathBuf,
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
        db.upgrade(|_| Ok(()))?;
        db.upgrade_workflow(|_| Ok(()))?;
        db.upgrade_management(|_| Ok(()))?;
        db.upgrade_contexts(|_| Ok(()))?;
        db.verify_schema(VERSION)?;
        Ok(db)
    }

    pub fn open(path: &Path) -> Result<Self, StorageError> {
        let mut db = Self::acquire(path)?;
        db.configure()?;
        if pragma(&db.conn, "user_version")? == EVIDENCE_VERSION {
            db.verify_schema(EVIDENCE_VERSION)?;
            db.upgrade_workflow(|_| Ok(()))?;
        }
        if pragma(&db.conn, "user_version")? == WORKFLOW_VERSION {
            db.verify_schema(WORKFLOW_VERSION)?;
            db.upgrade_management(|_| Ok(()))?;
        }
        if pragma(&db.conn, "user_version")? == MANAGEMENT_VERSION {
            db.verify_schema(MANAGEMENT_VERSION)?;
            db.upgrade_contexts(|_| Ok(()))?;
        }
        db.verify_schema(VERSION)?;
        Ok(db)
    }

    pub fn open_m3(path: &Path) -> Result<Self, StorageError> {
        let db = Self::acquire(path)?;
        db.configure()?;
        db.verify_schema(BASE_VERSION)?;
        Ok(db)
    }

    pub(crate) fn upgrade(
        &mut self,
        activate: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if pragma(&tx, "user_version")? != BASE_VERSION {
            return Err(StorageError::Incompatible);
        }
        install_migration(&tx, EVIDENCE_VERSION, EVIDENCE)?;
        tx.pragma_update(None, "user_version", EVIDENCE_VERSION)?;
        activate(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn upgrade_workflow(
        &mut self,
        before_commit: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if pragma(&tx, "user_version")? != EVIDENCE_VERSION {
            return Err(StorageError::Incompatible);
        }
        install_migration(&tx, WORKFLOW_VERSION, WORKFLOW)?;
        tx.pragma_update(None, "user_version", WORKFLOW_VERSION)?;
        before_commit(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn upgrade_management(
        &mut self,
        before_commit: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if pragma(&tx, "user_version")? != WORKFLOW_VERSION {
            return Err(StorageError::Incompatible);
        }
        install_migration(&tx, MANAGEMENT_VERSION, MANAGEMENT)?;
        tx.pragma_update(None, "user_version", MANAGEMENT_VERSION)?;
        before_commit(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn upgrade_contexts(
        &mut self,
        before_commit: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if pragma(&tx, "user_version")? != MANAGEMENT_VERSION {
            return Err(StorageError::Incompatible);
        }
        install_migration(&tx, VERSION, CONTEXTS)?;
        tx.pragma_update(None, "user_version", VERSION)?;
        before_commit(&tx)?;
        tx.commit()?;
        Ok(())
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
            path: path.to_path_buf(),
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

    fn verify_schema(&self, version: i64) -> Result<(), StorageError> {
        if pragma(&self.conn, "application_id")? != APP_ID
            || pragma(&self.conn, "user_version")? != version
        {
            return Err(StorageError::Incompatible);
        }
        let mut query = self
            .conn
            .prepare("SELECT version,checksum FROM migrations ORDER BY version")?;
        let stored = query
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let expected = Connection::open_in_memory()?;
        let steps = [
            (BASE_VERSION, SCHEMA),
            (EVIDENCE_VERSION, EVIDENCE),
            (WORKFLOW_VERSION, WORKFLOW),
            (MANAGEMENT_VERSION, MANAGEMENT),
            (VERSION, CONTEXTS),
        ];
        if stored.len() != usize::try_from(version).map_err(|_| StorageError::Incompatible)? {
            return Err(StorageError::Incompatible);
        }
        for ((recorded_version, recorded_digest), (step, sql)) in stored.iter().zip(steps) {
            let normalized = normalized_sql(sql);
            // Released Windows builds could embed either checkout line ending.
            // Accept only the two exact digests of this migration's declared SQL.
            if *recorded_version != step
                || (recorded_digest.as_slice() != checksum(&normalized)
                    && recorded_digest.as_slice() != checksum(&normalized.replace('\n', "\r\n")))
            {
                return Err(StorageError::Incompatible);
            }
            expected.execute_batch(&normalized)?;
        }
        if schema(&self.conn)? != schema(&expected)? {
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
    install_migration(&transaction, BASE_VERSION, SCHEMA)?;
    transaction.pragma_update(None, "application_id", APP_ID)?;
    transaction.pragma_update(None, "user_version", BASE_VERSION)?;
    before_commit(&transaction)?;
    transaction.commit()?;
    Ok(())
}

fn pragma(connection: &Connection, static_pragma: &str) -> Result<i64, StorageError> {
    Ok(connection.query_row(&format!("PRAGMA {static_pragma}"), [], |row| row.get(0))?)
}

fn install_migration(conn: &Connection, version: i64, source: &str) -> Result<(), StorageError> {
    let sql = normalized_sql(source);
    conn.execute_batch(&sql)?;
    conn.execute(
        "INSERT INTO migrations VALUES(?1,?2)",
        params![version, checksum(&sql).as_slice()],
    )?;
    Ok(())
}

fn normalized_sql(sql: &str) -> Cow<'_, str> {
    if sql.contains("\r\n") {
        Cow::Owned(sql.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(sql)
    }
}

fn checksum(schema: &str) -> [u8; 32] {
    Sha256::digest(schema.as_bytes()).into()
}

fn schema(connection: &Connection) -> Result<Vec<(String, String, String)>, StorageError> {
    let mut statement = connection.prepare(
        "SELECT type,name,sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name",
    )?;
    Ok(statement
        .query_map([], |row| {
            let sql: String = row.get(2)?;
            Ok((row.get(0)?, row.get(1)?, normalized_sql(&sql).into_owned()))
        })?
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
    fn v2_workflow_migration_is_atomic_and_preserves_legacy_evidence() {
        use crate::{Authority, Context};
        use std::sync::Arc;
        use writwell_core::Timestamp;
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("state").join("security.sqlite");
        let context = Context {
            contract: Arc::new(
                writwell_contract::compile(include_bytes!(
                    "../../../contracts/examples/local-read.yaml"
                ))
                .unwrap(),
            ),
            session: "legacy".parse().unwrap(),
            configuration: [8; 32],
            approval_seconds: 30,
            max_records: 64,
        };
        let authority = Authority::initialize(
            Database::initialize(&path).unwrap(),
            context.clone(),
            Timestamp(1),
        )
        .unwrap();
        let old_key = authority.public_key();
        let original = writwell_evidence::canonical(&authority.evidence_bundle().unwrap()).unwrap();
        drop(authority);
        let mut db = Database::acquire(&path).unwrap();
        db.configure().unwrap();
        db.conn.execute_batch("DROP TABLE context_login_keys; DROP TABLE context_head; DROP TABLE configuration_snapshots; DROP TABLE policy_revisions; DROP TABLE server_revisions; DROP TABLE management_head; DROP TABLE workflows; DELETE FROM migrations WHERE version>=3; PRAGMA user_version=2;").unwrap();
        db.verify_schema(EVIDENCE_VERSION).unwrap();
        assert!(db.upgrade_workflow(|_| Err(StorageError::State)).is_err());
        db.verify_schema(EVIDENCE_VERSION).unwrap();
        drop(db);
        let mut authority = Authority::open(Database::open(&path).unwrap(), context).unwrap();
        assert_eq!(authority.public_key(), old_key);
        assert_eq!(
            writwell_evidence::canonical(&authority.evidence_bundle().unwrap()).unwrap(),
            original
        );
        assert!(
            authority
                .status(Timestamp(2))
                .unwrap()
                .get("workflow")
                .is_none()
        );
    }

    #[test]
    fn v3_management_migration_rolls_back_and_standalone_bytes_are_unchanged() {
        use crate::{Authority, Context};
        use std::sync::Arc;
        use writwell_core::Timestamp;
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("state").join("legacy.sqlite");
        let context = Context {
            contract: Arc::new(
                writwell_contract::compile(include_bytes!(
                    "../../../contracts/examples/local-read.yaml"
                ))
                .unwrap(),
            ),
            session: "legacy-v3".parse().unwrap(),
            configuration: [23; 32],
            approval_seconds: 15,
            max_records: 100,
        };
        let authority = Authority::initialize(
            Database::initialize(&path).unwrap(),
            context.clone(),
            Timestamp(1),
        )
        .unwrap();
        let key = authority.public_key();
        let bundle = writwell_evidence::canonical(&authority.evidence_bundle().unwrap()).unwrap();
        drop(authority);
        let mut db = Database::acquire(&path).unwrap();
        db.configure().unwrap();
        db.conn.execute_batch("DROP TABLE context_login_keys; DROP TABLE context_head; DROP TABLE configuration_snapshots; DROP TABLE policy_revisions; DROP TABLE server_revisions;
            DROP TABLE management_head; DELETE FROM migrations WHERE version>=4; PRAGMA user_version=3;").unwrap();
        db.verify_schema(WORKFLOW_VERSION).unwrap();
        assert!(db.upgrade_management(|_| Err(StorageError::State)).is_err());
        db.verify_schema(WORKFLOW_VERSION).unwrap();
        drop(db);
        let owner = Authority::open(Database::open(&path).unwrap(), context).unwrap();
        assert_eq!(owner.public_key(), key);
        assert_eq!(
            writwell_evidence::canonical(&owner.evidence_bundle().unwrap()).unwrap(),
            bundle
        );
        assert!(owner.registry().is_err());
    }

    #[test]
    fn v4_migration_keeps_signed_managed_state_and_rolls_back_on_failure() {
        use crate::{Authority, Capture, Context};
        use std::sync::Arc;
        use writwell_core::Timestamp;
        use writwell_evidence::{
            Bytes, canonical,
            management::{Change, ServerRevision, Snapshot},
        };
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("state").join("m8.sqlite");
        let contract = writwell_contract::compile(include_bytes!(
            "../../../contracts/examples/local-read.yaml"
        ))
        .unwrap();
        let policy = contract.digest().to_string().parse().unwrap();
        let context = Context {
            contract: Arc::new(contract),
            session: "m8-session".parse().unwrap(),
            configuration: [8; 32],
            approval_seconds: 30,
            max_records: 64,
        };
        let server = ServerRevision {
            remote: None,
            server: "files".parse().unwrap(),
            launch: Bytes([27; 32]),
            pins: vec![writwell_evidence::management::Pin {
                alias: "read".into(),
                tool: "read_file".parse().unwrap(),
                action: "read".parse().unwrap(),
                resource_argument: "path".into(),
                schema: Bytes([28; 32]),
                flow: writwell_core::DataFlow::Local {
                    classification: writwell_core::Classification::Public,
                },
            }],
        };
        let profile = Snapshot {
            policy,
            servers: [(server.server.clone(), server.digest().unwrap())].into(),
            constraints: Bytes([29; 32]),
        };
        let workflow = "m8-workflow".parse().unwrap();
        let mut owner = Authority::initialize_managed(
            Database::initialize(&path).unwrap(),
            context.clone(),
            Timestamp(1),
            Capture::AuthorizationMetadata,
            Some(&workflow),
            Some(&profile),
        )
        .unwrap();
        owner
            .manage(
                0,
                Change::AdmitServer { record: server },
                None,
                Timestamp(2),
            )
            .unwrap();
        let key = owner.public_key();
        let bundle = canonical(&owner.evidence_bundle().unwrap()).unwrap();
        let checkpoint = owner.evidence_checkpoint(Timestamp(2)).unwrap();
        let registry = owner.registry().unwrap().clone();
        drop(owner);
        let mut historical = Database::acquire(&path).unwrap();
        historical.configure().unwrap();
        historical
            .conn
            .execute_batch(
                "DROP TABLE context_login_keys; DROP TABLE context_head;
             DELETE FROM migrations WHERE version=5; PRAGMA user_version=4;",
            )
            .unwrap();
        historical.verify_schema(MANAGEMENT_VERSION).unwrap();
        assert!(matches!(
            historical.upgrade_contexts(|_| Err(StorageError::State)),
            Err(StorageError::State)
        ));
        historical.verify_schema(MANAGEMENT_VERSION).unwrap();
        drop(historical);
        let owner = Authority::open_managed(
            Database::open(&path).unwrap(),
            context,
            Some(&workflow),
            Some(&profile),
        )
        .unwrap();
        assert_eq!(owner.public_key(), key);
        assert_eq!(
            canonical(&owner.evidence_bundle().unwrap()).unwrap(),
            bundle
        );
        assert_eq!(owner.evidence_checkpoint(Timestamp(2)).unwrap(), checkpoint);
        assert_eq!(owner.registry().unwrap(), &registry);
        assert!(matches!(
            owner.context_authority(),
            Err(StorageError::Incompatible)
        ));
    }

    #[test]
    fn historical_checkout_line_endings_do_not_change_schema_identity() {
        for windows in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("state").join("legacy.sqlite");
            let mut db = Database::initialize(&path).unwrap();
            db.conn
                .execute_batch(
                    "DROP TABLE context_login_keys; DROP TABLE context_head; DROP TABLE configuration_snapshots; DROP TABLE policy_revisions;
                DROP TABLE server_revisions; DROP TABLE management_head; DROP TABLE workflows;
                DELETE FROM migrations WHERE version>=4; PRAGMA user_version=3;",
                )
                .unwrap();
            let normalized = normalized_sql(WORKFLOW);
            let historical_sql = if windows {
                normalized.replace('\n', "\r\n")
            } else {
                normalized.into_owned()
            };
            db.conn.execute_batch(&historical_sql).unwrap();
            db.conn
                .execute(
                    "UPDATE migrations SET checksum=?1 WHERE version=3",
                    [checksum(&historical_sql).as_slice()],
                )
                .unwrap();
            let recorded: String = db
                .conn
                .query_row(
                    "SELECT lower(hex(checksum)) FROM migrations WHERE version=3",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(
                recorded,
                if windows {
                    "1861d640725b6a89a41e392b919f9cd38ac56b78532e0ff4d38bcb7e4747d2c4"
                } else {
                    "1cc35334552886662275426f36ec39ed8aa026f8ff8eeddedef572ba5d8b5e90"
                }
            );
            db.verify_schema(WORKFLOW_VERSION).unwrap();
            db.upgrade_management(|_| Ok(())).unwrap();
            db.upgrade_contexts(|_| Ok(())).unwrap();
            db.verify_schema(VERSION).unwrap();
            db.conn
                .execute(
                    "UPDATE migrations SET checksum=zeroblob(32) WHERE version=3",
                    [],
                )
                .unwrap();
            assert!(matches!(
                db.verify_schema(VERSION),
                Err(StorageError::Incompatible)
            ));
        }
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
    fn v1_upgrade_preserves_unsigned_operational_history() {
        use crate::{Authority, Capture, Context, Entries};
        use std::sync::Arc;
        use writwell_core::Timestamp;
        use writwell_evidence::{Activation, Event, Execution};
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("state");
        let path = directory.join("security.sqlite");
        create_private_directory(&directory).unwrap();
        create_private_file(&directory.join(OWNER), b"").unwrap();
        create_private_file(&path, b"").unwrap();
        let mut db = Database::acquire(&path).unwrap();
        db.conn.execute_batch("PRAGMA journal_mode=WAL").unwrap();
        db.configure().unwrap();
        apply_migration(&mut db.conn, |_| Ok(())).unwrap();
        let source = include_str!("../../../contracts/examples/approved-update.yaml")
            .replace("max_dispatches: 1", "max_dispatches: 2");
        let contract = writwell_contract::compile(source.as_bytes()).unwrap();
        let budget = contract.policy().session().budget().max_dispatches();
        let session = Context {
            contract: Arc::new(contract),
            session: "old".parse().unwrap(),
            configuration: [17; 32],
            approval_seconds: 30,
            max_records: 100,
        };
        let expiry = 10 + session.contract.policy().session().max_duration_seconds();
        db.conn
            .execute(
                "INSERT INTO sessions VALUES(1,'old',?1,?2,10,?3,12,NULL,2,?4,2,2)",
                params![
                    session.contract.digest().to_string(),
                    session.configuration.as_slice(),
                    expiry,
                    budget
                ],
            )
            .unwrap();
        db.conn.execute_batch(
            r#"INSERT INTO authority VALUES(1,'operator',zeroblob(32));
             INSERT INTO requests VALUES
             ('prior','old',zeroblob(32),'{}','{"classification":"confidential"}','[]',printf('%064d',1),
              10,12,'consumed',30,'recovered_unknown',1,'unfinished_at_restart'),
             ('inflight','old',CAST(printf('%032d',7) AS BLOB),'{}','{"classification":"public"}','[]',printf('%064d',2),
              11,12,'none',NULL,'attempted',2,NULL);
             INSERT INTO approval_events VALUES
                ('prior','pending','gateway',10),('prior','approved','operator',11),('prior','consumed','gateway',12);"#
        ).unwrap();
        assert!(db.upgrade(|_| Err(StorageError::State)).is_err());
        db.verify_schema(BASE_VERSION).unwrap();
        drop(db);
        assert!(matches!(
            Database::open(&path),
            Err(StorageError::Incompatible)
        ));
        let mut authority = Authority::migrate_m3(
            Database::open_m3(&path).unwrap(),
            session,
            Capture::EvidenceOnly,
            Timestamp(13),
        )
        .unwrap();
        let bundle = authority.evidence_bundle().unwrap();
        assert_eq!(bundle.receipts.len(), 1);
        assert!(matches!(bundle.receipts[0].event, Event::Activation {
            activation: Activation::MigratedFromM3, state, ..
        } if state.consumed == 2));
        assert_eq!(bundle.receipts[0].body.at, Timestamp(13));
        let record = authority
            .show(Entries::Approvals, &"prior".parse().unwrap(), Timestamp(13))
            .unwrap();
        assert_eq!(record["approval"], "consumed");
        assert_eq!(record["phase"], "recovered_unknown");
        let state = authority.status(Timestamp(13)).unwrap();
        assert_eq!(state["consumed"], 2);
        assert_eq!(state["confidentiality"], "confidential");
        assert_eq!(state["unknown"], 1);
        assert_eq!(authority.recover(Timestamp(14)).unwrap(), 1);
        let bundle = authority.evidence_bundle().unwrap();
        assert!(matches!(&bundle.receipts[1].event, Event::Execution {
            state: Execution::RecoveredUnknown, request, ..
        } if request.to_string() == "inflight"));
        writwell_evidence::verify(&bundle, &authority.public_key(), None).unwrap();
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

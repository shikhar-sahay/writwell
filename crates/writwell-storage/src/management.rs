use crate::{
    Authority, StorageError,
    evidence::Journal,
    session::{expire, touch},
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use std::collections::BTreeSet;
use writwell_contract::{CompiledContract, compile};
use writwell_core::{DataFlow, Timestamp};
use writwell_evidence::{
    Event, canonical, decode,
    management::{Change, Digest, PolicyRevision, Reference, Registry, Snapshot},
};

pub fn policy_record(contract: &CompiledContract) -> Result<PolicyRevision, StorageError> {
    let policy = contract.policy();
    Ok(PolicyRevision {
        id: policy.id().clone(),
        version: policy.revision().get(),
        digest: contract.digest().to_string().parse()?,
        references: policy
            .selectors()
            .map(|selector| Reference {
                server: selector.server.clone(),
                tool: selector.tool.clone(),
                action: selector.action.clone(),
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    })
}

pub(crate) fn initialize(
    tx: &Transaction<'_>,
    journal: &Journal,
    profile: &Snapshot,
    at: Timestamp,
) -> Result<(), StorageError> {
    let registry = Registry::first(profile.clone())?;
    tx.execute(
        "INSERT INTO management_head VALUES (1,0,?1)",
        [canonical(&registry)?],
    )?;
    journal.append(
        tx,
        at,
        Event::ManagementV1 {
            revision: 0,
            change: Box::new(Change::Initialize {
                profile: profile.clone(),
            }),
        },
    )
}

pub(crate) fn load(connection: &Connection) -> Result<Option<Registry>, StorageError> {
    let row: Option<(i64, Vec<u8>)> = connection
        .query_row(
            "SELECT revision,state FROM management_head WHERE singleton=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    row.map(|(revision, bytes)| {
        let registry: Registry = decode(&bytes, 262_144, 32_768)?;
        if i64::try_from(registry.revision).ok() != Some(revision) {
            return Err(StorageError::Corrupt);
        }
        Ok(registry)
    })
    .transpose()
}

fn policy_source(
    connection: &Connection,
    registry: &Registry,
    digest: Digest,
) -> Result<String, StorageError> {
    let expected = &registry
        .policies
        .get(&digest)
        .ok_or(StorageError::State)?
        .record;
    let (source, compiled): (String, Vec<u8>) = connection.query_row(
        "SELECT source,compiled FROM policy_revisions WHERE digest=?1",
        [digest.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let canonical = compile(source.as_bytes()).map_err(|_| StorageError::Corrupt)?;
    if canonical.canonical_json() != compiled || &policy_record(&canonical)? != expected {
        return Err(StorageError::Corrupt);
    }
    Ok(source)
}

fn validate_snapshot_inventory(
    connection: &Connection,
    registry: &Registry,
    snapshot: &Snapshot,
) -> Result<(), StorageError> {
    let source = policy_source(connection, registry, snapshot.policy)?;
    let policy = compile(source.as_bytes()).map_err(|_| StorageError::Corrupt)?;
    for revision in snapshot.servers.values() {
        let row = &registry
            .server_revisions
            .get(revision)
            .ok_or(StorageError::Corrupt)?
            .record;
        let stored: Vec<u8> = connection.query_row(
            "SELECT body FROM server_revisions WHERE digest=?1",
            [revision.to_string()],
            |row| row.get(0),
        )?;
        if stored != canonical(row)? {
            return Err(StorageError::Corrupt);
        }
        if row.pins.iter().any(|pin| matches!(&pin.flow,
            DataFlow::Transfer { destination, .. } if !policy.policy().declares_destination(destination))) {
            return Err(StorageError::Incompatible);
        }
    }
    Ok(())
}

impl Authority {
    pub fn registry(&self) -> Result<&Registry, StorageError> {
        self.registry.as_ref().ok_or(StorageError::State)
    }

    pub fn management_policy(&self, digest: Digest) -> Result<String, StorageError> {
        policy_source(&self.db.conn, self.registry()?, digest)
    }

    pub fn preview_management(&self, snapshot: &Snapshot) -> Result<(), StorageError> {
        let registry = self.registry()?;
        registry.compatible(snapshot, true)?;
        validate_snapshot_inventory(&self.db.conn, registry, snapshot)
    }

    pub fn manage(
        &mut self,
        revision: u64,
        change: Change,
        source: Option<&str>,
        at: Timestamp,
    ) -> Result<u64, StorageError> {
        let mut next = self.registry()?.clone();
        next.apply(revision, &change)
            .map_err(|_| StorageError::State)?;
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let state = touch(&tx, &self.context, &self.journal, at)?;
        // Creation of the managed workflow is gated on binding. No late enrollment is possible.
        if matches!(change, Change::Bind { .. })
            && (state.consumed != 0
                || state.terminated.is_some()
                || state.last_seen >= state.expires)
        {
            return Err(StorageError::State);
        }
        match &change {
            Change::AdmitServer { record } => {
                tx.execute(
                    "INSERT INTO server_revisions VALUES(?1,?2,?3)",
                    params![
                        record.digest()?.to_string(),
                        canonical(record)?,
                        state.last_seen
                    ],
                )?;
            }
            Change::AddPolicy { record } => {
                let source = source.ok_or(StorageError::State)?;
                let contract = compile(source.as_bytes()).map_err(|_| StorageError::State)?;
                if &policy_record(&contract)? != record {
                    return Err(StorageError::State);
                }
                tx.execute(
                    "INSERT INTO policy_revisions VALUES(?1,?2,?3,?4)",
                    params![
                        record.digest.to_string(),
                        source,
                        contract.canonical_json(),
                        state.last_seen
                    ],
                )?;
            }
            Change::CreateSnapshot { snapshot } => {
                tx.execute(
                    "INSERT INTO configuration_snapshots VALUES(?1,?2,?3,?4)",
                    params![
                        snapshot.digest()?.to_string(),
                        snapshot.policy.to_string(),
                        canonical(snapshot)?,
                        state.last_seen
                    ],
                )?;
            }
            Change::Activate { digest, .. } | Change::Bind { digest } => {
                let snapshot = next.snapshots.get(digest).ok_or(StorageError::State)?;
                let stored: Vec<u8> = tx.query_row(
                    "SELECT body FROM configuration_snapshots WHERE digest=?1",
                    [digest.to_string()],
                    |row| row.get(0),
                )?;
                if stored != canonical(snapshot)? {
                    return Err(StorageError::Corrupt);
                }
                validate_snapshot_inventory(&tx, &next, snapshot)?;
            }
            _ => {}
        }
        let encoded = canonical(&next)?;
        if encoded.len() > 42_000 {
            return Err(StorageError::Limits);
        }
        crate::request::change_one(tx.execute(
            "UPDATE management_head SET revision=?1,state=?2 WHERE singleton=1 AND revision=?3",
            params![
                i64::try_from(next.revision).map_err(|_| StorageError::Limits)?,
                encoded,
                i64::try_from(revision).map_err(|_| StorageError::Limits)?
            ],
        )?)?;
        let invalidate = change.invalidates_approvals();
        self.journal.append(
            &tx,
            at,
            Event::ManagementV1 {
                revision: next.revision,
                change: Box::new(change),
            },
        )?;
        if invalidate {
            expire(&tx, &self.journal, state.last_seen, true)?;
        }
        tx.commit()?;
        self.registry = Some(next);
        Ok(revision + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Authorization, Capture, Context, Database, Input, Outcome};
    use serde_json::json;
    use std::{
        path::PathBuf,
        sync::{Arc, Barrier, Mutex},
    };
    use writwell_core::{Classification, Request, Selector};
    use writwell_evidence::{
        Bytes,
        management::{Pin, ServerRevision, ServerStatus},
    };

    const SOURCE: &str = include_str!("../../../contracts/examples/local-read.yaml");

    struct Fixture {
        _temp: tempfile::TempDir,
        path: PathBuf,
        context: Context,
        snapshot: Snapshot,
        server: ServerRevision,
    }

    impl Fixture {
        fn setup() -> (Self, Authority) {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("state").join("owner.sqlite");
            let contract = compile(SOURCE.as_bytes()).unwrap();
            let policy = policy_record(&contract).unwrap();
            let server = ServerRevision {
                server: "project-fs".parse().unwrap(),
                launch: Bytes([11; 32]),
                pins: vec![Pin {
                    alias: "read".into(),
                    tool: "read_text_file".parse().unwrap(),
                    action: "read".parse().unwrap(),
                    resource_argument: "path".into(),
                    schema: Bytes([7; 32]),
                    flow: DataFlow::Local {
                        classification: Classification::Confidential,
                    },
                }],
            };
            let digest = server.digest().unwrap();
            let snapshot = Snapshot {
                policy: policy.digest,
                servers: [(server.server.clone(), digest)].into(),
                constraints: Bytes([6; 32]),
            };
            let context = Context {
                contract: Arc::new(contract),
                session: "registry".parse().unwrap(),
                configuration: [19; 32],
                approval_seconds: 10,
                max_records: 128,
            };
            let mut owner = Authority::initialize_managed(
                Database::initialize(&path).unwrap(),
                context.clone(),
                Timestamp(1),
                Capture::AuthorizationMetadata,
                None,
                Some(&snapshot),
            )
            .unwrap();
            for (change, source) in [
                (
                    Change::AdmitServer {
                        record: server.clone(),
                    },
                    None,
                ),
                (Change::ValidateServer { digest }, None),
                (
                    Change::SetServer {
                        server: server.server.clone(),
                        status: ServerStatus::Enabled,
                    },
                    None,
                ),
                (
                    Change::AddPolicy {
                        record: policy.clone(),
                    },
                    Some(SOURCE),
                ),
                (
                    Change::ValidatePolicy {
                        digest: policy.digest,
                    },
                    None,
                ),
                (
                    Change::CreateSnapshot {
                        snapshot: snapshot.clone(),
                    },
                    None,
                ),
                (
                    Change::Activate {
                        digest: snapshot.digest().unwrap(),
                        rollback: false,
                    },
                    None,
                ),
                (
                    Change::Bind {
                        digest: snapshot.digest().unwrap(),
                    },
                    None,
                ),
            ] {
                owner
                    .manage(
                        owner.registry().unwrap().revision,
                        change,
                        source,
                        Timestamp(2),
                    )
                    .unwrap();
            }
            (
                Self {
                    _temp: temp,
                    path,
                    context,
                    snapshot,
                    server,
                },
                owner,
            )
        }

        fn reopen(&self) -> Authority {
            Authority::open_managed(
                Database::open(&self.path).unwrap(),
                self.context.clone(),
                None,
                Some(&self.snapshot),
            )
            .unwrap()
        }

        fn candidate(&self, owner: &mut Authority, name: &str) -> Digest {
            let source = SOURCE.replace("id: ", &format!("id: {name}-"));
            let policy = policy_record(&compile(source.as_bytes()).unwrap()).unwrap();
            let snapshot = Snapshot {
                policy: policy.digest,
                ..self.snapshot.clone()
            };
            for change in [
                Change::AddPolicy {
                    record: policy.clone(),
                },
                Change::ValidatePolicy {
                    digest: policy.digest,
                },
                Change::CreateSnapshot {
                    snapshot: snapshot.clone(),
                },
            ] {
                let source = matches!(change, Change::AddPolicy { .. }).then_some(source.as_str());
                owner
                    .manage(
                        owner.registry().unwrap().revision,
                        change,
                        source,
                        Timestamp(3),
                    )
                    .unwrap();
            }
            snapshot.digest().unwrap()
        }

        fn reserve(&self, owner: &mut Authority) -> crate::Reservation {
            let request = Request {
                id: "call".parse().unwrap(),
                selector: Selector {
                    server: self.server.server.clone(),
                    tool: "read_text_file".parse().unwrap(),
                    action: "read".parse().unwrap(),
                    resource: "notes/overview.txt".parse().unwrap(),
                },
                flow: DataFlow::Local {
                    classification: Classification::Confidential,
                },
            };
            let arguments = json!({"path":"notes/overview.txt"});
            let fingerprint = Bytes([7; 32]).to_string();
            let outcome = owner
                .authorize(
                    Input {
                        request: &request,
                        exposed_tool: "read",
                        fingerprint: &fingerprint,
                        arguments: &arguments,
                    },
                    Timestamp(4),
                )
                .unwrap();
            let Authorization::Reserved(reservation) = outcome else {
                panic!("expected reservation");
            };
            reservation
        }
    }

    #[test]
    fn failed_activation_is_atomic_and_stale_operators_cannot_both_win() {
        let (fixture, mut owner) = Fixture::setup();
        let left = fixture.candidate(&mut owner, "left");
        let right = fixture.candidate(&mut owner, "right");
        let revision = owner.registry().unwrap().revision;
        let head = owner.evidence_bundle().unwrap().manifest.head;
        owner
            .db
            .conn
            .execute_batch(
                "CREATE TEMP TRIGGER fail_activation BEFORE INSERT ON main.evidence_receipts
             BEGIN SELECT RAISE(ABORT,'synthetic management interruption'); END;",
            )
            .unwrap();
        assert!(
            owner
                .manage(
                    revision,
                    Change::Activate {
                        digest: left,
                        rollback: false
                    },
                    None,
                    Timestamp(4)
                )
                .is_err()
        );
        assert_eq!(owner.registry().unwrap().revision, revision);
        assert_eq!(owner.evidence_bundle().unwrap().manifest.head, head);
        drop(owner);
        let authority = Arc::new(Mutex::new(fixture.reopen()));
        let ready = Arc::new(Barrier::new(2));
        let workers: Vec<_> = [left, right]
            .into_iter()
            .map(|digest| {
                let (authority, ready) = (authority.clone(), ready.clone());
                std::thread::spawn(move || {
                    ready.wait();
                    authority.lock().unwrap().manage(
                        revision,
                        Change::Activate {
                            digest,
                            rollback: false,
                        },
                        None,
                        Timestamp(4),
                    )
                })
            })
            .collect();
        let results: Vec<_> = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        drop(authority);
        let owner = fixture.reopen();
        assert_eq!(owner.registry().unwrap().revision, revision + 1);
        assert_eq!(
            owner.registry().unwrap().bound,
            Some(fixture.snapshot.digest().unwrap())
        );
        assert!(
            matches!(owner.registry().unwrap().default,Some(current) if current==left||current==right)
        );
    }

    #[test]
    fn disable_and_reenable_do_not_revive_an_old_permit() {
        let (fixture, mut owner) = Fixture::setup();
        let reserved = fixture.reserve(&mut owner);
        let revision = owner.registry().unwrap().revision;
        for (increment, status) in [(0, ServerStatus::Disabled), (1, ServerStatus::Enabled)] {
            owner
                .manage(
                    revision + increment,
                    Change::SetServer {
                        server: fixture.server.server.clone(),
                        status,
                    },
                    None,
                    Timestamp(5),
                )
                .unwrap();
            assert!(owner.attempt(&reserved, Timestamp(5)).is_err());
        }
        owner
            .finish(reserved.id(), Outcome::StoppedBeforeSend, Timestamp(5))
            .unwrap();
        drop(owner);
        let mut owner = fixture.reopen();
        let state = owner.status(Timestamp(6)).unwrap();
        assert_eq!(state["consumed"], 1);
        assert_eq!(state["confidentiality"], "confidential");
        assert_eq!(owner.recover(Timestamp(6)).unwrap(), 0);
    }
}

//! Bounded, mutually authenticated loopback operator transport.

use crate::{
    config::Config,
    durable::{Security, wall_time},
    gateway::Clock,
    management::CatalogReport,
    operations::{Category, Event, Operations},
    registry::{Change, Digest, Snapshot},
};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    net::{Ipv4Addr, SocketAddrV4},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncWrite, BufReader},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
use writwell_core::{PrincipalId, RequestId, ServerId, Timestamp};
use writwell_evidence::{
    Bytes,
    contexts::{Actor, Change as ContextChange, credential_digest},
};
use writwell_mcp::{FrameReader, strict_json, write_frame};
use writwell_storage::{Authority, Entries, ReviewAction, create_private_file, read_private_file};

const FRAME: usize = 65_536;
const TIME: Duration = Duration::from_secs(4);

type Key = [u8; 32];
pub(crate) type Shared = Arc<Mutex<Authority>>;

#[derive(Default, Serialize)]
pub(crate) struct Observations {
    upstreams: BTreeMap<ServerId, (&'static str, Timestamp)>,
    dispatch_quarantined: bool,
    ready: bool,
    operations: Operations,
    configured_stdio_upstreams: usize,
    remote: BTreeSet<ServerId>,
    http_mode: Option<&'static str>,
    limits: Option<crate::config::Limits>,
}

pub(crate) type RuntimeHealth = Arc<Mutex<Observations>>;

pub(crate) fn configure_health(settings: &crate::config::Settings) -> RuntimeHealth {
    Arc::new(Mutex::new(Observations {
        remote: settings
            .upstreams
            .iter()
            .filter_map(|upstream| match upstream {
                crate::config::UpstreamConfig::Http(config) => Some(config.id.clone()),
                crate::config::UpstreamConfig::Stdio(_) => None,
            })
            .collect(),
        limits: Some(settings.limits),
        configured_stdio_upstreams: settings
            .upstreams
            .iter()
            .filter(|upstream| matches!(upstream, crate::config::UpstreamConfig::Stdio(_)))
            .count(),
        ..Observations::default()
    }))
}

pub(crate) fn http_ready(health: &RuntimeHealth, dual: bool) -> Result<(), String> {
    health
        .lock()
        .map_err(|_| "runtime health unavailable")?
        .http_mode = Some(if dual { "stdio_and_http" } else { "http_only" });
    Ok(())
}

pub(crate) fn http_healthy(health: &RuntimeHealth) -> bool {
    health
        .lock()
        .is_ok_and(|state| state.ready && !state.dispatch_quarantined && state.http_mode.is_some())
}

pub(crate) fn record(health: &RuntimeHealth, category: Category, count: u32) -> Option<Event> {
    let mut health = health.lock().ok()?;
    match category {
        Category::Ready => health.ready = true,
        Category::Draining => health.ready = false,
        _ => {}
    }
    Some(health.operations.record(category, count))
}

pub(crate) fn record_dispatch_duration(health: &RuntimeHealth, start: std::time::Instant) {
    if let Ok(mut health) = health.lock() {
        health
            .operations
            .dispatch_duration(start.elapsed().as_millis());
    }
}

fn runtime_status(
    status: &mut Value,
    health: &RuntimeHealth,
) -> Result<(), writwell_storage::StorageError> {
    let health = health
        .lock()
        .map_err(|_| writwell_storage::StorageError::State)?;
    status["upstreams"] = json!(health.upstreams.iter().map(|(server, (state, at))|
        json!({"server":server,"last_observed":state,"observed_at":at,
            "transport":if health.remote.contains(server) { "streamable_http" } else { "stdio" }})).collect::<Vec<_>>());
    status["deployment"] = json!({
        "ingress":health.http_mode.unwrap_or("stdio"),
        "configured_http_upstreams":health.remote.len(),
        "configured_stdio_upstreams":health.configured_stdio_upstreams,
        "limits":health.limits,
    });
    status["dispatch_quarantined"] = json!(health.dispatch_quarantined);
    let readiness = if health.dispatch_quarantined {
        "unavailable"
    } else if !health.ready {
        "not_ready"
    } else if health
        .upstreams
        .values()
        .any(|(state, _)| !matches!(*state, "catalog_verified" | "response_observed"))
    {
        "upstream_degraded"
    } else {
        "ready"
    };
    status["operations"] = json!({
        "format":"writwell.runtime-observations/v1",
        "source":"process_local",
        "readiness":readiness,
        "uptime_seconds":health.operations.uptime(),
        "observations":health.operations,
    });
    Ok(())
}

pub(crate) fn observe(
    health: &RuntimeHealth,
    server: &ServerId,
    state: &'static str,
    clock: Clock,
) {
    if let Some(at) = clock.now()
        && let Ok(mut health) = health.lock()
    {
        health.upstreams.insert(server.clone(), (state, at));
    }
}

pub(crate) fn quarantine(health: &RuntimeHealth) {
    if let Ok(mut health) = health.lock() {
        health.dispatch_quarantined = true;
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "operation", deny_unknown_fields, rename_all = "snake_case")]
pub enum OperatorCommand {
    Status,
    List {
        entries: Entries,
        offset: u32,
    },
    Show {
        entries: Entries,
        id: RequestId,
    },
    Review {
        id: RequestId,
        digest: String,
        action: ReviewAction,
    },
    Terminate,
    WorkflowTransition {
        id: writwell_core::WorkflowId,
        revision: i64,
        action: writwell_contract::WorkflowAction,
    },
    ContextView,
    ContextChange {
        revision: u64,
        change: Box<ContextChange>,
    },
    ContextLogin {
        revision: u64,
        id: Digest,
        principal: PrincipalId,
        expires_at: Timestamp,
        key: Digest,
    },
    ManagementState,
    ManagementServer {
        digest: Digest,
    },
    ManagementPolicy {
        digest: Digest,
    },
    ManagementCompare {
        before: Digest,
        after: Digest,
    },
    ManagementPreview {
        snapshot: Snapshot,
    },
    ManagementMutation {
        revision: u64,
        change: Box<Change>,
        source: Option<String>,
    },
    ManagementValidateObserved {
        revision: u64,
        digest: Digest,
    },
    WorkstationStatus,
    WorkstationReceipts {
        query: writwell_storage::ReceiptQuery,
    },
    WorkstationKey,
    WorkstationCheckpoint,
    WorkstationList {
        entries: Entries,
        offset: u32,
        status: Option<String>,
    },
    WorkstationReview {
        id: RequestId,
        digest: String,
        action: ReviewAction,
        revision: i64,
    },
    WorkstationTerminate {
        id: writwell_core::SessionId,
        revision: i64,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hello {
    nonce: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    login: Option<Digest>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HelloReply {
    nonce: String,
    proof: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Signed {
    body: Value,
    proof: String,
}

type Mac256 = Hmac<Sha256>;

fn mac(key: &Key, role: &[u8], client: &Key, server: &Key, body: &[u8]) -> Mac256 {
    let mut padded = [0; 64];
    padded[..32].copy_from_slice(key);
    let mut signer = Mac256::new((&padded).into());
    signer.update(b"writwell.operator.v1\0");
    signer.update(role);
    signer.update(client);
    signer.update(server);
    signer.update(body);
    signer
}

pub(crate) fn random() -> Result<Key, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "operating-system random source unavailable")?;
    Ok(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(result, "{byte:02x}");
    }
    result
}

fn unhex(text: &str) -> Result<Key, String> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err("invalid operator protocol field".into());
    }
    let mut bytes = [0; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16)
            .map_err(|_| "invalid operator protocol field")?;
    }
    Ok(bytes)
}

fn verifier(secret: &Key) -> Key {
    let mut hash = Sha256::new();
    hash.update(b"writwell.operator-credential.v1\0");
    hash.update(secret);
    hash.finalize().into()
}

fn key_from_file(path: &Path) -> Result<Key, String> {
    let bytes = read_private_file(path, 32).map_err(|error| error.to_string())?;
    let secret: Key = bytes
        .try_into()
        .map_err(|_| "invalid operator credential file")?;
    Ok(verifier(&secret))
}

fn equal_key(actual: &Key, expected: &Key) -> bool {
    let nonce = [0; 32];
    let tag = mac(actual, b"rotate", &nonce, &nonce, b"")
        .finalize()
        .into_bytes();
    mac(expected, b"rotate", &nonce, &nonce, b"")
        .verify_slice(&tag)
        .is_ok()
}

pub(crate) fn authenticate_local_owner(
    config: &Config,
    authority: &Authority,
) -> Result<(), String> {
    let expected = authority
        .verifier()
        .map_err(|error| error.to_string())?
        .ok_or("operator not initialized")?;
    let actual = key_from_file(&config.durable()?.credential)?;
    if !equal_key(&actual, &expected) {
        return Err("operator credential does not authenticate".into());
    }
    Ok(())
}

pub fn initialize_operator(config: &Config, rotate: bool) -> Result<Value, String> {
    let security = config.durable()?;
    let at = wall_time().ok_or("trusted clock unavailable")?;
    let mut authority = config.open_authority()?;
    if !rotate {
        if authority
            .verifier()
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Err("operator already initialized".into());
        }
        create_private_file(&security.credential, &random()?).map_err(|error| error.to_string())?;
        authority
            .set_verifier(key_from_file(&security.credential)?, false, at)
            .map_err(|error| error.to_string())?;
    } else {
        let expected = authority
            .verifier()
            .map_err(|error| error.to_string())?
            .ok_or("operator not initialized")?;
        let staged = security.credential.with_extension("credential-rotation");
        match fs::symlink_metadata(&staged) {
            Ok(_) if equal_key(&key_from_file(&staged)?, &expected) => {
                fs::rename(staged, &security.credential)
                    .map_err(|_| "cannot install staged credential")?;
                return Ok(json!({"operator":"rotated"}));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !equal_key(&key_from_file(&security.credential)?, &expected) {
                    return Err("operator credential does not authenticate".into());
                }
                create_private_file(&staged, &random()?).map_err(|error| error.to_string())?;
            }
            Err(_) => return Err("cannot inspect staged credential".into()),
        }
        if !equal_key(&key_from_file(&security.credential)?, &expected) {
            return Err("operator credential does not authenticate".into());
        }
        authority
            .set_verifier(key_from_file(&staged)?, true, at)
            .map_err(|error| error.to_string())?;
        fs::rename(staged, &security.credential)
            .map_err(|_| "cannot install staged credential; rerun rotation offline")?;
    }
    Ok(json!({"operator":if rotate {"rotated"} else {"initialized"}}))
}

pub(crate) struct OperatorServer(JoinHandle<()>);

impl Drop for OperatorServer {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) async fn listen(
    security: &Security,
    authority: Shared,
    clock: Clock,
    health: RuntimeHealth,
    reports: BTreeMap<ServerId, CatalogReport>,
) -> Result<OperatorServer, String> {
    let key = authority
        .lock()
        .map_err(|_| "durable state unavailable")?
        .verifier()
        .map_err(|error| error.to_string())?
        .ok_or("initialize the operator credential before serving")?;
    // An interrupted credential replacement must be finalized offline before serving.
    if !equal_key(&key_from_file(&security.credential)?, &key) {
        return Err("operator credential and durable verifier differ".into());
    }
    let listener = TcpListener::bind(security.endpoint)
        .await
        .map_err(|_| "cannot bind local operator endpoint")?;
    let address = listener
        .local_addr()
        .map_err(|_| "cannot read operator endpoint")?;
    let scratch = security
        .database
        .with_file_name(format!(".operator-{}", hex(&random()?[..12])));
    create_private_file(&scratch, address.to_string().as_bytes())
        .map_err(|error| error.to_string())?;
    if fs::rename(&scratch, security.locator()).is_err() {
        let _ = fs::remove_file(&scratch);
        return Err("cannot publish local operator endpoint".into());
    }
    // Only the operator endpoint is advertised on stderr. Stdout remains MCP.
    let _ = std::io::Write::write_all(
        &mut std::io::stderr().lock(),
        format!("writwell operator listening on {address}\n").as_bytes(),
    );
    let reports = Arc::new(reports);
    let task = tokio::spawn(async move {
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                accepted = listener.accept() => {
                    let Ok((socket,remote)) = accepted else { break; };
                    if remote.ip().is_loopback() && tasks.len() < 8 {
                        let authority = authority.clone();
                        let health = health.clone();
                        let reports = reports.clone();
                        tasks.spawn(async move {
                            let _ = timeout(TIME,handle(socket,key,authority,clock,address.to_string(), health,reports)).await;
                        });
                    }
                }
            }
        }
    });
    Ok(OperatorServer(task))
}

async fn handle(
    socket: TcpStream,
    key: Key,
    authority: Shared,
    clock: Clock,
    endpoint: String,
    health: RuntimeHealth,
    reports: Arc<BTreeMap<ServerId, CatalogReport>>,
) -> Result<(), String> {
    let (rx, mut tx) = socket.into_split();
    let mut rx = FrameReader::new(BufReader::new(rx), FRAME);
    let hello: Hello = receive(&mut rx).await?;
    let client = unhex(&hello.nonce)?;
    let key = if let Some(login) = hello.login {
        let now = clock.now().ok_or("trusted clock unavailable")?;
        authority
            .lock()
            .map_err(|_| "durable state unavailable")?
            .context_login_key(login, now)
            .map_err(|_| "operator authentication failed")?
    } else {
        key
    };
    let server = random()?;
    let proof = hex(&mac(&key, b"hello", &client, &server, b"")
        .finalize()
        .into_bytes());
    send(
        &mut tx,
        &HelloReply {
            nonce: hex(&server),
            proof,
        },
    )
    .await?;
    let packet: Signed = receive(&mut rx).await?;
    verify(&packet, &key, b"request", &client, &server)?;
    let command = serde_json::from_value::<OperatorCommand>(packet.body)
        .map_err(|_| "invalid operator command")?;
    let time = clock.now().ok_or("trusted clock unavailable")?;
    let result = {
        let mut db = authority.lock().map_err(|_| "durable state unavailable")?;
        let actor = if let Some(login) = hello.login {
            db.context_authority()
                .ok()
                .and_then(|state| state.actor(login, time))
                .ok_or("operator session revoked or expired")?
        } else {
            Actor::Owner
        };
        execute(&mut db, command, time, endpoint, &health, &reports, actor)
    };
    let body = match result {
        Ok(value) => json!({"ok":true,"result":value}),
        Err(error) => json!({"ok":false,"error":error.to_string()}),
    };
    send(&mut tx, &signed(body, &key, b"response", &client, &server)).await
}

fn execute(
    authority: &mut Authority,
    command: OperatorCommand,
    now: Timestamp,
    endpoint: String,
    health: &RuntimeHealth,
    reports: &BTreeMap<ServerId, CatalogReport>,
    actor: Actor,
) -> Result<Value, writwell_storage::StorageError> {
    use writwell_storage::StorageError;
    if actor != Actor::Owner
        && !matches!(
            command,
            OperatorCommand::ContextView | OperatorCommand::ContextChange { .. }
        )
    {
        return Err(StorageError::State);
    }
    match command {
        OperatorCommand::ContextView => authority.context_view(&actor, now),
        OperatorCommand::ContextChange { revision, change } => {
            use writwell_evidence::contexts::Lifecycle;
            let category = match change.as_ref() {
                ContextChange::RevokePrincipal { .. }
                | ContextChange::RevokeLogin { .. }
                | ContextChange::SetSession {
                    status: Lifecycle::Revoked,
                    ..
                }
                | ContextChange::SetWorkflow {
                    status: Lifecycle::Revoked,
                    ..
                } => Some(Category::RevocationCommitted),
                ContextChange::Review { .. } => Some(Category::ApprovalReviewed),
                _ => None,
            };
            authority.context_manage(revision, actor.clone(), *change, now)?;
            if let Some(category) = category {
                record(health, category, 1);
            }
            authority.context_view(&actor, now)
        }
        OperatorCommand::ContextLogin {
            revision,
            id,
            principal,
            expires_at,
            key,
        } => {
            authority.context_login(revision, id, principal, expires_at, key.0, now)?;
            Ok(json!({"login":id}))
        }
        OperatorCommand::ManagementState => {
            let registry = authority.registry()?;
            let health = health.lock().map_err(|_| StorageError::State)?;
            Ok(
                json!({"registry":registry,"catalogs":reports,"health":health.upstreams,"observed_at":now}),
            )
        }
        OperatorCommand::ManagementServer { digest } => {
            let registry = authority.registry()?;
            let record = registry
                .server_revisions
                .get(&digest)
                .ok_or(StorageError::State)?;
            let lifecycle = registry
                .servers
                .get(&record.record.server)
                .ok_or(StorageError::Corrupt)?;
            Ok(
                json!({"revision":digest,"record":record,"lifecycle":lifecycle,"catalog":reports.get(&record.record.server)}),
            )
        }
        OperatorCommand::ManagementPolicy { digest } => {
            Ok(json!({"digest":digest,"source":authority.management_policy(digest)?}))
        }
        OperatorCommand::ManagementCompare { before, after } => {
            crate::management::compare_policies(
                &authority.management_policy(before)?,
                &authority.management_policy(after)?,
            )
        }
        OperatorCommand::ManagementPreview { snapshot } => {
            let registry = authority.registry()?;
            let previous = registry
                .default
                .and_then(|current| registry.snapshots.get(&current));
            let status = authority.preview_management(&snapshot);
            let servers: std::collections::BTreeSet<_> = snapshot
                .servers
                .keys()
                .chain(previous.into_iter().flat_map(|s| s.servers.keys()))
                .collect();
            let mut changed = Vec::new();
            let mut inventory = Vec::new();
            for server in servers {
                let old = previous.and_then(|s| s.servers.get(server));
                let new = snapshot.servers.get(server);
                if old == new {
                    continue;
                }
                changed.push(server);
                let pins = |revision: Option<&Digest>| {
                    revision
                        .and_then(|key| registry.server_revisions.get(key))
                        .map_or(&[][..], |entry| entry.record.pins.as_slice())
                };
                let before = pins(old);
                let after = pins(new);
                inventory.push(json!({
                    "server":server, "previous_revision":old, "proposed_revision":new,
                    "removed_or_changed_pins":before.iter().filter(|pin| !after.contains(pin)).collect::<Vec<_>>(),
                    "added_or_changed_pins":after.iter().filter(|pin| !before.contains(pin)).collect::<Vec<_>>(),
                }));
            }
            let digest = snapshot.digest()?;
            record(
                health,
                if status.is_ok() {
                    Category::ConfigurationValidated
                } else {
                    Category::InvalidConfiguration
                },
                1,
            );
            let action = match (
                status.is_ok(),
                registry.snapshots.contains_key(&digest),
                registry.default == Some(digest),
            ) {
                (false, _, _) => "resolve_compatibility",
                (true, _, true) => "already_selected",
                (true, false, _) => "record_snapshot_before_activation",
                (true, true, false) => "confirm_activation_at_current_revision",
            };
            Ok(
                json!({"revision":registry.revision,"proposed":digest,"compatible":status.is_ok(),
                "problem":status.err().map(|error| error.to_string()),"changed_servers":changed,
                "inventory_changes":inventory,"previous_policy":previous.map(|s|s.policy),
                "proposed_policy":snapshot.policy,"bound_unchanged":registry.bound,
                "existing_workflows_rebound":0,"pending_approvals_invalidated":false,
                "operator_action":action}),
            )
        }
        OperatorCommand::ManagementMutation {
            revision,
            change,
            source,
        } => {
            if source.as_ref().is_some_and(|source| source.len() > 12_000) {
                return Err(StorageError::Limits);
            }
            let selection = matches!(change.as_ref(), Change::Activate { .. });
            let revision = authority.manage(revision, *change, source.as_deref(), now)?;
            if selection {
                record(health, Category::ConfigurationSelected, 1);
            }
            Ok(json!({"revision":revision}))
        }
        OperatorCommand::ManagementValidateObserved { revision, digest } => {
            let observation = reports
                .values()
                .find(|report| report.revision == digest)
                .ok_or(StorageError::State)?;
            if !observation.valid() {
                return Err(StorageError::Incompatible);
            }
            Ok(
                json!({"revision":authority.manage(revision, Change::ValidateServer { digest }, None, now)?, "catalog":observation}),
            )
        }
        OperatorCommand::Status => {
            let mut status = authority.status(now)?;
            status["operator_endpoint"] = json!(endpoint);
            runtime_status(&mut status, health)?;
            Ok(status)
        }
        OperatorCommand::List { entries, offset } => authority.list(entries, offset, now),
        OperatorCommand::Show { entries, id } => authority.show(entries, &id, now),
        OperatorCommand::Review { id, digest, action } => {
            let result = authority.review(&id, &digest, action, now)?;
            record(health, Category::ApprovalReviewed, 1);
            Ok(result)
        }
        OperatorCommand::Terminate => {
            authority.terminate(now)?;
            Ok(json!({"status":"terminated"}))
        }
        OperatorCommand::WorkflowTransition {
            id,
            revision,
            action,
        } => authority.transition_workflow(&id, revision, action, now),
        OperatorCommand::WorkstationStatus => {
            let mut status = authority.workstation_status(now)?;
            runtime_status(&mut status, health)?;
            Ok(status)
        }
        OperatorCommand::WorkstationReceipts { query } => authority.receipts(&query),
        OperatorCommand::WorkstationKey => Ok(json!(authority.public_key())),
        OperatorCommand::WorkstationCheckpoint => Ok(json!(authority.workstation_checkpoint(now)?)),
        OperatorCommand::WorkstationList {
            entries,
            offset,
            status,
        } => authority.list_filtered(entries, offset, status.as_deref(), now),
        OperatorCommand::WorkstationReview {
            id,
            digest,
            action,
            revision,
        } => {
            let result = authority.review_bound(&id, &digest, action, Some(revision), now)?;
            record(health, Category::ApprovalReviewed, 1);
            Ok(result)
        }
        OperatorCommand::WorkstationTerminate { id, revision } => {
            let status = authority.status(now)?;
            if status["session"] != json!(id) {
                return Err(writwell_storage::StorageError::State);
            }
            authority.terminate_at_revision(Some(revision), now)?;
            Ok(json!({"status":"terminated"}))
        }
    }
}

struct OperatorIdentity {
    login: Option<Digest>,
    key: Key,
}

impl OperatorIdentity {
    fn load(file: &Path) -> Result<Self, String> {
        let data = read_private_file(file, 64).map_err(|error| error.to_string())?;
        let (login, secret): (Option<Digest>, Key) = match data.as_slice() {
            raw if raw.len() == 32 => (None, raw.try_into().map_err(|_| "invalid credential")?),
            raw if raw.len() == 64 => (
                Some(Bytes(
                    raw[..32].try_into().map_err(|_| "invalid credential")?,
                )),
                raw[32..].try_into().map_err(|_| "invalid credential")?,
            ),
            _ => return Err("invalid operator credential file".into()),
        };
        Ok(Self {
            login,
            key: verifier(&secret),
        })
    }
}

/// The workstation binds its running browser authority to one enrolled login.
pub struct ScopedOperatorCredential(OperatorIdentity);

impl ScopedOperatorCredential {
    pub fn load(path: &Path) -> Result<Self, String> {
        let identity = OperatorIdentity::load(path)?;
        if identity.login.is_none() {
            return Err("the workstation requires an enrolled scoped credential".into());
        }
        Ok(Self(identity))
    }

    pub async fn call(&self, config: &Config, command: OperatorCommand) -> Result<Value, String> {
        operator_call_authenticated(config, &self.0, command).await
    }
}

pub async fn operator_call(
    config: &Config,
    credential: Option<&Path>,
    command: OperatorCommand,
) -> Result<Value, String> {
    let security = config.durable()?;
    let identity = OperatorIdentity::load(credential.unwrap_or(&security.credential))?;
    operator_call_authenticated(config, &identity, command).await
}

async fn operator_call_authenticated(
    config: &Config,
    identity: &OperatorIdentity,
    command: OperatorCommand,
) -> Result<Value, String> {
    let security = config.durable()?;
    let endpoint = if security.endpoint.port() != 0 {
        security.endpoint
    } else {
        let file = read_private_file(&security.locator(), 64).map_err(|error| error.to_string())?;
        let endpoint: SocketAddrV4 = std::str::from_utf8(&file)
            .ok()
            .and_then(|text| text.parse().ok())
            .ok_or("invalid operator endpoint locator")?;
        if endpoint.ip() != &Ipv4Addr::LOCALHOST || endpoint.port() == 0 {
            return Err("invalid operator endpoint locator".into());
        }
        endpoint
    };
    timeout(TIME, call(endpoint, identity.key, identity.login, command))
        .await
        .map_err(|_| "operator connection timed out".to_owned())?
}

pub struct ContextEnrollment {
    pub id: writwell_core::SessionId,
    pub snapshot: Digest,
    pub budget: u32,
    pub expires_at: Timestamp,
}

pub async fn provision_context_credential(
    config: &Config,
    operator: Option<&Path>,
    output: &Path,
    expected: u64,
    enrollment: ContextEnrollment,
) -> Result<Value, String> {
    let ContextEnrollment {
        id,
        snapshot,
        budget,
        expires_at,
    } = enrollment;
    let secret = random()?;
    let result = operator_call(
        config,
        operator,
        OperatorCommand::ContextChange {
            revision: expected,
            change: Box::new(ContextChange::CreateSession {
                id,
                snapshot,
                budget,
                expires_at,
                verifier: credential_digest(Bytes(secret)),
            }),
        },
    )
    .await?;
    create_private_file(output, &secret).map_err(|error| error.to_string())?;
    Ok(result)
}

pub async fn provision_scoped_login(
    config: &Config,
    operator: Option<&Path>,
    output: &Path,
    expected: u64,
    principal: PrincipalId,
    expires_at: Timestamp,
) -> Result<Value, String> {
    let id = random()?;
    let secret = random()?;
    let result = operator_call(
        config,
        operator,
        OperatorCommand::ContextLogin {
            revision: expected,
            id: Bytes(id),
            principal,
            expires_at,
            key: Bytes(verifier(&secret)),
        },
    )
    .await?;
    let mut data = [0; 64];
    data[..32].copy_from_slice(&id);
    data[32..].copy_from_slice(&secret);
    create_private_file(output, &data).map_err(|error| error.to_string())?;
    Ok(result)
}

async fn call(
    endpoint: SocketAddrV4,
    key: Key,
    login: Option<Digest>,
    command: OperatorCommand,
) -> Result<Value, String> {
    let socket = TcpStream::connect(endpoint)
        .await
        .map_err(|_| "operator endpoint unavailable")?;
    let (rx, mut tx) = socket.into_split();
    let mut rx = FrameReader::new(BufReader::new(rx), FRAME);
    let client = random()?;
    send(
        &mut tx,
        &Hello {
            nonce: hex(&client),
            login,
        },
    )
    .await?;
    let reply: HelloReply = receive(&mut rx).await?;
    let server = unhex(&reply.nonce)?;
    mac(&key, b"hello", &client, &server, b"")
        .verify_slice(&unhex(&reply.proof)?)
        .map_err(|_| "operator authentication failed")?;
    let request = signed(json!(command), &key, b"request", &client, &server);
    send(&mut tx, &request).await?;
    let reply: Signed = receive(&mut rx).await?;
    verify(&reply, &key, b"response", &client, &server)?;
    if reply.body["ok"] == true {
        Ok(reply.body["result"].clone())
    } else {
        Err(reply.body["error"]
            .as_str()
            .unwrap_or("operator command failed")
            .into())
    }
}

fn signed(mut body: Value, key: &Key, role: &[u8], client: &Key, server: &Key) -> Signed {
    body.sort_all_objects();
    let proof = hex(&mac(key, role, client, server, body.to_string().as_bytes())
        .finalize()
        .into_bytes());
    Signed { body, proof }
}

fn verify(
    packet: &Signed,
    key: &Key,
    role: &[u8],
    client: &Key,
    server: &Key,
) -> Result<(), String> {
    let mut body = packet.body.clone();
    body.sort_all_objects();
    mac(key, role, client, server, body.to_string().as_bytes())
        .verify_slice(&unhex(&packet.proof)?)
        .map_err(|_| "operator authentication failed".into())
}

async fn send(
    writer: &mut (impl AsyncWrite + Unpin),
    value: &impl Serialize,
) -> Result<(), String> {
    let value = serde_json::to_value(value).map_err(|_| "operator encoding failed")?;
    write_frame(writer, &value, FRAME)
        .await
        .map_err(|_| "operator write failed".into())
}

async fn receive<T: DeserializeOwned>(
    reader: &mut FrameReader<impl AsyncBufRead + Unpin>,
) -> Result<T, String> {
    let frame = reader
        .next()
        .await
        .map_err(|_| "invalid operator frame")?
        .ok_or("operator connection closed")?;
    let value = strict_json(&frame).map_err(|_| "invalid operator JSON")?;
    serde_json::from_value(value).map_err(|_| "invalid operator envelope".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authentication_covers_command_role_key_and_fresh_challenges() {
        let key = [1; 32];
        let client = [2; 32];
        let server = [3; 32];
        let mut packet = signed(
            json!({"operation":"status"}),
            &key,
            b"request",
            &client,
            &server,
        );
        assert!(verify(&packet, &key, b"request", &client, &server).is_ok());
        assert!(verify(&packet, &[5; 32], b"request", &client, &server).is_err());
        assert!(verify(&packet, &key, b"request", &client, &[4; 32]).is_err());
        assert!(verify(&packet, &key, b"response", &client, &server).is_err());
        packet.body["operation"] = json!("terminate");
        assert!(verify(&packet, &key, b"request", &client, &server).is_err());
    }
}

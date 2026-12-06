use crate::{
    config::{Config, Limits, Logging},
    schema::{BoundTool, Candidate, CheckedCall, SchemaError},
    upstream::{Upstream, UpstreamError},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    io::Write,
    num::NonZeroUsize,
    sync::{Arc, mpsc},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufRead, AsyncWrite},
    time::timeout,
};
use writwell_contract::{ReasonCode, Reservation, ReservationOutcome, Session, SessionStore};
use writwell_core::{ContractDigest, ServerId, SessionId, Timestamp};
use writwell_mcp::{
    FrameReader, Incoming, Method, Object, RpcError, discovery, parse_client, server_result,
    write_frame,
};

#[derive(Debug)]
pub struct GatewayError(String);

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for GatewayError {}

#[derive(Clone, Copy)]
struct Clock {
    origin: Instant,
    unix: u64,
}

impl Clock {
    fn start() -> Option<Self> {
        let origin = Instant::now();
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        Some(Self { origin, unix })
    }

    fn now(self) -> Option<Timestamp> {
        self.unix
            .checked_add(self.origin.elapsed().as_secs())
            .map(Timestamp)
    }
}

#[derive(Debug)]
struct Fault {
    code: i32,
    message: &'static str,
    outcome: Option<&'static str>,
}

impl Fault {
    fn new(code: i32, message: &'static str) -> Self {
        Self {
            code,
            message,
            outcome: None,
        }
    }
    fn unknown(message: &'static str) -> Self {
        Self {
            code: -32035,
            message,
            outcome: Some("execution_unknown"),
        }
    }
    fn message(self, id: Value) -> Value {
        let mut error = RpcError::new(Some(id), self.code, self.message);
        error.data = self.outcome.map(|state| json!({"outcome":state}));
        error.into_message()
    }
}

struct Gateway {
    session: Arc<Session>,
    session_id: SessionId,
    digest: ContractDigest,
    clock: Clock,
    sequence: u64,
    upstreams: BTreeMap<ServerId, Upstream>,
    bindings: BTreeMap<String, BoundTool>,
    limits: Limits,
    diagnostics: Option<mpsc::SyncSender<Value>>,
}

/// Owned exactly once. Private construction requires a successful session reservation.
pub(crate) struct Permit {
    call: CheckedCall,
    reservation: Reservation,
}

impl Permit {
    fn issue(
        session: &Session,
        call: CheckedCall,
        at: Timestamp,
    ) -> Result<Self, (Fault, Option<ReasonCode>)> {
        let state_error = |_| (Fault::new(-32032, "Session state unavailable"), None);
        let revision = session.snapshot().map_err(state_error)?.revision();
        match session
            .reserve(&call.request, revision, at)
            .map_err(state_error)?
        {
            ReservationOutcome::Reserved(reservation) => Ok(Self { call, reservation }),
            ReservationOutcome::Rejected(decision) => {
                let reason = decision.reason();
                let fault = match reason {
                    ReasonCode::ApprovalRequired => Fault::new(-32031, "Approval required"),
                    ReasonCode::BudgetExhausted => Fault::new(-32033, "Session budget exhausted"),
                    ReasonCode::SessionExpired
                    | ReasonCode::SessionTerminated
                    | ReasonCode::EvaluationTimeBeforeState
                    | ReasonCode::ContractMismatch => Fault::new(-32032, "Session is inactive"),
                    _ => Fault::new(-32030, "Policy denied tool call"),
                };
                Err((fault, Some(reason)))
            }
        }
    }

    pub(crate) fn into_call(self) -> CheckedCall {
        self.call
    }
}

pub async fn inspect(config: &Config) -> Result<Value, GatewayError> {
    let mut candidates = Vec::new();
    for server in &config.settings.upstreams {
        let mut process = Upstream::start(server, 1, config.settings.limits)
            .map_err(|error| GatewayError(format!("{}: {error}", server.id)))?;
        let discovered = process.catalog().await;
        process
            .shutdown()
            .await
            .map_err(|error| GatewayError(format!("{}: {error}", server.id)))?;
        for tool in discovered.map_err(|error| GatewayError(format!("{}: {error}", server.id)))? {
            let candidate = Candidate::from_tool(&server.id, tool)
                .map_err(|_| GatewayError(format!("{}: cannot fingerprint tool", server.id)))?;
            candidates.push(candidate);
        }
    }
    Ok(json!({"tools": candidates}))
}

pub async fn serve(
    config: Config,
    reader: impl AsyncBufRead + Unpin,
    writer: impl AsyncWrite + Unpin,
) -> Result<(), GatewayError> {
    let (mut gateway, result) = establish(config).await?;
    if let Err(error) = result {
        let _ = gateway.shutdown().await;
        return Err(error);
    }
    let outcome = gateway.run(reader, writer).await;
    let reaped = gateway.shutdown().await;
    outcome.and(reaped)
}

async fn establish(config: Config) -> Result<(Gateway, Result<(), GatewayError>), GatewayError> {
    let settings = config.settings;
    let clock =
        Clock::start().ok_or_else(|| GatewayError("trusted runtime clock unavailable".into()))?;
    let digest = config.contract.digest();
    let session = SessionStore::new(NonZeroUsize::MIN)
        .create(
            config.contract,
            settings.session_id.clone(),
            clock
                .now()
                .ok_or_else(|| GatewayError("trusted runtime clock exceeded range".into()))?,
        )
        .map_err(|error| GatewayError(error.to_string()))?;
    let mut gateway = Gateway {
        session,
        session_id: settings.session_id,
        digest,
        clock,
        sequence: 0,
        upstreams: BTreeMap::new(),
        bindings: BTreeMap::new(),
        limits: settings.limits,
        diagnostics: diagnostics(settings.logging),
    };
    let result = timeout(settings.limits.startup(), async {
        let mut catalogs = BTreeMap::new();
        for (index, server) in settings.upstreams.iter().enumerate() {
            let generation = index as u64 + 1;
            let process = Upstream::start(server, generation, settings.limits)
                .map_err(|error| GatewayError(format!("{}: {error}", server.id)))?;
            let process = gateway
                .upstreams
                .entry(server.id.clone())
                .or_insert(process);
            let catalog = process
                .catalog()
                .await
                .map_err(|error| GatewayError(format!("{}: {error}", server.id)))?;
            catalogs.insert(server.id.clone(), catalog);
        }
        for binding in settings.bindings {
            let process = gateway
                .upstreams
                .get_mut(&binding.server)
                .ok_or_else(|| GatewayError("missing configured upstream process".into()))?;
            let definition = catalogs
                .get(&binding.server)
                .and_then(|catalog| {
                    catalog.iter().find(|tool| {
                        tool.get("name")
                            .and_then(Value::as_str)
                            .is_some_and(|name| name == binding.tool.to_string())
                    })
                })
                .ok_or_else(|| {
                    GatewayError(format!(
                        "configured tool is absent for binding {}",
                        binding.name
                    ))
                })?;
            let candidate =
                Candidate::from_tool(&binding.server, definition.clone()).map_err(|_| {
                    GatewayError(format!("cannot fingerprint binding {}", binding.name))
                })?;
            let name = binding.name.clone();
            let bound =
                BoundTool::new(binding, candidate, process.generation()).map_err(|error| {
                    let reason = match error {
                        SchemaError::FingerprintMismatch => "schema fingerprint mismatch",
                        SchemaError::ResourceMapping => "invalid required string resource field",
                        SchemaError::Unsupported => "unsupported schema keyword or dialect",
                        SchemaError::Invalid => "invalid schema",
                    };
                    GatewayError(format!("{name}: {reason}"))
                })?;
            process.pin(
                bound.configured.tool.clone(),
                bound.configured.fingerprint.clone(),
            );
            gateway.bindings.insert(name, bound);
        }
        if serde_json::to_vec(&server_result(json!("\0".repeat(128)), gateway.list()))
            .map_or(true, |result| result.len() > gateway.limits.response_bytes)
        {
            return Err(GatewayError(
                "bound catalog exceeds downstream response limit".into(),
            ));
        }
        Ok(())
    })
    .await
    .unwrap_or_else(|_| Err(GatewayError("gateway startup timed out".into())));
    Ok((gateway, result))
}

impl Gateway {
    fn list(&self) -> Object {
        Object::from_iter([
            (
                "tools".into(),
                Value::Array(
                    self.bindings
                        .values()
                        .map(|binding| binding.listed.clone())
                        .collect(),
                ),
            ),
            ("ttlMs".into(), json!(0)),
            ("cacheScope".into(), json!("private")),
        ])
    }

    async fn run(
        &mut self,
        reader: impl AsyncBufRead + Unpin,
        mut writer: impl AsyncWrite + Unpin,
    ) -> Result<(), GatewayError> {
        let limits = self.limits;
        let mut reader = FrameReader::new(reader, limits.request_bytes);
        while let Some(frame) = next_frame(&mut reader).await? {
            let (id, method) = match parse_client(&frame) {
                Ok(Incoming::Request { id, method }) => (id, method),
                Ok(_) => continue,
                Err(error) => {
                    send(&mut writer, error.into_message(), limits).await?;
                    continue;
                }
            };
            let response = match method {
                Method::Discover => server_result(id, discovery()),
                Method::List => server_result(id, self.list()),
                Method::Call { name, arguments } => {
                    let active = self.call(&name, arguments);
                    tokio::pin!(active);
                    let mut overlapping = 0;
                    loop {
                        tokio::select! {
                            biased;
                            frame = next_frame(&mut reader) => {
                                let Some(frame) = frame? else { return Ok(()); };
                                overlapping += 1;
                                if overlapping > 16 {
                                    return Err(GatewayError("too many overlapping requests".into()));
                                }
                                match parse_client(&frame) {
                                    Ok(Incoming::Cancel { id: cancelled }) if cancelled == id => {
                                        return Ok(());
                                    }
                                    Ok(Incoming::Request { id: duplicate, .. }) if duplicate == id => {
                                        return Err(GatewayError("duplicate in-flight JSON-RPC identity".into()));
                                    }
                                    Ok(Incoming::Request { id, .. }) => {
                                        send(&mut writer, Fault::new(-32036, "Gateway busy").message(id), limits).await?;
                                    }
                                    Err(error) if error.id.as_ref() == Some(&id) => {
                                        return Err(GatewayError("conflicting in-flight JSON-RPC identity".into()));
                                    }
                                    Err(error) => send(&mut writer, error.into_message(), limits).await?,
                                    _ => {}
                                }
                            }
                            result = &mut active => {
                                break match result {
                                    Ok(result) => server_result(id, result),
                                    Err(error) => error.message(id),
                                };
                            }
                        }
                    }
                }
            };
            send(&mut writer, response, limits).await?;
        }
        Ok(())
    }

    async fn call(&mut self, name: &str, arguments: Object) -> Result<Object, Fault> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| Fault::new(-32603, "Gateway request limit reached"))?;
        let request_id = format!("gateway-{}", self.sequence)
            .parse()
            .map_err(|_| Fault::new(-32603, "Unable to allocate request identity"))?;
        let Some(binding) = self.bindings.get(name) else {
            return Err(Fault::new(-32602, "Unknown tool"));
        };
        let Some(call) = binding.check(request_id, arguments) else {
            return Err(Fault::new(-32602, "Tool arguments rejected"));
        };
        let process = self
            .upstreams
            .get_mut(&call.request.selector.server)
            .ok_or_else(|| Fault::new(-32034, "Upstream unavailable"))?;
        if process.check_binding(&call).is_err() {
            let _ = process.shutdown().await;
            return Err(Fault::new(-32034, "Upstream unavailable"));
        }
        if !process.fits_request(&call) {
            return Err(Fault::new(
                -32602,
                "Normalized tool request exceeds byte limit",
            ));
        }
        let trace = Trace {
            sender: self.diagnostics.as_ref(),
            session: &self.session_id,
            digest: self.digest,
            server: call.request.selector.server.clone(),
            name,
            sequence: self.sequence,
            generation: call.generation,
        };
        let at = self
            .clock
            .now()
            .ok_or_else(|| Fault::new(-32032, "Trusted clock unavailable"))?;
        let permit = match Permit::issue(&self.session, call, at) {
            Ok(permit) => permit,
            Err((fault, reason)) => {
                trace.write(
                    "rejected_before_reservation",
                    reason,
                    self.session
                        .snapshot()
                        .ok()
                        .map(|state| state.reserved_dispatches()),
                );
                return Err(fault);
            }
        };
        let state = self
            .session
            .snapshot()
            .map_err(|_| Fault::new(-32032, "Session state unavailable"))?;
        let reserved = Some(state.reserved_dispatches());
        trace.write("reserved", None, reserved);
        let now = self
            .clock
            .now()
            .ok_or_else(|| Fault::new(-32032, "Trusted clock unavailable"))?;
        if now >= state.expires_at()
            || state.terminated_at().is_some()
            || state.revision() != permit.reservation.session_revision
            || permit.reservation.contract_digest != self.digest
            || permit.reservation.session_id != self.session_id
            || permit.reservation.request_id != permit.call.request.id
        {
            trace.write("reserved_without_dispatch", None, reserved);
            return Err(Fault::new(-32032, "Session changed before dispatch"));
        }

        if process.check_binding(&permit.call).is_err() {
            trace.write("reserved_without_dispatch", None, reserved);
            let _ = process.shutdown().await;
            return Err(Fault::new(-32034, "Upstream unavailable"));
        }
        trace.write("dispatch_attempted", None, reserved);
        let mut guard = DispatchTrace {
            trace: &trace,
            reserved,
            finished: false,
        };
        let dispatched = process.dispatch(permit).await;
        guard.finished = true;
        match dispatched {
            Ok(raw) => match binding.checked_result(raw) {
                Some(result) => {
                    let stage = if result.get("isError") == Some(&json!(true)) {
                        "upstream_tool_error"
                    } else {
                        "upstream_success"
                    };
                    trace.write(stage, None, reserved);
                    Ok(result)
                }
                None => {
                    trace.write("invalid_upstream_result", None, reserved);
                    let _ = process.shutdown().await;
                    Err(Fault::unknown("Invalid upstream result"))
                }
            },
            Err(error) => {
                let label = match error {
                    UpstreamError::Timeout => "timeout",
                    UpstreamError::Protocol => "upstream_protocol_error",
                    UpstreamError::RemoteError => "upstream_rpc_error",
                    UpstreamError::InputRequired => "unsupported_input_required",
                    _ => "upstream_connection_lost",
                };
                trace.write(label, None, reserved);
                let _ = process.shutdown().await;
                Err(Fault::unknown(match error {
                    UpstreamError::Timeout => "Upstream request timed out",
                    UpstreamError::InputRequired => "Upstream continuation unsupported",
                    _ => "Upstream execution outcome unknown",
                }))
            }
        }
    }

    async fn shutdown(&mut self) -> Result<(), GatewayError> {
        if let (Some(at), Ok(state)) = (self.clock.now(), self.session.snapshot()) {
            let _ = self.session.terminate(state.revision(), at);
        }
        let mut failed = false;
        for upstream in self.upstreams.values_mut() {
            failed |= upstream.shutdown().await.is_err();
        }
        if failed {
            Err(GatewayError(
                "unable to reap upstream process within shutdown deadline".into(),
            ))
        } else {
            Ok(())
        }
    }
}

async fn next_frame<R: AsyncBufRead + Unpin>(
    reader: &mut FrameReader<R>,
) -> Result<Option<Vec<u8>>, GatewayError> {
    reader
        .next()
        .await
        .map_err(|_| GatewayError("downstream framing or transport failure".into()))
}

async fn send(
    writer: &mut (impl AsyncWrite + Unpin),
    response: Value,
    limits: Limits,
) -> Result<(), GatewayError> {
    timeout(limits.request(), async {
        match write_frame(writer, &response, limits.response_bytes).await {
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                let id = response.get("id").cloned().unwrap_or(Value::Null);
                let fallback =
                    Fault::unknown("Gateway response exceeds configured limit").message(id);
                write_frame(writer, &fallback, limits.response_bytes).await
            }
            result => result,
        }
    })
    .await
    .map_err(|_| GatewayError("downstream output timed out".into()))?
    .map_err(|_| GatewayError("downstream output failed".into()))
}

fn diagnostics(logging: Logging) -> Option<mpsc::SyncSender<Value>> {
    if matches!(logging, Logging::Off) {
        return None;
    }
    let (sender, receiver) = mpsc::sync_channel::<Value>(64);
    std::thread::Builder::new()
        .name("writwell-diagnostics".into())
        .spawn(move || {
            while let Ok(event) = receiver.recv() {
                if writeln!(std::io::stderr().lock(), "{event}").is_err() {
                    break;
                }
            }
        })
        .ok()?;
    Some(sender)
}

struct DispatchTrace<'a> {
    trace: &'a Trace<'a>,
    reserved: Option<u32>,
    finished: bool,
}

impl Drop for DispatchTrace<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.trace.write(
                "cancelled_or_disconnected_execution_unknown",
                None,
                self.reserved,
            );
        }
    }
}

struct Trace<'a> {
    sender: Option<&'a mpsc::SyncSender<Value>>,
    session: &'a SessionId,
    digest: ContractDigest,
    server: ServerId,
    name: &'a str,
    sequence: u64,
    generation: u64,
}

impl Trace<'_> {
    fn write(&self, stage: &'static str, reason: Option<ReasonCode>, reserved: Option<u32>) {
        if let Some(sender) = self.sender {
            let _ = sender.try_send(json!({
                "stage":stage,"request_sequence":self.sequence,"server":self.server,"tool":self.name,
                "session_id":self.session,"contract_digest":self.digest,"generation":self.generation,
                "reason":reason,"reserved_dispatches":reserved,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use writwell_contract::compile;
    use writwell_core::{Classification, DataFlow, Request, Selector};

    const POLICY: &[u8] = include_bytes!("../../../contracts/examples/local-read.yaml");

    fn session() -> Arc<Session> {
        SessionStore::new(NonZeroUsize::MIN)
            .create(
                Arc::new(compile(POLICY).unwrap()),
                "tests".parse().unwrap(),
                Timestamp(10),
            )
            .unwrap()
    }

    fn call(resource: &str) -> CheckedCall {
        CheckedCall {
            request: Request {
                id: "internal-1".parse().unwrap(),
                selector: Selector {
                    server: "project-fs".parse().unwrap(),
                    tool: "read_text_file".parse().unwrap(),
                    action: "read".parse().unwrap(),
                    resource: resource.parse().unwrap(),
                },
                flow: DataFlow::Local {
                    classification: Classification::Internal,
                },
            },
            generation: 2,
            fingerprint: "test".into(),
            arguments: json!({"path": resource}),
        }
    }

    #[test]
    fn matching_reservation_is_the_only_source_of_a_permit() {
        let session = session();
        let Err((_, reason)) = Permit::issue(&session, call("notes/private.txt"), Timestamp(10))
        else {
            panic!("explicit denial produced a permit");
        };
        assert_eq!(reason, Some(ReasonCode::ExplicitDeny));
        let permit = Permit::issue(&session, call("notes/overview.txt"), Timestamp(11)).unwrap();
        assert_eq!(permit.reservation.session_revision, 1);
        assert_eq!(permit.reservation.request_id, permit.call.request.id);
        assert_eq!(
            permit.into_call().arguments,
            json!({"path":"notes/overview.txt"})
        );
        assert!(Permit::issue(&session, call("notes/overview.txt"), Timestamp(12)).is_err());
        assert_eq!(session.snapshot().unwrap().reserved_dispatches(), 1);
    }

    #[test]
    fn terminated_or_expired_session_cannot_issue_a_permit() {
        let terminated = session();
        terminated.terminate(0, Timestamp(11)).unwrap();
        let expired = session();
        for test in [&terminated, &expired] {
            assert!(Permit::issue(test, call("notes/overview.txt"), Timestamp(3610)).is_err());
            assert_eq!(test.snapshot().unwrap().reserved_dispatches(), 0);
        }
    }
}

use crate::{
    config::{Config, Limits, Logging},
    management::CatalogReport,
    operations::Category,
    operator::{self, OperatorServer, RuntimeHealth, Shared},
    schema::{BoundTool, Candidate, CheckedCall, SchemaError},
    upstream::{Upstream, UpstreamError},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    io::Write,
    sync::{Arc, Mutex, mpsc},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufRead, AsyncWrite},
    time::timeout,
};
use writwell_contract::ReasonCode;
use writwell_core::{ContractDigest, ServerId, SessionId, Timestamp};
use writwell_evidence::contexts::Ingress;
use writwell_mcp::{
    FrameReader, Incoming, Method, Object, RpcError, discovery, parse_client, server_result,
    write_frame,
};
use writwell_storage::{Authorization, Input, Outcome, Reservation};

#[derive(Debug)]
pub struct GatewayError(pub(crate) String);

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for GatewayError {}

#[derive(Clone, Copy)]
pub(crate) struct Clock {
    origin: Instant,
    unix: u64,
}

impl Clock {
    fn start() -> Option<Self> {
        let origin = Instant::now();
        let unix = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        Some(Self { origin, unix })
    }

    pub(crate) fn now(self) -> Option<Timestamp> {
        self.unix
            .checked_add(self.origin.elapsed().as_secs())
            .map(Timestamp)
    }
}

#[derive(Debug)]
struct Fault {
    code: i32,
    message: &'static str,
    data: Option<Value>,
}

impl Fault {
    fn new(code: i32, message: &'static str) -> Self {
        Self {
            code,
            message,
            data: None,
        }
    }
    fn unknown(message: &'static str) -> Self {
        Self {
            code: -32035,
            message,
            data: Some(json!({"outcome":"execution_unknown"})),
        }
    }
    fn message(self, id: Value) -> Value {
        let mut error = RpcError::new(Some(id), self.code, self.message);
        error.data = self.data;
        error.into_message()
    }
}

pub(crate) struct Gateway {
    authority: Shared,
    operator: Option<OperatorServer>,
    storage_failed: bool,
    health: RuntimeHealth,
    checkpoint: fn(Checkpoint),
    session_id: SessionId,
    digest: ContractDigest,
    clock: Clock,
    sequence: u64,
    scoped: bool,
    upstreams: BTreeMap<ServerId, Upstream>,
    bindings: BTreeMap<String, BoundTool>,
    limits: Limits,
    diagnostics: Option<mpsc::SyncSender<Value>>,
}

/// An owned permit exists only after both durable commits.
pub(crate) struct Permit {
    call: CheckedCall,
    _reservation: Reservation,
}

impl Permit {
    pub(crate) fn into_call(self) -> CheckedCall {
        self.call
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checkpoint {
    BeforeReservation,
    ReservationCommitted,
    AttemptCommitted,
    OutcomeObserved,
    OutcomeCommitted,
}

fn session_fault() -> Fault {
    Fault::new(-32032, "Durable session state unavailable")
}

fn deny(reason: ReasonCode) -> Fault {
    match reason {
        ReasonCode::BudgetExhausted => Fault::new(-32033, "Session budget exhausted"),
        ReasonCode::SessionExpired
        | ReasonCode::SessionTerminated
        | ReasonCode::EvaluationTimeBeforeState
        | ReasonCode::ContractMismatch => Fault::new(-32032, "Session is inactive"),
        _ => Fault::new(-32030, "Policy denied tool call"),
    }
}

pub async fn inspect(config: &Config) -> Result<Value, GatewayError> {
    let mut candidates = Vec::new();
    for server in &config.settings.upstreams {
        let mut process = Upstream::start(server, 1, config.settings.limits)
            .map_err(|error| GatewayError(format!("{}: {error}", server.id())))?;
        let discovered = process.catalog().await;
        process
            .shutdown()
            .await
            .map_err(|error| GatewayError(format!("{}: {error}", server.id())))?;
        for tool in discovered.map_err(|error| GatewayError(format!("{}: {error}", server.id())))? {
            let candidate = Candidate::from_tool(server.id(), tool)
                .map_err(|_| GatewayError(format!("{}: cannot fingerprint tool", server.id())))?;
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
    serve_observed(config, reader, writer, |_| {}).await
}

pub async fn serve_observed(
    config: Config,
    reader: impl AsyncBufRead + Unpin,
    writer: impl AsyncWrite + Unpin,
    checkpoint: fn(Checkpoint),
) -> Result<(), GatewayError> {
    if config.settings.mcp_http.is_some() {
        return serve_networked(config, Some((reader, writer)), checkpoint).await;
    }
    let limits = config.settings.limits;
    let owner = ready(config, checkpoint).await?;
    owner.lock().await.event(Category::Ready);
    let outcome = Gateway::run(&owner, reader, writer, limits).await;
    let reaped = owner.lock().await.shutdown().await;
    outcome.and(reaped)
}

pub async fn http_health(config: &Config) -> Result<(), GatewayError> {
    let unavailable = || GatewayError("MCP HTTP readiness check failed".into());
    let listener = config
        .settings
        .mcp_http
        .filter(|address| address.port() != 0)
        .ok_or_else(|| {
            GatewayError("HTTP readiness requires a configured fixed loopback port".into())
        })?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .map_err(|_| unavailable())?;
    let response = client
        .get(format!("http://{listener}/healthz"))
        .send()
        .await
        .map_err(|_| unavailable())?;
    if response.status() != reqwest::StatusCode::NO_CONTENT {
        return Err(unavailable());
    }
    Ok(())
}

pub async fn serve_http(config: Config) -> Result<(), GatewayError> {
    serve_networked::<tokio::io::Empty, tokio::io::Sink>(config, None, |_| {}).await
}

async fn ready(
    config: Config,
    checkpoint: fn(Checkpoint),
) -> Result<Arc<tokio::sync::Mutex<Gateway>>, GatewayError> {
    let (mut gateway, result) = establish(config, checkpoint).await?;
    if let Err(error) = result {
        let _ = gateway.shutdown().await;
        return Err(error);
    }
    Ok(Arc::new(tokio::sync::Mutex::new(gateway)))
}

async fn serve_networked<R: AsyncBufRead + Unpin, W: AsyncWrite + Unpin>(
    config: Config,
    stdio: Option<(R, W)>,
    checkpoint: fn(Checkpoint),
) -> Result<(), GatewayError> {
    let address = config.settings.mcp_http.ok_or_else(|| {
        GatewayError("configure a loopback mcp_http listener before serving HTTP".into())
    })?;
    let limits = config.settings.limits;
    let owner = ready(config, checkpoint).await?;
    let health = owner.lock().await.health.clone();
    let dual = stdio.is_some();
    let outcome = async {
        let listener = tokio::net::TcpListener::bind(address)
            .await
            .map_err(|_| GatewayError("cannot bind MCP HTTP listener".into()))?;
        operator::http_ready(&health, dual).map_err(GatewayError)?;
        {
            let gateway = owner.lock().await;
            gateway.event(Category::ListenerBound);
            gateway.event(Category::Ready);
        }
        let console = async {
            if let Some((reader, writer)) = stdio {
                Gateway::run(&owner, reader, writer, limits).await
            } else {
                std::future::pending().await
            }
        };
        tokio::select! {
            result = crate::http_ingress::run(listener, owner.clone(), health, limits) => result,
            result = console => result,
            result = shutdown_signal() => result,
        }
    }
    .await;
    let reaped = owner.lock().await.shutdown().await;
    outcome.and(reaped)
}

async fn shutdown_signal() -> Result<(), GatewayError> {
    #[cfg(unix)]
    let result = {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())
            .map_err(|_| GatewayError("cannot monitor shutdown signal".into()))?;
        tokio::select! {
            _ = terminate.recv() => Ok(()),
            result = tokio::signal::ctrl_c() => result,
        }
    };
    #[cfg(not(unix))]
    let result = tokio::signal::ctrl_c().await;
    result.map_err(|_| GatewayError("cannot monitor shutdown signal".into()))
}

async fn establish(
    mut config: Config,
    checkpoint: fn(Checkpoint),
) -> Result<(Gateway, Result<(), GatewayError>), GatewayError> {
    let clock =
        Clock::start().ok_or_else(|| GatewayError("trusted runtime clock unavailable".into()))?;
    let digest = config.contract.digest();
    let health = operator::configure_health(&config.settings);
    let diagnostics = diagnostics(config.settings.logging);
    operational_event(&health, diagnostics.as_ref(), Category::Starting, 1);
    let authority = config
        .open_authority_classified()
        .map_err(|(category, error)| {
            operational_event(&health, diagnostics.as_ref(), category, 1);
            GatewayError(error)
        })?;
    config
        .verify_launch_deployment(&authority)
        .map_err(|error| {
            operational_event(
                &health,
                diagnostics.as_ref(),
                Category::InvalidConfiguration,
                1,
            );
            GatewayError(error)
        })?;
    let authority = Arc::new(Mutex::new(authority));
    if let Some(deployment) = config.deployment.take() {
        config = *deployment;
    }
    operational_event(&health, diagnostics.as_ref(), Category::AuthorityOpened, 1);
    let profile = config
        .settings
        .managed
        .then(|| config.management_profile())
        .transpose()
        .map_err(GatewayError)?;
    let catalog_sources = if profile.is_some() {
        config.catalog_sources()
    } else {
        BTreeMap::new()
    };
    // A process generation is meaningful within this launch and distinct after restart.
    // Keep observations exactly representable as JavaScript integers.
    let entropy = operator::random().map_err(GatewayError)?;
    let mut prefix = [0; 8];
    prefix[2..].copy_from_slice(&entropy[..6]);
    let generation_base = u64::from_be_bytes(prefix) << 4;
    let settings = config.settings;
    let mut gateway = Gateway {
        authority,
        operator: None,
        storage_failed: false,
        health,
        checkpoint,
        session_id: settings.session_id,
        digest,
        clock,
        sequence: 0,
        scoped: settings.context_budget.is_some(),
        upstreams: BTreeMap::new(),
        bindings: BTreeMap::new(),
        limits: settings.limits,
        diagnostics,
    };
    let result = timeout(settings.limits.startup(), async {
        let mut catalogs = BTreeMap::new();
        let mut observations = BTreeMap::<ServerId, CatalogReport>::new();
        for (index, server) in settings.upstreams.iter().enumerate() {
            let generation = generation_base + index as u64 + 1;
            operator::observe(&gateway.health, server.id(), "starting", clock);
            let spawned = Upstream::start(server, generation, settings.limits);
            let catalog = match spawned {
                Ok(process) => {
                    gateway
                        .upstreams
                        .entry(server.id().clone())
                        .or_insert(process)
                        .catalog()
                        .await
                }
                Err(error) => Err(error),
            };
            if let Err(error) = &catalog {
                gateway.event((*error).into());
            }
            if let Some(profile) = &profile {
                let revision = profile
                    .servers
                    .get(server.id())
                    .ok_or_else(|| GatewayError("missing managed server".into()))?;
                let source = catalog_sources
                    .get(server.id())
                    .ok_or_else(|| GatewayError("missing catalog source".into()))?;
                let mut report = source.compare(*revision, catalog.clone());
                report.generation = gateway
                    .upstreams
                    .contains_key(server.id())
                    .then_some(generation);
                report.observed_at = clock.now();
                let ready = report.valid();
                operator::observe(&gateway.health, server.id(), report.status, clock);
                observations.insert(server.id().clone(), report);
                if !ready {
                    if report_is_schema_issue(&observations, server.id()) {
                        gateway.event(Category::SchemaMismatch);
                    }
                    if let Some(mut process) = gateway.upstreams.remove(server.id()) {
                        process
                            .shutdown()
                            .await
                            .map_err(|error| GatewayError(error.to_string()))?;
                    }
                    continue;
                }
            }
            let catalog =
                catalog.map_err(|error| GatewayError(format!("{}: {error}", server.id())))?;
            catalogs.insert(server.id().clone(), catalog);
            operator::observe(&gateway.health, server.id(), "catalog_verified", clock);
        }
        for binding in settings.bindings {
            if profile.is_some() && !catalogs.contains_key(&binding.server) {
                continue;
            }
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
        let now = clock
            .now()
            .ok_or_else(|| GatewayError("trusted runtime clock unavailable".into()))?;
        let recovered = gateway
            .authority
            .lock()
            .map_err(|_| GatewayError("durable session unavailable".into()))?
            .recover(now)
            .map_err(|error| {
                gateway.event(Category::from(&error));
                GatewayError(error.to_string())
            })?;
        if recovered > 0 {
            operational_event(
                &gateway.health,
                gateway.diagnostics.as_ref(),
                Category::RecoveredUnknown,
                u32::try_from(recovered).unwrap_or(u32::MAX),
            );
        }
        let security = settings
            .security
            .as_ref()
            .ok_or_else(|| GatewayError("durable security configuration required".into()))?;
        gateway.operator = Some(
            operator::listen(
                security,
                gateway.authority.clone(),
                clock,
                gateway.health.clone(),
                observations,
            )
            .await
            .map_err(GatewayError)?,
        );
        Ok(())
    })
    .await
    .unwrap_or_else(|_| Err(GatewayError("gateway startup timed out".into())));
    Ok((gateway, result))
}

fn report_is_schema_issue(reports: &BTreeMap<ServerId, CatalogReport>, id: &ServerId) -> bool {
    reports
        .get(id)
        .is_some_and(|report| report.status == "schema_mismatch")
}

impl Gateway {
    fn event(&self, category: Category) {
        operational_event(&self.health, self.diagnostics.as_ref(), category, 1);
    }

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

    pub(crate) fn context_active(&self, credential: &writwell_mcp::ContextCredential) -> bool {
        if self.storage_failed {
            return false;
        }
        let admitted = self.clock.now().and_then(|now| {
            let authority = self.authority.lock().ok()?;
            Some(authority.context_credential_active(writwell_evidence::Bytes(credential.0), now))
        });
        match admitted {
            Some(true) => true,
            Some(false) => {
                self.event(Category::AuthenticationRequired);
                false
            }
            None => false,
        }
    }

    pub(crate) async fn http_request(
        &mut self,
        id: Value,
        method: Method,
        credential: writwell_mcp::ContextCredential,
    ) -> Value {
        match method {
            Method::Discover => server_result(id, discovery()),
            Method::List => server_result(id, self.list()),
            Method::Call { name, arguments } => match self
                .call(
                    &name,
                    arguments,
                    Some(writwell_evidence::Bytes(credential.0)),
                    Ingress::StreamableHttp,
                )
                .await
            {
                Ok(result) => {
                    let result = server_result(id.clone(), result);
                    if serde_json::to_vec(&result)
                        .is_ok_and(|body| body.len() <= self.limits.response_bytes)
                    {
                        result
                    } else {
                        Fault::unknown("Response exceeded output limit").message(id)
                    }
                }
                Err(error) => error.message(id),
            },
            Method::ScopedCall { .. } => {
                Fault::new(-32602, "Invalid HTTP context metadata").message(id)
            }
        }
    }

    async fn run(
        owner: &tokio::sync::Mutex<Self>,
        reader: impl AsyncBufRead + Unpin,
        mut writer: impl AsyncWrite + Unpin,
        limits: Limits,
    ) -> Result<(), GatewayError> {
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
                Method::List => match owner.try_lock() {
                    Ok(gateway) => server_result(id, gateway.list()),
                    Err(_) => Fault::new(-32036, "Gateway busy").message(id),
                },
                call @ (Method::Call { .. } | Method::ScopedCall { .. }) => {
                    let (name, arguments, credential) = match call {
                        Method::Call { name, arguments } => (name, arguments, None),
                        Method::ScopedCall {
                            name,
                            arguments,
                            credential,
                        } => (
                            name,
                            arguments,
                            Some(writwell_evidence::Bytes(credential.0)),
                        ),
                        _ => unreachable!("match restricts tool calls"),
                    };
                    let Ok(mut gateway) = owner.try_lock() else {
                        send(
                            &mut writer,
                            Fault::new(-32036, "Gateway busy").message(id),
                            limits,
                        )
                        .await?;
                        continue;
                    };
                    let active = gateway.call(&name, arguments, credential, Ingress::Stdio);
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

    async fn call(
        &mut self,
        name: &str,
        arguments: Object,
        credential: Option<writwell_evidence::Bytes<32>>,
        ingress: Ingress,
    ) -> Result<Object, Fault> {
        if self.scoped != credential.is_some() {
            self.event(Category::AuthenticationRequired);
            return Err(Fault::new(
                -32032,
                "Context authentication is required or unsupported",
            ));
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| Fault::new(-32603, "Gateway request limit reached"))?;
        if self.storage_failed {
            return Err(session_fault());
        }
        let nonce = operator::random().map_err(|_| session_fault())?;
        let request_id = format!("req-{}", operator::hex(&nonce[..24]))
            .parse()
            .map_err(|_| Fault::new(-32603, "Unable to allocate request identity"))?;
        let Some(binding) = self.bindings.get(name) else {
            return Err(Fault::new(-32602, "Unknown tool"));
        };
        let Some(call) = binding.check(request_id, arguments) else {
            self.event(Category::SchemaMismatch);
            return Err(Fault::new(-32602, "Tool arguments rejected"));
        };
        let event =
            |category| operational_event(&self.health, self.diagnostics.as_ref(), category, 1);
        let process = self
            .upstreams
            .get_mut(&call.request.selector.server)
            .ok_or_else(|| {
                event(Category::UpstreamConnectionFailure);
                Fault::new(-32034, "Upstream unavailable")
            })?;
        if let Err(error) = process.check_binding(&call) {
            event(error.into());
            operator::observe(
                &self.health,
                &call.request.selector.server,
                "unavailable",
                self.clock,
            );
            let _ = process.shutdown().await;
            return Err(Fault::new(-32034, "Upstream unavailable"));
        }
        if !process.fits_request(&call) {
            event(Category::ResourceLimit);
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
        let at = self.clock.now().ok_or_else(session_fault)?;
        (self.checkpoint)(Checkpoint::BeforeReservation);
        let decision = {
            let mut authority = self.authority.lock().map_err(|_| session_fault())?;
            let input = Input {
                request: &call.request,
                exposed_tool: name,
                fingerprint: &call.fingerprint,
                arguments: &call.arguments,
            };
            match credential {
                Some(secret) => {
                    authority.context_authorize(secret, call.generation, ingress, input, at)
                }
                None => authority.authorize(input, at),
            }
            .map_err(|error| {
                event(Category::from(&error));
                session_fault()
            })?
        };
        let reservation = match decision {
            Authorization::Reserved(reservation) => reservation,
            Authorization::Pending { id, expires } => {
                event(Category::ApprovalRequired);
                let mut fault = Fault::new(
                    -32031,
                    "Approval required; resubmit the exact call after operator approval",
                );
                fault.data = Some(json!({"challenge":id,"expires_at":expires}));
                return Err(fault);
            }
            Authorization::ManagementDenied => {
                event(Category::AuthorizationDenied);
                return Err(Fault::new(
                    -32032,
                    "Managed configuration denies this server",
                ));
            }
            Authorization::WorkflowInactive(status) => {
                event(Category::AuthorizationDenied);
                let mut fault = Fault::new(-32032, "Workflow is inactive");
                fault.data = Some(json!({"workflow_status":status}));
                return Err(fault);
            }
            Authorization::Denied(reason) => {
                event(if reason == ReasonCode::BudgetExhausted {
                    Category::BudgetExhausted
                } else {
                    Category::AuthorizationDenied
                });
                trace.write("rejected_before_reservation", Some(reason), None);
                return Err(deny(reason));
            }
            Authorization::ApprovalUnavailable | Authorization::Duplicate => {
                event(Category::AuthorizationDenied);
                return Err(Fault::new(
                    -32030,
                    "Request is terminal or has already reserved execution",
                ));
            }
        };
        let id = reservation.id().to_owned();
        let used = Some(reservation.consumed());
        event(Category::ReservationCommitted);
        trace.write("reserved", None, used);
        (self.checkpoint)(Checkpoint::ReservationCommitted);
        let now = self.clock.now().ok_or_else(session_fault)?;
        if let Err(error) = process.check_binding(&call) {
            event(error.into());
            operator::observe(
                &self.health,
                &call.request.selector.server,
                "unavailable",
                self.clock,
            );
            let _ = finish(&self.authority, &id, Outcome::StoppedBeforeSend, now);
            let _ = process.shutdown().await;
            return Err(Fault::new(-32034, "Upstream unavailable"));
        }
        let attempted = self
            .authority
            .lock()
            .map_err(|_| session_fault())?
            .attempt(&reservation, now);
        if let Err(error) = attempted {
            event(Category::from(&error));
            let _ = finish(&self.authority, &id, Outcome::StoppedBeforeSend, now);
            return Err(session_fault());
        }
        (self.checkpoint)(Checkpoint::AttemptCommitted);
        let permit = Permit {
            call,
            _reservation: reservation,
        };
        event(Category::DispatchAttempted);
        trace.write("dispatch_attempted", None, used);
        let mut guard = PendingOutcome {
            authority: &self.authority,
            id: &id,
            clock: self.clock,
            finished: false,
        };
        let started = Instant::now();
        let dispatched = process.dispatch(permit).await;
        operator::record_dispatch_duration(&self.health, started);
        if let Err(error) = &dispatched {
            event((*error).into());
        }
        let (reply, outcome, label, retire) = match dispatched {
            Ok(raw) => match binding.checked_result(raw) {
                Some(result) if result.get("isError") == Some(&json!(true)) => {
                    (Ok(result), Outcome::ToolError, "upstream_tool_error", false)
                }
                Some(result) => (Ok(result), Outcome::Success, "upstream_success", false),
                None => {
                    event(Category::ResponseValidationFailure);
                    (
                        Err(Fault::unknown("Invalid upstream result")),
                        Outcome::ProtocolError,
                        "invalid_upstream_result",
                        true,
                    )
                }
            },
            Err(UpstreamError::Timeout) => (
                Err(Fault::unknown("Upstream request timed out")),
                Outcome::TimedOut,
                "timeout",
                true,
            ),
            Err(UpstreamError::InputRequired) => (
                Err(Fault::unknown("Upstream continuation unsupported")),
                Outcome::ProtocolError,
                "unsupported_input_required",
                true,
            ),
            Err(UpstreamError::Protocol | UpstreamError::RemoteError) => (
                Err(Fault::unknown("Upstream execution outcome unknown")),
                Outcome::ProtocolError,
                "upstream_protocol_error",
                true,
            ),
            Err(_) => (
                Err(Fault::unknown("Upstream execution outcome unknown")),
                Outcome::ConnectionUnknown,
                "upstream_connection_lost",
                true,
            ),
        };
        (self.checkpoint)(Checkpoint::OutcomeObserved);
        guard.finished = true;
        let stored = self
            .clock
            .now()
            .ok_or(writwell_storage::StorageError::Clock)
            .and_then(|time| finish(&self.authority, &id, outcome, time));
        if let Err(error) = stored {
            event(Category::from(&error));
            event(Category::AmbiguousOutcome);
            self.storage_failed = true;
            operator::quarantine(&self.health);
            operator::observe(&self.health, &trace.server, "unavailable", self.clock);
            let _ = process.shutdown().await;
            return Err(Fault::unknown(
                "Durable execution outcome could not be recorded",
            ));
        }
        (self.checkpoint)(Checkpoint::OutcomeCommitted);
        event(Category::OutcomeRecorded);
        if retire {
            event(Category::AmbiguousOutcome);
        }
        trace.write(label, None, used);
        if retire {
            operator::observe(&self.health, &trace.server, "unavailable", self.clock);
            let _ = process.shutdown().await;
        } else {
            operator::observe(&self.health, &trace.server, "response_observed", self.clock);
        }
        reply
    }

    async fn shutdown(&mut self) -> Result<(), GatewayError> {
        self.event(Category::Draining);
        self.operator.take();
        let mut failed = false;
        for upstream in self.upstreams.values_mut() {
            failed |= upstream.shutdown().await.is_err();
        }
        if failed {
            self.event(Category::ShutdownFailure);
            Err(GatewayError(
                "unable to reap upstream process within its shutdown deadline".into(),
            ))
        } else {
            self.event(Category::Stopped);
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

fn operational_event(
    health: &RuntimeHealth,
    sender: Option<&mpsc::SyncSender<Value>>,
    category: Category,
    count: u32,
) {
    if let Some(event) = operator::record(health, category, count)
        && let Some(sender) = sender
    {
        let _ = sender.try_send(
            json!({"format":"writwell.operational-event/v1","event":event,"count":count}),
        );
    }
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

struct PendingOutcome<'a> {
    authority: &'a Shared,
    id: &'a str,
    clock: Clock,
    finished: bool,
}

impl Drop for PendingOutcome<'_> {
    fn drop(&mut self) {
        if !self.finished
            && let Some(now) = self.clock.now()
        {
            let _ = finish(self.authority, self.id, Outcome::CancelledUnknown, now);
        }
    }
}

fn finish(
    authority: &Shared,
    id: &str,
    outcome: Outcome,
    at: Timestamp,
) -> Result<(), writwell_storage::StorageError> {
    authority
        .lock()
        .map_err(|_| writwell_storage::StorageError::State)?
        .finish(id, outcome, at)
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

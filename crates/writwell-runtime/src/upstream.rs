use crate::{
    config::{Limits, StdioConfig, UpstreamConfig},
    http_upstream::HttpPeer,
};
use serde_json::{Value, json};
use std::{error::Error, fmt, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::mpsc,
    task::JoinHandle,
    time::{Instant, timeout, timeout_at},
};
use writwell_mcp::{
    FrameReader, Object, ResponseError, VERSION, parse_upstream, tool_name, upstream_request,
    write_frame,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpstreamError {
    Startup,
    Endpoint,
    Credential,
    TlsTrust,
    ExecutableIdentity,
    ExecutableInput,
    Exited,
    Transport,
    Timeout,
    Protocol,
    RemoteError,
    InputRequired,
    Shutdown,
}

impl fmt::Display for UpstreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "upstream {self:?}")
    }
}

impl Error for UpstreamError {}

enum Peer {
    Stdio(Box<StdioPeer>),
    Http(HttpPeer),
}

struct StdioPeer {
    child: Child,
    stdin: Option<ChildStdin>,
    frames: mpsc::Receiver<Result<Vec<u8>, UpstreamError>>,
    stdout_task: JoinHandle<()>,
    stderr_task: JoinHandle<()>,
}

pub struct Upstream {
    peer: Peer,
    next_id: u64,
    generation: u64,
    server: writwell_core::ServerId,
    pins: std::collections::BTreeMap<writwell_core::ToolId, String>,
    limits: Limits,
    healthy: bool,
}

impl StdioPeer {
    fn start(config: &StdioConfig, limits: Limits) -> Result<Self, UpstreamError> {
        config.verify_identity()?;
        let mut command = Command::new(&config.executable);
        command
            .args(&config.args)
            .current_dir(&config.working_directory)
            .env_clear();
        for key in &config.inherit_environment {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| UpstreamError::Startup)?;
        let stdin = child.stdin.take().ok_or(UpstreamError::Startup)?;
        let stdout = child.stdout.take().ok_or(UpstreamError::Startup)?;
        let mut stderr = child.stderr.take().ok_or(UpstreamError::Startup)?;
        let (sender, frames) = mpsc::channel(1);
        let stdout_task = tokio::spawn(async move {
            let mut reader = FrameReader::new(BufReader::new(stdout), limits.response_bytes);
            loop {
                let frame = match reader.next().await {
                    Ok(Some(frame)) => Ok(frame),
                    Ok(None) => Err(UpstreamError::Exited),
                    Err(_) => Err(UpstreamError::Protocol),
                };
                let is_error = frame.is_err();
                if sender.send(frame).await.is_err() || is_error {
                    break;
                }
            }
        });
        let stderr_task = tokio::spawn(async move {
            let mut discarded = [0; 4096];
            while let Ok(1..) = stderr.read(&mut discarded).await {}
        });
        Ok(Self {
            child,
            stdin: Some(stdin),
            frames,
            stdout_task,
            stderr_task,
        })
    }

    fn available(&mut self) -> Result<(), UpstreamError> {
        if !matches!(self.child.try_wait(), Ok(None)) {
            return Err(UpstreamError::Exited);
        }
        match self.frames.try_recv() {
            Err(mpsc::error::TryRecvError::Empty) => Ok(()),
            Ok(Err(error)) => Err(error),
            _ => Err(UpstreamError::Protocol),
        }
    }

    async fn exchange(&mut self, message: &Value, limit: usize) -> Result<Vec<u8>, UpstreamError> {
        let stdin = self.stdin.as_mut().ok_or(UpstreamError::Exited)?;
        write_frame(stdin, message, limit)
            .await
            .map_err(|_| UpstreamError::Transport)?;
        self.frames.recv().await.ok_or(UpstreamError::Exited)?
    }

    async fn shutdown(&mut self, limit: Duration) -> Result<(), UpstreamError> {
        self.stdin.take();
        let deadline = Instant::now() + limit;
        let graceful = (limit / 2).min(Duration::from_millis(250));
        let exited = matches!(timeout(graceful, self.child.wait()).await, Ok(Ok(_)));
        let result = if exited {
            Ok(())
        } else {
            let _ = self.child.start_kill();
            timeout_at(deadline, self.child.wait())
                .await
                .map_err(|_| UpstreamError::Shutdown)
                .and_then(|result| result.map_err(|_| UpstreamError::Shutdown))
                .map(|_| ())
        };
        self.stdout_task.abort();
        self.stderr_task.abort();
        result
    }
}

impl Drop for StdioPeer {
    fn drop(&mut self) {
        self.stdout_task.abort();
        self.stderr_task.abort();
    }
}

impl Upstream {
    pub fn start(
        config: &UpstreamConfig,
        generation: u64,
        limits: Limits,
    ) -> Result<Self, UpstreamError> {
        let peer = match config {
            UpstreamConfig::Stdio(process) => {
                Peer::Stdio(Box::new(StdioPeer::start(process, limits)?))
            }
            UpstreamConfig::Http(remote) => Peer::Http(HttpPeer::start(remote, limits)?),
        };
        Ok(Self {
            peer,
            next_id: 0,
            generation,
            server: config.id().clone(),
            pins: std::collections::BTreeMap::new(),
            limits,
            healthy: true,
        })
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn available(&mut self) -> Result<(), UpstreamError> {
        if !self.healthy {
            return Err(UpstreamError::Exited);
        }
        let result = match &mut self.peer {
            Peer::Stdio(peer) => peer.available(),
            Peer::Http(_) => Ok(()),
        };
        self.healthy = result.is_ok();
        result
    }

    pub(crate) fn pin(&mut self, tool: writwell_core::ToolId, fingerprint: String) {
        self.pins.insert(tool, fingerprint);
    }

    pub(crate) fn check_binding(
        &mut self,
        call: &crate::schema::CheckedCall,
    ) -> Result<(), UpstreamError> {
        self.available()?;
        let selector = &call.request.selector;
        if !writwell_evidence::contexts::generation_matches(call.generation, self.generation)
            || selector.server != self.server
            || self.pins.get(&selector.tool) != Some(&call.fingerprint)
        {
            return Err(UpstreamError::Protocol);
        }
        Ok(())
    }

    pub(crate) fn fits_request(&self, call: &crate::schema::CheckedCall) -> bool {
        let params = tool_params(&call.request.selector.tool, call.arguments.clone());
        // Use the largest upstream ID so a later counter value cannot push the same payload over the limit.
        let message = upstream_request(u64::MAX, "tools/call", params);
        serde_json::to_vec(&message).is_ok_and(|bytes| bytes.len() <= self.limits.request_bytes)
    }

    pub(crate) async fn dispatch(
        &mut self,
        permit: crate::gateway::Permit,
    ) -> Result<Object, UpstreamError> {
        let call = permit.into_call();
        self.check_binding(&call)?;
        let params = tool_params(&call.request.selector.tool, call.arguments);
        self.exchange("tools/call", params).await
    }

    pub async fn catalog(&mut self) -> Result<Vec<Object>, UpstreamError> {
        match timeout(self.limits.startup(), self.discover()).await {
            Ok(Ok(catalog)) => Ok(catalog),
            Ok(Err(error)) => {
                self.healthy = false;
                Err(error)
            }
            Err(_) => {
                self.healthy = false;
                Err(UpstreamError::Timeout)
            }
        }
    }

    async fn discover(&mut self) -> Result<Vec<Object>, UpstreamError> {
        let discovery = self.exchange("server/discover", Object::new()).await?;
        let supports_version = discovery
            .get("supportedVersions")
            .and_then(Value::as_array)
            .is_some_and(|versions| {
                versions.iter().all(Value::is_string)
                    && versions.iter().any(|version| version == VERSION)
            });
        let tools_enabled = discovery
            .get("capabilities")
            .and_then(|caps| caps.get("tools"))
            .is_some_and(Value::is_object);
        if !supports_version || !tools_enabled {
            return Err(UpstreamError::Protocol);
        }

        let mut cursor = None;
        let mut seen_cursors = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        let mut tools = Vec::new();
        for _ in 0..self.limits.max_pages {
            let mut params = Object::new();
            if let Some(cursor) = cursor {
                params.insert("cursor".into(), Value::String(cursor));
            }
            let mut page = self.exchange("tools/list", params).await?;
            let Some(Value::Array(page_tools)) = page.remove("tools") else {
                return Err(UpstreamError::Protocol);
            };
            if page_tools.len() > self.limits.max_tools.saturating_sub(tools.len()) {
                return Err(UpstreamError::Protocol);
            }
            for definition in page_tools {
                let Value::Object(mut definition) = definition else {
                    return Err(UpstreamError::Protocol);
                };
                let name = definition
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|name| tool_name(name))
                    .ok_or(UpstreamError::Protocol)?;
                let input = definition
                    .get("inputSchema")
                    .filter(|value| value.is_object())
                    .ok_or(UpstreamError::Protocol)?;
                let schemas = std::iter::once(input).chain(definition.get("outputSchema"));
                if !names.insert(name.to_owned())
                    || schemas.into_iter().any(|schema| {
                        !schema.is_object()
                            || serde_json::to_vec(schema)
                                .map_or(true, |bytes| bytes.len() > self.limits.max_schema_bytes)
                    })
                {
                    return Err(UpstreamError::Protocol);
                }
                definition.retain(|key, _| {
                    matches!(key.as_str(), "name" | "inputSchema" | "outputSchema")
                });
                tools.push(definition);
            }
            cursor = match page.remove("nextCursor") {
                None => return Ok(tools),
                Some(Value::String(value))
                    if value.len() <= 256 && seen_cursors.insert(value.clone()) =>
                {
                    Some(value)
                }
                _ => return Err(UpstreamError::Protocol),
            };
        }
        Err(UpstreamError::Protocol)
    }

    async fn exchange(
        &mut self,
        method: &'static str,
        params: Object,
    ) -> Result<Object, UpstreamError> {
        self.available()?;
        self.next_id = self.next_id.checked_add(1).ok_or(UpstreamError::Protocol)?;
        let id = self.next_id;
        let message = upstream_request(id, method, params);
        let exchange = async {
            let frame = match &mut self.peer {
                Peer::Stdio(peer) => peer.exchange(&message, self.limits.request_bytes).await?,
                Peer::Http(peer) => peer.exchange(&message, id, self.limits).await?,
            };
            parse_upstream(&frame, id).map_err(|error| match error {
                ResponseError::Invalid => UpstreamError::Protocol,
                ResponseError::Remote => UpstreamError::RemoteError,
                ResponseError::InputRequired => UpstreamError::InputRequired,
            })
        };
        let result = timeout(self.limits.request(), exchange)
            .await
            .unwrap_or(Err(UpstreamError::Timeout));
        if matches!(
            result,
            Err(UpstreamError::Exited
                | UpstreamError::Transport
                | UpstreamError::Timeout
                | UpstreamError::Protocol)
        ) {
            self.healthy = false;
        }
        result
    }

    pub async fn shutdown(&mut self) -> Result<(), UpstreamError> {
        self.healthy = false;
        match &mut self.peer {
            Peer::Stdio(peer) => peer.shutdown(self.limits.shutdown()).await,
            Peer::Http(peer) => {
                peer.shutdown();
                Ok(())
            }
        }
    }
}

fn tool_params(tool: &writwell_core::ToolId, arguments: Value) -> Object {
    Object::from_iter([
        ("name".into(), json!(tool)),
        ("arguments".into(), arguments),
    ])
}

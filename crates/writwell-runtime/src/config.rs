use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    error::Error,
    fmt,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use writwell_contract::{CompiledContract, MAX_CONTRACT_BYTES, compile};
use writwell_core::{
    Action, Classification, DataFlow, DestinationId, ServerId, SessionId, ToolId, WorkflowId,
};
use writwell_mcp::{strict_json, tool_name};

const MAX_CONFIG_BYTES: usize = 65_536;

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for ConfigError {}

pub struct Config {
    pub(crate) settings: Settings,
    pub(crate) contract: Arc<CompiledContract>,
    source: String,
    pub(crate) deployment: Option<Box<Config>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    version: ConfigVersion,
    contract: PathBuf,
    pub(crate) session_id: SessionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) workflow: Option<WorkflowId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) managed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) context_budget: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mcp_http: Option<std::net::SocketAddrV4>,
    pub(crate) upstreams: Vec<UpstreamConfig>,
    pub(crate) bindings: Vec<BindingConfig>,
    pub(crate) limits: Limits,
    pub(crate) logging: Logging,
    pub(crate) security: Option<crate::durable::Security>,
}

#[derive(Deserialize, Serialize)]
enum ConfigVersion {
    #[serde(rename = "writwell.gateway/v1alpha1")]
    V1,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum UpstreamConfig {
    Stdio(StdioConfig),
    Http(crate::http_upstream::HttpConfig),
}

impl UpstreamConfig {
    pub(crate) fn id(&self) -> &ServerId {
        match self {
            Self::Stdio(config) => &config.id,
            Self::Http(config) => &config.id,
        }
    }

    pub(crate) fn pinned(&self) -> bool {
        match self {
            Self::Stdio(config) => config.integrity.is_some(),
            Self::Http(_) => true,
        }
    }

    pub(crate) fn verify_identity(&self) -> Result<(), crate::upstream::UpstreamError> {
        match self {
            Self::Stdio(config) => config.verify_identity(),
            Self::Http(config) => config.endpoint().map(|_| ()),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StdioConfig {
    pub(crate) id: ServerId,
    pub(crate) executable: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) working_directory: PathBuf,
    pub(crate) inherit_environment: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) integrity: Option<crate::identity::Integrity>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BindingConfig {
    pub(crate) name: String,
    pub(crate) server: ServerId,
    pub(crate) tool: ToolId,
    pub(crate) action: Action,
    pub(crate) resource_argument: String,
    pub(crate) flow: Flow,
    pub(crate) fingerprint: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Flow {
    Local {
        classification: Classification,
    },
    Transfer {
        classification: Classification,
        destination: DestinationId,
    },
}

impl From<&Flow> for DataFlow {
    fn from(flow: &Flow) -> Self {
        match flow {
            Flow::Local { classification } => Self::Local {
                classification: *classification,
            },
            Flow::Transfer {
                classification,
                destination,
            } => Self::Transfer {
                classification: *classification,
                destination: destination.clone(),
            },
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub(crate) request_bytes: usize,
    pub(crate) response_bytes: usize,
    pub(crate) max_tools: usize,
    pub(crate) max_pages: usize,
    pub(crate) max_schema_bytes: usize,
    startup_ms: u64,
    request_ms: u64,
    shutdown_ms: u64,
    max_in_flight: usize,
}

impl Limits {
    pub(crate) fn startup(self) -> Duration {
        Duration::from_millis(self.startup_ms)
    }

    pub(crate) fn request(self) -> Duration {
        Duration::from_millis(self.request_ms)
    }

    pub(crate) fn shutdown(self) -> Duration {
        Duration::from_millis(self.shutdown_ms)
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Logging {
    Off,
    Outcomes,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let bytes = read_file(path, MAX_CONFIG_BYTES)?;
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        let directory =
            crate::durable::resolve_base(directory).map_err(|error| ConfigError(error.into()))?;
        Self::parse(&bytes, &directory)
    }

    fn parse(bytes: &[u8], directory: &Path) -> Result<Self, ConfigError> {
        let tree = strict_json(bytes).map_err(|error| ConfigError(error.to_string()))?;
        let mut settings: Settings =
            serde_json::from_value(tree).map_err(|error| ConfigError(error.to_string()))?;
        settings.validate()?;
        let has_http = settings
            .upstreams
            .iter()
            .any(|server| matches!(server, UpstreamConfig::Http(_)));
        if let Some(listener) = settings.mcp_http
            && (*listener.ip() != std::net::Ipv4Addr::LOCALHOST
                || settings
                    .security
                    .as_ref()
                    .is_some_and(|security| listener.port() != 0 && listener == security.endpoint))
        {
            return Err(ConfigError(
                "MCP HTTP requires a separate IPv4 loopback listener".into(),
            ));
        }
        if (has_http || settings.mcp_http.is_some()) && settings.context_budget.is_none() {
            return Err(ConfigError(
                "MCP HTTP requires durable managed multi-context mode".into(),
            ));
        }
        if let Some(budget) = settings.context_budget
            && (!settings.managed
                || settings.workflow.is_some()
                || settings.security.is_none()
                || !(1..=writwell_evidence::contexts::MAX_BUDGET).contains(&budget)
                || settings.upstreams.iter().any(|server| !server.pinned()))
        {
            return Err(ConfigError("multi-context mode requires managed profiles, pinned upstreams and a valid owner budget".into()));
        }
        if let Some(security) = settings.security.as_mut() {
            security
                .resolve(directory)
                .map_err(|error| ConfigError(error.into()))?;
        }
        let bytes = read_file(&directory.join(&settings.contract), MAX_CONTRACT_BYTES)?;
        let contract = compile(&bytes).map_err(|error| ConfigError(error.to_string()))?;
        Ok(Self {
            settings,
            deployment: None,
            contract: Arc::new(contract),
            source: String::from_utf8(bytes)
                .map_err(|_| ConfigError("contract must be UTF-8".into()))?,
        })
    }

    pub fn contract(&self) -> &CompiledContract {
        &self.contract
    }

    pub fn session_id(&self) -> &SessionId {
        &self.settings.session_id
    }

    /// This is the exact operator-selected source that compiled at configuration load.
    pub fn contract_source(&self) -> &str {
        &self.source
    }

    pub fn configured_upstreams(&self) -> impl Iterator<Item = &ServerId> {
        self.settings.upstreams.iter().map(UpstreamConfig::id)
    }

    pub fn binding_count(&self) -> usize {
        self.settings.bindings.len()
    }
}

fn read_file(path: &Path, max: usize) -> Result<Vec<u8>, ConfigError> {
    let invalid = |_| ConfigError("unable to read configuration or contract file".into());
    if !std::fs::metadata(path).map_err(invalid)?.is_file() {
        return Err(ConfigError(
            "expected a regular configuration or contract file".into(),
        ));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max as u64 + 1).read_to_end(&mut bytes))
        .map_err(invalid)?;
    if bytes.len() > max {
        return Err(ConfigError(
            "configuration or contract exceeds byte limit".into(),
        ));
    }
    Ok(bytes)
}

impl Settings {
    fn validate(&mut self) -> Result<(), ConfigError> {
        let ConfigVersion::V1 = self.version;
        let limit = self.limits;
        if !(512..=262_144).contains(&limit.request_bytes)
            || !(1_024..=1_048_576).contains(&limit.response_bytes)
            || !(1..=256).contains(&limit.max_tools)
            || !(1..=32).contains(&limit.max_pages)
            || !(64..=16_384).contains(&limit.max_schema_bytes)
            || !(100..=60_000).contains(&limit.startup_ms)
            || !(50..=60_000).contains(&limit.request_ms)
            || !(50..=5_000).contains(&limit.shutdown_ms)
            || limit.max_in_flight != 1
        {
            return Err(ConfigError("invalid gateway limits".into()));
        }
        if !(1..=8).contains(&self.upstreams.len()) || !(1..=64).contains(&self.bindings.len()) {
            return Err(ConfigError(
                "expected 1–8 upstreams and 1–64 bindings".into(),
            ));
        }
        let mut servers = BTreeSet::new();
        for upstream in &mut self.upstreams {
            match upstream {
                UpstreamConfig::Stdio(process) => validate_process(process)?,
                UpstreamConfig::Http(remote) => remote
                    .endpoint()
                    .map_err(|error| ConfigError(error.to_string()))
                    .map(|_| ())?,
            }
            if !servers.insert(upstream.id().clone()) {
                return Err(ConfigError("duplicate upstream identity".into()));
            }
        }

        let mut names = BTreeSet::new();
        for binding in &self.bindings {
            if !names.insert(binding.name.as_str())
                || !tool_name(&binding.name)
                || !tool_name(&binding.resource_argument)
                || !servers.contains(&binding.server)
                || !valid_fingerprint(&binding.fingerprint)
                || (!matches!(binding.flow, Flow::Transfer { .. })
                    && self.upstreams.iter().any(|server| {
                        server.id() == &binding.server && matches!(server, UpstreamConfig::Http(_))
                    }))
            {
                return Err(ConfigError("invalid or duplicate tool binding".into()));
            }
        }
        Ok(())
    }
}

fn validate_process(upstream: &mut StdioConfig) -> Result<(), ConfigError> {
    if !upstream.executable.is_absolute() || !upstream.working_directory.is_absolute() {
        return Err(ConfigError(
            "upstream executable and working directory must be absolute".into(),
        ));
    }
    if let Some(integrity) = &upstream.integrity {
        integrity.validate(upstream).map_err(ConfigError)?;
    }
    upstream.executable = upstream
        .executable
        .canonicalize()
        .map_err(|_| ConfigError("upstream executable cannot be resolved".into()))?;
    upstream.working_directory = upstream
        .working_directory
        .canonicalize()
        .map_err(|_| ConfigError("upstream working directory cannot be resolved".into()))?;
    if !upstream.executable.is_file()
        || !upstream.working_directory.is_dir()
        || (cfg!(windows)
            && !upstream
                .executable
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("exe")))
    {
        return Err(ConfigError(
            "expected an executable file and working directory; Windows requires .exe".into(),
        ));
    }
    if upstream.args.len() > 32
        || upstream
            .args
            .iter()
            .any(|arg| arg.len() > 2_048 || arg.contains('\0'))
    {
        return Err(ConfigError("invalid upstream arguments".into()));
    }
    let mut environment = BTreeSet::new();
    if upstream.inherit_environment.len() > 32
        || upstream.inherit_environment.iter().any(|name| {
            name.is_empty()
                || name.len() > 128
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                || name
                    .to_ascii_uppercase()
                    .starts_with(crate::http_upstream::SECRET_PREFIX)
                || !environment.insert(name.to_ascii_uppercase())
        })
    {
        return Err(ConfigError(
            "invalid or duplicate inherited environment name".into(),
        ));
    }
    Ok(())
}

fn valid_fingerprint(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

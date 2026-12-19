use crate::{
    config::{BindingConfig, Config, Limits, UpstreamConfig},
    schema::{BoundTool, Candidate},
    upstream::{Upstream, UpstreamError},
};
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use writwell_core::ServerId;
use writwell_evidence::{
    Bytes, canonical, hash,
    management::{Digest, Pin, ServerRevision, Snapshot},
};
use writwell_mcp::{Object, VERSION};

impl Config {
    pub fn server_revision(&self, id: &ServerId) -> Result<ServerRevision, String> {
        let upstream = self
            .settings
            .upstreams
            .iter()
            .find(|server| server.id() == id)
            .ok_or("server is not configured")?;
        let mut launch = Sha256::new();
        launch.update(b"writwell.trusted-launch.v1\0");
        match upstream {
            UpstreamConfig::Stdio(config) => {
                launch.update(
                    canonical(&(config, self.settings.limits, VERSION, "stdio"))
                        .map_err(|error| error.to_string())?,
                );
                for name in &config.inherit_environment {
                    let value = std::env::var_os(name);
                    launch.update([u8::from(value.is_some())]);
                    if let Some(value) = value {
                        let bytes = value.as_encoded_bytes();
                        launch.update((bytes.len() as u64).to_be_bytes());
                        launch.update(bytes);
                    }
                }
            }
            UpstreamConfig::Http(config) => launch.update(
                canonical(&(config, self.settings.limits, VERSION, "streamable_http"))
                    .map_err(|error| error.to_string())?,
            ),
        }
        let mut pins = self
            .settings
            .bindings
            .iter()
            .filter(|pin| &pin.server == id)
            .map(|pin| {
                Ok(Pin {
                    alias: pin.name.clone(),
                    tool: pin.tool.clone(),
                    action: pin.action.clone(),
                    resource_argument: pin.resource_argument.clone(),
                    schema: pin
                        .fingerprint
                        .parse()
                        .map_err(|_| "invalid schema digest")?,
                    flow: (&pin.flow).into(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        pins.sort_by(|left, right| left.alias.cmp(&right.alias));
        let record = ServerRevision {
            server: id.clone(),
            launch: Bytes(launch.finalize().into()),
            pins,
            remote: match upstream {
                UpstreamConfig::Http(config) => Some(config.evidence()?),
                UpstreamConfig::Stdio(_) => None,
            },
        };
        record.digest().map_err(|error| error.to_string())?;
        Ok(record)
    }

    pub fn verify_server_identity(&self, id: &ServerId) -> Result<(), String> {
        self.settings
            .upstreams
            .iter()
            .find(|server| server.id() == id)
            .ok_or("server is not configured")?
            .verify_identity()
            .map_err(|error| error.to_string())
    }

    pub fn management_profile(&self) -> Result<Snapshot, String> {
        let servers = self
            .configured_upstreams()
            .map(|id| {
                let digest = self
                    .server_revision(id)?
                    .digest()
                    .map_err(|error| error.to_string())?;
                Ok((id.clone(), digest))
            })
            .collect::<Result<_, String>>()?;
        let security = self.durable()?;
        let constraints = canonical(&(
            VERSION,
            self.settings.limits,
            security.approval_seconds,
            security.max_records,
            self.settings.workflow.is_some(),
        ))
        .map_err(|error| error.to_string())?;
        Ok(Snapshot {
            policy: self
                .contract()
                .digest()
                .to_string()
                .parse()
                .map_err(|_| "invalid compiled digest")?,
            servers,
            constraints: hash("writwell.management-constraints.v1", &constraints),
        })
    }

    pub(crate) fn catalog_sources(&self) -> BTreeMap<ServerId, CatalogSource> {
        self.settings
            .upstreams
            .iter()
            .map(|server| {
                (
                    server.id().clone(),
                    CatalogSource {
                        upstream: server.clone(),
                        limits: self.settings.limits,
                        bindings: self
                            .settings
                            .bindings
                            .iter()
                            .filter(|pin| &pin.server == server.id())
                            .cloned()
                            .collect(),
                    },
                )
            })
            .collect()
    }

    pub async fn validate_server(&self, id: &ServerId) -> Result<CatalogReport, String> {
        let sources = self.catalog_sources();
        let source = sources.get(id).ok_or("server is not configured")?;
        let digest = self
            .server_revision(id)?
            .digest()
            .map_err(|error| error.to_string())?;
        Ok(source.validate(digest).await)
    }
}

#[derive(Clone)]
pub(crate) struct CatalogSource {
    upstream: UpstreamConfig,
    limits: Limits,
    bindings: Vec<BindingConfig>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogReport {
    pub revision: Digest,
    pub protocol: &'static str,
    pub generation: Option<u64>,
    pub observed_at: Option<writwell_core::Timestamp>,
    pub expected: BTreeMap<String, String>,
    pub observed: BTreeMap<String, String>,
    pub missing: Vec<String>,
    pub unexpected: Vec<String>,
    pub mismatched: Vec<String>,
    pub status: &'static str,
}

impl CatalogReport {
    pub fn valid(&self) -> bool {
        self.status == "ready"
    }
}

impl CatalogSource {
    pub(crate) async fn validate(&self, revision: Digest) -> CatalogReport {
        let catalog = match Upstream::start(&self.upstream, 1, self.limits) {
            Ok(mut child) => {
                let result = child.catalog().await;
                if child.shutdown().await.is_err() {
                    Err(UpstreamError::Shutdown)
                } else {
                    result
                }
            }
            Err(error) => Err(error),
        };
        self.compare(revision, catalog)
    }

    pub(crate) fn compare(
        &self,
        revision: Digest,
        catalog: Result<Vec<Object>, UpstreamError>,
    ) -> CatalogReport {
        let expected: BTreeMap<_, _> = self
            .bindings
            .iter()
            .map(|pin| (pin.tool.to_string(), pin.fingerprint.clone()))
            .collect();
        let mut report = CatalogReport {
            revision,
            protocol: VERSION,
            generation: None,
            observed_at: None,
            expected,
            observed: BTreeMap::new(),
            missing: Vec::new(),
            unexpected: Vec::new(),
            mismatched: Vec::new(),
            status: "ready",
        };
        let tools = match catalog {
            Ok(tools) => tools,
            Err(error) => {
                report.status = match error {
                    UpstreamError::Timeout => "timeout",
                    UpstreamError::TlsTrust => "tls_trust_failure",
                    UpstreamError::Credential => "upstream_authentication_failure",
                    UpstreamError::Endpoint => "endpoint_admission_failure",
                    UpstreamError::Protocol | UpstreamError::RemoteError => "protocol_incompatible",
                    UpstreamError::Startup => "startup_failure",
                    UpstreamError::ExecutableIdentity => "executable_identity_mismatch",
                    UpstreamError::ExecutableInput => "executable_input_unavailable",
                    _ => "unavailable",
                };
                return report;
            }
        };
        for tool in &tools {
            let Ok(candidate) = Candidate::from_tool(self.upstream.id(), tool.clone()) else {
                report.status = "schema_mismatch";
                return report;
            };
            if report
                .observed
                .insert(candidate.tool, candidate.fingerprint)
                .is_some()
            {
                report.status = "schema_mismatch";
                return report;
            }
        }
        for pin in &self.bindings {
            let name = pin.tool.to_string();
            if let Some(tool) = tools
                .iter()
                .find(|tool| tool.get("name").and_then(serde_json::Value::as_str) == Some(&name))
            {
                if Candidate::from_tool(self.upstream.id(), tool.clone())
                    .ok()
                    .and_then(|candidate| BoundTool::new(pin.clone(), candidate, 1).ok())
                    .is_none()
                {
                    report.mismatched.push(name);
                }
            } else {
                report.missing.push(name);
            }
        }
        report.unexpected = report
            .observed
            .keys()
            .filter(|tool| !report.expected.contains_key(*tool))
            .cloned()
            .collect();
        report.missing.sort();
        report.missing.dedup();
        report.mismatched.sort();
        report.mismatched.dedup();
        if !report.missing.is_empty() || !report.mismatched.is_empty() {
            report.status = "schema_mismatch";
        }
        report
    }
}

pub(crate) fn compare_policies(
    before: &str,
    after: &str,
) -> Result<serde_json::Value, writwell_storage::StorageError> {
    use serde_json::{Value, json};
    use writwell_storage::StorageError;
    let compile = |source: &str| -> Result<Value, StorageError> {
        let contract =
            writwell_contract::compile(source.as_bytes()).map_err(|_| StorageError::State)?;
        serde_json::from_slice(contract.canonical_json()).map_err(|_| StorageError::Corrupt)
    };
    let before = compile(before)?;
    let after = compile(after)?;
    let mut rules = serde_json::Map::new();
    for field in ["permissions", "denials", "approvals"] {
        let left = before[field].as_array().ok_or(StorageError::Corrupt)?;
        let right = after[field].as_array().ok_or(StorageError::Corrupt)?;
        rules.insert(
            field.into(),
            json!({
                "removed":left.iter().filter(|item| !right.contains(item)).collect::<Vec<_>>(),
                "added":right.iter().filter(|item| !left.contains(item)).collect::<Vec<_>>(),
            }),
        );
    }
    Ok(
        json!({"method":"structural","rules":rules,"session":{"before":before["session"],"after":after["session"]},
        "information_flow":{"before":before["information_flow"],"after":after["information_flow"]}}),
    )
}

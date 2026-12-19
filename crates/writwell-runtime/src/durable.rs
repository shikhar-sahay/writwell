use crate::config::Config;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::{Ipv4Addr, SocketAddrV4},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use writwell_core::Timestamp;
use writwell_storage::{Authority, Capture, Context, Database};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Security {
    pub(crate) version: SecurityVersion,
    pub(crate) database: PathBuf,
    pub(crate) credential: PathBuf,
    pub(crate) endpoint: SocketAddrV4,
    pub(crate) approval_seconds: u64,
    pub(crate) max_records: u32,
    pub(crate) resume: Resume,
    pub(crate) durability: Durability,
    pub(crate) recovery: Recovery,
}

#[derive(Deserialize, Serialize)]
pub(crate) enum SecurityVersion {
    #[serde(rename = "writwell.security/v1alpha1")]
    V1,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Resume {
    RequireExisting,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Durability {
    WalFull,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Recovery {
    MarkUnknown,
}

impl Security {
    pub(crate) fn resolve(&mut self, base: &Path) -> Result<(), &'static str> {
        self.database = base.join(&self.database);
        self.credential = base.join(&self.credential);
        if self.endpoint.ip() != &Ipv4Addr::LOCALHOST
            || !(1..=300).contains(&self.approval_seconds)
            || !(32..=50_000).contains(&self.max_records)
        {
            return Err("invalid durable endpoint, approval lifetime or record limit");
        }
        if self.database.parent() != self.credential.parent()
            || !safe_name(&self.credential, ".credential")
            || !safe_name(&self.database, ".sqlite")
        {
            return Err(
                "database and credential must share a private directory and use .sqlite and .credential names",
            );
        }
        if self
            .database
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err("durable paths cannot contain parent traversal");
        }
        Ok(())
    }

    pub(crate) fn locator(&self) -> PathBuf {
        self.database.with_file_name(".operator-endpoint")
    }
}

fn safe_name(path: &Path, suffix: &str) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.len() <= 80
                && !name.starts_with('.')
                && name.ends_with(suffix)
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
        })
}

pub(crate) fn wall_time() -> Option<Timestamp> {
    Some(Timestamp(
        SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs(),
    ))
}

impl Config {
    pub(crate) fn durable(&self) -> Result<&Security, String> {
        self.settings.security.as_ref().ok_or_else(|| {
            "gateway serving requires explicit durable security configuration".into()
        })
    }

    fn context(&self) -> Result<Context, String> {
        let security = self.durable()?;
        let mut serialized = serde_json::to_value(&self.settings)
            .map_err(|_| "cannot encode security configuration")?;
        // A local listener changes how the same credentials reach this authority.
        // Transport endpoints and credential references selected for egress remain pinned.
        if let Some(settings) = serialized.as_object_mut() {
            settings.remove("mcp_http");
        }
        serialized.sort_all_objects();
        let mut identity = Sha256::new();
        identity.update(b"writwell.gateway-security.v1\0");
        identity.update(self.contract.digest().to_string().as_bytes());
        identity.update(
            serde_json::to_vec(&serialized)
                .map_err(|_| "cannot serialize security configuration")?,
        );

        for upstream in &self.settings.upstreams {
            let crate::config::UpstreamConfig::Stdio(upstream) = upstream else {
                continue;
            };
            for name in &upstream.inherit_environment {
                let value = std::env::var_os(name);
                identity.update([u8::from(value.is_some())]);
                let bytes = value
                    .as_deref()
                    .map(std::ffi::OsStr::as_encoded_bytes)
                    .unwrap_or_default();
                identity.update((bytes.len() as u64).to_be_bytes());
                identity.update(bytes);
            }
        }
        Ok(Context {
            contract: self.contract.clone(),
            session: self.settings.session_id.clone(),
            configuration: identity.finalize().into(),
            approval_seconds: security.approval_seconds,
            max_records: security.max_records,
        })
    }

    pub fn initialize_storage(
        &self,
        capture: Capture,
        migrate_m3: bool,
    ) -> Result<serde_json::Value, String> {
        let context = self.context()?;
        let at = wall_time().ok_or("trusted clock unavailable")?;
        let path = &self.durable()?.database;
        let workflow = self.settings.workflow.as_ref();
        let profile = self
            .settings
            .managed
            .then(|| self.management_profile())
            .transpose()?;
        if migrate_m3 && (workflow.is_some() || profile.is_some()) {
            return Err(
                "existing authorization history cannot be enrolled as a new workflow".into(),
            );
        }
        let mut authority = if migrate_m3 {
            Database::open_m3(path).and_then(|db| Authority::migrate_m3(db, context, capture, at))
        } else {
            Database::initialize(path).and_then(|db| {
                Authority::initialize_owner(
                    db,
                    context,
                    at,
                    capture,
                    workflow,
                    profile.as_ref(),
                    self.settings.context_budget,
                )
            })
        }
        .map_err(|error| error.to_string())?;
        let mut status = authority.status(at).map_err(|error| error.to_string())?;
        status["sqlite"] = serde_json::json!(writwell_storage::sqlite_version());
        status["evidence_key"] = serde_json::json!(authority.public_key());
        Ok(status)
    }

    /// Provision fresh state from an owner-verified default. The source owner lock is held
    /// until the selected snapshot has been recorded in the new isolated authority.
    pub fn provision_from(
        &self,
        source: &Self,
        capture: Capture,
    ) -> Result<serde_json::Value, String> {
        use crate::registry::{Change, ServerStatus};
        let source = source.open_authority()?;
        let registry = source.registry().map_err(|error| error.to_string())?;
        let expected = registry
            .default
            .ok_or("source registry has no active selection")?;
        let snapshot = registry
            .snapshots
            .get(&expected)
            .ok_or("source snapshot unavailable")?;
        registry
            .compatible(snapshot, true)
            .map_err(|error| error.to_string())?;
        if !self.settings.managed
            || self.settings.context_budget.is_some()
            || &self.management_profile()? != snapshot
        {
            return Err("target configuration does not match the active snapshot".into());
        }
        let mut events = Vec::new();
        for (id, digest) in &snapshot.servers {
            let record = registry
                .server_revisions
                .get(digest)
                .ok_or("admitted server missing")?
                .record
                .clone();
            events.push((Change::AdmitServer { record }, None));
            events.push((Change::ValidateServer { digest: *digest }, None));
            events.push((
                Change::SetServer {
                    server: id.clone(),
                    status: ServerStatus::Enabled,
                },
                None,
            ));
        }
        let policy = registry
            .policies
            .get(&snapshot.policy)
            .ok_or("admitted policy missing")?
            .record
            .clone();
        let source_policy = source
            .management_policy(snapshot.policy)
            .map_err(|error| error.to_string())?;
        events.push((
            Change::AddPolicy { record: policy },
            Some(source_policy.as_str()),
        ));
        events.push((
            Change::ValidatePolicy {
                digest: snapshot.policy,
            },
            None,
        ));
        events.push((
            Change::CreateSnapshot {
                snapshot: snapshot.clone(),
            },
            None,
        ));
        events.push((
            Change::Activate {
                digest: expected,
                rollback: false,
            },
            None,
        ));
        events.push((Change::Bind { digest: expected }, None));
        self.initialize_storage(capture, false)?;
        let mut target = self.open_authority()?;
        let at = wall_time().ok_or("trusted clock unavailable")?;
        for (revision, (change, source)) in events.into_iter().enumerate() {
            target
                .manage(revision as u64, change, source, at)
                .map_err(|error| error.to_string())?;
        }
        target.status(at).map_err(|error| error.to_string())
    }

    /// Offline management holds the same exclusive owner lock as the live gateway.
    pub fn open_authority(&self) -> Result<Authority, String> {
        self.open_authority_classified()
            .map_err(|(_, message)| message)
    }

    pub(crate) fn open_authority_classified(
        &self,
    ) -> Result<Authority, (crate::operations::Category, String)> {
        use crate::operations::Category;
        let config_error = |message| (Category::InvalidConfiguration, message);
        let storage_error =
            |error: writwell_storage::StorageError| (Category::from(&error), error.to_string());
        let context = self.context().map_err(config_error)?;
        let db = Database::open(&self.durable().map_err(config_error)?.database)
            .map_err(storage_error)?;
        let profile = self
            .settings
            .managed
            .then(|| self.management_profile())
            .transpose()
            .map_err(config_error)?;
        let authority = Authority::open_managed(
            db,
            context,
            self.settings.workflow.as_ref(),
            profile.as_ref(),
        )
        .map_err(storage_error)?;
        if authority.context_authority().ok().map(|state| state.budget)
            != self.settings.context_budget
        {
            return Err(config_error(
                "context authority does not match configured owner mode".into(),
            ));
        }
        Ok(authority)
    }
}

pub(crate) fn resolve_base(path: &Path) -> Result<PathBuf, &'static str> {
    fs::canonicalize(if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    })
    .map_err(|_| "configuration directory cannot be resolved")
}

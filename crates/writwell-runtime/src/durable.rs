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
        serialized.sort_all_objects();
        let mut identity = Sha256::new();
        identity.update(b"writwell.gateway-security.v1\0");
        identity.update(self.contract.digest().to_string().as_bytes());
        identity.update(
            serde_json::to_vec(&serialized)
                .map_err(|_| "cannot serialize security configuration")?,
        );

        for upstream in &self.settings.upstreams {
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
        if migrate_m3 && workflow.is_some() {
            return Err(
                "existing authorization history cannot be enrolled as a new workflow".into(),
            );
        }
        let mut authority = if migrate_m3 {
            Database::open_m3(path).and_then(|db| Authority::migrate_m3(db, context, capture, at))
        } else {
            Database::initialize(path)
                .and_then(|db| Authority::initialize_bound(db, context, at, capture, workflow))
        }
        .map_err(|error| error.to_string())?;
        let mut status = authority.status(at).map_err(|error| error.to_string())?;
        status["sqlite"] = serde_json::json!(writwell_storage::sqlite_version());
        status["evidence_key"] = serde_json::json!(authority.public_key());
        Ok(status)
    }

    /// Offline management holds the same exclusive owner lock as the live gateway.
    pub fn open_authority(&self) -> Result<Authority, String> {
        let context = self.context()?;
        let db = Database::open(&self.durable()?.database).map_err(|error| error.to_string())?;
        Authority::open_bound(db, context, self.settings.workflow.as_ref())
            .map_err(|error| error.to_string())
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

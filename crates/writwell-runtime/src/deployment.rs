//! Offline maintenance of HTTPS revisions for a managed multi-context owner.

use crate::{
    config::{Config, UpstreamConfig},
    durable::wall_time,
    operator::authenticate_local_owner,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use writwell_core::ServerId;
use writwell_storage::Authority;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Maintenance {
    Preview,
    Activate,
    Rollback,
}

impl Config {
    /// A candidate is consulted only after the durable selection has been checked.
    pub fn with_deployment(mut self, candidate: Self) -> Result<Self, String> {
        self.maintenance_difference(&candidate, false)?;
        self.deployment = Some(Box::new(candidate));
        Ok(self)
    }

    fn maintenance_difference(
        &self,
        next: &Self,
        forward: bool,
    ) -> Result<BTreeSet<ServerId>, String> {
        let incompatible = || {
            "maintenance can change only HTTPS credential references and explicit CA material on the same endpoint".to_owned()
        };
        if self.settings.context_budget.is_none()
            || self.contract.digest() != next.contract.digest()
        {
            return Err(incompatible());
        }
        let shape = |config: &Config| -> Result<Value, String> {
            let mut settings =
                serde_json::to_value(&config.settings).map_err(|_| incompatible())?;
            settings
                .as_object_mut()
                .ok_or_else(incompatible)?
                .remove("upstreams");
            Ok(settings)
        };
        if shape(self)? != shape(next)?
            || self.settings.upstreams.len() != next.settings.upstreams.len()
        {
            return Err(incompatible());
        }
        let mut changed = BTreeSet::new();
        for (previous, proposed) in self.settings.upstreams.iter().zip(&next.settings.upstreams) {
            let server = proposed.id();
            if previous.id() != server {
                return Err(incompatible());
            }
            if self.server_revision(server)? == next.server_revision(server)? {
                continue;
            }
            match (previous, proposed) {
                (UpstreamConfig::Http(before), UpstreamConfig::Http(after))
                    if before.compatible_maintenance(after, forward) => {}
                _ => return Err(incompatible()),
            }
            changed.insert(server.clone());
        }
        Ok(changed)
    }

    pub(crate) fn verify_launch_deployment(&self, authority: &Authority) -> Result<(), String> {
        if !self.settings.managed {
            return Ok(());
        }
        let registry = authority.registry().map_err(|error| error.to_string())?;
        let expected = registry
            .active_profile()
            .map_err(|error| error.to_string())?;
        let configured = self
            .deployment
            .as_deref()
            .unwrap_or(self)
            .management_profile()?;
        if &configured != expected {
            return Err(
                "startup configuration does not match the signed deployment selection".into(),
            );
        }
        Ok(())
    }

    /// Preview and selection use the exclusive local owner and never dispatch tools.
    pub async fn maintain_deployment(
        &self,
        current: &Self,
        candidate: &Self,
        revision: u64,
        mode: Maintenance,
    ) -> Result<Value, String> {
        let mut authority = self.open_authority()?;
        authenticate_local_owner(self, &authority)?;
        let registry = authority.registry().map_err(|error| error.to_string())?;
        if revision != registry.revision {
            return Err("stale deployment registry revision".into());
        }
        let active = registry
            .active_profile()
            .map_err(|error| error.to_string())?;
        if &current.management_profile()? != active {
            return Err(
                "current configuration does not match the signed deployment selection".into(),
            );
        }
        self.maintenance_difference(current, false)?;
        self.maintenance_difference(candidate, false)?;
        let changed = current.maintenance_difference(candidate, mode == Maintenance::Activate)?;
        let snapshot = candidate.management_profile()?;
        let digest = snapshot.digest().map_err(|error| error.to_string())?;
        let at = wall_time().ok_or("trusted clock unavailable")?;
        let (affected, blockers) = authority
            .deployment_impact(digest, at)
            .map_err(|error| error.to_string())?;
        if changed != affected {
            return Err("deployment impact does not match the proposed configuration".into());
        }
        let mut sources_available = true;
        let mut connections = Vec::new();
        for server in &candidate.settings.upstreams {
            let UpstreamConfig::Http(http) = server else {
                continue;
            };
            if !affected.contains(server.id()) {
                continue;
            }
            let source_status = http.check_maintenance_sources();
            sources_available &= source_status.is_ok();
            connections.push(json!({
                "server":server.id(),
                "server_revision":snapshot.servers.get(server.id()),
                "local_sources_available":source_status.is_ok(),
                "failure_category":source_status.err().map(crate::operations::Category::from),
            }));
        }
        if mode != Maintenance::Preview {
            if !sources_available || !blockers.is_empty() {
                return Err("deployment blocked by missing local trust or credential material or live affected contexts".into());
            }
            // Provenance and schema are checked with discovery only. A successful discovery
            // cannot predict connectivity after the subsequent restart.
            for id in &affected {
                let report = candidate.validate_server(id).await?;
                if !report.valid() {
                    return Err(format!(
                        "replacement discovery for {id} failed: {}",
                        report.status
                    ));
                }
            }
            let committed_at = wall_time().ok_or("trusted clock unavailable")?;
            let committed = authority
                .select_deployment(
                    revision,
                    digest,
                    mode == Maintenance::Rollback,
                    committed_at,
                )
                .map_err(|error| error.to_string())?;
            return Ok(
                json!({"deployment":digest,"revision":committed,"restart_required":true,"connections":connections}),
            );
        }
        Ok(json!({
            "revision":revision,
            "proposed":digest,
            "policy":snapshot.policy,
            "constraints":snapshot.constraints,
            "affected_connections":connections,
            "blocking_contexts":blockers,
            "local_sources_available":sources_available,
            "existing_snapshots_rewritten":false,
            "restart_required":true,
            "commit_possible":sources_available && blockers.is_empty(),
        }))
    }
}

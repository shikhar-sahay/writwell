use crate::{
    Authority, Authorization, Input, Reservation, StorageError,
    evidence::{Journal, read_head},
    management::{policy_source, validate_snapshot_inventory},
    session::touch,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{Value, json};
use writwell_contract::{
    ReasonCode, SessionCheckpoint, SessionSnapshot, Verdict, compile, evaluate,
};
use writwell_core::{DataFlow, Timestamp};
use writwell_evidence::{
    Bytes, Capture, Event, Execution, MAX_RECEIPT_BYTES, Receipt, RequestEvidence, canonical,
    contexts::{
        Actor, Change, Decision, Ingress, Lifecycle, Phase, State, Transition, credential_digest,
    },
    decode, hash,
};

const STATE_BYTES: usize = 262_144;

pub(crate) fn load(conn: &Connection) -> Result<Option<State>, StorageError> {
    let data: Option<Vec<u8>> = conn
        .query_row(
            "SELECT state FROM context_head WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    data.map(|data| decode(&data, STATE_BYTES, 32_768).map_err(StorageError::from))
        .transpose()
}

pub(crate) fn initialize(
    tx: &Transaction<'_>,
    journal: &Journal,
    budget: u32,
    at: Timestamp,
) -> Result<(), StorageError> {
    let state = State::new(budget)?;
    tx.execute(
        "INSERT INTO context_head VALUES(1,?1)",
        [canonical(&state)?],
    )?;
    journal.append(
        tx,
        at,
        Event::ContextV1 {
            change: Box::new(Transition::Initialize { budget }),
        },
    )
}

impl Authority {
    pub fn context_authority(&self) -> Result<&State, StorageError> {
        self.contexts.as_ref().ok_or(StorageError::Incompatible)
    }

    pub fn context_login_key(
        &self,
        id: writwell_evidence::management::Digest,
        at: Timestamp,
    ) -> Result<[u8; 32], StorageError> {
        let state = self.context_authority()?;
        state.actor(id, at).ok_or(StorageError::State)?;
        let stored: Vec<u8> = self.db.conn.query_row(
            "SELECT key FROM context_login_keys WHERE id=?1",
            [id.to_string()],
            |row| row.get(0),
        )?;
        let key: [u8; 32] = stored.try_into().map_err(|_| StorageError::Corrupt)?;
        if hash("writwell.scoped-operator-key.v1", &key) != state.logins[&id].verifier {
            return Err(StorageError::Corrupt);
        }
        Ok(key)
    }

    pub fn context_login(
        &mut self,
        expected: u64,
        id: writwell_evidence::management::Digest,
        principal: writwell_core::PrincipalId,
        expires_at: Timestamp,
        key: [u8; 32],
        at: Timestamp,
    ) -> Result<(), StorageError> {
        let verifier = hash("writwell.scoped-operator-key.v1", &key);
        self.commit_with(
            Transition::Administration {
                expected,
                actor: Actor::Owner,
                change: Change::OpenLogin {
                    id,
                    principal,
                    expires_at,
                    verifier,
                },
            },
            at,
            |tx| {
                tx.execute(
                    "INSERT INTO context_login_keys VALUES(?1,?2)",
                    rusqlite::params![id.to_string(), &key[..]],
                )?;
                Ok(())
            },
        )
    }

    pub fn context_view(&self, actor: &Actor, at: Timestamp) -> Result<Value, StorageError> {
        let state = self.context_authority()?;
        if let Actor::Scoped { login, .. } = actor
            && state.actor(*login, at).as_ref() != Some(actor)
        {
            return Err(StorageError::State);
        }
        let sessions: Vec<_> = state.sessions.iter().filter(|(id, _)| state.permits(actor, id, false, at)).map(|(id, row)| {
            let status = if at >= row.expires_at && !row.status.terminal() { json!("expired") } else { json!(row.status) };
            json!({"id":id,"snapshot":row.snapshot,"policy":row.policy,"status":status,"revision":row.revision,
                "budget":row.budget,"used":row.used,"confidentiality":row.confidentiality,"expires_at":row.expires_at,"workflow":row.workflow,"can_operate":state.permits(actor,id,true,at)})
        }).collect();
        let workflows: Vec<_> = state
            .workflows
            .iter()
            .filter(|(_, row)| state.permits(actor, &row.session, false, at))
            .map(|(id, workflow)| json!({"id":id,"workflow":workflow}))
            .collect();
        let registry = self.registry()?;
        let requests: Vec<_> = state.requests.iter().filter(|(_, row)| state.permits(actor, &row.binding.session, false, at))
            .map(|(id, row)| json!({"id":id,"session":row.binding.session,"workflow":row.binding.workflow,
                "commitment":row.request.commitment,"server":row.request.server,"tool":row.request.tool,"action":row.request.action,
                "ingress":row.ingress,"generation":row.binding.generation,"server_revision":row.binding.server_revision,"snapshot":row.binding.snapshot,
                "upstream":if registry.server_revisions.get(&row.binding.server_revision).is_some_and(|revision| revision.record.remote.is_some()) { "streamable_http" } else { "stdio" },
                "expires_at":row.expires_at,"phase":row.phase})).collect();
        let principals = (*actor == Actor::Owner).then_some(&state.principals);
        let logins: Vec<_> = if *actor == Actor::Owner {
            state
                .logins
                .iter()
                .map(|(id, login)| {
                    json!({"id":id,"principal":login.principal,"expires_at":login.expires_at,
                "revision":login.revision,"active": state.actor(*id,at).is_some()})
                })
                .collect()
        } else {
            Vec::new()
        };
        let visible_owner = (*actor == Actor::Owner).then(|| {
            json!({"budget":state.budget,"used":state.used,
            "confidentiality":state.confidentiality})
        });
        let head = if *actor == Actor::Owner {
            Some(read_head(&self.db.conn)?)
        } else {
            None
        };
        let mut query = self
            .db
            .conn
            .prepare("SELECT receipt FROM evidence_receipts ORDER BY sequence DESC LIMIT 24")?;
        let mut receipts = query.query([])?;
        let mut decisions = Vec::new();
        while let Some(row) = receipts.next()? {
            let bytes: Vec<u8> = row.get(0)?;
            let receipt: Receipt = decode(&bytes, MAX_RECEIPT_BYTES, 150)?;
            if let Event::ContextV1 { change } = receipt.event
                && let Transition::Evaluation {
                    binding,
                    request,
                    reason,
                    decision,
                    ingress,
                    ..
                } = *change
                && state.permits(actor, &binding.session, false, at)
            {
                decisions.push(json!({
                    "sequence": receipt.body.sequence,
                    "session": binding.session,
                    "workflow": binding.workflow,
                    "server": request.server,
                    "tool": request.tool,
                    "decision": decision,
                    "reason": reason,
                    "ingress": ingress,
                    "generation": binding.generation,
                    "server_revision": binding.server_revision,
                }));
            }
        }
        Ok(json!({
            "actor":actor,"revision":state.revision,"owner":visible_owner,"sessions":sessions,
            "workflows":workflows,"requests":requests,"principals":principals,"logins":logins,
            "evidence_head":head,"recent_decisions":decisions,
        }))
    }

    pub fn context_manage(
        &mut self,
        expected: u64,
        actor: Actor,
        change: Change,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        if matches!(change, Change::OpenLogin { .. }) {
            return Err(StorageError::State);
        }
        let registry = self.registry()?;
        if let Change::CreateSession {
            snapshot,
            budget,
            expires_at,
            ..
        } = &change
        {
            let snapshot = registry
                .snapshots
                .get(snapshot)
                .ok_or(StorageError::State)?;
            validate_snapshot_inventory(&self.db.conn, registry, snapshot)?;
            let source = policy_source(&self.db.conn, registry, snapshot.policy)?;
            let compiled = compile(source.as_bytes()).map_err(|_| StorageError::Corrupt)?;
            let limits = compiled.policy().session();
            if *budget > limits.budget().max_dispatches()
                || expires_at
                    .0
                    .checked_sub(at.0)
                    .is_none_or(|duration| duration > u64::from(limits.max_duration_seconds()))
            {
                return Err(StorageError::Limits);
            }
        }
        self.commit_context(
            Transition::Administration {
                expected,
                actor,
                change,
            },
            at,
        )
    }

    /// Authenticate the current session for context-scoped discovery and request admission.
    /// An invocation still requires the transactional checks for its exact server and workflow.
    pub fn context_credential_active(&self, credential: Bytes<32>, at: Timestamp) -> bool {
        let verifier = credential_digest(credential);
        self.context_authority().is_ok_and(|state| {
            state.sessions.values().any(|record| {
                record.verifier == verifier
                    && record.status == Lifecycle::Active
                    && at >= record.created_at
                    && at < record.expires_at
            })
        })
    }

    pub fn context_authorize(
        &mut self,
        credential: Bytes<32>,
        generation: u64,
        ingress: Ingress,
        input: Input<'_>,
        at: Timestamp,
    ) -> Result<Authorization, StorageError> {
        let state = self.context_authority()?;
        let verifier = credential_digest(credential);
        let (session_id, session) = state
            .sessions
            .iter()
            .find(|(_, record)| record.verifier == verifier)
            .ok_or(StorageError::State)?;
        let registry = self.registry()?;
        let Some(binding) = state.binding(
            session_id,
            &input.request.selector.server,
            generation,
            registry,
        ) else {
            return Ok(Authorization::ManagementDenied);
        };
        let source = policy_source(&self.db.conn, registry, session.policy)?;
        let contract = compile(source.as_bytes()).map_err(|_| StorageError::Corrupt)?;
        let transfer = matches!(input.request.flow, DataFlow::Transfer { .. });
        let label = if transfer {
            session.confidentiality.max(state.confidentiality)
        } else {
            session.confidentiality
        };
        let checkpoint = SessionSnapshot::restore(
            &contract,
            session_id.clone(),
            session.created_at,
            SessionCheckpoint {
                time: at,
                revision: session.revision.max(u64::from(session.used)),
                consumed: session.used,
                confidentiality: label,
                terminated_at: None,
            },
        )
        .ok_or(StorageError::Corrupt)?;
        let verdict = evaluate(&contract, &checkpoint, input.request, at);
        let classification = input.request.flow.classification();
        let commitment = Bytes(input.digest()?);
        let approved = state
            .grant(&binding, commitment, at)
            .map(|(id, row)| (id.clone(), row.expires_at));
        let duplicate = state.matching(&binding, commitment).map(|(id, row)| {
            (
                id.clone(),
                row.expires_at,
                row.phase == Phase::Pending && row.binding == binding,
            )
        });
        let decision = if !state.active(&binding, &input.request.selector.server, registry, at) {
            Decision::Inactive
        } else if verdict.verdict() == Verdict::Deny {
            Decision::Denied
        } else if transfer && state.confidentiality > classification {
            Decision::Restricted
        } else if state.exhausted(&binding) {
            Decision::Exhausted
        } else if verdict.verdict() == Verdict::ApprovalRequired && approved.is_some() {
            Decision::Reserved
        } else if duplicate.is_some() {
            Decision::Duplicate
        } else if verdict.verdict() == Verdict::ApprovalRequired {
            Decision::Pending
        } else {
            Decision::Reserved
        };
        let expires_at = Timestamp(
            at.0.checked_add(self.context.approval_seconds)
                .ok_or(StorageError::Limits)?
                .min(session.expires_at.0)
                .min(
                    approved
                        .as_ref()
                        .map_or(u64::MAX, |(_, expiration)| expiration.0),
                ),
        );
        let request = RequestEvidence {
            id: input.request.id.clone(),
            commitment,
            server: input.request.selector.server.clone(),
            tool: input.request.selector.tool.clone(),
            action: input.request.selector.action.clone(),
            resource_commitment: hash(
                "writwell.evidence.resource.v1",
                &canonical(&input.request.selector.resource)?,
            ),
            schema: input.fingerprint.parse()?,
            metadata: (self.journal.capture == Capture::AuthorizationMetadata)
                .then(|| input.request.clone()),
        };
        self.commit_context(
            Transition::Evaluation {
                binding,
                ingress,
                request: Box::new(request),
                verdict: verdict.verdict(),
                reason: verdict.reason(),
                decision,
                classification,
                transfer,
                expires_at,
                approved: if decision == Decision::Reserved
                    && verdict.verdict() == Verdict::ApprovalRequired
                {
                    approved.map(|(id, _)| id)
                } else {
                    None
                },
            },
            at,
        )?;
        Ok(match decision {
            Decision::Inactive => Authorization::ManagementDenied,
            Decision::Denied => Authorization::Denied(verdict.reason()),
            Decision::Restricted => Authorization::ManagementDenied,
            Decision::Exhausted => Authorization::Denied(ReasonCode::BudgetExhausted),
            Decision::Pending => Authorization::Pending {
                id: input.request.id.to_string(),
                expires: i64::try_from(expires_at.0).map_err(|_| StorageError::Clock)?,
            },
            Decision::Duplicate => {
                if let Some((id, expires, true)) = duplicate
                    && at < expires
                {
                    Authorization::Pending {
                        id: id.to_string(),
                        expires: i64::try_from(expires.0).map_err(|_| StorageError::Clock)?,
                    }
                } else {
                    Authorization::Duplicate
                }
            }
            Decision::Reserved => Authorization::Reserved(Reservation::scoped(
                input.request.id.to_string(),
                self.context_authority()?.used,
            )),
        })
    }

    fn commit_context(&mut self, change: Transition, at: Timestamp) -> Result<(), StorageError> {
        self.commit_with(change, at, |_| Ok(()))
    }

    fn commit_with(
        &mut self,
        change: Transition,
        at: Timestamp,
        extra: impl FnOnce(&Transaction<'_>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let mut next = self.context_authority()?.clone();
        next.apply(&change, self.registry()?, at)
            .map_err(|_| StorageError::State)?;
        let encoded = canonical(&next)?;
        if encoded.len() > STATE_BYTES {
            return Err(StorageError::Limits);
        }
        let tx = self
            .db
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        touch(&tx, &self.context, &self.journal, at)?;
        crate::request::change_one(tx.execute(
            "UPDATE context_head SET state=?1 WHERE singleton=1",
            [encoded],
        )?)?;
        extra(&tx)?;
        self.journal.append(
            &tx,
            at,
            Event::ContextV1 {
                change: Box::new(change),
            },
        )?;
        tx.commit()?;
        self.contexts = Some(next);
        Ok(())
    }

    pub(crate) fn context_execution(
        &mut self,
        id: &str,
        outcome: Execution,
        at: Timestamp,
    ) -> Result<(), StorageError> {
        self.commit_context(
            Transition::Execution {
                id: id.parse().map_err(|_| StorageError::State)?,
                outcome,
            },
            at,
        )
    }

    pub(crate) fn recover_contexts(&mut self, at: Timestamp) -> Result<usize, StorageError> {
        let remaining: Vec<_> = self
            .context_authority()?
            .requests
            .iter()
            .filter(|(_, record)| matches!(record.phase, Phase::Reserved { .. } | Phase::Attempted))
            .map(|(id, _)| id.to_string())
            .collect();
        for id in &remaining {
            self.context_execution(id, Execution::RecoveredUnknown, at)?;
        }
        Ok(remaining.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Database};
    use std::sync::{Arc, Barrier, Mutex};
    use writwell_evidence::management::Snapshot;

    fn fixture() -> (tempfile::TempDir, Authority) {
        let root = tempfile::tempdir().unwrap();
        let contract = Arc::new(
            compile(include_bytes!(
                "../../../contracts/examples/local-read.yaml"
            ))
            .unwrap(),
        );
        let profile = Snapshot {
            policy: contract.digest().to_string().parse().unwrap(),
            servers: [("files".parse().unwrap(), Bytes([8; 32]))].into(),
            constraints: Bytes([9; 32]),
        };
        let context = Context {
            contract,
            session: "owner-legacy-row".parse().unwrap(),
            configuration: [2; 32],
            approval_seconds: 30,
            max_records: 64,
        };
        let owner = Authority::initialize_owner(
            Database::initialize(&root.path().join("state").join("owner.sqlite")).unwrap(),
            context,
            Timestamp(1),
            Capture::EvidenceOnly,
            None,
            Some(&profile),
            Some(4),
        )
        .unwrap();
        (root, owner)
    }

    fn role(id: &str, role: writwell_evidence::contexts::Role) -> Change {
        Change::SetPrincipal {
            id: id.parse().unwrap(),
            role,
            sessions: Default::default(),
        }
    }

    #[test]
    fn receipt_failure_rolls_back_principal_creation_and_scoped_login_key() {
        use writwell_evidence::contexts::Role;
        let (_root, mut owner) = fixture();
        let fail = "CREATE TEMP TRIGGER fail_context_receipt BEFORE INSERT ON evidence_receipts
                    BEGIN SELECT RAISE(ABORT, 'synthetic persistence failure'); END;";
        owner.db.conn.execute_batch(fail).unwrap();
        let before = owner.context_authority().unwrap().clone();
        let head = read_head(&owner.db.conn).unwrap();
        assert!(
            owner
                .context_manage(
                    0,
                    Actor::Owner,
                    role("reviewer", Role::Auditor),
                    Timestamp(2)
                )
                .is_err()
        );
        assert_eq!(owner.context_authority().unwrap(), &before);
        assert_eq!(load(&owner.db.conn).unwrap(), Some(before));
        assert_eq!(read_head(&owner.db.conn).unwrap(), head);
        owner
            .db
            .conn
            .execute_batch("DROP TRIGGER fail_context_receipt")
            .unwrap();
        owner
            .context_manage(
                0,
                Actor::Owner,
                role("reviewer", Role::Auditor),
                Timestamp(2),
            )
            .unwrap();
        owner.db.conn.execute_batch(fail).unwrap();
        let before = owner.context_authority().unwrap().clone();
        let head = read_head(&owner.db.conn).unwrap();
        let login = Bytes([33; 32]);
        assert!(
            owner
                .context_login(
                    1,
                    login,
                    "reviewer".parse().unwrap(),
                    Timestamp(42),
                    [34; 32],
                    Timestamp(2)
                )
                .is_err()
        );
        assert_eq!(owner.context_authority().unwrap(), &before);
        assert_eq!(load(&owner.db.conn).unwrap(), Some(before));
        assert_eq!(read_head(&owner.db.conn).unwrap(), head);
        let rows: u32 = owner
            .db
            .conn
            .query_row("SELECT count(*) FROM context_login_keys", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn competing_owner_transitions_commit_one_revision() {
        use writwell_evidence::contexts::Role;
        let (_root, owner) = fixture();
        let owner = Mutex::new(owner);
        let ready = Barrier::new(2);
        std::thread::scope(|scope| {
            let mutation = |id| {
                ready.wait();
                owner.lock().unwrap().context_manage(
                    0,
                    Actor::Owner,
                    role(id, Role::Auditor),
                    Timestamp(2),
                )
            };
            let first = scope.spawn(move || mutation("first"));
            let second = scope.spawn(move || mutation("second"));
            let results = [first.join().unwrap(), second.join().unwrap()];
            assert_eq!(results.iter().filter(|outcome| outcome.is_ok()).count(), 1);
        });
        let authority = owner.into_inner().unwrap();
        let state = authority.context_authority().unwrap();
        assert_eq!(state.revision, 1);
        assert_eq!(state.principals.len(), 1);
        assert_eq!(load(&authority.db.conn).unwrap().as_ref(), Some(state));
        assert_eq!(authority.evidence_bundle().unwrap().receipts.len(), 4);
    }
}

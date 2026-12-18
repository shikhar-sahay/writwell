use crate::{
    App, Error, MAX_ARTIFACT_BYTES, PREFIX,
    auth::{self, Principal, Secret, header_value},
    jobs::{Input, compile_contract},
    lock, output, wall_seconds,
};
use axum::{
    body::to_bytes,
    extract::{Query, Request},
    http::{HeaderValue, Method, StatusCode, Uri, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::stream;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use writwell_core::{RequestId, SessionId, WorkflowId};
use writwell_evidence::{Bundle, Bytes, Head, Receipt, TrustedKey};
use writwell_runtime::{Entries, OperatorCommand, ReceiptQuery, ReviewAction, WorkflowAction};

use writwell_runtime::contexts::Change as ContextChange;
use writwell_runtime::registry::{Change, Digest, ServerStatus, Snapshot};

const SMALL_BODY: usize = 128 * 1024;
const LIVE_EXPORT_MAX: u64 = 512;

pub(crate) async fn handle(app: &App, request: Request) -> Result<Response, Error> {
    let path = request.uri().path().to_owned();
    let Some(route) = path
        .strip_prefix(PREFIX)
        .filter(|tail| tail.starts_with('/'))
    else {
        if path.starts_with("/api/") {
            return Err(Error::Unsupported);
        }
        if request.method() != Method::GET {
            return Err(Error::NotFound);
        }
        return app.0.assets.respond(&path);
    };
    if matches!(
        header_value(request.headers(), "sec-fetch-site"),
        Some("cross-site" | "same-site")
    ) {
        return Err(Error::Forbidden);
    }
    if request.method() == Method::POST && route == "/auth/bootstrap" {
        return bootstrap(app, request).await;
    }
    let principal = app.authenticate(request.headers())?;
    if app.0.scoped_credential.is_some() && !matches!(route, "/auth/logout") {
        app.live(OperatorCommand::ContextView)
            .await
            .map_err(|_| Error::Unauthorized)?;
        if !matches!(route, "/auth" | "/contexts") {
            return Err(Error::Forbidden);
        }
    }
    if request.method() == Method::POST {
        principal.check_csrf(request.headers())?;
        return mutate(app, principal, route, request).await;
    }
    read(app, principal, route, request.uri()).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bootstrap {
    code: Secret,
}

async fn bootstrap(app: &App, request: Request) -> Result<Response, Error> {
    let input: Bootstrap = body(request, 1024).await?;
    if app.0.scoped_credential.is_some() {
        app.live(OperatorCommand::ContextView)
            .await
            .map_err(|_| Error::Unauthorized)?;
    }
    let (cookie, principal) = lock(&app.0.auth)?.login(input.code, Instant::now())?;
    cookie_response(
        output(browser_operator(app, principal)),
        auth::set_cookie(cookie),
    )
}

fn browser_operator(app: &App, principal: Principal) -> Value {
    let mut value = json!(principal);
    value["scoped"] = json!(app.0.scoped_credential.is_some());
    value
}

fn cookie_response(mut response: Response, cookie: String) -> Result<Response, Error> {
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| Error::Unavailable)?,
    );
    Ok(response)
}

async fn body<T: DeserializeOwned>(request: Request, limit: usize) -> Result<T, Error> {
    if header_value(request.headers(), "content-type").and_then(|header| header.split(';').next())
        != Some("application/json")
    {
        return Err(Error::Invalid);
    }
    let bytes = tokio::time::timeout(Duration::from_secs(5), to_bytes(request.into_body(), limit))
        .await
        .map_err(|_| Error::Invalid)?
        .map_err(|_| Error::TooLarge)?;
    let value = writwell_core::strict_json(&bytes, 32_768).map_err(|_| Error::Invalid)?;
    serde_json::from_value(value).map_err(|_| Error::Invalid)
}

fn query<T: DeserializeOwned>(uri: &Uri) -> Result<T, Error> {
    if uri.query().is_some_and(|query| query.len() > 512) {
        return Err(Error::TooLarge);
    }
    Query::<T>::try_from_uri(uri)
        .map(|query| query.0)
        .map_err(|_| Error::Invalid)
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    #[serde(default)]
    offset: u32,
    status: Option<String>,
}

fn request_id(text: &str) -> Result<RequestId, Error> {
    text.parse().map_err(|_| Error::Invalid)
}

async fn read(app: &App, principal: Principal, route: &str, uri: &Uri) -> Result<Response, Error> {
    let parts: Vec<_> = route[1..].split('/').take(5).collect();
    let value = match parts.as_slice() {
        ["auth"] => return Ok(output(browser_operator(app, principal))),
        ["contexts"] => app.live(OperatorCommand::ContextView).await?,
        ["runtime"] => return Ok(output(runtime(app).await)),
        ["settings"] => json!({
            "version":env!("CARGO_PKG_VERSION"),"protocol":"2026-07-28","operator_expires_at":principal.expires_at,
            "origin":app.0.origin,"transport":"loopback_http","runtime":runtime(app).await,
            "analysis":{"queue_capacity":6,"parallel":2,"max_import_bytes":MAX_ARTIFACT_BYTES,"retained_seconds":600}
        }),
        ["management"] => app.live(OperatorCommand::ManagementState).await?,
        ["management", "policies", digest] => {
            app.live(OperatorCommand::ManagementPolicy {
                digest: digest.parse().map_err(|_| Error::Invalid)?,
            })
            .await?
        }
        ["workflow"] => {
            let value = app.live(OperatorCommand::WorkstationStatus).await?;
            json!({"session":value["session"],"evidence":value["evidence"],"first_confidential_reservation":value["first_confidential_reservation"]})
        }
        ["sessions"] => {
            let value = app.live(OperatorCommand::WorkstationStatus).await?;
            json!({"entries":[value["session"].clone()],"next_offset":null,"scope":"configured_database"})
        }
        ["sessions", id] => {
            let id: SessionId = id.parse().map_err(|_| Error::Invalid)?;
            let value = app.live(OperatorCommand::WorkstationStatus).await?;
            if value["session"]["session"] != json!(id) {
                return Err(Error::NotFound);
            }
            value
        }
        ["contracts", "active"] => {
            let state = app.live(OperatorCommand::WorkstationStatus).await?;
            let contract = app.0.config.contract();
            let digest = contract.digest().to_string();
            if state["session"]["contract"] != digest {
                return Err(Error::Conflict);
            }
            let compiled: Value = serde_json::from_slice(contract.canonical_json())
                .map_err(|_| Error::Unavailable)?;
            json!({"digest":digest,"compiled":compiled,"source":app.0.config.contract_source(),"session":state["session"]["session"],"default_verdict":"deny"})
        }
        ["requests", id] => {
            app.live(OperatorCommand::Show {
                entries: Entries::Requests,
                id: request_id(id)?,
            })
            .await?
        }
        ["approvals", id] => {
            app.live(OperatorCommand::Show {
                entries: Entries::Approvals,
                id: request_id(id)?,
            })
            .await?
        }
        [name @ ("approvals" | "requests")] => {
            let page: Page = query(uri)?;
            if page.offset > 50_000
                || page.status.as_deref().is_some_and(|status| {
                    !matches!(
                        status,
                        "pending" | "approved" | "consumed" | "denied" | "revoked" | "expired"
                    )
                })
            {
                return Err(Error::Invalid);
            }
            let entries = if *name == "approvals" {
                Entries::Approvals
            } else {
                Entries::Requests
            };
            app.live(OperatorCommand::WorkstationList {
                entries,
                offset: page.offset,
                status: page.status,
            })
            .await?
        }
        ["evidence", "receipts"] => {
            let query: ReceiptQuery = query(uri)?;
            if query.after > 16_384
                || query
                    .through
                    .is_some_and(|end| end > 16_384 || end <= query.after)
                || matches!((query.from, query.until),(Some(start),Some(end)) if start > end)
                || query.from.is_some_and(|at| at > i64::MAX as u64)
                || query.until.is_some_and(|at| at > i64::MAX as u64)
            {
                return Err(Error::Invalid);
            }
            app.live(OperatorCommand::WorkstationReceipts { query })
                .await?
        }
        ["evidence", "receipts", sequence] => {
            let sequence: u32 = sequence
                .parse()
                .ok()
                .filter(|seq| (1..=16_384).contains(seq))
                .ok_or(Error::Invalid)?;
            let result = app
                .live(OperatorCommand::WorkstationReceipts {
                    query: ReceiptQuery {
                        after: sequence - 1,
                        through: Some(sequence),
                        ..ReceiptQuery::default()
                    },
                })
                .await?;
            result["receipts"].get(0).cloned().ok_or(Error::NotFound)?
        }
        ["evidence", "key"] => {
            return download(
                "writwell-public-key.json",
                app.live(OperatorCommand::WorkstationKey).await?,
            );
        }
        ["evidence", "checkpoint"] => {
            return download(
                "writwell-checkpoint.json",
                app.live(OperatorCommand::WorkstationCheckpoint).await?,
            );
        }
        ["evidence", "bundle"] => {
            return download("writwell-evidence.json", export_bundle(app).await?);
        }
        ["verification", "example"] => serde_json::from_str(include_str!(
            "../../../verification/examples/sensitive-transfer.json"
        ))
        .map_err(|_| Error::Unavailable)?,
        ["jobs", id] => app
            .0
            .jobs
            .get(principal.id, id.parse().map_err(|_| Error::Invalid)?)?,
        ["events"] => return events(app.clone(), principal),
        _ => return Err(Error::NotFound),
    };
    Ok(output(value))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manage {
    revision: u64,
    change: Change,
    confirmation: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedRevision {
    revision: u64,
    digest: Digest,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyDraft {
    revision: u64,
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyComparison {
    before: Digest,
    after: Digest,
}

fn management_confirmation(change: &Change) -> Result<Option<String>, Error> {
    let confirmation = match change {
        Change::Activate {
            digest,
            rollback: false,
        } => format!("ACTIVATE {digest}"),
        Change::Activate {
            digest,
            rollback: true,
        } => format!("ROLLBACK {digest}"),
        Change::Bind { digest } => format!("BIND {digest}"),
        Change::RetirePolicy { digest } => format!("RETIRE {digest}"),
        Change::SetServer { server, status } => {
            let action = match status {
                ServerStatus::Enabled => "ENABLE",
                ServerStatus::Disabled => "DISABLE",
                ServerStatus::Retired => "RETIRE",
            };
            format!("{action} {server}")
        }
        Change::CreateSnapshot { .. } | Change::ValidatePolicy { .. } => return Ok(None),
        _ => return Err(Error::Forbidden),
    };
    Ok(Some(confirmation))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    digest: Bytes<32>,
    action: ReviewAction,
    revision: i64,
    confirmation: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Terminate {
    revision: i64,
    confirmation: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkflowTransition {
    action: WorkflowAction,
    revision: i64,
    confirmation: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractInput {
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompareInput {
    original: String,
    alternative: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContextMutation {
    revision: u64,
    change: ContextChange,
    confirmation: String,
}

fn context_confirmation(change: &ContextChange) -> Result<String, Error> {
    Ok(match change {
        ContextChange::SetSession { id, .. } => format!("SESSION {id}"),
        ContextChange::SetWorkflow { id, .. } | ContextChange::CreateWorkflow { id, .. } => {
            format!("WORKFLOW {id}")
        }
        ContextChange::SetPrincipal { id, .. } | ContextChange::RevokePrincipal { id } => {
            format!("PRINCIPAL {id}")
        }
        ContextChange::RevokeLogin { id } => format!("LOGIN {id}"),
        ContextChange::Review { id, approve, .. } => {
            format!("{} {id}", if *approve { "APPROVE" } else { "REVOKE" })
        }
        ContextChange::CreateSession { .. } | ContextChange::OpenLogin { .. } => {
            return Err(Error::Forbidden);
        }
    })
}

async fn mutate(
    app: &App,
    principal: Principal,
    route: &str,
    request: Request,
) -> Result<Response, Error> {
    let parts: Vec<_> = route[1..].split('/').take(5).collect();
    let result = match parts.as_slice() {
        ["contexts"] => {
            let input: ContextMutation = body(request, 16_384).await?;
            if input.confirmation != context_confirmation(&input.change)? {
                return Err(Error::Forbidden);
            }
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::ContextChange {
                revision: input.revision,
                change: Box::new(input.change),
            })
            .await?
        }
        ["auth", "logout"] => {
            lock(&app.0.auth)?.logout(principal);
            app.0.jobs.invalidate(principal.id)?;
            return cookie_response(StatusCode::NO_CONTENT.into_response(), auth::clear_cookie());
        }
        ["approvals", id, "review"] => {
            let id = request_id(id)?;
            let review: Review = body(request, 1024).await?;
            let verb = match review.action {
                ReviewAction::Approve => "APPROVE",
                ReviewAction::Deny => "DENY",
                ReviewAction::Revoke => "REVOKE",
            };
            if review.revision < 0 || review.confirmation != format!("{verb} {id}") {
                return Err(Error::Forbidden);
            }
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::WorkstationReview {
                id,
                digest: review.digest.to_string(),
                action: review.action,
                revision: review.revision,
            })
            .await?
        }
        ["management", "change"] => {
            let input: Manage = body(request, 12_000).await?;
            let expected = management_confirmation(&input.change)?;
            if expected.is_some() && input.confirmation != expected {
                return Err(Error::Forbidden);
            }
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::ManagementMutation {
                revision: input.revision,
                change: Box::new(input.change),
                source: None,
            })
            .await?
        }
        ["management", "policy"] => {
            let input: PolicyDraft = body(request, 20_000).await?;
            let contract = compile_contract(&input.source).map_err(|_| Error::Invalid)?;
            let record = writwell_runtime::policy_record(&contract).map_err(|_| Error::Invalid)?;
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::ManagementMutation {
                revision: input.revision,
                change: Box::new(Change::AddPolicy { record }),
                source: Some(input.source),
            })
            .await?
        }
        ["management", "validate-server"] => {
            let input: NamedRevision = body(request, 1024).await?;
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::ManagementValidateObserved {
                revision: input.revision,
                digest: input.digest,
            })
            .await?
        }
        ["management", "compare"] => {
            let input: PolicyComparison = body(request, 1024).await?;
            app.live(OperatorCommand::ManagementCompare {
                before: input.before,
                after: input.after,
            })
            .await?
        }
        ["management", "preview"] => {
            let snapshot: Snapshot = body(request, 8192).await?;
            app.live(OperatorCommand::ManagementPreview { snapshot })
                .await?
        }
        ["workflow", id, "transition"] => {
            let id: WorkflowId = id.parse().map_err(|_| Error::Invalid)?;
            let input: WorkflowTransition = body(request, 1024).await?;
            if input.revision < 0
                || (input.action == WorkflowAction::Terminate
                    && input.confirmation.as_deref() != Some(format!("TERMINATE {id}").as_str()))
            {
                return Err(Error::Forbidden);
            }
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::WorkflowTransition {
                id,
                action: input.action,
                revision: input.revision,
            })
            .await?
        }
        ["sessions", id, "terminate"] => {
            let id: SessionId = id.parse().map_err(|_| Error::Invalid)?;
            let input: Terminate = body(request, 1024).await?;
            if input.revision < 0 || input.confirmation != format!("TERMINATE {id}") {
                return Err(Error::Forbidden);
            }
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            app.live(OperatorCommand::WorkstationTerminate {
                id,
                revision: input.revision,
            })
            .await?
        }
        ["contracts", "validate"] => {
            let input: ContractInput = body(request, SMALL_BODY).await?;
            contract_report(&input.source)
        }
        ["contracts", "compare"] => {
            let input: CompareInput = body(request, SMALL_BODY * 2).await?;
            json!({"method":"structural_comparison","original":contract_report(&input.original),"alternative":contract_report(&input.alternative)})
        }
        ["jobs"] => {
            let input: Input = body(request, MAX_ARTIFACT_BYTES).await?;
            if !app.session_valid(principal.id) {
                return Err(Error::Unauthorized);
            }
            return Ok((
                StatusCode::ACCEPTED,
                axum::Json(app.0.jobs.submit(principal.id, input)?),
            )
                .into_response());
        }
        ["jobs", id, "cancel"] => app
            .0
            .jobs
            .cancel(principal.id, id.parse().map_err(|_| Error::Invalid)?)?,
        _ => return Err(Error::NotFound),
    };
    Ok(output(result))
}

fn contract_report(source: &str) -> Value {
    match compile_contract(source) {
        Ok(contract) => {
            let compiled =
                serde_json::from_slice::<Value>(contract.canonical_json()).unwrap_or(Value::Null);
            json!({"valid":true,"digest":contract.digest(),"compiled":compiled})
        }
        Err(error) => json!({"valid":false,"diagnostic":error}),
    }
}

async fn runtime(app: &App) -> Value {
    let observed_at = wall_seconds().ok();
    let upstreams: Vec<_> = app.0.config.configured_upstreams().collect();
    let capabilities = json!({"analysis":true,"replay":true,"evidence":true,"approvals":true,"key_rotation":false,"hot_contract_activation":false});
    match app.live(OperatorCommand::WorkstationStatus).await {
        Ok(status) => json!({"connection":"connected","latest":status,"observed_at":observed_at,
            "configured_upstreams":upstreams,"pinned_bindings":app.0.config.binding_count(),"capabilities":capabilities,
            "protocol":"2026-07-28","version":env!("CARGO_PKG_VERSION")}),
        Err(_) => json!({"connection":"disconnected","latest":null,"observed_at":observed_at,
            "configured_upstreams":upstreams,"capabilities":capabilities,"protocol":"2026-07-28","version":env!("CARGO_PKG_VERSION")}),
    }
}

fn download(name: &'static str, value: Value) -> Result<Response, Error> {
    let mut response = output(value);
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{name}\""))
            .map_err(|_| Error::Unavailable)?,
    );
    Ok(response)
}

async fn export_bundle(app: &App) -> Result<Value, Error> {
    let status = app.live(OperatorCommand::WorkstationStatus).await?;
    let expected: Head = serde_json::from_value(status["evidence"]["head"].clone())
        .map_err(|_| Error::Unavailable)?;
    if expected.sequence == 0 || expected.sequence > LIVE_EXPORT_MAX {
        return Err(Error::TooLarge);
    }
    let key: TrustedKey = serde_json::from_value(status["evidence"]["key"].clone())
        .map_err(|_| Error::Unavailable)?;
    let mut receipts = Vec::with_capacity(expected.sequence as usize);
    let mut after = 0;
    while u64::from(after) < expected.sequence {
        let payload = app
            .live(OperatorCommand::WorkstationReceipts {
                query: ReceiptQuery {
                    after,
                    through: Some(expected.sequence as u32),
                    ..ReceiptQuery::default()
                },
            })
            .await?;
        let page: Vec<Receipt> =
            serde_json::from_value(payload["receipts"].clone()).map_err(|_| Error::Unavailable)?;
        if page.is_empty() || page.len() > 8 {
            return Err(Error::Unavailable);
        }
        for receipt in page {
            after += 1;
            if receipt.body.sequence != u64::from(after)
                || receipt.body.sequence > expected.sequence
            {
                return Err(Error::Unavailable);
            }
            receipts.push(receipt);
        }
    }
    tokio::task::spawn_blocking(move || {
        let bundle =
            Bundle::from_receipts(key.clone(), receipts).map_err(|_| Error::Unavailable)?;
        if bundle.manifest.head != expected {
            return Err(Error::Conflict);
        }
        writwell_evidence::verify(&bundle, &key, None).map_err(|_| Error::Unavailable)?;
        Ok(json!(bundle))
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

fn events(app: App, principal: Principal) -> Result<Response, Error> {
    let permit = app
        .0
        .streams
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Busy)?;
    let stream = stream::unfold(
        (app, principal, permit, true, None),
        |(app, principal, permit, first, last)| async move {
            if !first {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            if app.0.stopping.load(Ordering::Relaxed) || !app.session_valid(principal.id) {
                return None;
            }
            let status = app.live(OperatorCommand::WorkstationStatus).await.ok();
            let sequence = status
                .as_ref()
                .and_then(|value| value["evidence"]["head"]["sequence"].as_u64());
            let revision = status
                .as_ref()
                .and_then(|value| value["session"]["revision"].as_u64());
            let cursor = (sequence, revision);
            let changed = last != Some(cursor);
            let data = json!({"connection":if status.is_some() {"connected"} else {"disconnected"},"sequence":sequence,"revision":revision});
            let mut event = Event::default()
                .event(if changed { "snapshot" } else { "heartbeat" })
                .data(data.to_string());
            if let Some(sequence) = sequence {
                event = event.id(sequence.to_string());
            }
            Some((
                Ok::<_, Infallible>(event),
                (app, principal, permit, false, Some(cursor)),
            ))
        },
    );
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    fn payload(value: &str) -> Request {
        Request::builder()
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(value.to_owned()))
            .unwrap()
    }

    #[tokio::test]
    async fn body_admission_rejects_ambiguous_and_oversized_inputs() {
        let code = "5".repeat(64);
        let valid = format!(r#"{{"code":"{code}"}}"#);
        assert!(body::<Bootstrap>(payload(&valid), 1024).await.is_ok());
        assert!(matches!(
            body::<Bootstrap>(payload(&valid), valid.len() - 1).await,
            Err(Error::TooLarge)
        ));
        for invalid in [
            format!(r#"{{"code":"{code}","code":"{code}"}}"#),
            format!(r#"{{"code":"{code}","unexpected":true}}"#),
            "not JSON".into(),
        ] {
            assert!(matches!(
                body::<Bootstrap>(payload(&invalid), 1024).await,
                Err(Error::Invalid)
            ));
        }
    }

    #[test]
    fn receipt_query_accepts_exact_typed_filters_and_rejects_ambiguity() {
        let parse = |value: &str| query::<ReceiptQuery>(&value.parse::<Uri>().unwrap());
        let valid =
            parse("/api/v1/evidence/receipts?after=5&session=review-1&from=6&until=9").unwrap();
        assert_eq!(valid.after, 5);
        assert_eq!(valid.session, Some("review-1".parse().unwrap()));
        assert_eq!((valid.from, valid.until), (Some(6), Some(9)));
        for invalid in [
            "/x?after=1&after=2",
            "/x?verdict=unsupported",
            "/x?session=invalid%20session",
            "/x?unknown=true",
        ] {
            assert!(matches!(parse(invalid), Err(Error::Invalid)));
        }
        assert!(matches!(
            parse(&format!("/x?session={}", "x".repeat(513))),
            Err(Error::TooLarge)
        ));
    }
}

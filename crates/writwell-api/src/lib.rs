//! Loopback workstation orchestration. All live operations use the gateway owner.
mod assets;
mod auth;
mod jobs;
mod routes;

use assets::Assets;
use auth::{Auth, Principal, Secret, header_value};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    io::ErrorKind,
    net::{Ipv4Addr, SocketAddrV4},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpListener, sync::Semaphore};
use writwell_runtime::{OperatorCommand, config::Config, operator_call};

pub const PREFIX: &str = "/api/v1";
pub const MAX_ARTIFACT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone)]
struct App(Arc<Inner>);

struct Inner {
    origin: String,
    host: String,
    assets: Assets,
    auth: Mutex<Auth>,
    config: Config,
    scoped_credential: Option<writwell_runtime::ScopedOperatorCredential>,
    concurrent: Semaphore,
    streams: Arc<Semaphore>,
    jobs: jobs::Jobs,
    stopping: AtomicBool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Error {
    Unauthorized,
    Forbidden,
    NotFound,
    Invalid,
    TooLarge,
    Busy,
    Conflict,
    Unavailable,
    Unsupported,
}

impl Error {
    fn response(self) -> Response {
        let (status, code, message) = match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "authentication_required",
                "Sign in with a current workstation code.",
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "origin_or_csrf_rejected",
                "The request did not meet the workstation origin or confirmation policy.",
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "This record or route is unavailable.",
            ),
            Self::Invalid => (
                StatusCode::BAD_REQUEST,
                "invalid_input",
                "Check the request fields and supported limits.",
            ),
            Self::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "resource_limit",
                "The request exceeds the allowed size.",
            ),
            Self::Busy => (
                StatusCode::TOO_MANY_REQUESTS,
                "resource_busy",
                "The workstation is at capacity. Try again shortly.",
            ),
            Self::Conflict => (
                StatusCode::CONFLICT,
                "stale_or_ineligible",
                "The record changed or is no longer eligible. Refresh and review it again.",
            ),
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "runtime_unavailable",
                "The authenticated gateway or requested state is unavailable.",
            ),
            Self::Unsupported => (
                StatusCode::NOT_IMPLEMENTED,
                "unsupported",
                "This operation is outside the supported workstation scope.",
            ),
        };
        (
            status,
            Json(json!({"error":{"code":code,"message":message,"fields":{}}})),
        )
            .into_response()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>, Error> {
    mutex.lock().map_err(|_| Error::Unavailable)
}

fn wall_seconds() -> Result<u64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| Error::Unavailable)
}

async fn bind_workstation(port: u16) -> Result<TcpListener, &'static str> {
    let loopback = |port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    if port != 0 {
        return TcpListener::bind(loopback(port))
            .await
            .map_err(|_| "could not bind the requested loopback workstation port");
    }

    // The browser can reject ports that the host offers through bind(0).
    // Select from the dynamic/private range and bind directly without a reservation race.
    for _ in 0..16 {
        let mut random = [0; 2];
        getrandom::fill(&mut random).map_err(|_| "OS randomness is unavailable")?;
        let selected = 49_152 | (u16::from_ne_bytes(random) & 0x3fff);
        match TcpListener::bind(loopback(selected)).await {
            Ok(listener) => return Ok(listener),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::AddrInUse | ErrorKind::PermissionDenied
                ) => {}
            Err(_) => return Err("could not bind the loopback workstation"),
        }
    }
    Err("could not select an available loopback workstation port")
}

pub async fn serve(config: Config, assets: &Path, port: u16) -> Result<(), String> {
    serve_until(config, assets, port, async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

/// Serve the loopback workstation until its supervising process closes its lifetime signal.
pub async fn serve_until(
    config: Config,
    assets: &Path,
    port: u16,
    stopped: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<(), String> {
    serve_scoped_until(config, assets, port, None, stopped).await
}

pub async fn serve_scoped_until(
    config: Config,
    assets: &Path,
    port: u16,
    scoped_credential: Option<PathBuf>,
    stopped: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<(), String> {
    let scoped_credential = scoped_credential
        .as_deref()
        .map(writwell_runtime::ScopedOperatorCredential::load)
        .transpose()?;
    if let Some(credential) = &scoped_credential {
        credential
            .call(&config, OperatorCommand::ContextView)
            .await?;
    }
    let assets =
        Assets::load(assets).map_err(|_| "build and supply the trusted workstation assets")?;
    let listener = bind_workstation(port).await?;
    let host = listener
        .local_addr()
        .map_err(|_| "could not determine workstation endpoint")?
        .to_string();
    let origin = format!("http://{host}");
    let (auth, token) = Auth::new(Instant::now()).map_err(|_| "OS randomness is unavailable")?;
    let app = App(Arc::new(Inner {
        origin: origin.clone(),
        host,
        assets,
        auth: Mutex::new(auth),
        config,
        scoped_credential,
        concurrent: Semaphore::new(12),
        streams: Arc::new(Semaphore::new(4)),
        jobs: jobs::Jobs::new(),
        stopping: AtomicBool::new(false),
    }));
    println!("Workstation {origin}");
    println!("One-use workstation code (expires in 120 seconds) {token}");
    let shutdown = app.clone();
    axum::serve(
        listener,
        Router::new().fallback(serve_request).with_state(app),
    )
    .with_graceful_shutdown(async move {
        stopped.await;
        shutdown.0.stopping.store(true, Ordering::Relaxed);
    })
    .await
    .map_err(|_| "workstation HTTP service stopped".into())
}

async fn serve_request(State(app): State<App>, request: Request) -> Response {
    let mut response = match admit(&app, &request) {
        Err(error) => error.response(),
        Ok(()) => match app.0.concurrent.try_acquire() {
            Err(_) => Error::Busy.response(),
            Ok(_permit) => routes::handle(&app, request)
                .await
                .unwrap_or_else(Error::response),
        },
    };
    let headers = response.headers_mut();
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'",
        ),
        ("x-frame-options", "DENY"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

fn admit(app: &App, request: &Request) -> Result<(), Error> {
    validate_site(
        &app.0.host,
        &app.0.origin,
        request.method(),
        request.headers(),
    )
}

fn validate_site(
    host: &str,
    origin: &str,
    method: &Method,
    headers: &HeaderMap,
) -> Result<(), Error> {
    if header_value(headers, "host") != Some(host)
        || (headers.contains_key(header::ORIGIN) && header_value(headers, "origin") != Some(origin))
        || (method != Method::GET && header_value(headers, "origin") != Some(origin))
    {
        return Err(Error::Forbidden);
    }
    if !matches!(*method, Method::GET | Method::POST) {
        return Err(Error::Unsupported);
    }
    Ok(())
}

impl App {
    async fn live(&self, command: OperatorCommand) -> Result<Value, Error> {
        live_call(&self.0.config, self.0.scoped_credential.as_ref(), command).await
    }

    fn authenticate(&self, headers: &HeaderMap) -> Result<Principal, Error> {
        lock(&self.0.auth)?.authenticate(headers, Instant::now())
    }

    fn session_valid(&self, id: Secret) -> bool {
        lock(&self.0.auth).is_ok_and(|auth| auth.valid(id, Instant::now()))
    }
}

async fn live_call(
    config: &Config,
    credential: Option<&writwell_runtime::ScopedOperatorCredential>,
    command: OperatorCommand,
) -> Result<Value, Error> {
    let result = match credential {
        Some(credential) => credential.call(config, command).await,
        None => operator_call(config, None, command).await,
    };
    result.map_err(|error| {
        if error == "durable authorization transition is not available" {
            Error::Conflict
        } else {
            Error::Unavailable
        }
    })
}

fn output(value: impl Serialize) -> Response {
    Json(value).into_response()
}

#[cfg(test)]
mod tests {
    #[test]
    fn automatic_workstation_ports_use_the_dynamic_loopback_range() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("test runtime");
        runtime.block_on(async {
            let first = super::bind_workstation(0)
                .await
                .expect("first IPv4 listener");
            let second = super::bind_workstation(0)
                .await
                .expect("second IPv4 listener");
            let first = first.local_addr().expect("first local address");
            let second = second.local_addr().expect("second local address");
            for address in [first, second] {
                assert_eq!(address.ip(), std::net::Ipv4Addr::LOCALHOST);
                assert!(address.port() >= 49_152, "port outside the dynamic range");
            }
            assert_ne!(first, second);
        });
    }

    use super::*;

    #[test]
    fn exact_loopback_host_and_origin_are_enforced() {
        let mut headers = HeaderMap::new();
        let host = "127.0.0.1:63451";
        let origin = "http://127.0.0.1:63451";
        headers.insert(header::HOST, host.parse().unwrap());
        assert!(validate_site(host, origin, &Method::GET, &headers).is_ok());
        assert!(validate_site(host, origin, &Method::POST, &headers).is_err());
        headers.insert(header::ORIGIN, "http://127.0.0.1:62000".parse().unwrap());
        assert!(validate_site(host, origin, &Method::GET, &headers).is_err());
        headers.insert(header::ORIGIN, origin.parse().unwrap());
        assert!(validate_site(host, origin, &Method::POST, &headers).is_ok());
        headers.append(header::HOST, "unexpected.invalid".parse().unwrap());
        assert!(validate_site(host, origin, &Method::GET, &headers).is_err());
    }
}

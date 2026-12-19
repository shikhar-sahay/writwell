use crate::{
    config::Limits,
    gateway::{Gateway, GatewayError},
    operator::{RuntimeHealth, http_healthy},
};
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderMap},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::Value;
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::{net::TcpListener, sync::Mutex, task::JoinSet, time::timeout};
use writwell_mcp::{
    Incoming as McpMessage, RpcError, VERSION_KEY, context_credential, parse_client_value,
    strict_json,
};

const CONNECTIONS: usize = 16;
const HEAD_TIMEOUT: Duration = Duration::from_secs(3);
const BODY_TIMEOUT: Duration = Duration::from_secs(3);

type Reply = Response<Full<Bytes>>;

pub(crate) async fn run(
    listener: TcpListener,
    owner: Arc<Mutex<Gateway>>,
    health: RuntimeHealth,
    limits: Limits,
) -> Result<(), GatewayError> {
    let authority = Arc::<str>::from(
        listener
            .local_addr()
            .map_err(|_| GatewayError("cannot read MCP HTTP listener address".into()))?
            .to_string(),
    );
    eprintln!("writwell MCP HTTP listening on http://{authority}/mcp");
    let mut tasks = JoinSet::new();
    loop {
        tokio::select! {
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
            socket = listener.accept(), if tasks.len() < CONNECTIONS => {
                let (socket, remote) = socket.map_err(|_| GatewayError("MCP HTTP listener unavailable".into()))?;
                if !remote.ip().is_loopback() {
                    continue;
                }
                let owner = owner.clone();
                let health = health.clone();
                let authority = authority.clone();
                tasks.spawn(async move {
                    let service = service_fn(|req| async {
                        Ok::<_, Infallible>(handle(req, &authority, &owner, &health, limits).await)
                    });
                    let connection = http1::Builder::new()
                        .timer(TokioTimer::new())
                        .header_read_timeout(HEAD_TIMEOUT)
                        .max_headers(32)
                        .max_buf_size(16_384)
                        .keep_alive(false)
                        .serve_connection(TokioIo::new(socket), service);
                    let _ = timeout(HEAD_TIMEOUT + BODY_TIMEOUT + limits.request() + limits.shutdown(), connection).await;
                });
            }
        }
    }
}

async fn handle(
    req: Request<Incoming>,
    authority: &str,
    owner: &Mutex<Gateway>,
    health: &RuntimeHealth,
    limits: Limits,
) -> Reply {
    let (parts, body) = req.into_parts();
    let headers = &parts.headers;
    if one(headers, "host") != Some(authority)
        || headers.contains_key(header::ORIGIN)
        || parts.uri.authority().is_some()
        || parts.uri.query().is_some()
    {
        return empty(StatusCode::FORBIDDEN);
    }
    if parts.uri.path() == "/healthz" && parts.method == Method::GET {
        return empty(if http_healthy(health) {
            StatusCode::NO_CONTENT
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        });
    }
    if parts.uri.path() != "/mcp" {
        return empty(StatusCode::NOT_FOUND);
    }
    if parts.method != Method::POST {
        let mut reply = empty(StatusCode::METHOD_NOT_ALLOWED);
        reply
            .headers_mut()
            .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
        return reply;
    }
    let Some(credential) = one(headers, "authorization")
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .and_then(|(_, secret)| context_credential(secret))
    else {
        return unauthorized();
    };
    if headers.contains_key("mcp-session-id")
        || headers.contains_key("last-event-id")
        || headers
            .keys()
            .any(|name| name.as_str().starts_with("mcp-param-"))
    {
        return empty(StatusCode::BAD_REQUEST);
    }
    if !one(headers, "content-type").is_some_and(|media| {
        media
            .split(';')
            .next()
            .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
    }) || headers.contains_key(header::CONTENT_ENCODING)
    {
        return empty(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let media = headers.get_all(header::ACCEPT);
    let accepts = |needed: &str| {
        media
            .iter()
            .filter_map(|value| value.to_str().ok())
            .any(|value| {
                value
                    .split(',')
                    .any(|range| range.trim().eq_ignore_ascii_case(needed))
            })
    };
    if !accepts("application/json") || !accepts("text/event-stream") {
        return empty(StatusCode::NOT_ACCEPTABLE);
    }

    let collected = timeout(
        BODY_TIMEOUT,
        Limited::new(body, limits.request_bytes).collect(),
    )
    .await;
    let body = match collected {
        Ok(Ok(body)) => body.to_bytes(),
        Ok(Err(error)) if error.is::<http_body_util::LengthLimitError>() => {
            return empty(StatusCode::PAYLOAD_TOO_LARGE);
        }
        Ok(Err(_)) => return empty(StatusCode::BAD_REQUEST),
        Err(_) => return empty(StatusCode::REQUEST_TIMEOUT),
    };
    let Ok(value) = strict_json(&body) else {
        return rpc(
            StatusCode::BAD_REQUEST,
            RpcError::new(None, -32700, "Parse error").into_message(),
        );
    };
    let Ok(message) = parse_message(headers, value) else {
        return empty(StatusCode::BAD_REQUEST);
    };
    let Ok(mut gateway) = owner.try_lock() else {
        return empty(StatusCode::SERVICE_UNAVAILABLE);
    };
    if !gateway.context_active(&credential) {
        return unauthorized();
    }
    match message {
        Ok(McpMessage::Request { id, method }) => rpc(
            StatusCode::OK,
            gateway.http_request(id, method, credential).await,
        ),
        Ok(_) => empty(StatusCode::BAD_REQUEST),
        Err(error) => rpc(StatusCode::BAD_REQUEST, error.into_message()),
    }
}

fn parse_message(headers: &HeaderMap, message: Value) -> Result<Result<McpMessage, RpcError>, ()> {
    let version = one(headers, "mcp-protocol-version").ok_or(())?;
    let method = one(headers, "mcp-method").ok_or(())?;
    if message["method"] != method {
        return Err(());
    }
    let params = &message["params"];
    if params["_meta"][VERSION_KEY] != version {
        return Err(());
    }
    if method == "tools/call" {
        let name = one(headers, "mcp-name").ok_or(())?;
        if params["name"] != name {
            return Err(());
        }
    } else if headers.contains_key("mcp-name") {
        return Err(());
    }
    if params["_meta"]
        .get(writwell_mcp::CONTEXT_CREDENTIAL)
        .is_some()
    {
        return Err(());
    }
    Ok(parse_client_value(message))
}

fn one<'a>(headers: &'a HeaderMap, name: &'static str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn empty(status: StatusCode) -> Reply {
    let mut reply = Response::new(Full::new(Bytes::new()));
    *reply.status_mut() = status;
    reply
}

fn unauthorized() -> Reply {
    let mut reply = empty(StatusCode::UNAUTHORIZED);
    reply.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        header::HeaderValue::from_static("Bearer"),
    );
    reply
}

fn rpc(status: StatusCode, message: Value) -> Reply {
    let Ok(body) = serde_json::to_vec(&message) else {
        return empty(StatusCode::INTERNAL_SERVER_ERROR);
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Full::new(Bytes::from(body)))
        .expect("static response headers")
}

#[cfg(test)]
mod tests {
    use super::*;
    use writwell_mcp::{Object, VERSION, upstream_request};

    #[test]
    fn http_metadata_matches_an_independently_authenticated_request() {
        let value = upstream_request(
            1,
            "tools/call",
            Object::from_iter([("name".into(), Value::String("fixture_read".into()))]),
        );
        let mut headers = HeaderMap::new();
        headers.insert("mcp-protocol-version", VERSION.parse().unwrap());
        headers.insert("mcp-method", "tools/call".parse().unwrap());
        headers.insert("mcp-name", "fixture_read".parse().unwrap());
        assert!(matches!(
            parse_message(&headers, value.clone()),
            Ok(Ok(McpMessage::Request { .. }))
        ));
        headers.append("mcp-name", "another_tool".parse().unwrap());
        assert!(parse_message(&headers, value.clone()).is_err());
        headers.remove("mcp-name");
        headers.insert("mcp-name", "wrong_name".parse().unwrap());
        assert!(parse_message(&headers, value).is_err());
    }
}

use crate::strict_json;
use serde_json::{Map, Value, json};

pub const VERSION: &str = "2026-07-28";
pub const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
pub const CLIENT_INFO: &str = "io.modelcontextprotocol/clientInfo";
pub const CLIENT_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
pub const CONTEXT_CREDENTIAL: &str = "io.writwell/contextCredential";
const SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

pub type Object = Map<String, Value>;

#[derive(Debug, PartialEq)]
pub enum Incoming {
    Request { id: Value, method: Method },
    Cancel { id: Value },
    IgnoreNotification,
}

#[derive(Debug, PartialEq)]
pub enum Method {
    Discover,
    List,
    Call {
        name: String,
        arguments: Object,
    },
    ScopedCall {
        name: String,
        arguments: Object,
        credential: ContextCredential,
    },
}

#[derive(PartialEq)]
pub struct ContextCredential(pub [u8; 32]);

impl std::fmt::Debug for ContextCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("[context credential]")
    }
}

pub fn context_credential(text: &str) -> Option<ContextCredential> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return None;
    }
    let mut secret = [0; 32];
    for (index, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(ContextCredential(secret))
}

#[derive(Debug)]
pub struct RpcError {
    pub id: Option<Value>,
    pub code: i32,
    pub message: &'static str,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(id: Option<Value>, code: i32, message: &'static str) -> Self {
        Self {
            id,
            code,
            message,
            data: None,
        }
    }

    pub fn into_message(self) -> Value {
        let mut error = json!({"code": self.code, "message": self.message});
        if let Some(data) = self.data {
            error["data"] = data;
        }
        json!({"jsonrpc": "2.0", "id": self.id, "error": error})
    }
}

fn valid_id(id: &Value) -> bool {
    match id {
        Value::String(text) => text.len() <= 128,
        Value::Number(number) => number.is_i64() || number.is_u64(),
        _ => false,
    }
}

pub fn tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

pub fn parse_client(frame: &[u8]) -> Result<Incoming, RpcError> {
    let value = strict_json(frame).map_err(|_| RpcError::new(None, -32700, "Parse error"))?;
    parse_client_value(value)
}

pub fn parse_client_value(value: Value) -> Result<Incoming, RpcError> {
    let mut envelope = match value {
        Value::Object(object) => object,
        _ => return Err(RpcError::new(None, -32600, "Invalid Request")),
    };
    let id = envelope.remove("id");
    if envelope.remove("jsonrpc") != Some(json!("2.0"))
        || id.as_ref().is_some_and(|id| !valid_id(id))
    {
        return Err(RpcError::new(None, -32600, "Invalid Request"));
    }

    let method = envelope.remove("method");
    let params = envelope.remove("params");
    let Some(Value::String(method)) = method else {
        return Err(RpcError::new(None, -32600, "Invalid Request"));
    };
    if !envelope.is_empty() || method.is_empty() {
        return Err(RpcError::new(id, -32600, "Invalid Request"));
    }
    let Some(id) = id else {
        if method == "notifications/cancelled"
            && let Some(Value::Object(mut params)) = params
            && let Some(id) = params.remove("requestId").filter(valid_id)
            && params.get("reason").is_none_or(Value::is_string)
        {
            return Ok(Incoming::Cancel { id });
        }
        return Ok(Incoming::IgnoreNotification);
    };
    if !matches!(
        method.as_str(),
        "server/discover" | "tools/list" | "tools/call"
    ) {
        return Err(RpcError::new(Some(id), -32601, "Method not found"));
    }
    let bad_params = || RpcError::new(Some(id.clone()), -32602, "Invalid params");
    let Some(Value::Object(mut params)) = params else {
        return Err(bad_params());
    };
    let Some(Value::Object(meta)) = params.remove("_meta") else {
        return Err(bad_params());
    };
    let Some(version) = meta.get(VERSION_KEY).and_then(Value::as_str) else {
        return Err(bad_params());
    };
    if version != VERSION {
        let mut error = RpcError::new(Some(id), -32022, "Unsupported protocol version");
        error.data = Some(json!({"supported": [VERSION], "requested": version}));
        return Err(error);
    }
    if !meta
        .get(CLIENT_CAPABILITIES)
        .and_then(Value::as_object)
        .is_some_and(|capabilities| capabilities.values().all(Value::is_object))
        || meta.get(CLIENT_INFO).is_some_and(|info| {
            !["name", "version"]
                .iter()
                .all(|key| info.get(key).is_some_and(Value::is_string))
        })
        || meta
            .get("progressToken")
            .is_some_and(|token| !token.is_string() && !token.is_number())
        || meta
            .get("io.modelcontextprotocol/logLevel")
            .is_some_and(|level| {
                !matches!(
                    level.as_str(),
                    Some(
                        "debug"
                            | "info"
                            | "notice"
                            | "warning"
                            | "error"
                            | "critical"
                            | "alert"
                            | "emergency"
                    )
                )
            })
    {
        return Err(bad_params());
    }

    if method != "tools/call" && meta.contains_key(CONTEXT_CREDENTIAL) {
        return Err(bad_params());
    }
    let method = match method.as_str() {
        "server/discover" if params.is_empty() => Method::Discover,
        "tools/list" if params.is_empty() => Method::List,
        "tools/call" => {
            let Some(Value::String(name)) = params
                .remove("name")
                .filter(|name| name.as_str().is_some_and(tool_name))
            else {
                return Err(bad_params());
            };
            let arguments = match params.remove("arguments") {
                None => Object::new(),
                Some(Value::Object(arguments)) => arguments,
                _ => return Err(bad_params()),
            };
            // This includes MRTR, caller-selected authority and unknown extensions.
            if !params.is_empty() {
                return Err(bad_params());
            }
            if let Some(value) = meta.get(CONTEXT_CREDENTIAL) {
                Method::ScopedCall {
                    name,
                    arguments,
                    credential: value
                        .as_str()
                        .and_then(context_credential)
                        .ok_or_else(bad_params)?,
                }
            } else {
                Method::Call { name, arguments }
            }
        }
        _ => return Err(bad_params()),
    };
    Ok(Incoming::Request { id, method })
}

pub fn server_result(id: Value, mut result: Object) -> Value {
    result.insert("resultType".to_owned(), json!("complete"));
    result.insert("_meta".to_owned(), json!({(SERVER_INFO): identity()}));
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub fn discovery() -> Object {
    Object::from_iter([
        ("supportedVersions".to_owned(), json!([VERSION])),
        ("capabilities".to_owned(), json!({"tools": {}})),
        ("ttlMs".to_owned(), json!(0)),
        ("cacheScope".to_owned(), json!("private")),
    ])
}

pub fn upstream_request(id: u64, method: &str, mut params: Object) -> Value {
    params.insert(
        "_meta".to_owned(),
        json!({
            (VERSION_KEY): VERSION,
            (CLIENT_INFO): identity(),
            (CLIENT_CAPABILITIES): {}
        }),
    );
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn identity() -> Value {
    json!({"name": "Writwell", "version": env!("CARGO_PKG_VERSION")})
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseError {
    Invalid,
    Remote,
    InputRequired,
}

pub fn parse_upstream(frame: &[u8], expected_id: u64) -> Result<Object, ResponseError> {
    let value = strict_json(frame).map_err(|_| ResponseError::Invalid)?;
    let Value::Object(mut envelope) = value else {
        return Err(ResponseError::Invalid);
    };
    if envelope.remove("jsonrpc") != Some(json!("2.0"))
        || envelope.remove("id").and_then(|value| value.as_u64()) != Some(expected_id)
        || envelope.len() != 1
    {
        return Err(ResponseError::Invalid);
    }
    if let Some(Value::Object(error)) = envelope.remove("error")
        && error.get("code").and_then(Value::as_i64).is_some()
        && error.get("message").is_some_and(Value::is_string)
    {
        return Err(ResponseError::Remote);
    }
    let Some(Value::Object(result)) = envelope.remove("result") else {
        return Err(ResponseError::Invalid);
    };
    match result.get("resultType").and_then(Value::as_str) {
        Some("complete") => Ok(result),
        Some("input_required") => Err(ResponseError::InputRequired),
        _ => Err(ResponseError::Invalid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(value: &Value) -> Result<Incoming, RpcError> {
        parse_client(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn accepts_modern_requests_without_prior_discovery() {
        for method in ["server/discover", "tools/list", "tools/call"] {
            let mut packet = upstream_request(1, method, Object::new());
            packet["params"]["_meta"]
                .as_object_mut()
                .unwrap()
                .remove(CLIENT_INFO);
            if method == "tools/call" {
                packet["params"]["name"] = json!("write_note");
            }
            assert!(matches!(parse(&packet), Ok(Incoming::Request { .. })));
        }
    }

    #[test]
    fn rejects_legacy_ping_version_and_illegal_metadata() {
        for method in ["initialize", "ping", "subscriptions/listen"] {
            assert_eq!(
                parse(&upstream_request(1, method, Object::new()))
                    .unwrap_err()
                    .code,
                -32601
            );
        }
        let mut packet = upstream_request(1, "tools/list", Object::new());
        packet["params"]["_meta"][VERSION_KEY] = json!("2025-11-25");
        assert_eq!(parse(&packet).unwrap_err().code, -32022);
        packet["params"] = json!({});
        assert_eq!(parse(&packet).unwrap_err().code, -32602);
    }

    #[test]
    fn rejects_overrides_continuations_and_invalid_envelopes() {
        for key in [
            "requestState",
            "inputResponses",
            "server",
            "session",
            "action",
            "classification",
        ] {
            let mut packet = upstream_request(1, "tools/call", Object::new());
            packet["params"]["name"] = json!("write_note");
            packet["params"][key] = json!("override");
            assert_eq!(parse(&packet).unwrap_err().code, -32602);
        }
        for (key, value) in [
            ("id", Value::Null),
            ("id", json!(1.2)),
            ("jsonrpc", json!("1.0")),
        ] {
            let mut packet = upstream_request(1, "tools/list", Object::new());
            packet[key] = value;
            assert_eq!(parse(&packet).unwrap_err().code, -32600);
        }
        assert_eq!(parse(&json!([])).unwrap_err().code, -32600);
    }

    #[test]
    fn requires_exact_upstream_correlation_and_a_single_result() {
        assert_eq!(
            parse_upstream(
                br#"{"jsonrpc":"2.0","id":1,"result":{"resultType":"complete"}}"#,
                2
            ),
            Err(ResponseError::Invalid)
        );
        assert_eq!(
            parse_upstream(
                br#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"input_required"}}"#,
                2
            ),
            Err(ResponseError::InputRequired)
        );
        assert_eq!(
            parse_upstream(br#"{"jsonrpc":"2.0","id":2,"result":{},"error":{}}"#, 2),
            Err(ResponseError::Invalid)
        );
    }
}

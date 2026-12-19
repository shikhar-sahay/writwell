use crate::{config::Limits, upstream::UpstreamError};
use reqwest::{
    Client, Url,
    header::{self, HeaderValue},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::{IpAddr, SocketAddr};
use writwell_core::ServerId;
use writwell_mcp::{CLIENT_CAPABILITIES, VERSION, strict_json};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Transport {
    StreamableHttp,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CredentialReference {
    environment: String,
    revision: u32,
}

pub(crate) const SECRET_PREFIX: &str = "WRITWELL_UPSTREAM_";

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HttpConfig {
    pub(crate) id: ServerId,
    transport: Transport,
    endpoint: String,
    address: IpAddr,
    #[serde(default)]
    allow_loopback_cleartext: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tls_ca_pem: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    credential: Option<CredentialReference>,
}

impl HttpConfig {
    pub(crate) fn compatible_maintenance(&self, next: &Self, forward: bool) -> bool {
        self.id == next.id
            && !self.allow_loopback_cleartext
            && !next.allow_loopback_cleartext
            && self.endpoint == next.endpoint
            && self.address == next.address
            && self.tls_ca_pem.is_some() == next.tls_ca_pem.is_some()
            && match (&self.credential, &next.credential) {
                (None, None) => true,
                (Some(before), Some(after)) => {
                    before == after || !forward || after.revision > before.revision
                }
                _ => false,
            }
    }

    pub(crate) fn check_maintenance_sources(&self) -> Result<(), UpstreamError> {
        self.endpoint()?;
        self.authorization()?;
        Ok(())
    }

    pub(crate) fn evidence(
        &self,
    ) -> Result<writwell_evidence::management::RemoteTransport, String> {
        use writwell_evidence::{
            canonical, hash,
            management::{EndpointTrust, HttpProtocol, RemoteTransport},
        };
        let endpoint =
            canonical(&(&self.endpoint, self.address)).map_err(|error| error.to_string())?;
        Ok(RemoteTransport::StreamableHttp {
            protocol: HttpProtocol::Modern,
            endpoint: hash("writwell.http-endpoint.v1", &endpoint),
            trust: if self.allow_loopback_cleartext {
                EndpointTrust::LoopbackFixture
            } else if self.tls_ca_pem.is_some() {
                EndpointTrust::ConfiguredCaTls
            } else {
                EndpointTrust::PlatformTls
            },
            credential_configured: self.credential.is_some(),
        })
    }

    pub(crate) fn endpoint(&self) -> Result<Url, UpstreamError> {
        let invalid = UpstreamError::Endpoint;
        let url = Url::parse(&self.endpoint).map_err(|_| invalid)?;
        if (!matches!(url.scheme(), "http" | "https"))
            || self.endpoint.len() > 1024
            || url.as_str() != self.endpoint
            || url.host().is_none()
            || url.port_or_known_default().is_none_or(|port| port == 0)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.query().is_some()
            || self.address.is_unspecified()
            || self.address.is_multicast()
        {
            return Err(invalid);
        }

        let literal = url
            .host_str()
            .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok());
        if literal.is_some_and(|ip| ip != self.address)
            || (url.scheme() == "http"
                && (!self.allow_loopback_cleartext
                    || !self.address.is_loopback()
                    || literal.is_none()
                    || self.tls_ca_pem.is_some()
                    || self.credential.is_some()))
            || (url.scheme() == "https" && self.allow_loopback_cleartext)
        {
            return Err(invalid);
        }
        if let Some(cert) = &self.tls_ca_pem
            && (cert.len() > 8192 || reqwest::Certificate::from_pem(cert.as_bytes()).is_err())
        {
            return Err(invalid);
        }
        if let Some(credential) = &self.credential
            && (credential.revision == 0
                || !credential.environment.starts_with(SECRET_PREFIX)
                || !(SECRET_PREFIX.len() + 1..=80).contains(&credential.environment.len())
                || !credential
                    .environment
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'))
        {
            return Err(UpstreamError::Credential);
        }
        Ok(url)
    }

    fn authorization(&self) -> Result<Option<HeaderValue>, UpstreamError> {
        let Some(reference) = &self.credential else {
            return Ok(None);
        };
        let invalid = UpstreamError::Credential;
        let token = std::env::var(&reference.environment).map_err(|_| invalid)?;
        if !(16..=2048).contains(&token.len())
            || !token
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-._~+/=".contains(&byte))
        {
            return Err(invalid);
        }
        let mut value = HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| invalid)?;
        value.set_sensitive(true);
        Ok(Some(value))
    }
}

pub(crate) struct HttpPeer {
    client: Option<Client>,
    endpoint: Url,
    authorization: Option<HeaderValue>,
}

impl HttpPeer {
    pub(crate) fn start(config: &HttpConfig, limits: Limits) -> Result<Self, UpstreamError> {
        let endpoint = config.endpoint()?;
        let mut builder = Client::builder()
            .http1_only()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .pool_max_idle_per_host(0)
            .connect_timeout(limits.request())
            .timeout(limits.request());
        if let Some(host) = endpoint.domain() {
            let port = endpoint
                .port_or_known_default()
                .ok_or(UpstreamError::Endpoint)?;
            builder = builder.resolve(host, SocketAddr::new(config.address, port));
        }
        if let Some(cert) = &config.tls_ca_pem {
            let cert = reqwest::Certificate::from_pem(cert.as_bytes())
                .map_err(|_| UpstreamError::TlsTrust)?;
            builder = builder.tls_certs_only([cert]);
        }
        Ok(Self {
            client: Some(builder.build().map_err(|_| UpstreamError::Startup)?),
            endpoint,
            authorization: config.authorization()?,
        })
    }

    pub(crate) async fn exchange(
        &mut self,
        message: &Value,
        id: u64,
        limits: Limits,
    ) -> Result<Vec<u8>, UpstreamError> {
        let client = self.client.as_ref().ok_or(UpstreamError::Exited)?;
        let body = serde_json::to_vec(message).map_err(|_| UpstreamError::Protocol)?;
        if body.len() > limits.request_bytes {
            return Err(UpstreamError::Protocol);
        }
        let method = message["method"].as_str().ok_or(UpstreamError::Protocol)?;
        debug_assert!(message["params"]["_meta"][CLIENT_CAPABILITIES].is_object());
        let mut request = client
            .post(self.endpoint.clone())
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", VERSION)
            .header("mcp-method", method)
            .body(body);
        if method == "tools/call" {
            let name = message["params"]["name"]
                .as_str()
                .ok_or(UpstreamError::Protocol)?;
            request = request.header("mcp-name", name);
        }
        if let Some(credential) = &self.authorization {
            request = request.header(header::AUTHORIZATION, credential.clone());
        }
        let mut response = request.send().await.map_err(transport_error)?;
        if matches!(
            response.status(),
            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
        ) {
            return Err(UpstreamError::Credential);
        }
        if response.status() != reqwest::StatusCode::OK
            || response
                .content_length()
                .is_some_and(|size| size > limits.response_bytes as u64)
            || response.headers().contains_key(header::CONTENT_ENCODING)
        {
            return Err(UpstreamError::Protocol);
        }
        let mut media = response.headers().get_all(header::CONTENT_TYPE).iter();
        let kind = media
            .next()
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .map(str::trim)
            .ok_or(UpstreamError::Protocol)?;
        let is_sse = kind.eq_ignore_ascii_case("text/event-stream");
        if media.next().is_some() || (!is_sse && !kind.eq_ignore_ascii_case("application/json")) {
            return Err(UpstreamError::Protocol);
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
            if chunk.len() > limits.response_bytes.saturating_sub(body.len()) {
                return Err(UpstreamError::Protocol);
            }
            body.extend_from_slice(&chunk);
        }
        if is_sse {
            sse_response(&body, id)
        } else {
            Ok(body)
        }
    }

    pub(crate) fn shutdown(&mut self) {
        self.client.take();
        self.authorization.take();
    }
}

fn transport_error(error: reqwest::Error) -> UpstreamError {
    if error.is_timeout() {
        UpstreamError::Timeout
    } else {
        let mut source = std::error::Error::source(&error);
        while let Some(error) = source {
            if matches!(
                error.downcast_ref::<rustls::Error>(),
                Some(rustls::Error::InvalidCertificate(_) | rustls::Error::NoCertificatesPresented)
            ) {
                return UpstreamError::TlsTrust;
            }
            // I/O errors can wrap the TLS error without returning it from source().
            source = error
                .downcast_ref::<std::io::Error>()
                .and_then(std::io::Error::get_ref)
                .map(|inner| inner as &dyn std::error::Error)
                .or_else(|| error.source());
        }
        UpstreamError::Transport
    }
}

fn sse_response(body: &[u8], id: u64) -> Result<Vec<u8>, UpstreamError> {
    let invalid = UpstreamError::Protocol;
    let stream = std::str::from_utf8(body).map_err(|_| invalid)?;
    let stream = stream.strip_prefix('\u{feff}').unwrap_or(stream);
    let stream = stream.replace("\r\n", "\n").replace('\r', "\n");
    let mut final_response = None;
    let mut count = 0;
    let mut data = String::new();
    let mut event_type = None;
    for line in stream.split_terminator('\n') {
        if line.is_empty() {
            if !data.is_empty() {
                count += 1;
                if count > 64
                    || final_response.is_some()
                    || event_type.is_some_and(|kind| kind != "message")
                {
                    return Err(invalid);
                }
                let frame = strict_json(data.as_bytes()).map_err(|_| invalid)?;
                if frame.get("id").and_then(Value::as_u64) == Some(id) {
                    final_response = Some(data.as_bytes().to_vec());
                } else if frame["jsonrpc"] != "2.0"
                    || frame.get("id").is_some()
                    || frame.get("result").is_some()
                    || frame.get("error").is_some()
                    || !matches!(
                        frame["method"].as_str(),
                        Some("notifications/progress" | "notifications/message")
                    )
                {
                    return Err(invalid);
                }
                data.clear();
            }
            event_type = None;
        } else if !line.starts_with(':') {
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match key {
                "data" => {
                    data.push_str(value);
                    data.push('\n');
                }
                "event" => event_type = Some(value),
                _ => {}
            }
        }
    }
    if !data.is_empty() {
        return Err(invalid);
    }
    final_response.ok_or(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn endpoint(url: &str, address: &str, cleartext: bool) -> Result<Url, UpstreamError> {
        let config: HttpConfig = serde_json::from_value(json!({
            "id":"fixture",
            "transport":"streamable_http",
            "endpoint":url,
            "address":address,
            "allow_loopback_cleartext":cleartext
        }))
        .unwrap();
        config.endpoint()
    }

    #[test]
    fn admission_requires_a_canonical_endpoint_and_explicit_address() {
        assert!(endpoint("http://127.0.0.1:8040/mcp", "127.0.0.1", true).is_ok());
        assert!(endpoint("https://fixture.example/mcp", "192.0.2.1", false).is_ok());
        for (url, address, cleartext) in [
            ("http://localhost:8040/mcp", "127.0.0.1", true),
            ("http://192.0.2.1/mcp", "192.0.2.1", true),
            ("http://127.0.0.1/mcp", "127.0.0.1", false),
            ("https://192.0.2.1/mcp", "192.0.2.2", false),
            ("https://fixture.example/mcp?key=value", "192.0.2.1", false),
            ("https://fixture.example/mcp#fragment", "192.0.2.1", false),
            ("https://account@fixture.example/mcp", "192.0.2.1", false),
            ("https://fixture.example/a/../mcp", "192.0.2.1", false),
            ("https://fixture.example/mcp", "0.0.0.0", false),
        ] {
            assert_eq!(
                endpoint(url, address, cleartext),
                Err(UpstreamError::Endpoint)
            );
        }
    }

    #[test]
    fn request_scoped_sse_accepts_one_correlated_result() {
        let notice = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\r\n\r\n";
        let reply = "event: message\r\ndata: {\"jsonrpc\":\"2.0\",\r\ndata: \"id\":9,\"result\":{\"resultType\":\"complete\"}}\r\n\r\n";
        let data = format!(": keepalive\r\n\r\n{notice}{reply}");
        let bytes = sse_response(data.as_bytes(), 9).unwrap();
        assert!(writwell_mcp::parse_upstream(&bytes, 9).is_ok());
        assert!(sse_response(data.as_bytes(), 10).is_err());
        assert!(sse_response(format!("{reply}{reply}").as_bytes(), 9).is_err());
        assert!(sse_response(reply.trim_end_matches(['\r', '\n']).as_bytes(), 9).is_err());
    }
}

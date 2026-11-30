//! Native HTTPS transport for the existing Copilot server. No pairing or
//! provider credentials are stored here. The owner supplies a server endpoint
//! and an MCP access token; the backend retains Gemini/calendar credentials.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use serde_json::Value;
use url::Url;
use crate::copilot_rpc::{Request, RpcError, decode};

pub struct CopilotClient {
    endpoint: Url,
    token: String,
    agent: ureq::Agent,
    next_id: AtomicU64,
}

fn endpoint(input: &str) -> Result<Url, RpcError> {
    let mut url = Url::parse(input.trim()).map_err(|_| RpcError::InvalidInput)?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || (loopback && url.scheme() == "http"))
        || url.host_str().is_none() || !url.username().is_empty()
        || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return Err(RpcError::InvalidInput);
    }
    match url.path() {
        "/" | "" => url.set_path("/mcp"),
        "/mcp" | "/mcp/" => url.set_path("/mcp"),
        _ => return Err(RpcError::InvalidInput),
    }
    Ok(url)
}

impl CopilotClient {
    pub fn new(server: &str, token: String) -> Result<Self, RpcError> {
        if token.len() < 32 || token.len() > 4096 ||
            !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(RpcError::InvalidInput);
        }
        let endpoint = endpoint(server)?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .max_redirects(0)
            .proxy(None)
            .build().into();
        Ok(Self { endpoint, token, agent, next_id: AtomicU64::new(1) })
    }

    /// Blocking I/O. Call only from the GUI's background executor.
    /// No redirect, retry loop, body logging or URL credential propagation.
    pub fn execute(&self, request: Request<'_>) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let body = request.envelope(id)?.to_string();
        let mut response = self.agent.post(self.endpoint.as_str())
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .send(body.as_bytes()).map_err(|_| RpcError::Transport)?;
        if !response.status().is_success() {
            return Err(RpcError::Transport);
        }
        // Native v12 responds with application/json, not an SSE event stream.
        // Fail closed on any other response rather than parsing HTML or a proxy.
        let mime = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("");
        if !mime.split(';').next().is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json")) {
            return Err(RpcError::InvalidResponse);
        }
        let body = response.body_mut().with_config().limit(2 * 1024 * 1024)
            .read_to_string().map_err(|_| RpcError::Transport)?;
        let json = serde_json::from_str(&body).map_err(|_| RpcError::InvalidResponse)?;
        decode(id, &json)
    }
}


/// Direct personal-provider mode. Only a fixed Google endpoint may receive
/// the session's user-supplied key. No credentials enter logs or the URL.
pub fn gemini_generate(key: &str, model: &str, payload: &Value) -> Result<String, &'static str> {
    use crate::copilot_gemini::{endpoint, valid_key, decode};
    if !valid_key(key) { return Err("Invalid Gemini key."); }
    let endpoint = endpoint(model).ok_or("Invalid Gemini model.")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .proxy(None)
        .build().into();
    let mut response = agent.post(endpoint.as_str())
        .header("x-goog-api-key", key)
        .header("Content-Type", "application/json")
        .send(payload.to_string().as_bytes())
        .map_err(|_| "Gemini request failed. Check key, model and quota.")?;
    if !response.status().is_success() {
        return Err("Gemini request failed. Check key, model and quota.");
    }
    let body = response.body_mut().with_config().limit(512 * 1024)
        .read_to_string().map_err(|_| "Gemini response unavailable.")?;
    let value = serde_json::from_str(&body).map_err(|_| "Invalid Gemini response.")?;
    decode(&value)
}


pub fn service_request(endpoint: &str, token: &str, payload: &Value) -> Result<Value, &'static str> {
    use crate::copilot_services as api;
    if !api::valid_token(token)||api::endpoint(endpoint).as_deref()!=Ok(endpoint){return Err("Invalid service configuration.")}
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).max_redirects(0).proxy(None).build().into();
    let mut response=agent.post(endpoint).header("Authorization",format!("Bearer {token}")).header("Content-Type","application/json")
        .send(payload.to_string().as_bytes()).map_err(|_|"Service unavailable. No automatic retry.")?;
    if !response.status().is_success(){return Err("Service rejected request. No automatic retry.")}
    let body=response.body_mut().with_config().limit(512*1024).read_to_string().map_err(|_|"Service response unavailable.")?;
    api::decode(serde_json::from_str(&body).map_err(|_|"Malformed service response.")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn remote_https_only() {
        assert!(endpoint("http://example.com").is_err());
        assert_eq!(endpoint("https://example.com").unwrap().as_str(),"https://example.com/mcp");
    }
    #[test] fn loopback_development() { assert!(endpoint("http://127.0.0.1:8092").is_ok()); }
    #[test] fn no_secrets_in_urls() {
        for s in ["https://user:pass@example.com","https://example.com?token=secret","https://example.com/#secret","https://example.com/other"] { assert!(endpoint(s).is_err()); }
    }
    #[test] fn no_header_injection() { assert!(CopilotClient::new("https://example.com","x".repeat(32)+"\r\n").is_err()); }
}

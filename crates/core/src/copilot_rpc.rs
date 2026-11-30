//! Explicit desktop RPC contract for the Copilot v12 backend.
//! No generic arbitrary tool execution from the assistant composer.
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcError { InvalidInput, InvalidResponse, RemoteRejected, Transport }

#[derive(Debug, Clone)]
pub enum Request<'a> {
    Runtime, Connection, Voice, AppleCalendar, GoogleCalendar,
    Chats { page: u32 },
    Messages { chat: &'a str, page: u32 },
    Activity, Approvals,
    Policy { chat: &'a str },
    Draft { chat: &'a str, instruction: &'a str },
    CallStatus { id: &'a str },
    CallResult { id: &'a str },
}
fn checked(s: &str, max: usize) -> Result<&str, RpcError> {
    if s.trim().is_empty() || s.len() > max || s.chars().any(|c| c == '\0') {
        return Err(RpcError::InvalidInput);
    }
    Ok(s)
}
fn chat(s: &str) -> Result<&str, RpcError> {
    let s = checked(s, 128)?;
    if s.split_once('@').is_none() || s.chars().any(char::is_whitespace) {
        return Err(RpcError::InvalidInput);
    }
    Ok(s)
}
impl Request<'_> {
    pub fn envelope(&self, id: u64) -> Result<Value, RpcError> {
        let (name, args) = match *self {
            Self::Runtime => ("copilot_runtime", json!({})),
            Self::Connection => ("connection_status", json!({})),
            Self::Voice => ("voice_settings", json!({})),
            Self::AppleCalendar => ("icloud_calendar_status", json!({})),
            Self::GoogleCalendar => ("google_calendar_status", json!({})),
            Self::Chats { page } => ("extended_list_chats", json!({"page":page,"limit":50})),
            Self::Messages { chat: jid, page } => ("extended_list_messages", json!({"chat_jid":chat(jid)?,"page":page,"limit":50})),
            Self::Activity => ("copilot_activity", json!({"limit":100})),
            Self::Approvals => ("list_pending_actions", json!({"limit":50,"offset":0})),
            Self::Policy { chat: jid } => ("conversation_settings", json!({"chat_jid":chat(jid)?})),
            Self::Draft { chat: jid, instruction } => ("gemini_draft_reply", json!({"recipient":chat(jid)?,"instruction":checked(instruction,2000)?})),
            Self::CallStatus { id } => ("call_status", json!({"call_id":checked(id,128)?})),
            Self::CallResult { id } => ("call_result", json!({"call_id":checked(id,128)?})),
        };
        Ok(json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}}))
    }
}
/// Reject mismatched replies, server errors and unsupported operations rather than
/// presenting them as success. v12 wraps its JSON result in MCP text content.
pub fn decode(id: u64, response: &Value) -> Result<Value, RpcError> {
    if response["jsonrpc"] != "2.0" || response["id"].as_u64() != Some(id) {
        return Err(RpcError::InvalidResponse);
    }
    if response.get("error").is_some() || response["result"]["isError"] == true {
        return Err(RpcError::RemoteRejected);
    }
    let result = &response["result"];
    if let Some(value) = result.get("structuredContent") {
        if value.get("error").is_some() { return Err(RpcError::RemoteRejected); }
        return Ok(value.clone());
    }
    let parts = result["content"].as_array().ok_or(RpcError::InvalidResponse)?;
    if parts.len() != 1 || parts[0]["type"] != "text" { return Err(RpcError::InvalidResponse); }
    let payload: Value = serde_json::from_str(parts[0]["text"].as_str().ok_or(RpcError::InvalidResponse)?)
        .map_err(|_| RpcError::InvalidResponse)?;
    if payload.get("error").is_some() { return Err(RpcError::RemoteRejected); }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exact_chat() {
        let r = Request::Messages { chat:"123@s.whatsapp.net",page:1 }.envelope(1).unwrap();
        assert_eq!(r["params"]["arguments"]["chat_jid"],"123@s.whatsapp.net");
        assert_eq!(r["params"]["arguments"]["limit"],50);
    }
    #[test] fn draft_never_sends() {
        let r = Request::Draft {chat:"123@s.whatsapp.net",instruction:"send a message"}.envelope(1).unwrap();
        assert_eq!(r["params"]["name"],"gemini_draft_reply");
    }
    #[test] fn bad_chat_rejected() { assert!(Request::Policy{chat:"name"}.envelope(1).is_err()); }
    #[test] fn empty_instruction_rejected() { assert!(Request::Draft{chat:"1@s.whatsapp.net",instruction:" "}.envelope(1).is_err()); }
    #[test] fn wrapped_success() {
        assert_eq!(decode(7,&json!({"jsonrpc":"2.0","id":7,"result":{"isError":false,"content":[{"type":"text","text":"{\"connected\":true}"}]}})).unwrap(),json!({"connected":true}));
    }
    #[test] fn remote_error() {
        assert_eq!(decode(7,&json!({"jsonrpc":"2.0","id":7,"result":{"isError":true,"content":[]}})),Err(RpcError::RemoteRejected));
    }
    #[test] fn wrong_id() {
        assert_eq!(decode(7,&json!({"jsonrpc":"2.0","id":8,"result":{"structuredContent":{}}})),Err(RpcError::InvalidResponse));
    }
    #[test] fn malformed_result() {
        assert_eq!(decode(7,&json!({"jsonrpc":"2.0","id":7,"result":{"content":[{"type":"text","text":"not JSON"}]}})),Err(RpcError::InvalidResponse));
    }
    #[test] fn nested_failure() {
        assert_eq!(decode(7,&json!({"jsonrpc":"2.0","id":7,"result":{"content":[{"type":"text","text":"{\"error\":\"unsupported\"}"}]}})),Err(RpcError::RemoteRejected));
    }
}

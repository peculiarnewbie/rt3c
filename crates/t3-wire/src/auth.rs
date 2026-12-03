//! WebSocket URL construction and auth ticket exchange.
//!
//! Upstream references at `UPSTREAM`:
//! - `apps/server/src/ws.ts` (`GET /ws`, `orchestrationProtocol`, `frameParts`, `wsTicket`)
//! - `apps/server/src/auth/http.ts` (`POST /api/auth/websocket-ticket/rpc` and `/api/auth/websocket-ticket`)
//! - `packages/contracts/src/environment.ts` (`ORCHESTRATION_PROTOCOL_VERSION`)

use serde::Deserialize;

use crate::error::SessionError;
use crate::framing::SOCKET_FRAME_PARTS_QUERY_PARAM;
use crate::transport;

/// Query parameter checked by upstream `apps/server/src/ws.ts` (`hasCompatibleOrchestrationProtocol`).
pub const ORCHESTRATION_PROTOCOL_QUERY_PARAM: &str = "orchestrationProtocol";

/// Current upstream orchestration protocol version (`packages/contracts/src/environment.ts`).
pub const ORCHESTRATION_PROTOCOL_VERSION: &str = "2";

/// Query parameter advertising client capabilities (`packages/contracts/src/environment.ts`).
pub const CLIENT_CAPABILITIES_QUERY_PARAM: &str = "clientCapabilities";

/// Default client capabilities advertised on `/ws`.
pub const DEFAULT_CLIENT_CAPABILITIES: &str = "settingsSecretReferences,httpUsageLimitSources";

/// Query parameter carrying a short-lived WebSocket upgrade ticket.
pub const WS_TICKET_QUERY_PARAM: &str = "wsTicket";

/// How a session authenticates with a T3 Code server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auth {
    /// Bearer session token (e.g. from `t3 auth session issue --token-only`), exchanged for a
    /// short-lived `wsTicket` via `POST /api/auth/websocket-ticket/rpc`.
    Bearer(String),
    /// Pre-minted short-lived `wsTicket` passed directly in the `/ws` query string.
    Ticket(String),
    /// No bearer token or ticket (relies on browser cookies or an unauthenticated server).
    None,
}

/// Response from `POST /api/auth/websocket-ticket/rpc` (or `/api/auth/websocket-ticket`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsTicket {
    pub ticket: String,
    pub expires_at: String,
}

/// Normalizes a server base URL into an HTTP(S) base URL with no trailing slash.
pub fn normalize_http_base_url(base_url: &str) -> Result<String, SessionError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(trimmed.to_owned());
    }
    if let Some(rest) = trimmed.strip_prefix("ws://") {
        return Ok(format!("http://{rest}"));
    }
    if let Some(rest) = trimmed.strip_prefix("wss://") {
        return Ok(format!("https://{rest}"));
    }
    Err(SessionError::InvalidUrl(format!(
        "expected http://, https://, ws://, or wss:// URL, got {base_url:?}"
    )))
}

/// Builds the `/ws` WebSocket URL with orchestration protocol, capabilities, optional
/// `frameParts=1`, and optional `wsTicket`.
pub fn build_ws_url(
    base_url: &str,
    ticket: Option<&str>,
    frame_parts: bool,
) -> Result<String, SessionError> {
    let http = normalize_http_base_url(base_url)?;
    let ws_base = if let Some(rest) = http.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = http.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        unreachable!("normalize_http_base_url only returns http:// or https://")
    };

    let ws_path = if ws_base.ends_with("/ws") {
        ws_base
    } else {
        format!("{ws_base}/ws")
    };

    let mut params = vec![
        (
            ORCHESTRATION_PROTOCOL_QUERY_PARAM,
            ORCHESTRATION_PROTOCOL_VERSION.to_owned(),
        ),
        (
            CLIENT_CAPABILITIES_QUERY_PARAM,
            DEFAULT_CLIENT_CAPABILITIES.to_owned(),
        ),
    ];
    if frame_parts {
        params.push((SOCKET_FRAME_PARTS_QUERY_PARAM, "1".to_owned()));
    }
    if let Some(ticket) = ticket {
        params.push((WS_TICKET_QUERY_PARAM, ticket.to_owned()));
    }

    let query = params
        .into_iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(&v)))
        .collect::<Vec<_>>()
        .join("&");

    Ok(format!("{ws_path}?{query}"))
}

/// Exchanges a bearer session token for a short-lived RPC WebSocket ticket.
///
/// Tries `POST /api/auth/websocket-ticket/rpc` first and falls back to
/// `POST /api/auth/websocket-ticket` on HTTP 404 (matching upstream client-runtime).
pub async fn mint_ws_ticket(base_url: &str, bearer_token: &str) -> Result<WsTicket, SessionError> {
    let http = normalize_http_base_url(base_url)?;
    let rpc_url = format!("{http}/api/auth/websocket-ticket/rpc");
    let resp = transport::http_post_ticket(&rpc_url, bearer_token).await?;
    let resp = if resp.status == 404 {
        let legacy_url = format!("{http}/api/auth/websocket-ticket");
        transport::http_post_ticket(&legacy_url, bearer_token).await?
    } else {
        resp
    };

    if !(200..300).contains(&resp.status) {
        return Err(SessionError::Auth {
            status: resp.status,
            detail: resp.body,
        });
    }

    serde_json::from_str::<WsTicket>(&resp.body)
        .map_err(|err| SessionError::Decode(format!("invalid websocket-ticket response: {err}")))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_http_and_ws_schemes() {
        assert_eq!(
            normalize_http_base_url("http://127.0.0.1:3773/").unwrap(),
            "http://127.0.0.1:3773"
        );
        assert_eq!(
            normalize_http_base_url("wss://example.com:8443/").unwrap(),
            "https://example.com:8443"
        );
        assert!(normalize_http_base_url("ftp://example.com").is_err());
    }

    #[test]
    fn builds_ws_url_with_protocol_frame_parts_and_ticket() {
        let url = build_ws_url("http://127.0.0.1:47913", Some("tok+1/2="), true).unwrap();
        assert_eq!(
            url,
            "ws://127.0.0.1:47913/ws?orchestrationProtocol=2&clientCapabilities=settingsSecretReferences%2ChttpUsageLimitSources&frameParts=1&wsTicket=tok%2B1%2F2%3D"
        );
    }

    #[test]
    fn builds_wss_url_without_optional_params() {
        let url = build_ws_url("https://host.example", None, false).unwrap();
        assert_eq!(
            url,
            "wss://host.example/ws?orchestrationProtocol=2&clientCapabilities=settingsSecretReferences%2ChttpUsageLimitSources"
        );
    }
}

//! WebSocket URL construction, OAuth `/oauth/token` exchange, and Bearer/DPoP ticket minting.
//!
//! Upstream references at `UPSTREAM`:
//! - `apps/server/src/ws.ts` (`GET /ws`, `orchestrationProtocol`, `frameParts`, `wsTicket`)
//! - `apps/server/src/auth/http.ts` (`POST /oauth/token`, `/api/auth/websocket-ticket/rpc`)
//! - `packages/client-runtime/src/authorization/remote.ts` (`exchangeRemoteDpopAccessToken`,
//!   `bootstrapRemoteBearerSession`, `issueRemoteWebSocketTicket`, `issueRemoteDpopWebSocketTicket`)
//! - `packages/contracts/src/auth.ts` (`AuthTokenExchangeRequest`, `AuthAccessTokenResult`)
//! - `packages/contracts/src/environment.ts` (`ORCHESTRATION_PROTOCOL_VERSION`)

use serde::Deserialize;

use crate::dpop::DpopKeyPair;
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

/// Query parameter carrying a DPoP proof for a DPoP-bound WebSocket upgrade ticket.
pub const DPOP_QUERY_PARAM: &str = "dpop";

/// OAuth 2.0 Token Exchange grant type (`packages/contracts/src/auth.ts`).
pub const OAUTH_TOKEN_EXCHANGE_GRANT_TYPE: &str =
    "urn:ietf:params:oauth:grant-type:token-exchange";

/// OAuth access token type (`packages/contracts/src/auth.ts`).
pub const OAUTH_ACCESS_TOKEN_TYPE: &str = "urn:ietf:params:oauth:token-type:access_token";

/// Environment bootstrap / pairing token type (`packages/contracts/src/auth.ts`).
pub const OAUTH_BOOTSTRAP_TOKEN_TYPE: &str =
    "urn:t3:params:oauth:token-type:environment-bootstrap";

/// How a session authenticates with a T3 Code server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auth {
    /// Bearer session token (e.g. from `t3 auth session issue --token-only`), exchanged for a
    /// short-lived `wsTicket` via `POST /api/auth/websocket-ticket/rpc`.
    Bearer(String),
    /// DPoP-bound access token obtained from `POST /oauth/token`, paired with its P-256 keypair.
    /// Mints a DPoP-bound `wsTicket` and signs the `GET /ws` upgrade proof automatically.
    DpopAccessToken {
        access_token: String,
        key: DpopKeyPair,
    },
    /// Pairing / bootstrap credential exchanged via `POST /oauth/token` (DPoP-bound when `dpop`
    /// is `Some`, Bearer otherwise), then used to mint a `wsTicket` and connect.
    Bootstrap {
        credential: String,
        dpop: Option<DpopKeyPair>,
    },
    /// Pre-minted short-lived `wsTicket` passed directly in the `/ws` query string.
    Ticket(String),
    /// No bearer token or ticket (relies on browser cookies or an unauthenticated server).
    None,
}

/// Optional metadata sent on `POST /oauth/token` (`AuthTokenExchangeRequest`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TokenExchangeOptions {
    /// Space-delimited OAuth scopes (omitted to use server defaults).
    pub scope: Option<String>,
    pub client_label: Option<String>,
    pub client_device_type: Option<String>,
    pub client_os: Option<String>,
}

/// Response from `POST /oauth/token` (`AuthAccessTokenResult`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AccessToken {
    pub access_token: String,
    pub issued_token_type: String,
    pub token_type: String,
    pub expires_in: f64,
    pub scope: String,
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
    build_ws_url_with_dpop(base_url, ticket, None, frame_parts)
}

/// Builds the `/ws` WebSocket URL, also attaching `&dpop=<proof>` when `dpop_proof` is `Some`.
pub fn build_ws_url_with_dpop(
    base_url: &str,
    ticket: Option<&str>,
    dpop_proof: Option<&str>,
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
    if let Some(proof) = dpop_proof {
        params.push((DPOP_QUERY_PARAM, proof.to_owned()));
    }

    let query = params
        .into_iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(&v)))
        .collect::<Vec<_>>()
        .join("&");

    Ok(format!("{ws_path}?{query}"))
}

/// Exchanges a pairing or bootstrap credential at `POST /oauth/token` for an access token.
///
/// When `dpop` is `Some(key)`, sends a `DPoP` proof header and binds the issued access token to
/// `key` (`token_type == "DPoP"`). When `None`, issues a plain Bearer access token.
pub async fn exchange_bootstrap_token(
    base_url: &str,
    credential: &str,
    dpop: Option<&DpopKeyPair>,
    options: &TokenExchangeOptions,
) -> Result<AccessToken, SessionError> {
    oauth_token_exchange(
        base_url,
        credential,
        OAUTH_BOOTSTRAP_TOKEN_TYPE,
        dpop,
        options,
    )
    .await
}

/// Renews a DPoP-bound access token in place at `POST /oauth/token`.
pub async fn renew_dpop_access_token(
    base_url: &str,
    access_token: &str,
    dpop: &DpopKeyPair,
) -> Result<AccessToken, SessionError> {
    oauth_token_exchange(
        base_url,
        access_token,
        OAUTH_ACCESS_TOKEN_TYPE,
        Some(dpop),
        &TokenExchangeOptions::default(),
    )
    .await
}

async fn oauth_token_exchange(
    base_url: &str,
    subject_token: &str,
    subject_token_type: &str,
    dpop: Option<&DpopKeyPair>,
    options: &TokenExchangeOptions,
) -> Result<AccessToken, SessionError> {
    let http = normalize_http_base_url(base_url)?;
    let token_url = format!("{http}/oauth/token");
    let form = encode_token_exchange_form(subject_token, subject_token_type, options);

    let proof_owned = match dpop {
        Some(key) => Some(key.sign_proof("POST", &token_url, None)?),
        None => None,
    };
    let mut headers: Vec<(&str, &str)> = Vec::new();
    if let Some(ref proof) = proof_owned {
        headers.push(("dpop", proof.as_str()));
    }

    let resp = transport::http_post(&token_url, &headers, Some(&form)).await?;
    if !(200..300).contains(&resp.status) {
        return Err(SessionError::Auth {
            status: resp.status,
            detail: resp.body,
        });
    }

    serde_json::from_str::<AccessToken>(&resp.body)
        .map_err(|err| SessionError::Decode(format!("invalid /oauth/token response: {err}")))
}

/// Exchanges a bearer session token for a short-lived RPC WebSocket ticket.
///
/// Tries `POST /api/auth/websocket-ticket/rpc` first and falls back to
/// `POST /api/auth/websocket-ticket` on HTTP 404 (matching upstream client-runtime).
pub async fn mint_ws_ticket(base_url: &str, bearer_token: &str) -> Result<WsTicket, SessionError> {
    let http = normalize_http_base_url(base_url)?;
    let auth_header = format!("Bearer {bearer_token}");
    let headers = [("authorization", auth_header.as_str())];

    let rpc_url = format!("{http}/api/auth/websocket-ticket/rpc");
    let resp = transport::http_post(&rpc_url, &headers, None).await?;
    let resp = if resp.status == 404 {
        let legacy_url = format!("{http}/api/auth/websocket-ticket");
        transport::http_post(&legacy_url, &headers, None).await?
    } else {
        resp
    };

    decode_ticket_response(resp)
}

/// Exchanges a DPoP-bound access token for a short-lived DPoP-bound RPC WebSocket ticket.
///
/// Sends `Authorization: DPoP <access_token>` and `DPoP: <proof>` (with `ath = hash(access_token)`).
/// Falls back to `/api/auth/websocket-ticket` on HTTP 404 with a fresh DPoP proof for that path.
pub async fn mint_dpop_ws_ticket(
    base_url: &str,
    access_token: &str,
    dpop: &DpopKeyPair,
) -> Result<WsTicket, SessionError> {
    let http = normalize_http_base_url(base_url)?;
    let auth_header = format!("DPoP {access_token}");

    let rpc_url = format!("{http}/api/auth/websocket-ticket/rpc");
    let rpc_proof = dpop.sign_proof("POST", &rpc_url, Some(access_token))?;
    let resp = transport::http_post(
        &rpc_url,
        &[
            ("authorization", auth_header.as_str()),
            ("dpop", rpc_proof.as_str()),
        ],
        None,
    )
    .await?;

    let resp = if resp.status == 404 {
        let legacy_url = format!("{http}/api/auth/websocket-ticket");
        let legacy_proof = dpop.sign_proof("POST", &legacy_url, Some(access_token))?;
        transport::http_post(
            &legacy_url,
            &[
                ("authorization", auth_header.as_str()),
                ("dpop", legacy_proof.as_str()),
            ],
            None,
        )
        .await?
    } else {
        resp
    };

    decode_ticket_response(resp)
}

fn decode_ticket_response(resp: transport::HttpResponse) -> Result<WsTicket, SessionError> {
    if !(200..300).contains(&resp.status) {
        return Err(SessionError::Auth {
            status: resp.status,
            detail: resp.body,
        });
    }
    serde_json::from_str::<WsTicket>(&resp.body)
        .map_err(|err| SessionError::Decode(format!("invalid websocket-ticket response: {err}")))
}

fn encode_token_exchange_form(
    subject_token: &str,
    subject_token_type: &str,
    options: &TokenExchangeOptions,
) -> String {
    let mut pairs: Vec<(&str, &str)> = vec![
        ("grant_type", OAUTH_TOKEN_EXCHANGE_GRANT_TYPE),
        ("subject_token", subject_token),
        ("subject_token_type", subject_token_type),
        ("requested_token_type", OAUTH_ACCESS_TOKEN_TYPE),
    ];
    if let Some(ref scope) = options.scope {
        pairs.push(("scope", scope.as_str()));
    }
    if let Some(ref label) = options.client_label {
        pairs.push(("client_label", label.as_str()));
    }
    if let Some(ref device_type) = options.client_device_type {
        pairs.push(("client_device_type", device_type.as_str()));
    }
    if let Some(ref os) = options.client_os {
        pairs.push(("client_os", os.as_str()));
    }
    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={}", percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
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
    fn builds_ws_url_with_protocol_frame_parts_ticket_and_dpop() {
        let url = build_ws_url("http://127.0.0.1:47913", Some("tok+1/2="), true).unwrap();
        assert_eq!(
            url,
            "ws://127.0.0.1:47913/ws?orchestrationProtocol=2&clientCapabilities=settingsSecretReferences%2ChttpUsageLimitSources&frameParts=1&wsTicket=tok%2B1%2F2%3D"
        );

        let dpop_url =
            build_ws_url_with_dpop("https://host.example", Some("t1"), Some("p.q.r"), true)
                .unwrap();
        assert!(dpop_url.contains("wsTicket=t1&dpop=p.q.r"));
    }

    #[test]
    fn builds_wss_url_without_optional_params() {
        let url = build_ws_url("https://host.example", None, false).unwrap();
        assert_eq!(
            url,
            "wss://host.example/ws?orchestrationProtocol=2&clientCapabilities=settingsSecretReferences%2ChttpUsageLimitSources"
        );
    }

    #[test]
    fn encodes_oauth_token_exchange_form_body() {
        let form = encode_token_exchange_form(
            "pair-secret",
            OAUTH_BOOTSTRAP_TOKEN_TYPE,
            &TokenExchangeOptions {
                client_label: Some("rt3c desktop".into()),
                ..TokenExchangeOptions::default()
            },
        );
        assert!(form.contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange"));
        assert!(form.contains("subject_token=pair-secret"));
        assert!(form.contains("client_label=rt3c%20desktop"));
    }
}

//! Platform-abstracted WebSocket and HTTP ticket transport (native tokio-tungstenite + wasm32 web-sys).

use std::future::Future;
use std::time::Duration;

use futures_channel::mpsc;

use crate::error::SessionError;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(not(target_arch = "wasm32"))]
use native as imp;
#[cfg(target_arch = "wasm32")]
use wasm as imp;

/// Raw HTTP response from a ticket minting request.
pub struct HttpTicketResponse {
    pub status: u16,
    pub body: String,
}

/// Inbound events from a live WebSocket connection.
#[derive(Clone, Debug)]
pub enum WsInbound {
    Text(String),
    Closed(String),
    Error(String),
}

/// Outbound commands to a live WebSocket connection.
#[derive(Clone, Debug)]
pub enum WsOutbound {
    Text(String),
    Close,
}

/// Connected WebSocket handle shared by the platform-independent session loop.
pub struct WsConnection {
    pub outgoing: mpsc::UnboundedSender<WsOutbound>,
    pub incoming: mpsc::UnboundedReceiver<WsInbound>,
}

/// Posts `Authorization: Bearer <token>` to `url` to mint a WebSocket ticket.
pub async fn http_post_ticket(
    url: &str,
    bearer_token: &str,
) -> Result<HttpTicketResponse, SessionError> {
    imp::http_post_ticket(url, bearer_token).await
}

/// Opens a WebSocket connection with an open-handshake timeout.
pub async fn connect_ws(url: &str, open_timeout: Duration) -> Result<WsConnection, SessionError> {
    imp::connect_ws(url, open_timeout).await
}

/// Sleeps for `duration` on the current async runtime (tokio on native, `setTimeout` on wasm32).
pub async fn sleep(duration: Duration) {
    imp::sleep(duration).await
}

/// Spawns a background task for the session event loop.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_session_task<F>(fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    imp::spawn_session_task(fut);
}

/// Spawns a background task for the session event loop on wasm32 (`spawn_local`).
#[cfg(target_arch = "wasm32")]
pub fn spawn_session_task<F>(fut: F)
where
    F: Future<Output = ()> + 'static,
{
    imp::spawn_session_task(fut);
}

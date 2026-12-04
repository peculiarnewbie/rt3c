//! Effect RPC WebSocket session client (same async API on native and wasm32).
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/rpc/session.ts` (`RpcSession`, `SOCKET_OPEN_TIMEOUT`)
//! - `packages/client-runtime/src/rpc/protocol.ts` (`PING_TIMEOUT`)

use std::collections::VecDeque;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use futures_channel::{mpsc, oneshot};
use futures_util::{FutureExt, StreamExt, select_biased};
use serde_json::Value;

use crate::auth::{
    Auth, TokenExchangeOptions, build_ws_url_with_dpop, exchange_bootstrap_token,
    mint_dpop_ws_ticket, mint_ws_ticket, normalize_http_base_url,
};
use crate::envelope::{Exit, RequestId};
use crate::error::{RpcError, SessionError};
use crate::protocol::{
    PingAction, ProtocolState, StreamItem, decode_failure_cause, decode_unary_exit,
};
use crate::rpc::{Streaming, Unary};
use crate::transport::{self, WsConnection, WsInbound, WsOutbound};

/// Default interval between outgoing Effect RPC `Ping` frames when the socket is idle.
pub const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(15);

/// Upstream `PING_TIMEOUT` (`packages/client-runtime/src/rpc/protocol.ts`).
pub const DEFAULT_PING_TIMEOUT: Duration = Duration::from_secs(15);

/// Upstream `SOCKET_OPEN_TIMEOUT` (`packages/client-runtime/src/rpc/session.ts`).
pub const DEFAULT_OPEN_TIMEOUT: Duration = Duration::from_secs(15);

/// Configuration for opening an [`RpcSession`].
#[derive(Clone, Debug)]
pub struct ConnectOptions {
    /// Server base URL, e.g. `http://127.0.0.1:3773` or `https://host.example`.
    pub base_url: String,
    /// Authentication strategy (bearer token exchanged for `wsTicket`, pre-minted ticket, or none).
    pub auth: Auth,
    /// Interval between keepalive `Ping` frames when no inbound frames arrive.
    pub ping_interval: Duration,
    /// Maximum wait for any inbound frame after sending `Ping`.
    pub ping_timeout: Duration,
    /// Maximum wait for the WebSocket open handshake.
    pub open_timeout: Duration,
    /// Opt in to server-side `?frameParts=1` splitting for large frames (default `true`).
    pub frame_parts: bool,
}

impl ConnectOptions {
    /// Creates options with upstream defaults (`15s` timeouts, `frameParts=1`).
    pub fn new(base_url: impl Into<String>, auth: Auth) -> Self {
        Self {
            base_url: base_url.into(),
            auth,
            ping_interval: DEFAULT_PING_INTERVAL,
            ping_timeout: DEFAULT_PING_TIMEOUT,
            open_timeout: DEFAULT_OPEN_TIMEOUT,
            frame_parts: true,
        }
    }
}

struct SharedStats {
    inbound_frames: AtomicU64,
    awaiting_reply: AtomicBool,
    closed: AtomicBool,
}

impl SharedStats {
    fn new() -> Self {
        Self {
            inbound_frames: AtomicU64::new(0),
            awaiting_reply: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        }
    }

    fn sync_from(&self, proto: &ProtocolState) {
        self.inbound_frames
            .store(proto.inbound_frames(), Ordering::Relaxed);
        self.awaiting_reply
            .store(proto.awaiting_reply(), Ordering::Relaxed);
        self.closed.store(proto.is_closed(), Ordering::Relaxed);
    }
}

enum SessionCmd {
    Call {
        tag: &'static str,
        payload: Value,
        reply: oneshot::Sender<Result<oneshot::Receiver<Result<Exit, SessionError>>, SessionError>>,
    },
    Stream {
        tag: &'static str,
        payload: Value,
        reply: oneshot::Sender<Result<(RequestId, mpsc::UnboundedReceiver<StreamItem>), SessionError>>,
    },
    Interrupt {
        request_id: RequestId,
    },
    Close,
}

/// Live Effect RPC session over one WebSocket connection.
///
/// Cheap to clone; all clones share the same underlying socket and multiplexer.
#[derive(Clone)]
pub struct RpcSession {
    cmd_tx: mpsc::UnboundedSender<SessionCmd>,
    stats: Arc<SharedStats>,
}

impl RpcSession {
    /// Resolves auth (minting a Bearer or DPoP `wsTicket` and exchanging `/oauth/token` when
    /// needed), opens `/ws`, and starts the session loop.
    pub async fn connect(options: ConnectOptions) -> Result<Self, SessionError> {
        let (ticket, dpop_proof) = match &options.auth {
            Auth::Bearer(token) => (
                Some(mint_ws_ticket(&options.base_url, token).await?.ticket),
                None,
            ),
            Auth::DpopAccessToken { access_token, key } => {
                let ticket = mint_dpop_ws_ticket(&options.base_url, access_token, key)
                    .await?
                    .ticket;
                let ws_htu = format!("{}/ws", normalize_http_base_url(&options.base_url)?);
                let proof = key.sign_proof("GET", &ws_htu, Some(&ticket))?;
                (Some(ticket), Some(proof))
            }
            Auth::Bootstrap { credential, dpop } => {
                let exchanged = exchange_bootstrap_token(
                    &options.base_url,
                    credential,
                    dpop.as_ref(),
                    &TokenExchangeOptions::default(),
                )
                .await?;
                match dpop {
                    Some(key) => {
                        let ticket =
                            mint_dpop_ws_ticket(&options.base_url, &exchanged.access_token, key)
                                .await?
                                .ticket;
                        let ws_htu = format!("{}/ws", normalize_http_base_url(&options.base_url)?);
                        let proof = key.sign_proof("GET", &ws_htu, Some(&ticket))?;
                        (Some(ticket), Some(proof))
                    }
                    None => (
                        Some(
                            mint_ws_ticket(&options.base_url, &exchanged.access_token)
                                .await?
                                .ticket,
                        ),
                        None,
                    ),
                }
            }
            Auth::Ticket(ticket) => (Some(ticket.clone()), None),
            Auth::None => (None, None),
        };
        let ws_url = build_ws_url_with_dpop(
            &options.base_url,
            ticket.as_deref(),
            dpop_proof.as_deref(),
            options.frame_parts,
        )?;
        let ws = transport::connect_ws(&ws_url, options.open_timeout).await?;

        let (cmd_tx, cmd_rx) = mpsc::unbounded();
        let stats = Arc::new(SharedStats::new());
        let loop_stats = Arc::clone(&stats);
        let ping_interval = options.ping_interval;
        let ping_timeout = options.ping_timeout;

        transport::spawn_session_task(async move {
            run_session_loop(ws, cmd_rx, loop_stats, ping_interval, ping_timeout).await;
        });

        Ok(Self { cmd_tx, stats })
    }

    /// Calls a unary Effect RPC method and returns its typed success value.
    pub async fn call<R: Unary>(
        &self,
        payload: &R::Payload,
    ) -> Result<R::Success, RpcError<R::Error>> {
        let payload =
            serde_json::to_value(payload).map_err(|e| SessionError::Serialize(e.to_string()))?;
        let (reg_tx, reg_rx) = oneshot::channel();
        self.cmd_tx
            .unbounded_send(SessionCmd::Call {
                tag: R::TAG,
                payload,
                reply: reg_tx,
            })
            .map_err(|_| SessionError::Disconnected("session task ended".into()))?;

        let exit_rx = reg_rx
            .await
            .map_err(|_| SessionError::Disconnected("session closed before request sent".into()))??;
        let exit = exit_rx
            .await
            .map_err(|_| SessionError::Disconnected("session closed before reply".into()))??;
        decode_unary_exit::<R>(exit)
    }

    /// Opens a streaming Effect RPC subscription.
    ///
    /// Each incoming `Chunk` is acknowledged automatically with `Ack`. Dropping the returned
    /// [`RpcStream`] sends `Interrupt` if the server has not already ended the stream.
    pub async fn stream<R: Streaming>(
        &self,
        payload: &R::Payload,
    ) -> Result<RpcStream<R>, RpcError<R::Error>> {
        let payload =
            serde_json::to_value(payload).map_err(|e| SessionError::Serialize(e.to_string()))?;
        let (reg_tx, reg_rx) = oneshot::channel();
        self.cmd_tx
            .unbounded_send(SessionCmd::Stream {
                tag: R::TAG,
                payload,
                reply: reg_tx,
            })
            .map_err(|_| SessionError::Disconnected("session task ended".into()))?;

        let (request_id, rx) = reg_rx
            .await
            .map_err(|_| SessionError::Disconnected("session closed before stream started".into()))??;

        Ok(RpcStream {
            request_id,
            rx,
            buffered: VecDeque::new(),
            cmd_tx: self.cmd_tx.clone(),
            ended: false,
            _marker: PhantomData,
        })
    }

    /// Number of inbound WebSocket frames received so far (liveness indicator).
    pub fn inbound_frames(&self) -> u64 {
        self.stats.inbound_frames.load(Ordering::Relaxed)
    }

    /// Whether a request was sent after the last inbound frame arrived.
    pub fn awaiting_reply(&self) -> bool {
        self.stats.awaiting_reply.load(Ordering::Relaxed)
    }

    /// Whether the underlying WebSocket session has closed.
    pub fn is_closed(&self) -> bool {
        self.stats.closed.load(Ordering::Relaxed)
    }

    /// Closes the underlying WebSocket session and fails any pending requests.
    pub fn close(&self) {
        let _ = self.cmd_tx.unbounded_send(SessionCmd::Close);
    }
}

/// Typed receiver for a streaming Effect RPC.
pub struct RpcStream<R: Streaming> {
    request_id: RequestId,
    rx: mpsc::UnboundedReceiver<StreamItem>,
    buffered: VecDeque<Value>,
    cmd_tx: mpsc::UnboundedSender<SessionCmd>,
    ended: bool,
    _marker: PhantomData<fn() -> R>,
}

impl<R: Streaming> RpcStream<R> {
    /// Returns the next typed stream item, `Some(Err(..))` on stream failure, or `None` on clean
    /// stream completion.
    pub async fn next(&mut self) -> Option<Result<R::Success, RpcError<R::Error>>> {
        loop {
            if let Some(val) = self.buffered.pop_front() {
                return Some(
                    serde_json::from_value::<R::Success>(val)
                        .map_err(|e| RpcError::Session(SessionError::Decode(e.to_string()))),
                );
            }
            if self.ended {
                return None;
            }
            match self.rx.next().await {
                Some(StreamItem::Values(values)) => {
                    self.buffered.extend(values);
                }
                Some(StreamItem::Exit(Exit::Success { .. })) => {
                    self.ended = true;
                    return None;
                }
                Some(StreamItem::Exit(Exit::Failure { cause })) => {
                    self.ended = true;
                    return Some(Err(decode_failure_cause::<R>(cause)));
                }
                Some(StreamItem::Error(err)) => {
                    self.ended = true;
                    return Some(Err(RpcError::Session(err)));
                }
                None => {
                    self.ended = true;
                    return None;
                }
            }
        }
    }

    /// Explicitly interrupts the stream on the server.
    pub fn interrupt(&mut self) {
        if !self.ended {
            self.ended = true;
            let _ = self.cmd_tx.unbounded_send(SessionCmd::Interrupt {
                request_id: self.request_id.clone(),
            });
        }
    }
}

impl<R: Streaming> Drop for RpcStream<R> {
    fn drop(&mut self) {
        self.interrupt();
    }
}

async fn run_session_loop(
    ws: WsConnection,
    mut cmd_rx: mpsc::UnboundedReceiver<SessionCmd>,
    stats: Arc<SharedStats>,
    ping_interval: Duration,
    ping_timeout: Duration,
) {
    let WsConnection {
        outgoing,
        mut incoming,
    } = ws;
    let mut proto = ProtocolState::new();
    let mut next_timer_wait = ping_interval;

    loop {
        let timer = transport::sleep(next_timer_wait).fuse();
        futures_util::pin_mut!(timer);

        select_biased! {
            inbound = incoming.next().fuse() => {
                match inbound {
                    Some(WsInbound::Text(raw)) => {
                        let effects = proto.on_text_frame(&raw);
                        stats.sync_from(&proto);
                        for frame in effects.outgoing {
                            let _ = outgoing.unbounded_send(WsOutbound::Text(frame));
                        }
                        if let Some(fatal) = effects.fatal {
                            proto.fail_all(fatal);
                            stats.sync_from(&proto);
                            let _ = outgoing.unbounded_send(WsOutbound::Close);
                            return;
                        }
                        next_timer_wait = ping_interval;
                    }
                    Some(WsInbound::Closed(reason)) => {
                        proto.fail_all(SessionError::Disconnected(reason));
                        stats.sync_from(&proto);
                        return;
                    }
                    Some(WsInbound::Error(err)) => {
                        proto.fail_all(SessionError::Transport(err));
                        stats.sync_from(&proto);
                        let _ = outgoing.unbounded_send(WsOutbound::Close);
                        return;
                    }
                    None => {
                        proto.fail_all(SessionError::Disconnected("socket closed".into()));
                        stats.sync_from(&proto);
                        return;
                    }
                }
            }
            cmd = cmd_rx.next().fuse() => {
                match cmd {
                    Some(SessionCmd::Call { tag, payload, reply }) => {
                        match proto.register_unary(tag, payload) {
                            Ok((_, encoded, rx)) => {
                                stats.sync_from(&proto);
                                if outgoing.unbounded_send(WsOutbound::Text(encoded)).is_err() {
                                    let err = SessionError::Disconnected("socket writer closed".into());
                                    proto.fail_all(err.clone());
                                    stats.sync_from(&proto);
                                    let _ = reply.send(Err(err));
                                    return;
                                }
                                let _ = reply.send(Ok(rx));
                            }
                            Err(err) => {
                                let _ = reply.send(Err(err));
                            }
                        }
                    }
                    Some(SessionCmd::Stream { tag, payload, reply }) => {
                        match proto.register_stream(tag, payload) {
                            Ok((id, encoded, rx)) => {
                                stats.sync_from(&proto);
                                if outgoing.unbounded_send(WsOutbound::Text(encoded)).is_err() {
                                    let err = SessionError::Disconnected("socket writer closed".into());
                                    proto.fail_all(err.clone());
                                    stats.sync_from(&proto);
                                    let _ = reply.send(Err(err));
                                    return;
                                }
                                let _ = reply.send(Ok((id, rx)));
                            }
                            Err(err) => {
                                let _ = reply.send(Err(err));
                            }
                        }
                    }
                    Some(SessionCmd::Interrupt { request_id }) => {
                        if let Some(encoded) = proto.interrupt(&request_id) {
                            let _ = outgoing.unbounded_send(WsOutbound::Text(encoded));
                        }
                    }
                    Some(SessionCmd::Close) | None => {
                        proto.fail_all(SessionError::Disconnected("session closed by client".into()));
                        stats.sync_from(&proto);
                        let _ = outgoing.unbounded_send(WsOutbound::Close);
                        return;
                    }
                }
            }
            _ = timer => {
                match proto.on_ping_tick() {
                    PingAction::SendPing(frame) => {
                        if outgoing.unbounded_send(WsOutbound::Text(frame)).is_err() {
                            proto.fail_all(SessionError::Disconnected("socket writer closed".into()));
                            stats.sync_from(&proto);
                            return;
                        }
                        next_timer_wait = ping_timeout;
                    }
                    PingAction::TimedOut => {
                        proto.fail_all(SessionError::PingTimeout {
                            seconds: ping_timeout.as_secs(),
                        });
                        stats.sync_from(&proto);
                        let _ = outgoing.unbounded_send(WsOutbound::Close);
                        return;
                    }
                }
            }
        }
    }
}

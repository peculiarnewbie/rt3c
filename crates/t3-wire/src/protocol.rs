//! Platform-independent Effect RPC session protocol state machine.
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/rpc/session.ts` (`RpcSession`, `inboundFrames`, `awaitingReply`,
//!   `onPingTimeout`, teardown interrupt handling)
//! - `packages/client-runtime/src/rpc/protocol.ts` (`PING_TIMEOUT`)
//! - `packages/shared/src/socketFrameParts.ts` (`joinSocketFrameParts`)

use std::collections::HashMap;

use futures_channel::{mpsc, oneshot};
use serde_json::Value;

use crate::envelope::{Cause, Exit, FromClient, FromServer, RequestId};
use crate::error::{RpcError, SessionError};
use crate::framing::{FrameJoiner, JoinedFrame};
use crate::rpc::Rpc;

/// An item delivered on a streaming RPC's internal channel.
#[derive(Clone, Debug, PartialEq)]
pub enum StreamItem {
    Values(Vec<Value>),
    Exit(Exit),
    Error(SessionError),
}

/// Explicit liveness state machine for Effect RPC `Ping` / `Pong` keepalive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PingState {
    Idle,
    AwaitingResponse,
}

/// Action returned by [`ProtocolState::on_ping_tick`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PingAction {
    /// Send this serialized `FromClient::Ping` frame.
    SendPing(String),
    /// No inbound frame arrived before the ping timeout expired; close the session.
    TimedOut,
}

/// Outcome of handling one inbound raw WebSocket text frame.
#[derive(Clone, Debug, PartialEq)]
pub struct InboundEffects {
    /// Outgoing frames to write immediately (e.g. `Ack` for each `Chunk`).
    pub outgoing: Vec<String>,
    /// Fatal protocol error, if any, that should terminate the session.
    pub fatal: Option<SessionError>,
}

/// Pure, synchronous state of one live Effect RPC WebSocket session.
#[derive(Debug)]
pub struct ProtocolState {
    next_id: u64,
    pending_unary: HashMap<RequestId, oneshot::Sender<Result<Exit, SessionError>>>,
    pending_streams: HashMap<RequestId, mpsc::UnboundedSender<StreamItem>>,
    joiner: FrameJoiner,
    inbound_frames: u64,
    awaiting_reply: bool,
    ping_state: PingState,
    closed: bool,
}

impl Default for ProtocolState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolState {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            pending_unary: HashMap::new(),
            pending_streams: HashMap::new(),
            joiner: FrameJoiner::new(),
            inbound_frames: 0,
            awaiting_reply: false,
            ping_state: PingState::Idle,
            closed: false,
        }
    }

    pub fn inbound_frames(&self) -> u64 {
        self.inbound_frames
    }

    pub fn awaiting_reply(&self) -> bool {
        self.awaiting_reply
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    fn alloc_id(&mut self) -> RequestId {
        let id = self.next_id;
        self.next_id += 1;
        id.to_string()
    }

    /// Registers a unary RPC request and returns `(request_id, encoded_frame, reply_rx)`.
    pub fn register_unary(
        &mut self,
        tag: &str,
        payload: Value,
    ) -> Result<(RequestId, String, oneshot::Receiver<Result<Exit, SessionError>>), SessionError>
    {
        if self.closed {
            return Err(SessionError::Disconnected("session is closed".into()));
        }
        let id = self.alloc_id();
        let frame = FromClient::Request {
            id: id.clone(),
            tag: tag.to_owned(),
            payload,
            headers: Vec::new(),
        };
        let encoded =
            serde_json::to_string(&frame).map_err(|e| SessionError::Serialize(e.to_string()))?;
        let (tx, rx) = oneshot::channel();
        self.pending_unary.insert(id.clone(), tx);
        self.awaiting_reply = true;
        Ok((id, encoded, rx))
    }

    /// Registers a streaming RPC request and returns `(request_id, encoded_frame, stream_rx)`.
    pub fn register_stream(
        &mut self,
        tag: &str,
        payload: Value,
    ) -> Result<(RequestId, String, mpsc::UnboundedReceiver<StreamItem>), SessionError> {
        if self.closed {
            return Err(SessionError::Disconnected("session is closed".into()));
        }
        let id = self.alloc_id();
        let frame = FromClient::Request {
            id: id.clone(),
            tag: tag.to_owned(),
            payload,
            headers: Vec::new(),
        };
        let encoded =
            serde_json::to_string(&frame).map_err(|e| SessionError::Serialize(e.to_string()))?;
        let (tx, rx) = mpsc::unbounded();
        self.pending_streams.insert(id.clone(), tx);
        self.awaiting_reply = true;
        Ok((id, encoded, rx))
    }

    /// Interrupts a pending stream (or unary request) and returns the encoded `Interrupt` frame
    /// if the session is still open and the request was active.
    pub fn interrupt(&mut self, request_id: &str) -> Option<String> {
        let removed_stream = self.pending_streams.remove(request_id).is_some();
        let removed_unary = self.pending_unary.remove(request_id).is_some();
        if self.closed || (!removed_stream && !removed_unary) {
            return None;
        }
        serde_json::to_string(&FromClient::Interrupt {
            request_id: request_id.to_owned(),
        })
        .ok()
    }

    /// Steps the ping liveness state machine on each ping timer tick.
    pub fn on_ping_tick(&mut self) -> PingAction {
        match self.ping_state {
            PingState::Idle => {
                self.ping_state = PingState::AwaitingResponse;
                let frame = serde_json::to_string(&FromClient::Ping)
                    .expect("FromClient::Ping serialization is infallible");
                PingAction::SendPing(frame)
            }
            PingState::AwaitingResponse => PingAction::TimedOut,
        }
    }

    /// Processes one raw inbound WebSocket text message.
    pub fn on_text_frame(&mut self, raw: &str) -> InboundEffects {
        self.inbound_frames += 1;
        self.awaiting_reply = false;
        self.ping_state = PingState::Idle;

        let complete = match self.joiner.push(raw) {
            JoinedFrame::PartReceived => {
                return InboundEffects {
                    outgoing: Vec::new(),
                    fatal: None,
                };
            }
            JoinedFrame::Complete(text) => text,
        };

        let frame: FromServer = match serde_json::from_str(&complete) {
            Ok(f) => f,
            Err(err) => {
                return InboundEffects {
                    outgoing: Vec::new(),
                    fatal: Some(SessionError::Decode(format!(
                        "failed to decode server frame: {err}"
                    ))),
                };
            }
        };

        let mut outgoing = Vec::new();
        match frame {
            FromServer::Pong => {}
            FromServer::Chunk { request_id, values } => {
                if let Some(tx) = self.pending_streams.get(&request_id) {
                    if tx.unbounded_send(StreamItem::Values(values)).is_ok() {
                        if let Ok(ack) = serde_json::to_string(&FromClient::Ack { request_id }) {
                            outgoing.push(ack);
                        }
                    } else {
                        // Receiver was dropped; remove and interrupt upstream.
                        self.pending_streams.remove(&request_id);
                        if let Ok(interrupt) =
                            serde_json::to_string(&FromClient::Interrupt { request_id })
                        {
                            outgoing.push(interrupt);
                        }
                    }
                }
            }
            FromServer::Exit { request_id, exit } => {
                if let Some(tx) = self.pending_unary.remove(&request_id) {
                    let _ = tx.send(Ok(exit));
                } else if let Some(tx) = self.pending_streams.remove(&request_id) {
                    let _ = tx.unbounded_send(StreamItem::Exit(exit));
                }
            }
            FromServer::Defect { defect } => {
                return InboundEffects {
                    outgoing,
                    fatal: Some(SessionError::Protocol(format!("server defect: {defect}"))),
                };
            }
            FromServer::ClientProtocolError { error } => {
                return InboundEffects {
                    outgoing,
                    fatal: Some(SessionError::Protocol(format!(
                        "client protocol error: {error}"
                    ))),
                };
            }
        }

        InboundEffects {
            outgoing,
            fatal: None,
        }
    }

    /// Marks the session closed and fails every in-flight unary and streaming RPC.
    pub fn fail_all(&mut self, err: SessionError) {
        self.closed = true;
        self.joiner.clear();
        for (_, tx) in self.pending_unary.drain() {
            let _ = tx.send(Err(err.clone()));
        }
        for (_, tx) in self.pending_streams.drain() {
            let _ = tx.unbounded_send(StreamItem::Error(err.clone()));
        }
    }
}

/// Decodes an Effect `Exit` into a typed unary RPC result.
pub fn decode_unary_exit<R: Rpc>(exit: Exit) -> Result<R::Success, RpcError<R::Error>> {
    match exit {
        Exit::Success { value } => serde_json::from_value::<R::Success>(value)
            .map_err(|e| RpcError::Session(SessionError::Decode(e.to_string()))),
        Exit::Failure { cause } => Err(decode_failure_cause::<R>(cause)),
    }
}

/// Decodes an Effect `Cause` list into [`RpcError`].
pub fn decode_failure_cause<R: Rpc>(causes: Vec<Cause>) -> RpcError<R::Error> {
    for cause in causes {
        match cause {
            Cause::Fail { error } => {
                return match serde_json::from_value::<R::Error>(error) {
                    Ok(typed) => RpcError::Fail(typed),
                    Err(e) => RpcError::Session(SessionError::Decode(e.to_string())),
                };
            }
            Cause::Die { defect } => return RpcError::Die(defect),
            Cause::Interrupt { .. } => return RpcError::Interrupted,
        }
    }
    RpcError::Session(SessionError::Protocol("empty failure cause".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::split_socket_frame;

    #[test]
    fn unary_request_and_success_exit() {
        let mut proto = ProtocolState::new();
        let (id, encoded, mut rx) = proto
            .register_unary("server.getConfig", serde_json::json!({}))
            .unwrap();
        assert_eq!(id, "1");
        assert!(proto.awaiting_reply());
        assert!(encoded.contains(r#""_tag":"Request""#));

        let reply = r#"{"_tag":"Exit","requestId":"1","exit":{"_tag":"Success","value":{"ok":true}}}"#;
        let effects = proto.on_text_frame(reply);
        assert!(effects.fatal.is_none());
        assert!(effects.outgoing.is_empty());
        assert_eq!(proto.inbound_frames(), 1);
        assert!(!proto.awaiting_reply());

        let exit = rx.try_recv().unwrap().unwrap().unwrap();
        assert_eq!(
            exit,
            Exit::Success {
                value: serde_json::json!({"ok": true})
            }
        );
    }

    #[test]
    fn stream_chunks_auto_ack_and_then_exit() {
        let mut proto = ProtocolState::new();
        let (id, _, mut rx) = proto
            .register_stream("orchestration.subscribeShell", serde_json::json!({}))
            .unwrap();
        assert_eq!(id, "1");

        let chunk = r#"{"_tag":"Chunk","requestId":"1","values":[{"seq":1},{"seq":2}]}"#;
        let effects = proto.on_text_frame(chunk);
        assert!(effects.fatal.is_none());
        assert_eq!(
            effects.outgoing,
            vec![r#"{"_tag":"Ack","requestId":"1"}"#]
        );

        let item = rx.try_recv().unwrap();
        assert_eq!(
            item,
            StreamItem::Values(vec![serde_json::json!({"seq": 1}), serde_json::json!({"seq": 2})])
        );

        let exit = r#"{"_tag":"Exit","requestId":"1","exit":{"_tag":"Success","value":null}}"#;
        let effects = proto.on_text_frame(exit);
        assert!(effects.outgoing.is_empty());
        assert_eq!(
            rx.try_recv().unwrap(),
            StreamItem::Exit(Exit::Success { value: Value::Null })
        );
    }

    #[test]
    fn ping_liveness_resets_on_pong_and_frame_parts() {
        let mut proto = ProtocolState::new();
        assert_eq!(
            proto.on_ping_tick(),
            PingAction::SendPing(r#"{"_tag":"Ping"}"#.to_owned())
        );

        // Receiving Pong resets state so next tick sends Ping rather than timing out.
        proto.on_text_frame(r#"{"_tag":"Pong"}"#);
        assert_eq!(
            proto.on_ping_tick(),
            PingAction::SendPing(r#"{"_tag":"Ping"}"#.to_owned())
        );

        // A frame part also counts as liveness.
        let big = r#"{"_tag":"Exit","requestId":"99","exit":{"_tag":"Success","value":"0123456789abcdef0123456789abcdef"}}"#;
        let parts = split_socket_frame(big, 32);
        assert!(parts.len() > 1);
        proto.on_text_frame(&parts[0]);
        assert_eq!(
            proto.on_ping_tick(),
            PingAction::SendPing(r#"{"_tag":"Ping"}"#.to_owned())
        );

        // Second tick without any inbound frame times out.
        assert_eq!(proto.on_ping_tick(), PingAction::TimedOut);
    }

    #[test]
    fn disconnect_fails_all_pending_requests() {
        let mut proto = ProtocolState::new();
        let (_, _, mut unary_rx) = proto.register_unary("server.probe", serde_json::json!({})).unwrap();
        let (_, _, mut stream_rx) = proto.register_stream("subscribeServerLifecycle", serde_json::json!({})).unwrap();

        proto.fail_all(SessionError::Disconnected("closed".into()));
        assert!(proto.is_closed());
        assert!(matches!(
            unary_rx.try_recv().unwrap().unwrap(),
            Err(SessionError::Disconnected(_))
        ));
        assert!(matches!(
            stream_rx.try_recv().unwrap(),
            StreamItem::Error(SessionError::Disconnected(_))
        ));
    }
}

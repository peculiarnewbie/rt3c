//! End-to-end tests for `RpcSession`: local mock Effect RPC WebSocket server (always run) and
//! live upstream `t3 serve` integration test (run when `T3_LIVE_URL` and `T3_LIVE_TOKEN` are set).

#![cfg(not(target_arch = "wasm32"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use t3_wire::framing::split_socket_frame;
use t3_wire::support::Empty;
use t3_wire::{
    Auth, ConnectOptions, DpopKeyPair, FromClient, FromServer, RpcError, RpcSession, SessionError,
    TokenExchangeOptions, exchange_bootstrap_token, renew_dpop_access_token, rpc,
};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

async fn spawn_mock_ws<F, Fut>(handler: F) -> String
where
    F: FnOnce(tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        handler(ws).await;
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn unary_stream_ack_frame_parts_and_ping_pong_work_over_ws() {
    let pings = Arc::new(AtomicUsize::new(0));
    let acks = Arc::new(AtomicUsize::new(0));
    let pings_srv = Arc::clone(&pings);
    let acks_srv = Arc::clone(&acks);

    let url = spawn_mock_ws(move |mut ws| async move {
        while let Some(Ok(Message::Text(raw))) = ws.next().await {
            let frame: FromClient = serde_json::from_str(&raw).unwrap();
            match frame {
                FromClient::Ping => {
                    pings_srv.fetch_add(1, Ordering::SeqCst);
                    let pong = serde_json::to_string(&FromServer::Pong).unwrap();
                    let _ = ws.send(Message::Text(pong.into())).await;
                }
                FromClient::Ack { .. } => {
                    acks_srv.fetch_add(1, Ordering::SeqCst);
                }
                FromClient::Request { id, tag, .. } if tag == "server.probe" => {
                    // Send the reply split into small `\u{001e}` parts to test reassembly.
                    let reply = json!({
                        "_tag": "Exit",
                        "requestId": id,
                        "exit": {
                            "_tag": "Success",
                            "value": { "serverTime": "2026-12-04T00:00:00.000Z" }
                        }
                    })
                    .to_string();
                    for part in split_socket_frame(&reply, 24) {
                        let _ = ws.send(Message::Text(part.into())).await;
                    }
                }
                FromClient::Request { id, tag, .. } if tag == "subscribeServerLifecycle" => {
                    for i in 0..2 {
                        let chunk = json!({
                            "_tag": "Chunk",
                            "requestId": id,
                            "values": [{
                                "version": 1,
                                "sequence": i + 1,
                                "type": "welcome",
                                "payload": {
                                    "environment": {
                                        "environmentId": "env-test",
                                        "label": "Test",
                                        "platform": { "os": "linux", "arch": "x64" },
                                        "serverVersion": "0.1.0",
                                        "capabilities": { "repositoryIdentity": false }
                                    },
                                    "cwd": "/tmp",
                                    "projectName": "demo"
                                }
                            }]
                        })
                        .to_string();
                        let _ = ws.send(Message::Text(chunk.into())).await;
                    }
                    let exit = json!({
                        "_tag": "Exit",
                        "requestId": id,
                        "exit": { "_tag": "Success", "value": null }
                    })
                    .to_string();
                    let _ = ws.send(Message::Text(exit.into())).await;
                }
                FromClient::Interrupt { .. } | FromClient::Eof | FromClient::Request { .. } => {}
            }
        }
    })
    .await;

    let mut opts = ConnectOptions::new(url, Auth::None);
    opts.ping_interval = Duration::from_millis(40);
    opts.ping_timeout = Duration::from_millis(80);
    let session = RpcSession::connect(opts).await.unwrap();

    // 1. Unary call reassembled from `\u{001e}` frame parts.
    let probe = session.call::<rpc::ServerProbe>(&Empty {}).await.unwrap();
    assert_eq!(probe.server_time.as_deref(), Some("2026-12-04T00:00:00.000Z"));

    // 2. Streaming call: receives both chunks and auto-acks each chunk.
    let mut stream = session
        .stream::<rpc::SubscribeServerLifecycle>(&Empty {})
        .await
        .unwrap();
    let first = stream.next().await.unwrap().unwrap();
    let second = stream.next().await.unwrap().unwrap();
    assert!(stream.next().await.is_none());
    let _ = (first, second);

    // 3. Let ping/pong run for a couple of intervals and confirm socket stays alive.
    tokio::time::sleep(Duration::from_millis(140)).await;
    assert!(!session.is_closed());
    assert!(pings.load(Ordering::SeqCst) >= 1, "expected at least one Ping");
    assert_eq!(acks.load(Ordering::SeqCst), 2, "expected one Ack per Chunk");
    assert!(session.inbound_frames() >= 3);

    session.close();
}

#[tokio::test]
async fn ping_timeout_closes_unresponsive_session() {
    let url = spawn_mock_ws(|mut ws| async move {
        // Accept and never answer any Ping or Request.
        while let Some(Ok(_)) = ws.next().await {}
    })
    .await;

    let mut opts = ConnectOptions::new(url, Auth::None);
    opts.ping_interval = Duration::from_millis(30);
    opts.ping_timeout = Duration::from_millis(50);
    let session = RpcSession::connect(opts).await.unwrap();

    let err = session
        .call::<rpc::ServerProbe>(&Empty {})
        .await
        .unwrap_err();
    assert!(
        matches!(err, RpcError::Session(SessionError::PingTimeout { .. })),
        "expected PingTimeout, got {err:?}"
    );
    assert!(session.is_closed());
}

#[tokio::test]
async fn live_local_t3_server_get_config_and_stream() {
    let Ok(base_url) = std::env::var("T3_LIVE_URL") else {
        return;
    };
    let token = std::env::var("T3_LIVE_TOKEN").expect("T3_LIVE_TOKEN must be set with T3_LIVE_URL");

    let session = RpcSession::connect(ConnectOptions::new(base_url, Auth::Bearer(token)))
        .await
        .expect("connect to live t3 serve");

    let config = session
        .call::<rpc::ServerGetConfig>(&Empty {})
        .await
        .expect("server.getConfig");
    assert_eq!(config.environment.orchestration_protocol_version, Some(2));
    assert!(!config.providers.is_empty());

    let shell_input: t3_wire::types::OrchestrationV2SubscribeShellInput =
        serde_json::from_value(json!({})).unwrap();
    let mut shell = session
        .stream::<rpc::OrchestrationSubscribeShell>(&shell_input)
        .await
        .expect("orchestration.subscribeShell");
    let first = tokio::time::timeout(Duration::from_secs(5), shell.next())
        .await
        .expect("initial shell chunk timeout")
        .expect("shell stream item")
        .expect("decoded shell stream item");
    let _ = first;
    drop(shell);

    session.close();
}

#[tokio::test]
async fn live_local_t3_server_oauth_token_exchange_and_dpop_ws() {
    let Ok(base_url) = std::env::var("T3_LIVE_URL") else {
        return;
    };
    let Ok(pairing_cred) = std::env::var("T3_LIVE_PAIRING_CREDENTIAL") else {
        return;
    };

    let key = DpopKeyPair::generate().expect("generate P-256 DPoP keypair");

    // 1. Exchange pairing/bootstrap credential at POST /oauth/token with DPoP proof.
    let token = exchange_bootstrap_token(
        &base_url,
        &pairing_cred,
        Some(&key),
        &TokenExchangeOptions {
            client_label: Some("rt3c-dpop-test".into()),
            ..TokenExchangeOptions::default()
        },
    )
    .await
    .expect("POST /oauth/token DPoP exchange");
    assert_eq!(token.token_type, "DPoP");
    assert!(!token.access_token.is_empty());

    // 2. Connect WebSocket using DPoP-bound access token -> DPoP wsTicket -> GET /ws?dpop=...
    let session = RpcSession::connect(ConnectOptions::new(
        base_url.clone(),
        Auth::DpopAccessToken {
            access_token: token.access_token.clone(),
            key: key.clone(),
        },
    ))
    .await
    .expect("connect with DPoP-bound access token");

    let config = session
        .call::<rpc::ServerGetConfig>(&Empty {})
        .await
        .expect("server.getConfig over DPoP WS");
    assert_eq!(config.environment.orchestration_protocol_version, Some(2));
    session.close();

    // 3. Renew the DPoP-bound access token in place.
    let renewed = renew_dpop_access_token(&base_url, &token.access_token, &key)
        .await
        .expect("renew DPoP access token");
    assert_eq!(renewed.token_type, "DPoP");
    assert!(!renewed.access_token.is_empty());
}

//! Native WebSocket (`tokio-tungstenite`) and HTTP ticket (`ureq`) transport.

use std::future::Future;
use std::time::Duration;

use futures_channel::mpsc;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

use crate::error::SessionError;
use crate::transport::{HttpResponse, WsConnection, WsInbound, WsOutbound};

pub async fn http_post(
    url: &str,
    headers: &[(&str, &str)],
    form_body: Option<&str>,
) -> Result<HttpResponse, SessionError> {
    let url = url.to_owned();
    let owned_headers: Vec<(String, String)> = headers
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let form_body = form_body.map(str::to_owned);
    tokio::task::spawn_blocking(move || {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(15)))
            .build();
        let agent: ureq::Agent = config.into();
        let mut req = agent.post(&url);
        for (k, v) in &owned_headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let mut resp = match form_body {
            Some(body) => req
                .header("content-type", "application/x-www-form-urlencoded")
                .send(body.as_bytes()),
            None => req.send_empty(),
        }
        .map_err(|e| SessionError::Transport(format!("auth HTTP request failed: {e}")))?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| SessionError::Transport(format!("reading auth response failed: {e}")))?;
        Ok(HttpResponse { status, body })
    })
    .await
    .map_err(|e| SessionError::Transport(format!("auth HTTP task failed: {e}")))?
}

pub async fn connect_ws(url: &str, open_timeout: Duration) -> Result<WsConnection, SessionError> {
    let (stream, _resp) = tokio::time::timeout(open_timeout, tokio_tungstenite::connect_async(url))
        .await
        .map_err(|_| SessionError::OpenTimeout)?
        .map_err(|e| SessionError::Transport(format!("WebSocket connect failed: {e}")))?;

    let (mut sink, mut source) = stream.split();
    let (out_tx, mut out_rx) = mpsc::unbounded::<WsOutbound>();
    let (in_tx, in_rx) = mpsc::unbounded::<WsInbound>();

    // Reader task: forwards text frames and closes/errors to the session loop.
    let in_tx_read = in_tx.clone();
    let pong_tx = out_tx.clone();
    tokio::spawn(async move {
        while let Some(msg) = source.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if in_tx_read.unbounded_send(WsInbound::Text(text.to_string())).is_err() {
                        break;
                    }
                }
                Ok(Message::Ping(_)) => {
                    // tungstenite handles protocol Pong on next flush; no app action needed.
                    let _ = &pong_tx;
                }
                Ok(Message::Pong(_)) | Ok(Message::Binary(_)) | Ok(Message::Frame(_)) => {}
                Ok(Message::Close(frame)) => {
                    let reason = frame
                        .map(|f| format!("{} {}", f.code, f.reason))
                        .unwrap_or_else(|| "remote closed".into());
                    let _ = in_tx_read.unbounded_send(WsInbound::Closed(reason));
                    return;
                }
                Err(err) => {
                    let _ = in_tx_read.unbounded_send(WsInbound::Error(err.to_string()));
                    return;
                }
            }
        }
        let _ = in_tx_read.unbounded_send(WsInbound::Closed("socket stream ended".into()));
    });

    // Writer task: drains outgoing text frames and close requests.
    tokio::spawn(async move {
        while let Some(cmd) = out_rx.next().await {
            match cmd {
                WsOutbound::Text(text) => {
                    if let Err(err) = sink.send(Message::Text(text.into())).await {
                        let _ = in_tx.unbounded_send(WsInbound::Error(err.to_string()));
                        break;
                    }
                }
                WsOutbound::Close => {
                    let _ = sink.send(Message::Close(None)).await;
                    break;
                }
            }
        }
    });

    Ok(WsConnection {
        outgoing: out_tx,
        incoming: in_rx,
    })
}

pub async fn sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}

pub fn spawn_session_task<F>(fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(fut);
}

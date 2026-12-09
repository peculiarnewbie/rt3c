//! Browser WebSocket (`web_sys::WebSocket`) and HTTP ticket (`fetch`) transport for wasm32.

use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use futures_channel::{mpsc, oneshot};
use futures_util::StreamExt;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{CloseEvent, Event, Headers, MessageEvent, Request, RequestCredentials, RequestInit, Response, WebSocket};

use crate::error::SessionError;
use crate::transport::{HttpResponse, WsConnection, WsInbound, WsOutbound};

fn window() -> Result<web_sys::Window, SessionError> {
    web_sys::window().ok_or_else(|| SessionError::Transport("browser window unavailable".into()))
}

fn js_err(err: JsValue) -> String {
    err.as_string().unwrap_or_else(|| format!("{err:?}"))
}

pub async fn http_post(
    url: &str,
    headers: &[(&str, &str)],
    form_body: Option<&str>,
) -> Result<HttpResponse, SessionError> {
    let win = window()?;
    let init = RequestInit::new();
    init.set_method("POST");
    // Auth goes in headers (bearer, DPoP), never cookies. `same-origin` still sends the page's
    // cookies to its own server, and lets a page on another origin (T3 Code desktop's
    // `t3code://app`) call a server whose CORS allows any origin without credentials.
    init.set_credentials(RequestCredentials::SameOrigin);

    let js_headers = Headers::new().map_err(|e| SessionError::Transport(js_err(e)))?;
    for (k, v) in headers {
        js_headers
            .set(k, v)
            .map_err(|e| SessionError::Transport(js_err(e)))?;
    }
    if let Some(body) = form_body {
        js_headers
            .set("content-type", "application/x-www-form-urlencoded")
            .map_err(|e| SessionError::Transport(js_err(e)))?;
        init.set_body(&JsValue::from_str(body));
    }
    init.set_headers(&js_headers);

    let request = Request::new_with_str_and_init(url, &init)
        .map_err(|e| SessionError::Transport(js_err(e)))?;
    let resp_val = JsFuture::from(win.fetch_with_request(&request))
        .await
        .map_err(|e| SessionError::Transport(format!("fetch failed: {}", js_err(e))))?;
    let resp: Response = resp_val
        .dyn_into()
        .map_err(|e| SessionError::Transport(js_err(e)))?;
    let status = resp.status();
    let text_promise = resp
        .text()
        .map_err(|e| SessionError::Transport(js_err(e)))?;
    let text_val = JsFuture::from(text_promise)
        .await
        .map_err(|e| SessionError::Transport(js_err(e)))?;
    let body = text_val.as_string().unwrap_or_default();
    Ok(HttpResponse { status, body })
}

pub async fn connect_ws(url: &str, open_timeout: Duration) -> Result<WsConnection, SessionError> {
    let ws = WebSocket::new(url)
        .map_err(|e| SessionError::Transport(format!("WebSocket::new failed: {}", js_err(e))))?;

    let (in_tx, in_rx) = mpsc::unbounded::<WsInbound>();
    let (open_tx, open_rx) = oneshot::channel::<Result<(), SessionError>>();
    let open_tx = Rc::new(RefCell::new(Some(open_tx)));

    let open_tx_ok = Rc::clone(&open_tx);
    let onopen = Closure::wrap(Box::new(move |_ev: JsValue| {
        if let Some(tx) = open_tx_ok.borrow_mut().take() {
            let _ = tx.send(Ok(()));
        }
    }) as Box<dyn FnMut(JsValue)>);

    let in_tx_msg = in_tx.clone();
    let onmessage = Closure::wrap(Box::new(move |ev: MessageEvent| {
        if let Some(text) = ev.data().as_string() {
            let _ = in_tx_msg.unbounded_send(WsInbound::Text(text));
        }
    }) as Box<dyn FnMut(MessageEvent)>);

    let in_tx_err = in_tx.clone();
    let open_tx_err = Rc::clone(&open_tx);
    // A WebSocket's `error` is a plain `Event` with no detail (browsers hide the reason); the
    // close that follows carries the code.
    let onerror = Closure::wrap(Box::new(move |_: Event| {
        let detail = "WebSocket error".to_owned();
        if let Some(tx) = open_tx_err.borrow_mut().take() {
            let _ = tx.send(Err(SessionError::Transport(detail.clone())));
        }
        let _ = in_tx_err.unbounded_send(WsInbound::Error(detail));
    }) as Box<dyn FnMut(Event)>);

    let in_tx_close = in_tx.clone();
    let open_tx_close = Rc::clone(&open_tx);
    let onclose = Closure::wrap(Box::new(move |ev: CloseEvent| {
        let detail = format!("{} {}", ev.code(), ev.reason());
        if let Some(tx) = open_tx_close.borrow_mut().take() {
            let _ = tx.send(Err(SessionError::Disconnected(detail.clone())));
        }
        let _ = in_tx_close.unbounded_send(WsInbound::Closed(detail));
    }) as Box<dyn FnMut(CloseEvent)>);

    ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
    ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
    ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));

    // Wait for either handshake open/error or the open timeout.
    let timeout_fut = sleep(open_timeout);
    futures_util::pin_mut!(open_rx, timeout_fut);
    let open_res = match futures_util::future::select(open_rx, timeout_fut).await {
        futures_util::future::Either::Left((res, _)) => {
            res.unwrap_or_else(|_| Err(SessionError::Disconnected("handshake cancelled".into())))
        }
        futures_util::future::Either::Right((_, _)) => {
            let _ = ws.close();
            Err(SessionError::OpenTimeout)
        }
    };

    if let Err(err) = open_res {
        ws.set_onopen(None);
        ws.set_onmessage(None);
        ws.set_onerror(None);
        ws.set_onclose(None);
        return Err(err);
    }

    // Outgoing writer loop also owns the closures for the socket's lifetime.
    let (out_tx, mut out_rx) = mpsc::unbounded::<WsOutbound>();
    let ws_writer = ws.clone();
    spawn_local(async move {
        let _keep_alive = (onopen, onmessage, onerror, onclose);
        while let Some(cmd) = out_rx.next().await {
            match cmd {
                WsOutbound::Text(text) => {
                    if let Err(err) = ws_writer.send_with_str(&text) {
                        let _ = in_tx.unbounded_send(WsInbound::Error(js_err(err)));
                        break;
                    }
                }
                WsOutbound::Close => {
                    let _ = ws_writer.close();
                    break;
                }
            }
        }
        ws_writer.set_onopen(None);
        ws_writer.set_onmessage(None);
        ws_writer.set_onerror(None);
        ws_writer.set_onclose(None);
    });

    Ok(WsConnection {
        outgoing: out_tx,
        incoming: in_rx,
    })
}

pub async fn sleep(duration: Duration) {
    let millis = duration.as_millis().min(i32::MAX as u128) as i32;
    let Ok(win) = window() else {
        return;
    };
    let (tx, rx) = oneshot::channel::<()>();
    let cb = Closure::once(move || {
        let _ = tx.send(());
    });
    let Ok(handle) =
        win.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), millis)
    else {
        return;
    };
    let _timer = PendingTimeout { win, handle, _cb: cb };
    let _ = rx.await;
}

/// A `setTimeout` that is cancelled when dropped. A `sleep` dropped early (a `select` whose
/// other side won, such as the open timeout racing a handshake) must clear its timer: a timer
/// that fires after its closure is freed throws "closure invoked recursively or after being
/// dropped".
struct PendingTimeout {
    win: web_sys::Window,
    handle: i32,
    _cb: Closure<dyn FnMut()>,
}

impl Drop for PendingTimeout {
    fn drop(&mut self) {
        self.win.clear_timeout_with_handle(self.handle);
    }
}

pub fn spawn_session_task<F>(fut: F)
where
    F: Future<Output = ()> + 'static,
{
    spawn_local(fut);
}

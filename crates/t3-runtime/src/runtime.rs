//! Live async runtime driving the supervisor, shell subscription, active thread subscription,
//! and intent-to-RPC command dispatch (same API on native and wasm32).
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/connection/supervisor.ts`
//! - `packages/client-runtime/src/state/threads.ts`

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_channel::mpsc;
use futures_util::{FutureExt, StreamExt, select_biased};
use t3_kernel::{Intent, Model, ThreadId};
use t3_wire::support::Empty;
use t3_wire::types::{
    OrchestrationV2ShellStreamItem, OrchestrationV2SubscribeShellInput,
    OrchestrationV2SubscribeThreadInput, OrchestrationV2ThreadStreamItem, ServerConfig,
    VcsStatusStreamEvent,
};
use t3_wire::{
    Auth, ConnectOptions, RpcSession, RpcStream, SessionError, TokenExchangeOptions,
    exchange_bootstrap_token, renew_dpop_access_token, rpc,
};

use crate::commands::intent_to_command;
use crate::vcs_stream::{VcsStream, sync_vcs_stream};
use crate::project::{
    CwdIndex, ProjectionMeta, apply_server_config, apply_shell_item, apply_thread_item,
    apply_vcs_event,
};
pub use crate::supervisor::ConnectionPhase;
use crate::supervisor::{Effect, Event, FailureKind, State, step};

/// Configuration to connect a [`RuntimeHandle`] to a T3 Code server.
#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    pub base_url: String,
    pub auth: Auth,
}

impl RuntimeConfig {
    pub fn new(base_url: impl Into<String>, auth: Auth) -> Self {
        Self {
            base_url: base_url.into(),
            auth,
        }
    }
}

/// Called from the runtime task whenever a server update is queued, so an idle UI window can
/// wake and run its `poll` (Rune's `Waker`, from `AppSpec::setup`, has this exact type).
pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

enum RuntimeCmd {
    SelectThread(Option<ThreadId>),
    SendIntent(Intent),
    Wakeup,
    Retry,
    Disconnect,
}

enum RuntimeUpdate {
    PhaseChanged,
    /// A second passed while the open thread's turn runs: its "Working for …" timer moves on.
    Clock,
    ServerConfig(Box<ServerConfig>),
    Shell(Box<OrchestrationV2ShellStreamItem>),
    Thread {
        thread_id: ThreadId,
        item: Box<OrchestrationV2ThreadStreamItem>,
    },
    /// A `subscribeVcsStatus` event for `thread_id`'s folder.
    Vcs {
        thread_id: ThreadId,
        event: Box<VcsStatusStreamEvent>,
    },
}

/// Producer side of the update queue: queues an update, then wakes the UI at most once per
/// drain (`pending` is cleared at the top of [`RuntimeHandle::drain_into`]).
#[derive(Clone)]
struct UpdateSink {
    tx: mpsc::UnboundedSender<RuntimeUpdate>,
    wake: Option<WakeFn>,
    pending: Arc<AtomicBool>,
}

impl UpdateSink {
    fn send(&self, update: RuntimeUpdate) {
        if self.tx.unbounded_send(update).is_err() {
            return;
        }
        if let Some(wake) = &self.wake
            && !self.pending.swap(true, Ordering::SeqCst)
        {
            wake();
        }
    }
}

/// Handle held by the UI shell (`apps/desktop/src/intents.rs`) to drive a live server connection.
pub struct RuntimeHandle {
    cmd_tx: mpsc::UnboundedSender<RuntimeCmd>,
    updates_rx: Mutex<mpsc::UnboundedReceiver<RuntimeUpdate>>,
    wake_pending: Arc<AtomicBool>,
    phase: Arc<Mutex<ConnectionPhase>>,
    meta: Mutex<ProjectionMeta>,
    selected_thread: Mutex<Option<ThreadId>>,
}

impl RuntimeHandle {
    /// Starts the connection supervisor and background sync loop. Updates are only picked up
    /// when the UI next calls [`drain_into`](Self::drain_into); use
    /// [`start_with_wake`](Self::start_with_wake) to also wake an idle window.
    pub fn start(config: RuntimeConfig) -> Self {
        Self::start_inner(config, None)
    }

    /// Like [`start`](Self::start), and calls `wake` (from the runtime task) whenever a server
    /// update is queued and the previous one has been drained, so an idle UI polls right away.
    pub fn start_with_wake(config: RuntimeConfig, wake: WakeFn) -> Self {
        Self::start_inner(config, Some(wake))
    }

    fn start_inner(config: RuntimeConfig, wake: Option<WakeFn>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded();
        let (upd_tx, upd_rx) = mpsc::unbounded();
        let wake_pending = Arc::new(AtomicBool::new(false));
        let sink = UpdateSink {
            tx: upd_tx,
            wake,
            pending: Arc::clone(&wake_pending),
        };
        let phase = Arc::new(Mutex::new(ConnectionPhase::Connecting));
        let phase_bg = Arc::clone(&phase);

        spawn_runtime_loop(async move {
            run_supervisor_loop(config, cmd_rx, sink, phase_bg).await;
        });

        Self {
            cmd_tx,
            updates_rx: Mutex::new(upd_rx),
            wake_pending,
            phase,
            meta: Mutex::new(ProjectionMeta::default()),
            selected_thread: Mutex::new(None),
        }
    }

    /// Switches the active `orchestration.subscribeThread` subscription.
    pub fn select_thread(&self, thread: Option<ThreadId>) {
        if let Ok(mut sel) = self.selected_thread.lock() {
            *sel = thread.clone();
        }
        let _ = self.cmd_tx.unbounded_send(RuntimeCmd::SelectThread(thread));
    }

    /// Forwards a server-bound `Intent` (`SendMessage`, `StopTurn`, `NewThread`, etc.).
    pub fn send_intent(&self, intent: Intent) {
        let _ = self.cmd_tx.unbounded_send(RuntimeCmd::SendIntent(intent));
    }

    pub fn wake(&self) {
        let _ = self.cmd_tx.unbounded_send(RuntimeCmd::Wakeup);
    }

    pub fn retry(&self) {
        let _ = self.cmd_tx.unbounded_send(RuntimeCmd::Retry);
    }

    pub fn disconnect(&self) {
        let _ = self.cmd_tx.unbounded_send(RuntimeCmd::Disconnect);
    }

    pub fn phase(&self) -> ConnectionPhase {
        self.phase
            .lock()
            .map(|p| *p)
            .unwrap_or(ConnectionPhase::Available)
    }

    /// Non-blocking drain called from the UI poll loop. Returns `true` if `model` changed.
    pub fn drain_into(&self, model: &mut Model) -> bool {
        // Cleared before draining: anything queued after this point wakes the UI again.
        self.wake_pending.store(false, Ordering::SeqCst);
        let Ok(mut rx) = self.updates_rx.lock() else {
            return false;
        };
        let Ok(mut meta) = self.meta.lock() else {
            return false;
        };
        let selected = self
            .selected_thread
            .lock()
            .ok()
            .and_then(|s| s.clone());

        let mut changed = false;
        while let Ok(update) = rx.try_recv() {
            match update {
                RuntimeUpdate::PhaseChanged | RuntimeUpdate::Clock => {
                    changed = true;
                }
                RuntimeUpdate::ServerConfig(cfg) => {
                    apply_server_config(model, &mut meta, &cfg);
                    changed = true;
                }
                RuntimeUpdate::Shell(item) => {
                    apply_shell_item(model, &mut meta, &item);
                    changed = true;
                }
                RuntimeUpdate::Thread { thread_id, item } => {
                    if selected.as_ref() == Some(&thread_id) {
                        apply_thread_item(model, &item);
                        changed = true;
                    }
                }
                RuntimeUpdate::Vcs { thread_id, event } => {
                    if selected.as_ref() == Some(&thread_id) {
                        model.git_status = Some(apply_vcs_event(model.git_status.as_ref(), &event));
                        changed = true;
                    }
                }
            }
        }
        if changed {
            model.now_ms = now_unix_ms();
        }
        changed
    }
}

async fn run_supervisor_loop(
    config: RuntimeConfig,
    mut cmd_rx: mpsc::UnboundedReceiver<RuntimeCmd>,
    upd_tx: UpdateSink,
    phase_slot: Arc<Mutex<ConnectionPhase>>,
) {
    let mut state = State::default();
    let mut selected_thread: Option<ThreadId> = None;
    let mut meta = ProjectionMeta::default();
    let mut active_session: Option<(u64, RpcSession)> = None;
    let mut shell_stream: Option<RpcStream<rpc::OrchestrationSubscribeShell>> = None;
    let mut thread_stream: Option<(ThreadId, RpcStream<rpc::OrchestrationSubscribeThread>)> = None;
    // The selected thread's checkout status, on the folder `cwds` says it runs in.
    let mut cwds = CwdIndex::default();
    let mut vcs_stream: Option<VcsStream> = None;
    let mut retry_delay: Option<Duration> = None;
    // When the next clock tick is due (Unix ms), while the open thread's turn runs.
    let mut next_tick_ms: Option<i64> = None;
    // A pairing credential is single-use: after the first `/oauth/token` exchange this holds the
    // resulting access token so reconnects don't replay the pairing credential.
    let mut auth = config.auth.clone();
    let mut connected_once = false;

    let set_phase = |phase: ConnectionPhase| {
        if let Ok(mut slot) = phase_slot.lock() {
            *slot = phase;
        }
        upd_tx.send(RuntimeUpdate::PhaseChanged);
    };

    // Kick off initial connection immediately.
    let initial_effects = step(&mut state, Event::ConnectRequested);
    set_phase(state.phase());
    let mut pending_connect: Option<u64> = initial_effects.into_iter().find_map(|e| match e {
        Effect::StartConnect { generation } => Some(generation),
        _ => None,
    });

    loop {
        if active_session.is_none() {
            vcs_stream = None;
        } else if let Some((_, session)) = &active_session {
            sync_vcs_stream(session, &cwds, selected_thread.as_ref(), &mut vcs_stream).await;
        }
        if let Some(generation) = pending_connect.take() {
            match establish_session(&config.base_url, &mut auth, connected_once).await {
                Ok((session, server_cfg, shell)) => {
                    connected_once = true;
                    step(
                        &mut state,
                        Event::ConnectSucceeded {
                            generation,
                            now_ms: now_unix_ms(),
                        },
                    );
                    set_phase(state.phase());
                    let mut scratch = Model::default();
                    apply_server_config(&mut scratch, &mut meta, &server_cfg);
                    upd_tx.send(RuntimeUpdate::ServerConfig(Box::new(server_cfg)));
                    active_session = Some((generation, session.clone()));
                    shell_stream = Some(shell);
                    if let Some(tid) = selected_thread.clone() {
                        thread_stream = open_thread_stream(&session, &tid).await.map(|s| (tid, s));
                    }
                }
                Err(err) => {
                    let failure = classify_session_error(&err);
                    let effects = step(
                        &mut state,
                        Event::ConnectFailed {
                            generation,
                            error: failure,
                            jitter_unit: pseudo_jitter(),
                        },
                    );
                    set_phase(state.phase());
                    for eff in effects {
                        if let Effect::ScheduleRetry { delay_ms } = eff {
                            retry_delay = Some(Duration::from_millis(delay_ms));
                        }
                    }
                }
            }
            continue;
        }

        enum LoopTick {
            Cmd(Option<RuntimeCmd>),
            Shell(Option<Result<OrchestrationV2ShellStreamItem, t3_wire::RpcError<t3_wire::types::OrchestrationSubscribeShellError>>>),
            Thread(Option<(ThreadId, Option<Result<OrchestrationV2ThreadStreamItem, t3_wire::RpcError<t3_wire::types::OrchestrationSubscribeThreadError>>>)>),
            Vcs(Option<Result<VcsStatusStreamEvent, t3_wire::RpcError<t3_wire::types::SubscribeVcsStatusError>>>),
            RetryFired,
            Clock,
        }

        // Upstream's working timer ticks once a second (`tickTextContent`); nothing ticks while
        // no turn runs, so an idle window stays still.
        let turn_running = selected_thread
            .as_ref()
            .is_some_and(|t| meta.turn_running.contains(&t.0));
        let now = now_unix_ms();
        next_tick_ms = turn_running.then(|| next_tick_ms.unwrap_or(now + 1_000));
        let clock_delay = next_tick_ms.map(|at| Duration::from_millis((at - now).max(0) as u64));

        let tick = {
            let delay = retry_delay;
            let clock_fut = async move {
                match clock_delay {
                    Some(d) => sleep(d).await,
                    None => futures_util::future::pending::<()>().await,
                }
            }
            .fuse();
            let retry_fut = async move {
                match delay {
                    Some(d) => sleep(d).await,
                    None => futures_util::future::pending::<()>().await,
                }
            }
            .fuse();
            let shell_next = async {
                match shell_stream.as_mut() {
                    Some(s) => s.next().await,
                    None => futures_util::future::pending().await,
                }
            }
            .fuse();
            let thread_next = async {
                match thread_stream.as_mut() {
                    Some((tid, s)) => Some((tid.clone(), s.next().await)),
                    None => futures_util::future::pending().await,
                }
            }
            .fuse();

            let vcs_next = async {
                match vcs_stream.as_mut().and_then(VcsStream::stream_mut) {
                    Some(stream) => stream.next().await,
                    None => futures_util::future::pending().await,
                }
            }
            .fuse();

            futures_util::pin_mut!(retry_fut, clock_fut, shell_next, thread_next, vcs_next);

            select_biased! {
                cmd = cmd_rx.next().fuse() => LoopTick::Cmd(cmd),
                item = shell_next => LoopTick::Shell(item),
                item = thread_next => LoopTick::Thread(item),
                item = vcs_next => LoopTick::Vcs(item),
                _ = retry_fut => LoopTick::RetryFired,
                _ = clock_fut => LoopTick::Clock,
            }
        };

        match tick {
            LoopTick::Cmd(cmd) => match cmd {
                Some(RuntimeCmd::SelectThread(tid)) => {
                    selected_thread = tid.clone();
                    thread_stream = None;
                    if let (Some((_, session)), Some(tid)) = (&active_session, tid) {
                        thread_stream = open_thread_stream(session, &tid).await.map(|s| (tid, s));
                    }
                }
                Some(RuntimeCmd::SendIntent(intent)) => {
                    if let Some((_, session)) = &active_session {
                        let active_run = match &intent {
                            Intent::StopTurn(tid) => meta.active_runs.get(&tid.0).map(String::as_str),
                            _ => None,
                        };
                        if let Some(command) = intent_to_command(&intent, active_run, None) {
                            let session = session.clone();
                            spawn_command(session, command);
                        }
                    }
                }
                Some(RuntimeCmd::Wakeup) => {
                    let effects = step(&mut state, Event::Wakeup);
                    set_phase(state.phase());
                    for eff in effects {
                        match eff {
                            Effect::CancelRetry => retry_delay = None,
                            Effect::StartConnect { generation } => pending_connect = Some(generation),
                            Effect::StartProbe { generation } => {
                                if let Some((_, session)) = &active_session {
                                    match session.call::<rpc::ServerProbe>(&Empty {}).await {
                                        Ok(_) => {
                                            step(&mut state, Event::ProbeSucceeded { generation });
                                        }
                                        Err(err) => {
                                            drop_session(
                                                &mut state,
                                                generation,
                                                err.to_string(),
                                                &mut active_session,
                                                &mut shell_stream,
                                                &mut thread_stream,
                                                &mut retry_delay,
                                            );
                                        }
                                    }
                                    set_phase(state.phase());
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Some(RuntimeCmd::Retry) => {
                    let effects = step(&mut state, Event::RetryRequested);
                    set_phase(state.phase());
                    for eff in effects {
                        match eff {
                            Effect::CancelRetry => retry_delay = None,
                            Effect::StartConnect { generation } => pending_connect = Some(generation),
                            _ => {}
                        }
                    }
                }
                Some(RuntimeCmd::Disconnect) | None => {
                    let _ = step(&mut state, Event::DisconnectRequested);
                    set_phase(state.phase());
                    if let Some((_, session)) = active_session.take() {
                        session.close();
                    }
                    return;
                }
            },
            LoopTick::Shell(item) => match item {
                Some(Ok(shell_item)) => {
                    let mut scratch = Model::default();
                    apply_shell_item(&mut scratch, &mut meta, &shell_item);
                    cwds.apply(&shell_item);
                    upd_tx.send(RuntimeUpdate::Shell(Box::new(shell_item)));
                }
                Some(Err(err)) => {
                    if let Some((generation, _)) = &active_session {
                        let generation = *generation;
                        drop_session(
                            &mut state,
                            generation,
                            err.to_string(),
                            &mut active_session,
                            &mut shell_stream,
                            &mut thread_stream,
                            &mut retry_delay,
                        );
                        set_phase(state.phase());
                    }
                }
                None => {
                    if let Some((generation, _)) = &active_session {
                        let generation = *generation;
                        drop_session(
                            &mut state,
                            generation,
                            "shell stream ended".into(),
                            &mut active_session,
                            &mut shell_stream,
                            &mut thread_stream,
                            &mut retry_delay,
                        );
                        set_phase(state.phase());
                    }
                }
            },
            LoopTick::Thread(item) => {
                if let Some((tid, next)) = item {
                    match next {
                        Some(Ok(thread_item)) => {
                            upd_tx.send(RuntimeUpdate::Thread {
                                thread_id: tid,
                                item: Box::new(thread_item),
                            });
                        }
                        Some(Err(_)) | None => {
                            thread_stream = None;
                        }
                    }
                }
            }
            LoopTick::Vcs(item) => match (item, &vcs_stream) {
                (Some(Ok(event)), Some(v)) => upd_tx.send(RuntimeUpdate::Vcs {
                    thread_id: v.thread().clone(),
                    event: Box::new(event),
                }),
                // An ended or failed stream stays closed until the thread or its folder changes.
                _ => {
                    if let Some(v) = vcs_stream.as_mut() {
                        v.close();
                    }
                }
            },
            LoopTick::Clock => {
                next_tick_ms = None;
                upd_tx.send(RuntimeUpdate::Clock);
            }
            LoopTick::RetryFired => {
                retry_delay = None;
                let effects = step(&mut state, Event::RetryTimerFired);
                set_phase(state.phase());
                for eff in effects {
                    if let Effect::StartConnect { generation } = eff {
                        pending_connect = Some(generation);
                    }
                }
            }
        }
    }
}

/// Turns a pairing credential into a reusable access token (once), and best-effort renews a
/// DPoP access token before a reconnect. Upstream: `packages/client-runtime/src/authorization`.
async fn resolve_auth(base_url: &str, auth: &mut Auth, reconnect: bool) -> Result<(), SessionError> {
    match auth {
        Auth::Bootstrap { credential, dpop } => {
            let token = exchange_bootstrap_token(
                base_url,
                credential,
                dpop.as_ref(),
                &TokenExchangeOptions::default(),
            )
            .await?;
            let key = dpop.take();
            *auth = match key {
                Some(key) => Auth::DpopAccessToken {
                    access_token: token.access_token,
                    key,
                },
                None => Auth::Bearer(token.access_token),
            };
        }
        Auth::DpopAccessToken { access_token, key } if reconnect => {
            // Failure keeps the old token; the connect below reports a 401 if it expired.
            if let Ok(token) = renew_dpop_access_token(base_url, access_token, key).await {
                *access_token = token.access_token;
            }
        }
        _ => {}
    }
    Ok(())
}

async fn establish_session(
    base_url: &str,
    auth: &mut Auth,
    reconnect: bool,
) -> Result<
    (
        RpcSession,
        ServerConfig,
        RpcStream<rpc::OrchestrationSubscribeShell>,
    ),
    SessionError,
> {
    resolve_auth(base_url, auth, reconnect).await?;
    let session =
        RpcSession::connect(ConnectOptions::new(base_url.to_owned(), auth.clone())).await?;

    let server_cfg = session
        .call::<rpc::ServerGetConfig>(&Empty {})
        .await
        .map_err(|e| SessionError::Transport(e.to_string()))?;

    let shell_input: OrchestrationV2SubscribeShellInput =
        serde_json::from_value(serde_json::json!({}))
            .map_err(|e| SessionError::Serialize(e.to_string()))?;
    let shell = session
        .stream::<rpc::OrchestrationSubscribeShell>(&shell_input)
        .await
        .map_err(|e| SessionError::Transport(e.to_string()))?;

    Ok((session, server_cfg, shell))
}

async fn open_thread_stream(
    session: &RpcSession,
    thread_id: &ThreadId,
) -> Option<RpcStream<rpc::OrchestrationSubscribeThread>> {
    let input: OrchestrationV2SubscribeThreadInput = serde_json::from_value(serde_json::json!({
        "threadId": thread_id.0,
    }))
    .ok()?;
    session
        .stream::<rpc::OrchestrationSubscribeThread>(&input)
        .await
        .ok()
}

fn drop_session(
    state: &mut State,
    generation: u64,
    reason: String,
    active_session: &mut Option<(u64, RpcSession)>,
    shell_stream: &mut Option<RpcStream<rpc::OrchestrationSubscribeShell>>,
    thread_stream: &mut Option<(ThreadId, RpcStream<rpc::OrchestrationSubscribeThread>)>,
    retry_delay: &mut Option<Duration>,
) {
    *shell_stream = None;
    *thread_stream = None;
    if let Some((_, session)) = active_session.take() {
        session.close();
    }
    let effects = step(
        state,
        Event::SessionDropped {
            generation,
            reason,
            now_ms: now_unix_ms(),
            jitter_unit: pseudo_jitter(),
        },
    );
    for eff in effects {
        if let Effect::ScheduleRetry { delay_ms } = eff {
            *retry_delay = Some(Duration::from_millis(delay_ms));
        }
    }
}

fn classify_session_error(err: &SessionError) -> FailureKind {
    match err {
        SessionError::Auth { status, detail } if *status == 401 || *status == 403 => {
            FailureKind::Blocked(detail.clone())
        }
        SessionError::InvalidUrl(msg) => FailureKind::Blocked(msg.clone()),
        other => FailureKind::Transient(other.to_string()),
    }
}

fn pseudo_jitter() -> f64 {
    ((now_unix_ms() as u64) % 1000) as f64 / 1000.0
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_command(session: RpcSession, command: t3_wire::types::OrchestrationV2Command) {
    tokio::spawn(async move {
        let _ = session
            .call::<rpc::OrchestrationDispatchCommand>(&command)
            .await;
    });
}

#[cfg(target_arch = "wasm32")]
fn spawn_command(session: RpcSession, command: t3_wire::types::OrchestrationV2Command) {
    wasm_bindgen_futures::spawn_local(async move {
        let _ = session
            .call::<rpc::OrchestrationDispatchCommand>(&command)
            .await;
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_runtime_loop<F>(fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(fut);
    } else {
        std::thread::Builder::new()
            .name("t3-runtime".into())
            .spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    rt.block_on(fut);
                }
            })
            .expect("spawn t3-runtime thread");
    }
}

#[cfg(target_arch = "wasm32")]
fn spawn_runtime_loop<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

#[cfg(not(target_arch = "wasm32"))]
async fn sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}

#[cfg(target_arch = "wasm32")]
async fn sleep(duration: Duration) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    let millis = duration.as_millis().min(i32::MAX as u128) as i32;
    let Some(win) = web_sys::window() else {
        return;
    };
    let (tx, rx) = futures_channel::oneshot::channel::<()>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let cb = Closure::once(move || {
        if let Some(tx) = tx.borrow_mut().take() {
            let _ = tx.send(());
        }
    });
    if win
        .set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), millis)
        .is_ok()
    {
        let _ = rx.await;
    }
    drop(cb);
}

#[cfg(not(target_arch = "wasm32"))]
fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn now_unix_ms() -> i64 {
    js_sys::Date::now() as i64
}

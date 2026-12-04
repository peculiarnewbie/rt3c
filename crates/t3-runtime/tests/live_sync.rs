//! Live integration test for `RuntimeHandle` against a real local `t3 serve`
//! (runs when `T3_LIVE_URL` and `T3_LIVE_TOKEN` are set).

#![cfg(not(target_arch = "wasm32"))]

use std::time::{Duration, Instant};

use t3_kernel::{Intent, Model};
use t3_runtime::{Auth, ConnectionPhase, RuntimeConfig, RuntimeHandle};
use t3_wire::support::Empty;
use t3_wire::{ConnectOptions, RpcSession, rpc};

fn wait_until(
    handle: &RuntimeHandle,
    model: &mut Model,
    timeout: Duration,
    pred: impl Fn(&Model) -> bool,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        handle.drain_into(model);
        if pred(model) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

#[test]
fn live_server_fills_sidebar_streams_thread_and_accepts_send_message() {
    let Ok(base_url) = std::env::var("T3_LIVE_URL") else {
        return;
    };
    let token = std::env::var("T3_LIVE_TOKEN").expect("T3_LIVE_TOKEN must be set with T3_LIVE_URL");

    // Ensure a scratch project exists on a fresh throwaway server.
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let session =
            RpcSession::connect(ConnectOptions::new(base_url.clone(), Auth::Bearer(token.clone())))
                .await
                .expect("connect setup session");
        let _ = session
            .call::<rpc::ProjectsEnsureScratch>(&Empty {})
            .await
            .expect("projects.ensureScratch");
        session.close();
    });

    let handle = RuntimeHandle::start(RuntimeConfig::new(base_url, Auth::Bearer(token)));
    let mut model = Model::default();

    // 1. Connect and populate providers + projects from live server.
    assert!(
        wait_until(&handle, &mut model, Duration::from_secs(10), |m| {
            handle.phase() == ConnectionPhase::Connected
                && !m.providers.is_empty()
                && !m.projects.is_empty()
        }),
        "timed out waiting for initial config + shell snapshot (phase={:?}, providers={}, projects={})",
        handle.phase(),
        model.providers.len(),
        model.projects.len()
    );

    // 2. Create a thread via Intent::NewThread and wait for it to appear in sidebar (`model.threads`).
    let project_id = model.projects[0].id.clone();
    handle.send_intent(Intent::NewThread { project: project_id });
    assert!(
        wait_until(&handle, &mut model, Duration::from_secs(8), |m| !m.threads.is_empty()),
        "timed out waiting for new thread in shell stream"
    );

    // 3. Select the thread and send a message via Intent::SendMessage.
    let thread_id = model.threads[0].id.clone();
    handle.select_thread(Some(thread_id.clone()));
    std::thread::sleep(Duration::from_millis(150));
    handle.drain_into(&mut model);

    handle.send_intent(Intent::SendMessage {
        thread: thread_id.clone(),
        text: "hello from rt3c W-003".into(),
    });
    assert!(
        wait_until(&handle, &mut model, Duration::from_secs(8), |m| {
            m.messages
                .iter()
                .any(|msg| msg.text.contains("hello from rt3c W-003"))
        }),
        "timed out waiting for sent message to stream back (messages={:?})",
        model.messages
    );

    // 4. Issue StopTurn (interrupts active run if any) and disconnect cleanly.
    handle.send_intent(Intent::StopTurn(thread_id));
    std::thread::sleep(Duration::from_millis(100));
    handle.disconnect();
}

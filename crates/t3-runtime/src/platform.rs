//! What differs between native and wasm32: spawning tasks, timers and the clock.

use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn_runtime_loop<F>(fut: F)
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
pub(crate) fn spawn_runtime_loop<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn sleep(duration: Duration) {
    tokio::time::sleep(duration).await;
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn sleep(duration: Duration) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    /// Clears the timer when the sleep is dropped early (a lost `select`): a `setTimeout` that
    /// fires after its closure is freed throws "closure invoked … after being dropped".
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

    let millis = duration.as_millis().min(i32::MAX as u128) as i32;
    let Some(win) = web_sys::window() else {
        return;
    };
    let (tx, rx) = futures_channel::oneshot::channel::<()>();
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

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn now_unix_ms() -> i64 {
    js_sys::Date::now() as i64
}

/// Spawns a background task on the runtime's executor.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn spawn_task<F>(fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(fut);
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn spawn_task<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

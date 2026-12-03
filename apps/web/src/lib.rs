//! Browser entry: the same app as the desktop binary, drawn on a WebGPU canvas.

#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn start() {
    rt3c::app().run();
}

//! Browser startup and the small JavaScript boundary for files and audio.
use wasm_bindgen::prelude::*;
pub mod storage;
pub mod http;
#[cfg(feature = "single-thread")]
pub mod coroutine;

#[wasm_bindgen(module = "/web/browser.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    pub fn download(name: &str, bytes: &[u8]) -> Result<(), JsValue>;
    #[wasm_bindgen(catch)]
    pub async fn pick(accept: &str) -> Result<JsValue, JsValue>;
    pub fn sound(kind: u32, volume: f32);
    pub fn buzzer(freq: f32, volume: f32);
    pub fn status_error(message: &str);
    pub fn open_guide();
}

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement, #[cfg_attr(feature = "single-thread", allow(unused_variables))] shim_url: String, #[cfg_attr(feature = "single-thread", allow(unused_variables))] worker_url: String) -> Result<(), JsValue> {
    #[cfg(not(feature = "single-thread"))]
    wasm_thread::Builder::new().wasm_bindgen_shim_url(shim_url).worker_script_url(worker_url).stack_size(32 * 1024 * 1024).set_default();
    storage::init();
    http::start();
    let runner = eframe::WebRunner::new();
    runner.start(canvas, eframe::WebOptions::default(), Box::new(|cc| {
        Ok(Box::new(crate::ui::app::CircuitvilleApp::new(cc, None)))
    })).await?;
    #[cfg(feature = "web-tests")]
    test_bindings::set_runner(runner.clone());
    // WebRunner's DOM callbacks retain its shared state.
    Ok(())
}

pub fn download_path(path: &std::path::Path) -> Result<(), String> {
    let bytes = storage::read(path).map_err(|e| e.to_string())?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    download(&name, &bytes).map_err(|e| format!("Download failed: {e:?}"))
}

#[cfg(feature = "web-tests")]
mod test_bindings;

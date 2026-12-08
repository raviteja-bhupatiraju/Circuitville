//! Synchronous agent workers hand HTTP to asynchronous fetch on the UI thread.
//! No browser JS handles or eframe callbacks cross thread boundaries.
use crate::platform::{Mutex, time::Instant};
use std::{cell::RefCell, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}}, time::Duration};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/http.js")]
extern "C" {
    fn install_http_pump(callback: &js_sys::Function);
    fn abort_http(id: u32);
    #[wasm_bindgen(catch)]
    async fn http_request(id: u32, method: &str, address: &str, headers: &str, body: &str, timeout: u32) -> Result<JsValue, JsValue>;
}
#[derive(serde::Deserialize)]
pub struct Response { pub status: u16, pub text: String, pub retry_after: Option<u64> }
type Reply = Arc<Mutex<Option<Result<Response, String>>>>;
struct Request {
    id: u32, method: String, url: String, headers: String, body: String,
    timeout: u32, reply: Reply, cancel: Arc<AtomicBool>,
}
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static QUEUE: Mutex<Vec<Request>> = Mutex::new(Vec::new());
thread_local! {
    static PUMP_STARTED: RefCell<bool> = const { RefCell::new(false) };
    static CONTEXT: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static ACTIVE: RefCell<Vec<(u32, Arc<AtomicBool>)>> = const { RefCell::new(Vec::new()) };
    static CHAT: RefCell<Option<crate::ai::SharedChat>> = const { RefCell::new(None) };
}

pub struct CancelScope(Option<crate::ai::SharedChat>);
impl CancelScope {
    pub fn new(chat: crate::ai::SharedChat) -> Self { Self(CHAT.with(|c| c.replace(Some(chat)))) }
}
impl Drop for CancelScope { fn drop(&mut self) { CHAT.with(|c| c.replace(self.0.take())); } }
pub fn cancelled() -> bool {
    CHAT.with(|c| c.borrow().as_ref().map(|chat| crate::ai::lock_chat(chat).cancel).unwrap_or(false))
}
pub fn set_context(ctx: egui::Context) { CONTEXT.with(|c| *c.borrow_mut() = Some(ctx)); }
fn repaint() { CONTEXT.with(|c| { if let Some(ctx) = c.borrow().as_ref() { ctx.request_repaint(); } }); }

pub fn start() {
    if PUMP_STARTED.with(|s| s.replace(true)) { return; }
    let callback = Closure::<dyn FnMut()>::new(poll);
    install_http_pump(callback.as_ref().unchecked_ref());
    callback.forget(); // The page owns one pump for its lifetime.
}
fn poll() {
    ACTIVE.with(|active| {
        for (id, cancel) in active.borrow().iter() {
            if cancel.load(Ordering::Relaxed) { abort_http(*id); }
        }
    });
    let requests = std::mem::take(&mut *QUEUE.lock().unwrap());
    for request in requests {
        if request.cancel.load(Ordering::Relaxed) { continue; }
        ACTIVE.with(|active| active.borrow_mut().push((request.id, request.cancel.clone())));
        wasm_bindgen_futures::spawn_local(async move {
            let response = match http_request(request.id, &request.method, &request.url, &request.headers, &request.body, request.timeout).await {
                Ok(value) => value.as_string().ok_or_else(|| "The browser returned an invalid HTTP response.".to_string())
                    .and_then(|text| serde_json::from_str(&text).map_err(|_| "The browser returned an invalid HTTP response.".into())),
                Err(error) => Err(js_sys::Reflect::get(&error, &"message".into()).ok().and_then(|v| v.as_string())
                    .unwrap_or_else(|| "Browser HTTP request failed.".into())),
            };
            *request.reply.lock().unwrap() = Some(response);
            ACTIVE.with(|active| active.borrow_mut().retain(|(id, _)| *id != request.id));
            repaint();
        });
    }
}

#[cfg(feature = "single-thread")]
pub fn request(_: &str, _: &str, _: &[(&str, String)], _: &str, _: Duration) -> Result<Response, String> {
    Err("The assistant needs the hosted web version of Circuitville; this offline file has no network worker.".into())
}
#[cfg(not(feature = "single-thread"))]
pub fn request(method: &str, url: &str, headers: &[(&str, String)], body: &str, timeout: Duration) -> Result<Response, String> {
    if !wasm_thread::is_web_worker_thread() { return Err("API requests must run in the assistant worker.".into()); }
    let reply: Reply = Arc::new(Mutex::new(None));
    let cancel = Arc::new(AtomicBool::new(false));
    let request = Request {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed), method: method.into(), url: url.into(),
        headers: serde_json::to_string(headers).map_err(|_| "Invalid API request headers.".to_string())?,
        body: body.into(), timeout: timeout.as_millis().min(u32::MAX as u128) as u32,
        reply: reply.clone(), cancel: cancel.clone(),
    };
    QUEUE.lock().unwrap().push(request);
    let start = Instant::now();
    loop {
        if cancelled() {
            cancel.store(true, Ordering::Relaxed);
            return Err("Request cancelled.".into());
        }
        if let Some(response) = reply.lock().unwrap().take() { return response; }
        if start.elapsed() > timeout + Duration::from_secs(5) {
            cancel.store(true, Ordering::Relaxed);
            return Err("The API request timed out. Try again.".into());
        }
        wasm_thread::sleep(Duration::from_millis(10));
    }
}

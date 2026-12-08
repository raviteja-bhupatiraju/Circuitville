//! Test-only bindings. Excluded from the deployed release.
use std::sync::Arc;
use wasm_bindgen::prelude::*;
use crate::{mcp::Host, sim};

#[wasm_bindgen]
pub struct WebTestHost {
    host: Arc<Host>, chat: crate::ai::SharedChat,
    models: Arc<crate::platform::Mutex<Option<Result<Vec<crate::ai::ModelInfo>, String>>>>,
}
#[wasm_bindgen]
impl WebTestHost {
    pub fn configure(worker_url: String) {
        wasm_thread::Builder::new().worker_script_url(worker_url).set_default();
        super::http::start();
    }
    #[wasm_bindgen(constructor)]
    pub fn new() -> WebTestHost {
        let session = sim::shared();
        {
            let mut sim = session.lock().unwrap();
            sim.new_blank();
            sim.edit(|c| {
                let pi = c.add_component("rpi", 0.0, 0.0, None, Some("web_pi"), None).unwrap();
                c.add_component("button", 200.0, 100.0, None, Some("web_button"), None).unwrap();
                c.add_wire(&format!("{pi}.GPIO2"), "web_button.b");
                c.add_wire("web_button.a", &format!("{pi}.GND_9"));
            });
        }
        WebTestHost { host: Host::new(session), chat: Default::default(), models: Default::default() }
    }
    pub fn run(&self, code: &str) {
        self.host.sim.lock().unwrap().code = code.into();
        self.host.run();
    }
    pub fn stop(&self) { self.host.stop(); }
    pub fn press_button(&self, pressed: bool) {
        self.host.sim.lock().unwrap().set_state("web_button", "pressed", if pressed { 1.0 } else { 0.0 });
    }
    pub fn snapshot(&self) -> String {
        let mut sim = self.host.sim.lock().unwrap();
        sim.tick();
        serde_json::json!({
            "running": self.host.is_running(),
            "console": sim.console.iter().map(|l| l.text.as_str()).collect::<String>(),
            "high": sim.pins.get(&17).map(|p| p.level).unwrap_or(false),
            "state": format!("{:?}", sim.run_state),
        }).to_string()
    }
    pub fn upload_preserves_saved(&self) -> bool {
        let saved = crate::profile::default_root().join("saved/collision.circuitville");
        super::storage::write(&saved, b"keep the saved circuit").unwrap();
        super::storage::upload(&saved, b"not a circuit".to_vec());
        // Saving preferences must never turn an invalid upload into a replacement.
        super::storage::write(crate::profile::default_root().join("ui-test.json"), b"{}").unwrap();
        super::storage::init();
        super::storage::read(&saved).unwrap() == b"keep the saved circuit"
    }
    pub fn ai_start(&self, provider: &str, base_url: &str, key: &str, text: &str, mode: u8) {
        let settings = crate::ai::Settings { provider: provider.into(), base_url: base_url.into(), model: "mock".into(),
            mode: match mode { 1 => crate::ai::Mode::Build, 2 => crate::ai::Mode::Auto, _ => crate::ai::Mode::Teach } };
        crate::ai::save_settings(&settings);
        crate::ai::start_agent(self.host.clone(), self.chat.clone(), settings, key.into(), text.into());
    }
    pub fn ai_cancel(&self) { crate::ai::lock_chat(&self.chat).cancel = true; }
    pub fn ai_accept(&self) { crate::ai::accept_proposals(&self.host, &self.chat); }
    pub fn ai_models(&self, provider: &str, base_url: &str, key: &str) {
        let settings = crate::ai::Settings { provider: provider.into(), base_url: base_url.into(), model: "mock".into(), mode: crate::ai::Mode::Teach };
        let (models, key) = (self.models.clone(), key.to_string());
        *models.lock().unwrap() = None;
        wasm_thread::spawn(move || { *models.lock().unwrap() = Some(crate::ai::list_models(&settings, &key)); });
    }
    pub fn ai_snapshot(&self) -> String {
        let chat = crate::ai::lock_chat(&self.chat);
        let lines: Vec<_> = chat.lines.iter().map(|line| match line {
            crate::ai::Line::User(t) => serde_json::json!({"kind":"user","text":t}),
            crate::ai::Line::Assistant(t) => serde_json::json!({"kind":"assistant","text":t}),
            crate::ai::Line::Note(t) => serde_json::json!({"kind":"note","text":t}),
            crate::ai::Line::Error(t) => serde_json::json!({"kind":"error","text":t}),
        }).collect();
        let models = match self.models.lock().unwrap().as_ref() {
            None => serde_json::Value::Null,
            Some(Ok(list)) => serde_json::json!({"ids":list.iter().map(|m| m.id.as_str()).collect::<Vec<_>>()}),
            Some(Err(error)) => serde_json::json!({"error":error}),
        };
        serde_json::json!({"busy":chat.busy,"lines":lines,"proposals":chat.proposals.len(),"models":models,
            "parts":self.host.sim.lock().unwrap().circuit.components.len()}).to_string()
    }
    pub fn save_profile(&self) {
        let mut profiles = crate::profile::Profiles::load(crate::profile::default_root());
        let index = profiles.create("Web test", [52, 211, 153]);
        profiles.select(index);
        profiles.active_mut().unwrap().record("w1-1-light-it", 3, 1.0, 4, 0);
        profiles.save_all();
    }
}

thread_local! { static RUNNER: std::cell::RefCell<Option<eframe::WebRunner>> = const { std::cell::RefCell::new(None) }; }
pub(super) fn set_runner(runner: eframe::WebRunner) { RUNNER.with(|r| *r.borrow_mut() = Some(runner)); }
#[wasm_bindgen]
pub fn save_dialog_open() -> bool {
    RUNNER.with(|r| r.borrow().as_ref().and_then(|runner| runner.app_mut::<crate::ui::app::CircuitvilleApp>().map(|app| app.show_save)).unwrap_or(false))
}

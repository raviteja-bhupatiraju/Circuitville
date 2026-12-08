//! The MCP command layer.  EVERY operation the app can do (edit circuit, code, run, sim controls, projects, validation, docs)
//! is a tool here.  The in-app assistant is an in-process MCP client of this layer; external agents reach the same layer over
//! stdio (`circuitville --mcp`) or loopback HTTP (`http://127.0.0.1:8765/mcp` while the GUI is open).

use crate::model::Circuit;
use crate::runner::Runner;
use crate::sim::{RunState, Sim};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::io::Read;
use std::sync::Arc;
use crate::platform::Mutex;

pub struct Host {
    pub sim: Arc<Mutex<Sim>>,
    runner: Arc<Mutex<Runner>>,
    /// live program threads (shared with the Runner) + starts still being handed to a helper thread
    active: Arc<std::sync::atomic::AtomicUsize>,
    starting: Arc<std::sync::atomic::AtomicUsize>,
    /// bumped by every `stop`, so a start still waiting on a helper thread is cancelled by a later stop
    stop_gen: Arc<std::sync::atomic::AtomicU64>,
    ctx: Mutex<Option<egui::Context>>,
}

fn relock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn obj(props: Value, req: &[&str]) -> Value {
    json!({"type":"object","properties":props,"required":req})
}

const EXPLAIN: &str = "One short sentence for the learner: what this does and why.";

/// (name, description, input properties, required, mutates)
fn catalog_of_tools() -> Vec<(&'static str, &'static str, Value, Vec<&'static str>, bool)> {
    let ex = json!({"type":"string","description":EXPLAIN});
    let s = |d: &str| json!({"type":"string","description":d});
    let n = |d: &str| json!({"type":"number","description":d});
    vec![
        ("circuit_get", "The whole circuit: components (id, name, type, x, y, params) and wires.", json!({}), vec![], false),
        ("circuit_add_many", "Add several parts and wires in one step. components: [{key,type,x?,y?,params?}]; wires: [[\"key.port\",\"key.port\"]] where key is a new part's key or an existing component id (e.g. c1.GPIO17). Layout is automatic when x/y are omitted.",
            json!({"components":{"type":"array","items":{"type":"object","properties":{"key":{"type":"string"},"type":{"type":"string"},"x":{"type":"number"},"y":{"type":"number"},"params":{"type":"object"}},"required":["type"]}},"wires":{"type":"array","items":{"type":"array","items":{"type":"string"}}},"explain":ex.clone()}), vec!["components"], true),
        ("circuit_add", "Add one part. Returns its id.", json!({"type":s("part type id"),"x":n("x"),"y":n("y"),"params":{"type":"object"},"explain":ex.clone()}), vec!["type"], true),
        ("circuit_wire", "Connect two ports, e.g. a=\"c1.GPIO17\", b=\"r1.b\".", json!({"a":s("comp.port"),"b":s("comp.port"),"explain":ex.clone()}), vec!["a", "b"], true),
        ("circuit_remove", "Remove a component by id (its wires go too).", json!({"comp":s("component id"),"explain":ex.clone()}), vec!["comp"], true),
        ("circuit_remove_wire", "Remove the wire between two ports.", json!({"a":s("comp.port"),"b":s("comp.port"),"explain":ex.clone()}), vec!["a", "b"], true),
        ("circuit_set_param", "Change a part setting, e.g. comp=\"r1\", key=\"ohms\", value=330.", json!({"comp":s("id"),"key":s("param"),"value":{},"explain":ex.clone()}), vec!["comp", "key", "value"], true),
        ("circuit_move", "Move a part to x,y (world pixels, multiples of 20).", json!({"comp":s("id"),"x":n("x"),"y":n("y")}), vec!["comp", "x", "y"], true),
        ("circuit_flip", "Mirror a part left/right.", json!({"comp":s("id")}), vec!["comp"], true),
        ("circuit_tidy", "Auto-arrange all parts neatly.", json!({"explain":ex.clone()}), vec![], true),
        ("circuit_clear", "Remove everything (circuit only; code is kept).", json!({"explain":ex.clone()}), vec![], true),
        ("circuit_undo", "Undo the last edit.", json!({}), vec![], true),
        ("circuit_redo", "Redo.", json!({}), vec![], true),
        ("parts_search", "Search the part library by words; returns type ids, titles and ports.", json!({"query":s("words, e.g. 'servo' or 'light sensor'")}), vec!["query"], false),
        ("parts_describe", "Everything about one part type: ports, settings, sliders, summary, documentation.", json!({"type":s("part type id")}), vec!["type"], false),
        ("validate_get_problems", "Current problems (errors and warnings) with explanations and available fixes (by index).", json!({}), vec![], false),
        ("validate_apply_fix", "Apply the one-click fix of problem number `index` (from validate_get_problems).", json!({"index":n("problem index"),"explain":ex.clone()}), vec!["index"], true),
        ("code_get", "The Python program (main.py).", json!({}), vec![], false),
        ("code_set", "Replace the Python program (main.py). Prefer gpiozero.", json!({"code":s("full source"),"explain":ex.clone()}), vec!["code"], true),
        ("code_run", "Run the program, wait `seconds` real seconds (default 4) and return console output, run state and problems.", json!({"seconds":n("how long to wait")}), vec![], false),
        ("code_stop", "Stop the running program.", json!({}), vec![], false),
        ("console_get", "The console output so far.", json!({"last":n("only the last N lines")}), vec![], false),
        ("console_clear", "Clear the console.", json!({}), vec![], false),
        ("sim_set_input", "Press/toggle or move a slider on a part: comp, key (pressed, closed, light, temperature, distance, position, tilt_x, ...), value.", json!({"comp":s("id"),"key":s("state key"),"value":n("0/1 or number")}), vec!["comp", "key", "value"], false),
        ("sim_action", "Trigger a one-shot action on a part (e.g. rotary_encoder: cw, ccw, click; capacitor: discharge).", json!({"comp":s("id"),"name":s("action")}), vec!["comp", "name"], false),
        ("sim_clock", "Control simulated time: speed (0.1-10), paused (bool), step (seconds to advance while paused).", json!({"speed":n("x"),"paused":{"type":"boolean"},"step":n("seconds")}), vec![], false),
        ("sim_get_state", "Live state: every part's label/values/current, every used GPIO pin (mode, level, PWM, volts, mA), run state, sim time.", json!({}), vec![], false),
        ("sim_reset_damage", "Repair burnt LEDs and damaged pins.", json!({}), vec![], false),
        ("sim_get_i2c_log", "Recent I2C bus transactions.", json!({"last":n("N")}), vec![], false),
        ("project_list", "The guided projects (id, title, chapter, summary).", json!({"query":s("optional filter")}), vec![], false),
        ("project_open", "Open a guided project. finished=true loads the finished circuit, false starts empty.", json!({"id":s("project id"),"finished":{"type":"boolean"}}), vec!["id"], true),
        ("project_get_progress", "Steps of the open project with done flags.", json!({}), vec![], false),
        ("project_demo", "Start the scripted demo of the open project (and run its program).", json!({}), vec![], false),
        ("docs_get", "Read a documentation page: 'concepts/ohms-law' or 'components/led'. Call with no path to list.", json!({"path":s("doc path")}), vec![], false),
        ("app_new", "Start a fresh empty circuit with starter code.", json!({}), vec![], true),
    ]
}

impl Host {
    pub fn new(sim: Arc<Mutex<Sim>>) -> Arc<Host> {
        let runner = Runner::new();
        let active = runner.active_count();
        Arc::new(Host { sim, runner: Arc::new(Mutex::new(runner)), active, starting: Default::default(), stop_gen: Default::default(), ctx: Mutex::new(None) })
    }

    pub fn set_ctx(&self, c: egui::Context) {
        *relock(&self.ctx) = Some(c);
    }

    /// Lock-free: safe to call while holding the simulator lock (the UI does, every frame).
    pub fn is_running(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.active.load(SeqCst) > 0 || self.starting.load(SeqCst) > 0
    }

    /// Wait briefly for the simulator lock to be free. False means it stays taken, most likely by the calling thread
    /// itself (the UI calls run / stop from inside its frame while it holds the simulator).
    fn sim_free(&self) -> bool {
        for _ in 0..40 {
            match self.sim.try_lock() {
                Ok(_) | Err(std::sync::TryLockError::Poisoned(_)) => return true,
                Err(std::sync::TryLockError::WouldBlock) => crate::platform::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
        false
    }

    /// Start the program. Never deadlocks, even when the caller holds the simulator lock: then the start happens on a
    /// helper thread as soon as the lock is released.
    pub fn run(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        let ctx = relock(&self.ctx).clone();
        #[cfg(target_arch = "wasm32")]
        let ctx: Option<egui::Context> = None;
        if !cfg!(target_arch = "wasm32") && self.sim_free() {
            relock(&self.runner).start(&self.sim, ctx.as_ref());
            return;
        }
        use std::sync::atomic::Ordering::SeqCst;
        self.starting.fetch_add(1, SeqCst);
        #[cfg(not(target_arch = "wasm32"))]
        let gen = self.stop_gen.load(SeqCst);
        #[cfg(target_arch = "wasm32")]
        let gen = self.stop_gen.fetch_add(1, SeqCst) + 1;
        let (runner, sim, starting, stop_gen) = (self.runner.clone(), self.sim.clone(), self.starting.clone(), self.stop_gen.clone());
        crate::platform::thread::spawn(move || {
            let mut r = relock(&runner);
            if stop_gen.load(SeqCst) == gen {
                r.start(&sim, ctx.as_ref());
            }
            drop(r);
            starting.fetch_sub(1, SeqCst);
        });
    }

    /// Stop the program and wait for it to end (or, when the caller holds the simulator lock, ask it to stop and let a
    /// helper thread wait, instead of deadlocking).
    pub fn stop(&self) {
        let gen = self.stop_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        if !cfg!(target_arch = "wasm32") && self.sim_free() {
            relock(&self.runner).stop(&self.sim);
            return;
        }
        let (runner, sim, stop_gen) = (self.runner.clone(), self.sim.clone(), self.stop_gen.clone());
        crate::platform::thread::spawn(move || {
            let mut runner = relock(&runner);
            if !cfg!(target_arch = "wasm32") || stop_gen.load(std::sync::atomic::Ordering::SeqCst) == gen {
                runner.stop(&sim);
            }
        });
    }

    fn sim(&self) -> std::sync::MutexGuard<'_, Sim> {
        self.sim.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn tools(&self) -> Vec<Value> {
        catalog_of_tools()
            .into_iter()
            .map(|(name, desc, props, req, mutates)| json!({"name":name,"description":desc,"inputSchema":obj(props, &req),"annotations":{"readOnlyHint":!mutates}}))
            .collect()
    }

    pub fn is_mutating(name: &str) -> bool {
        catalog_of_tools().iter().any(|t| t.0 == name && t.4)
    }

    /// Several mutating calls as ONE undoable step.
    pub fn call_batch(&self, calls: &[(String, Value)]) -> Vec<Result<String, String>> {
        let mut s = self.sim();
        s.checkpoint();
        let mut out = vec![];
        for (n, a) in calls {
            out.push(self.apply_mutation(&mut s, n, a));
        }
        s.circuit_changed();
        out
    }

    /// Execute one tool. Mutating tools are undoable.
    pub fn call(&self, name: &str, a: &Value) -> Result<String, String> {
        if Self::is_mutating(name) && !matches!(name, "circuit_undo" | "circuit_redo" | "project_open" | "app_new") {
            let mut s = self.sim();
            s.checkpoint();
            let r = self.apply_mutation(&mut s, name, a);
            s.circuit_changed();
            return r;
        }
        self.call_other(name, a)
    }

    fn apply_mutation(&self, s: &mut Sim, name: &str, a: &Value) -> Result<String, String> {
        let mut code = s.code.clone();
        let r = match name {
            "validate_apply_fix" => {
                let i = a["index"].as_u64().unwrap_or(u64::MAX) as usize;
                let probs = s.problems();
                let fix = probs.get(i).and_then(|p| p.fix.clone()).ok_or("that problem has no fix (or the index is wrong)")?;
                match &fix.kind {
                    crate::problems::FixKind::InsertSeriesResistor { led, ohms } => crate::sim::insert_series_resistor(&mut s.circuit, led, *ohms as f64),
                    crate::problems::FixKind::FlipPart { comp } => {
                        let (ea, eb) = (format!("{comp}.anode"), format!("{comp}.cathode"));
                        for w in s.circuit.wires.values_mut() {
                            for e in [&mut w.a, &mut w.b] {
                                if *e == ea { *e = eb.clone() } else if *e == eb { *e = ea.clone() }
                            }
                        }
                    }
                }
                Ok(format!("applied: {}", fix.label))
            }
            _ => apply_mut(&mut s.circuit, &mut code, name, a),
        };
        if name == "code_set" {
            s.code = code;
        }
        r
    }

    fn call_other(&self, name: &str, a: &Value) -> Result<String, String> {
        let st = |k: &str| a.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let num = |k: &str| a.get(k).and_then(|v| v.as_f64());
        match name {
            "circuit_undo" => {
                self.sim().undo();
                Ok("undone".into())
            }
            "circuit_redo" => {
                self.sim().redo();
                Ok("redone".into())
            }
            "app_new" => {
                self.stop();
                self.sim().new_blank();
                Ok("new empty circuit".into())
            }
            "circuit_get" => {
                let s = self.sim();
                Ok(serde_json::to_string(&json!({"components": s.circuit.components.values().map(|c| json!({"id":c.id,"name":c.name,"type":c.ty,"x":c.x,"y":c.y,"flip":c.flip,"params":c.params})).collect::<Vec<_>>(),
                    "wires": s.circuit.wires.values().map(|w| json!([w.a, w.b])).collect::<Vec<_>>()})).unwrap())
            }
            "parts_search" => Ok(parts_search(&st("query"))),
            "parts_describe" => {
                let d = crate::catalog::part(&st("type")).ok_or("unknown part type")?;
                let doc = crate::catalog::doc(&format!("components/{}", d.ty)).unwrap_or("");
                Ok(serde_json::to_string(&json!({"type":d.ty,"title":d.title,"category":d.category,"summary":d.summary,
                    "ports":d.ports.iter().map(|p| json!({"name":p.name,"label":p.label,"kind":p.kind,"required":p.required})).collect::<Vec<_>>(),
                    "params":d.params,"param_options":d.param_options,"sliders":d.controls.iter().map(|c| json!({"key":c.key,"label":c.label,"min":c.min,"max":c.max,"unit":c.unit})).collect::<Vec<_>>(),
                    "actions":d.actions.iter().map(|x| x.name.clone()).collect::<Vec<_>>(),"interactive":d.interactive,"simulated":crate::parts::is_simulated(d),"doc":doc})).unwrap())
            }
            "validate_get_problems" => Ok(problems_json(&self.sim())),
            "code_get" => Ok(self.sim().code.clone()),
            "console_get" => {
                let s = self.sim();
                let n = num("last").unwrap_or(500.0) as usize;
                let v: Vec<String> = s.console.iter().map(|l| l.text.trim_end().to_string()).collect();
                Ok(v[v.len().saturating_sub(n)..].join("\n"))
            }
            "console_clear" => {
                self.sim().console.clear();
                Ok("cleared".into())
            }
            "code_run" => {
                self.run();
                let secs = num("seconds").unwrap_or(4.0).clamp(0.5, 20.0);
                let end = crate::platform::time::Instant::now() + std::time::Duration::from_secs_f64(secs);
                while crate::platform::time::Instant::now() < end && self.is_running() {
                    #[cfg(target_arch = "wasm32")]
                    if crate::web::http::cancelled() {
                        self.stop();
                        return Err("Cancelled by the learner.".into());
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    crate::platform::thread::sleep(std::time::Duration::from_millis(50));
                    #[cfg(target_arch = "wasm32")]
                    crate::platform::thread::sleep(std::time::Duration::from_millis(10));
                }
                let s = self.sim();
                let out: Vec<String> = s.console.iter().map(|l| l.text.trim_end().to_string()).collect();
                Ok(format!("run state: {:?}\nconsole:\n{}\nproblems:\n{}", s.run_state, out.join("\n"), problems_text(&s)))
            }
            "code_stop" => {
                self.stop();
                Ok("stopped".into())
            }
            "sim_set_input" => {
                let (id, key) = (st("comp"), st("key"));
                let mut s = self.sim();
                if !s.circuit.components.contains_key(&id) {
                    return Err(format!("no component '{id}'"));
                }
                s.set_state(&id, &key, num("value").unwrap_or(0.0));
                Ok("set".into())
            }
            "sim_action" => {
                let id = st("comp");
                let mut s = self.sim();
                if !s.circuit.components.contains_key(&id) {
                    return Err(format!("no component '{id}'"));
                }
                s.do_action(&id, &st("name"));
                Ok("started".into())
            }
            "sim_clock" => {
                let mut s = self.sim();
                if let Some(v) = num("speed") {
                    s.clock.set_speed(v.clamp(0.1, 10.0));
                }
                if let Some(p) = a.get("paused").and_then(|v| v.as_bool()) {
                    s.clock.set_paused(p);
                }
                if let Some(d) = num("step") {
                    s.clock.step(d.clamp(0.0, 10.0));
                }
                Ok(format!("t={:.3}s speed={} paused={}", s.clock.now(), s.clock.speed, s.clock.paused))
            }
            "sim_get_state" => Ok(state_json(&self.sim())),
            "sim_reset_damage" => {
                self.sim().reset_damage();
                Ok("repaired".into())
            }
            "sim_get_i2c_log" => {
                let s = self.sim();
                let n = num("last").unwrap_or(30.0) as usize;
                let l: Vec<Value> = s.i2c.log.iter().rev().take(n).map(|e| json!({"t":e.t,"addr":format!("0x{:02x}",e.addr),"write":e.write,"read":e.read,"device":e.dev,"ack":e.ok})).collect();
                Ok(serde_json::to_string(&l).unwrap())
            }
            "project_list" => {
                let q = st("query").to_lowercase();
                let v: Vec<Value> = crate::project::all().iter().filter(|p| q.is_empty() || format!("{} {} {}", p.title, p.summary, p.chapter).to_lowercase().contains(&q)).map(|p| json!({"id":p.id,"title":p.title,"chapter":p.chapter,"summary":p.summary,"needs_pi":p.pi})).collect();
                Ok(serde_json::to_string(&v).unwrap())
            }
            "project_open" => {
                let p = crate::project::find(&st("id")).ok_or("unknown project id (see project_list)")?;
                self.stop();
                let finished = a.get("finished").and_then(|v| v.as_bool()).unwrap_or(true);
                let mut s = self.sim();
                s.open_project(p.clone());
                if !finished {
                    let code = s.code.clone();
                    s.load_circuit(Circuit::default());
                    s.code = code;
                }
                Ok(format!("opened '{}'. Steps: {}", p.title, p.steps.iter().map(|x| x.title.clone()).collect::<Vec<_>>().join(" | ")))
            }
            "project_get_progress" => {
                let s = self.sim();
                let Some(p) = &s.project else { return Err("no project open".into()) };
                Ok(serde_json::to_string(&p.steps.iter().enumerate().map(|(i, x)| json!({"step":x.title,"text":x.text,"done":s.step_done.get(i).copied().unwrap_or(false)})).collect::<Vec<_>>()).unwrap())
            }
            "project_demo" => {
                let pi = {
                    let mut s = self.sim();
                    s.start_demo();
                    s.project.as_ref().map(|p| p.pi).unwrap_or(false)
                };
                if pi {
                    self.run();
                }
                Ok("demo started".into())
            }
            "docs_get" => {
                let p = st("path");
                if p.is_empty() {
                    let mut names = vec![];
                    if let Some(d) = crate::catalog::ASSETS.get_dir("docs/concepts") {
                        for f in d.files() {
                            names.push(format!("concepts/{}", f.path().file_stem().unwrap().to_string_lossy()));
                        }
                    }
                    return Ok(names.join("\n"));
                }
                crate::catalog::doc(&p).map(|s| s.to_string()).ok_or_else(|| "no such page".into())
            }
            _ => Err(format!("unknown tool '{name}'")),
        }
    }

    /// MCP JSON-RPC 2.0 entry point. Returns None for notifications.
    pub fn handle_rpc(&self, req: &Value) -> Option<Value> {
        let id = req.get("id").cloned();
        let method = req["method"].as_str().unwrap_or("");
        let reply = |result: Value| id.clone().map(|i| json!({"jsonrpc":"2.0","id":i,"result":result}));
        let err = |code: i64, msg: String| id.clone().map(|i| json!({"jsonrpc":"2.0","id":i,"error":{"code":code,"message":msg}}));
        match method {
            "initialize" => reply(json!({"protocolVersion":"2025-03-26","capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"circuitville","version":env!("CARGO_PKG_VERSION")},
                "instructions":"Circuitville: build Raspberry Pi circuits and run gpiozero code. Start with circuit_get and sim_get_state; use parts_search before adding unfamiliar parts."})),
            "ping" => reply(json!({})),
            "tools/list" => reply(json!({"tools": self.tools()})),
            "tools/call" => {
                let name = req["params"]["name"].as_str().unwrap_or("");
                let args = req["params"].get("arguments").cloned().unwrap_or(json!({}));
                let (text, is_error) = match self.call(name, &args) {
                    Ok(t) => (t, false),
                    Err(e) => (e, true),
                };
                reply(json!({"content":[{"type":"text","text":text}],"isError":is_error}))
            }
            m if m.starts_with("notifications/") => None,
            _ => err(-32601, format!("method not found: {method}")),
        }
    }

    // ---------------------------------------------------------------------------- transports
    /// Newline-delimited JSON-RPC on stdin/stdout (for `circuitville --mcp`).
    pub fn serve_stdio(self: &Arc<Self>) {
        let stdin = std::io::stdin();
        let mut out = std::io::stdout();
        for line in stdin.lock().lines().map_while(Result::ok) {
            if line.trim().is_empty() {
                continue;
            }
            let resp = match serde_json::from_str::<Value>(&line) {
                Ok(v) => self.handle_rpc(&v),
                Err(e) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}})),
            };
            if let Some(r) = resp {
                let _ = writeln!(out, "{r}");
                let _ = out.flush();
            }
        }
    }

    /// Loopback-only HTTP endpoint (POST /mcp). Rejects non-loopback Host headers and any browser Origin.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn serve_http(self: &Arc<Self>, port: u16) -> bool {
        let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) else { return false };
        let host = self.clone();
        crate::platform::thread::spawn(move || {
            for stream in listener.incoming() {
                let stream = match stream {
                    Ok(s) => s,
                    Err(_) => {
                        // e.g. out of file handles: back off instead of spinning on the error
                        crate::platform::thread::sleep(std::time::Duration::from_millis(50));
                        continue;
                    }
                };
                let h = host.clone();
                let _ = crate::platform::thread::Builder::new().name("circuitville-mcp-http".into()).spawn(move || {
                    let _ = handle_http(&h, stream);
                });
            }
        });
        true
    }
}

/// Is this Host header (`name[:port]`) exactly a loopback name? (`localhost.evil.example` is not.)
#[cfg(any(test, not(target_arch = "wasm32")))]
fn loopback_host(h: &str) -> bool {
    let h = h.trim();
    let name = if let Some(rest) = h.strip_prefix('[') {
        match rest.split_once(']') {
            Some((n, tail)) if tail.is_empty() || (tail.starts_with(':') && tail[1..].chars().all(|c| c.is_ascii_digit())) => n,
            _ => return false,
        }
    } else {
        match h.split_once(':') {
            Some((n, port)) if port.chars().all(|c| c.is_ascii_digit()) => n,
            Some(_) => return false,
            None => h,
        }
    };
    matches!(name, "127.0.0.1" | "localhost" | "::1")
}

#[cfg(not(target_arch = "wasm32"))]
fn handle_http(host: &Arc<Host>, mut stream: std::net::TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;
    if !stream.peer_addr().map(|a| a.ip().is_loopback()).unwrap_or(false) {
        return Ok(());
    }
    let mut buf = vec![];
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = p + 4;
            break;
        }
        if buf.len() > 65536 {
            return Ok(());
        }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let lower = head.to_lowercase();
    let hv = |k: &str| lower.lines().find_map(|l| l.strip_prefix(&format!("{k}:")).map(|v| v.trim().to_string()));
    let respond = |stream: &mut std::net::TcpStream, code: &str, body: &str| -> std::io::Result<()> {
        write!(stream, "HTTP/1.1 {code}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
    };
    let hostname = hv("host").unwrap_or_default();
    if !loopback_host(&hostname) || hv("origin").is_some() {
        return respond(&mut stream, "403 Forbidden", "{\"error\":\"forbidden\"}");
    }
    let target = head.lines().next().unwrap_or("").split_whitespace().take(2).collect::<Vec<_>>();
    if target != ["POST", "/mcp"] {
        return respond(&mut stream, "404 Not Found", "{\"error\":\"POST JSON-RPC to /mcp\"}");
    }
    let len: usize = hv("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > 4_000_000 {
        return respond(&mut stream, "413 Payload Too Large", "{\"error\":\"request too large\"}");
    }
    while buf.len() < header_end + len {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body = &buf[header_end..buf.len().min(header_end + len)];
    let out = match serde_json::from_slice::<Value>(body) {
        Ok(v) => host.handle_rpc(&v).map(|r| r.to_string()),
        Err(e) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {e}")}}).to_string()),
    };
    match out {
        Some(b) => respond(&mut stream, "200 OK", &b),
        None => write!(stream, "HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"),
    }
}

// ------------------------------------------------------------------------------------------------ helpers
fn resolve(map: &std::collections::HashMap<String, String>, ep: &str) -> String {
    match ep.split_once('.') {
        Some((k, p)) => format!("{}.{}", map.get(k).map(|s| s.as_str()).unwrap_or(k), p),
        None => ep.to_string(),
    }
}

/// A canvas coordinate from a tool argument: finite and within a sane range (1e300 would become an infinite f32).
fn coord(v: f64) -> f32 {
    if v.is_finite() { v.clamp(-100_000.0, 100_000.0) as f32 } else { 0.0 }
}

/// Apply one mutating tool to the circuit / code.
pub fn apply_mut(c: &mut Circuit, code: &mut String, name: &str, a: &Value) -> Result<String, String> {
    let s = |k: &str| a.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match name {
        "circuit_add_many" => {
            let mut map = std::collections::HashMap::new();
            let mut added = vec![];
            let mut needs_tidy = false;
            for comp in a.get("components").and_then(|v| v.as_array()).ok_or("components must be a list")? {
                let ty = comp.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if crate::catalog::part(ty).is_none() && ty != "rpi" {
                    return Err(format!("unknown part type '{ty}'. Use parts_search to find valid types."));
                }
                let (x, y) = (comp.get("x").and_then(|v| v.as_f64()).filter(|v| v.is_finite()), comp.get("y").and_then(|v| v.as_f64()).filter(|v| v.is_finite()));
                needs_tidy |= x.is_none() || y.is_none();
                let id = c.add_component(ty, coord(x.unwrap_or(0.0)), coord(y.unwrap_or(0.0)), comp.get("params").and_then(|v| v.as_object()), None, None).ok_or("could not add part")?;
                if let Some(k) = comp.get("key").and_then(|v| v.as_str()) {
                    map.insert(k.to_string(), id.clone());
                }
                added.push(format!("{} = {}", c.components[&id].name, id));
            }
            let mut wired = 0;
            let mut errs = vec![];
            for w in a.get("wires").and_then(|v| v.as_array()).unwrap_or(&vec![]) {
                let (Some(x), Some(y)) = (w.get(0).and_then(|v| v.as_str()), w.get(1).and_then(|v| v.as_str())) else { continue };
                let (x, y) = (resolve(&map, x), resolve(&map, y));
                if c.add_wire(&x, &y).is_some() { wired += 1 } else { errs.push(format!("{x} -> {y}")) }
            }
            if needs_tidy {
                crate::layout::tidy(c);
            }
            let mut out = format!("Added {}. Wired {wired}.", added.join(", "));
            if !errs.is_empty() {
                out.push_str(&format!(" Could not wire (bad port name or duplicate): {}", errs.join("; ")));
            }
            Ok(out)
        }
        "circuit_add" => {
            let ty = s("type");
            if crate::catalog::part(&ty).is_none() {
                return Err(format!("unknown part type '{ty}'"));
            }
            if !crate::settings::get().show_unsimulated && !crate::catalog::part(&ty).map(crate::parts::is_simulated).unwrap_or(true) {
                return Err(format!("'{ty}' is not simulated yet, so it would not do anything. Use parts_search to find a part that works."));
            }
            let id = c.add_component(&ty, coord(a["x"].as_f64().unwrap_or(0.0)), coord(a["y"].as_f64().unwrap_or(0.0)), a.get("params").and_then(|v| v.as_object()), None, None).ok_or("could not add")?;
            Ok(format!("added {} (id {id})", c.components[&id].name))
        }
        "circuit_wire" => c.add_wire(&s("a"), &s("b")).map(|id| format!("wire {id} added")).ok_or_else(|| "could not wire: check both port names (comp.port) exist, differ and are not already wired".into()),
        "circuit_remove" => {
            let id = s("comp");
            if !c.components.contains_key(&id) {
                return Err(format!("no component '{id}'"));
            }
            c.remove_component(&id);
            Ok(format!("removed {id}"))
        }
        "circuit_remove_wire" => {
            let (x, y) = (s("a"), s("b"));
            let before = c.wires.len();
            c.wires.retain(|_, w| !((w.a == x && w.b == y) || (w.a == y && w.b == x)));
            if c.wires.len() < before { Ok("wire removed".into()) } else { Err("no such wire".into()) }
        }
        "circuit_set_param" => {
            let id = s("comp");
            let comp = c.components.get_mut(&id).ok_or_else(|| format!("no component '{id}'"))?;
            comp.params.insert(s("key"), a.get("value").cloned().unwrap_or(Value::Null));
            Ok(format!("{id}.{} set", s("key")))
        }
        "circuit_move" => {
            let comp = c.components.get_mut(&s("comp")).ok_or("no such component")?;
            comp.x = (coord(a["x"].as_f64().unwrap_or(0.0)) / 20.0).round() * 20.0;
            comp.y = (coord(a["y"].as_f64().unwrap_or(0.0)) / 20.0).round() * 20.0;
            Ok("moved".into())
        }
        "circuit_flip" => {
            let comp = c.components.get_mut(&s("comp")).ok_or("no such component")?;
            comp.flip = !comp.flip;
            Ok("mirrored".into())
        }
        "circuit_tidy" => {
            crate::layout::tidy(c);
            Ok("tidied".into())
        }
        "circuit_clear" => {
            c.components.clear();
            c.wires.clear();
            Ok("cleared".into())
        }
        "code_set" => {
            *code = s("code");
            Ok(format!("code replaced ({} lines)", code.lines().count()))
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

pub fn parts_search(q: &str) -> String {
    let toks: Vec<String> = q.to_lowercase().split_whitespace().map(|s| s.to_string()).collect();
    let mut out = vec![];
    let show_all = crate::settings::get().show_unsimulated;
    for d in crate::catalog::catalog().parts.values().filter(|d| show_all || crate::parts::is_simulated(d)) {
        let hay = format!("{} {} {} {} {}", d.title, d.keywords.join(" "), d.category, d.ty, d.summary).to_lowercase();
        if toks.iter().all(|t| hay.contains(t)) {
            out.push(format!("{} — {} [{}] ports: {}", d.ty, d.title, d.category, d.ports.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")));
        }
        if out.len() >= 15 {
            break;
        }
    }
    if out.is_empty() { "no match".into() } else { out.join("\n") }
}

pub fn problems_text(sim: &Sim) -> String {
    let p = sim.problems();
    if p.is_empty() {
        return "No problems.".into();
    }
    p.iter().enumerate().map(|(i, x)| format!("#{i} [{}] {}: {} (why: {}){}", if x.severity == crate::problems::Sev::Error { "error" } else { "warning" }, x.code, x.message, x.why, x.fix.as_ref().map(|f| format!(" FIX: {}", f.label)).unwrap_or_default())).collect::<Vec<_>>().join("\n")
}

fn problems_json(sim: &Sim) -> String {
    problems_text(sim)
}

pub fn state_json(sim: &Sim) -> String {
    let mut parts = serde_json::Map::new();
    let mut pins = serde_json::Map::new();
    if let Some(ev) = &sim.eval {
        for (id, l) in &ev.comps {
            let name = sim.circuit.components.get(id).map(|c| c.name.clone()).unwrap_or_default();
            let vals: serde_json::Map<String, Value> = l.vals.iter().map(|(k, v)| ((*k).to_string(), match v { crate::parts::V::F(x) => json!(x), crate::parts::V::B(b) => json!(b), crate::parts::V::S(s) => json!(s) })).collect();
            parts.insert(id.clone(), json!({"name":name,"label":l.label,"lit":l.lit,"burnt":l.burnt,"current_ma":l.current_ma,"values":vals}));
        }
        for (b, p) in &ev.pins {
            if sim.claimed.contains(b) || sim.pins.contains_key(b) {
                pins.insert(format!("GPIO{b}"), json!({"mode":if p.st.out {"out"} else {"in"},"level":p.read,"duty":p.st.duty,"freq":p.st.freq,"volts":p.v,"current_ma":p.current_ma,"damaged":p.st.damaged}));
            }
        }
    }
    serde_json::to_string(&json!({"run_state":format!("{:?}", sim.run_state),"time_s":sim.clock.now(),"parts":parts,"pins":pins,"lcd":sim.i2c.lcds.iter().map(|(k,l)| (k.clone(), json!([l.row_text(0), l.row_text(1)]))).collect::<serde_json::Map<_,_>>(),
        "project_steps_done":sim.step_done.iter().filter(|d| **d).count()})).unwrap()
}

pub fn state_text(sim: &Sim) -> String {
    let comps: Vec<String> = sim.circuit.components.values().map(|x| format!("{} ({}) type={} params={}", x.id, x.name, x.ty, serde_json::to_string(&x.params).unwrap_or_default())).collect();
    let wires: Vec<String> = sim.circuit.wires.values().map(|w| format!("{} - {}", w.a, w.b)).collect();
    let console: Vec<&str> = sim.console.iter().rev().take(10).map(|l| l.text.trim_end()).collect();
    format!("## Project state\nComponents:\n{}\nWires:\n{}\nProblems:\n{}\nCode (main.py):\n```python\n{}\n```\nConsole (newest first):\n{}\nRun state: {:?}",
        if comps.is_empty() { "(empty)".into() } else { comps.join("\n") }, if wires.is_empty() { "(none)".into() } else { wires.join("\n") },
        problems_text(sim), sim.code, console.join("\n"), sim.run_state)
}

pub fn _unused(_: RunState) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_header_must_be_exactly_loopback() {
        for ok in ["127.0.0.1:8765", "localhost:8765", "localhost", "[::1]:8765", "127.0.0.1"] {
            assert!(loopback_host(ok), "{ok}");
        }
        for bad in ["localhost.evil.example", "127.0.0.1.nip.io:8765", "evil.example", "", "[::1]x", "localhost:80x"] {
            assert!(!loopback_host(bad), "{bad}");
        }
    }

    /// The UI calls `run` / `stop` / `is_running` while it holds the simulator lock: none of them may deadlock.
    #[test]
    fn run_and_stop_while_holding_the_sim_lock() {
        let sim = crate::sim::shared();
        let host = Host::new(sim.clone());
        {
            let mut g = sim.lock().unwrap();
            g.code = "from time import sleep\nwhile True:\n    sleep(0.01)\n".into();
            host.run();
            assert!(host.is_running());
            host.stop();
            let _ = host.is_running();
            drop(g);
        }
        let t = crate::platform::time::Instant::now();
        // the stop came after the run, so the program must not be left running
        while host.is_running() && t.elapsed().as_secs() < 10 {
            crate::platform::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!host.is_running());
        // and a normal run / stop still works afterwards
        host.run();
        assert!(host.is_running());
        host.stop();
        assert!(!host.is_running());
    }

    #[test]
    fn malformed_http_requests_get_an_answer() {
        let sim = crate::sim::shared();
        let host = Host::new(sim);
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        assert!(host.serve_http(port));
        let ask = |req: &[u8]| -> String {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
            s.write_all(req).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        assert!(ask(b"POST /mcp HTTP/1.1\r\nHost: localhost.evil.example\r\nContent-Length: 2\r\n\r\n{}").starts_with("HTTP/1.1 403"));
        assert!(ask(b"GET /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").starts_with("HTTP/1.1 404"));
        assert!(ask(b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 99999999\r\n\r\n").starts_with("HTTP/1.1 413"));
        let r = ask(b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 4\r\n\r\n\"ab\\");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let body = r.split("\r\n\r\n").nth(1).unwrap();
        assert!(serde_json::from_str::<Value>(body).is_ok(), "{body}");
        let r = ask(b"POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:1\r\nContent-Length: 40\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}");
        assert!(r.contains("\"result\""), "{r}");
    }
}

#[cfg(target_arch = "wasm32")]
impl Host {
    pub fn serve_http(self: &Arc<Self>, _port: u16) -> bool { false }
}

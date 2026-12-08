//! In-app AI assistant: provider adapters (Anthropic Messages + OpenAI-compatible chat), tools that edit the project through
//! the same model the UI uses, and the agent loop.  Teach mode turns edits into proposals the learner accepts.
//! API keys live in memory (or the provider's environment variable) only: never in files, projects or tools.

use crate::mcp::Host;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use crate::platform::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mode {
    Teach,
    Build,
    Auto,
}

pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub anthropic: bool,
    pub base_url: &'static str,
    pub model: &'static str,
    pub key_env: &'static str,
    pub needs_key: bool,
    pub key_url: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "anthropic", label: "Anthropic (Claude)", anthropic: true, base_url: "https://api.anthropic.com", model: "claude-sonnet-5-5", key_env: "ANTHROPIC_API_KEY", needs_key: true, key_url: "https://console.anthropic.com/settings/keys" },
    Preset { id: "openai", label: "OpenAI", anthropic: false, base_url: "https://api.openai.com/v1", model: "gpt-4.1", key_env: "OPENAI_API_KEY", needs_key: true, key_url: "https://platform.openai.com/api-keys" },
    Preset { id: "google", label: "Google (Gemini)", anthropic: false, base_url: "https://generativelanguage.googleapis.com/v1beta/openai", model: "gemini-2.5-flash", key_env: "GEMINI_API_KEY", needs_key: true, key_url: "https://aistudio.google.com/apikey" },
    Preset { id: "openrouter", label: "OpenRouter", anthropic: false, base_url: "https://openrouter.ai/api/v1", model: "openrouter/free", key_env: "OPENROUTER_API_KEY", needs_key: true, key_url: "https://openrouter.ai/keys" },
    Preset { id: "mistral", label: "Mistral", anthropic: false, base_url: "https://api.mistral.ai/v1", model: "mistral-large-latest", key_env: "MISTRAL_API_KEY", needs_key: true, key_url: "https://console.mistral.ai/api-keys" },
    Preset { id: "ollama", label: "Ollama (local)", anthropic: false, base_url: "http://localhost:11434/v1", model: "llama3.1", key_env: "", needs_key: false, key_url: "https://ollama.com/download" },
    Preset { id: "lmstudio", label: "LM Studio (local)", anthropic: false, base_url: "http://localhost:1234/v1", model: "", key_env: "", needs_key: false, key_url: "https://lmstudio.ai" },
    Preset { id: "custom", label: "Other OpenAI-compatible endpoint", anthropic: false, base_url: "", model: "", key_env: "", needs_key: false, key_url: "" },
];

pub const SYSTEM_PROMPT: &str = "You are Circuitville's assistant, helping a young learner build Raspberry Pi GPIO projects in a simulator.\n\n\
How to behave\n- Explain what you do and why in plain, friendly language. Define any electronics word you use. Keep answers short.\n\
- Stay on the learner's project. Politely decline unrelated requests.\n- Teach, don't just do: say what a part is for, and what to try next.\n\
- Never claim you did something you did not. In Teach mode your edits are only PROPOSALS: the learner must press Accept. Say so.\n\n\
How to work\n- You see the current circuit, problems, code and console in the \"Project state\" block. Use the tools to change it.\n\
- Prefer circuit_add_many to add several parts and their wires in one step. Give each new part a short `key`; wires are [\"key.port\", \"key.port\"]. Pi pins are written like c1.GPIO17, c1.GND_6, c1.3V3_1, c1.5V_2 (use the Pi's real id from the state).\n\
- Always pass a short `explain` string with each edit, written for the learner.\n\
- Every LED needs a series resistor (about 330 ohms on 3.3 V). GPIO pins are 3.3 V only: never connect 5 V to a GPIO.\n\
- After editing, check validate_get_problems and fix or explain anything wrong. Use code_set for the Python code (gpiozero is preferred).\n\
- In Auto mode carry the whole task through: run the code, read the console and problems, fix, and stop only when done or blocked.\n\
- Use parts_search / parts_describe to find part type ids and ports before adding unfamiliar parts. You can do everything the app can: edit, run, press buttons (sim_set_input), read live values (sim_get_state), open guided projects, read the docs. Never ask for, repeat or store API keys.";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub mode: Mode,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { provider: "anthropic".into(), model: String::new(), base_url: String::new(), mode: Mode::Teach }
    }
}

fn settings_path() -> Option<std::path::PathBuf> {
    Some(crate::profile::default_root().join("ai.json"))
}

pub fn load_settings() -> Settings {
    settings_path().and_then(|p| crate::storage::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_settings(s: &Settings) {
    if let (Some(p), Ok(j)) = (settings_path(), serde_json::to_string_pretty(s)) {
        let _ = crate::profile::write_atomic(&p, j);
    }
}

pub fn preset(id: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[0])
}

// ------------------------------------------------------------------------------------------------ model lists
/// One model a provider offers, for the searchable model picker.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    /// a friendlier name when the provider gives one
    pub name: String,
    /// costs nothing to use (known for OpenRouter; local servers are always free)
    pub free: bool,
    /// whether the model can call tools, when the provider says (the Assistant needs tools to build circuits)
    pub tools: Option<bool>,
}

/// Ask the provider which models it offers (`GET /models`). OpenRouter answers without a key; the others need one.
#[cfg(not(target_arch = "wasm32"))]
pub fn list_models(settings: &Settings, session_key: &str) -> Result<Vec<ModelInfo>, String> {
    let conf = conf_for(settings, session_key);
    let p = preset(&settings.provider);
    if conf.base_url.is_empty() {
        return Err("set the Base URL first".into());
    }
    if conf.key.is_empty() && p.needs_key && p.id != "openrouter" {
        return Err("add your API key to see this provider's models".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(20)).build();
    let base = conf.base_url.trim_end_matches('/');
    let req = if conf.anthropic {
        agent.get(&format!("{base}/v1/models?limit=1000")).set("x-api-key", &conf.key).set("anthropic-version", "2023-06-01")
    } else {
        let r = agent.get(&format!("{base}/models"));
        if conf.key.is_empty() { r } else { r.set("authorization", &format!("Bearer {}", conf.key)) }
    };
    let v: Value = match req.call() {
        Ok(r) => r.into_json().map_err(|e| format!("unexpected answer: {e}"))?,
        Err(ureq::Error::Status(401 | 403, _)) => return Err("the provider rejected the API key".into()),
        Err(ureq::Error::Status(code, _)) => return Err(format!("the provider answered {code}")),
        Err(e) => return Err(format!("could not reach {base}: {e}")),
    };
    parse_model_list(&v, p)
}

fn parse_model_list(v: &Value, p: &Preset) -> Result<Vec<ModelInfo>, String> {
    let local = !p.needs_key && p.id != "custom";
    let list = v["data"].as_array().or_else(|| v["models"].as_array()).ok_or("the provider sent no model list")?;
    let mut out: Vec<ModelInfo> = list
        .iter()
        .filter_map(|m| {
            // Google's OpenAI-compatible list names models "models/gemini-..."; the chat endpoint wants the bare name
            let id = m["id"].as_str().or_else(|| m["name"].as_str())?.trim_start_matches("models/").to_string();
            let name = m["display_name"].as_str().or_else(|| m["name"].as_str()).unwrap_or(&id).to_string();
            let price = |k: &str| m["pricing"][k].as_str().and_then(|x| x.parse::<f64>().ok());
            let free = local || id.ends_with(":free") || (price("prompt") == Some(0.0) && price("completion") == Some(0.0));
            let tools = m["supported_parameters"].as_array().map(|a| a.iter().any(|x| x.as_str() == Some("tools")));
            Some(ModelInfo { id, name, free, tools })
        })
        .collect();
    out.sort_by(|a, b| b.free.cmp(&a.free).then_with(|| a.id.to_lowercase().cmp(&b.id.to_lowercase())));
    out.dedup_by(|a, b| a.id == b.id);
    Ok(out)
}

/// Models matching what the user typed (any part of the id or name, any case), for the picker.
pub fn filter_models<'a>(all: &'a [ModelInfo], query: &str, free_only: bool) -> Vec<&'a ModelInfo> {
    let q = query.trim().to_lowercase();
    all.iter()
        .filter(|m| m.tools != Some(false))
        .filter(|m| !free_only || m.free)
        .filter(|m| q.is_empty() || m.id.to_lowercase().contains(&q) || m.name.to_lowercase().contains(&q))
        .collect()
}

// ------------------------------------------------------------------------------------------------ transcript
#[derive(Clone, Debug)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Clone, Debug)]
pub enum Msg {
    User(String),
    Assistant { text: String, calls: Vec<Call> },
    Results(Vec<(String, String, String)>), // (call id, tool name, result text)
}

#[derive(Clone, Debug)]
pub struct Proposal {
    pub name: String,
    pub args: Value,
    pub explain: String,
}

#[derive(Clone, Debug)]
pub enum Line {
    User(String),
    Assistant(String),
    Note(String),
    Error(String),
}

#[derive(Default)]
pub struct Chat {
    pub transcript: Vec<Msg>,
    pub lines: Vec<Line>,
    pub busy: bool,
    pub cancel: bool,
    pub proposals: Vec<Proposal>,
}

pub type SharedChat = Arc<Mutex<Chat>>;

/// Lock the chat even if a thread panicked while holding it (a poisoned lock must not take the whole UI down with it).
pub fn lock_chat(chat: &SharedChat) -> std::sync::MutexGuard<'_, Chat> {
    chat.lock().unwrap_or_else(|e| e.into_inner())
}

/// Clears `busy` when the agent thread ends, however it ends (also on a panic), so the chat never stays stuck on "thinking".
struct BusyGuard(SharedChat);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        let mut c = lock_chat(&self.0);
        if std::thread::panicking() {
            c.lines.push(Line::Error("The assistant stopped because of an internal error.".into()));
        }
        c.busy = false;
    }
}

// ------------------------------------------------------------------------------------------------ providers
pub struct Conf {
    pub anthropic: bool,
    pub base_url: String,
    pub model: String,
    pub key: String,
}

pub fn conf_for(s: &Settings, session_key: &str) -> Conf {
    let p = preset(&s.provider);
    // a key pasted in the box wins over the environment variable; spaces or line breaks copied with it are dropped
    let session_key = session_key.trim();
    let key = if session_key.is_empty() && !p.key_env.is_empty() { std::env::var(p.key_env).unwrap_or_default().trim().to_string() } else { session_key.to_string() };
    Conf { anthropic: p.anthropic, base_url: if s.base_url.is_empty() { p.base_url.to_string() } else { s.base_url.clone() }, model: if s.model.is_empty() { p.model.to_string() } else { s.model.clone() }, key }
}

fn tools_for(mcp_tools: &[Value], anthropic: bool) -> Vec<Value> {
    mcp_tools.iter().cloned()
        .into_iter()
        .map(|t| {
            let (name, desc, sch) = (t["name"].clone(), t["description"].clone(), t["inputSchema"].clone());
            if anthropic { json!({"name":name,"description":desc,"input_schema":sch}) } else { json!({"type":"function","function":{"name":name,"description":desc,"parameters":sch}}) }
        })
        .collect()
}

fn anthropic_messages(t: &[Msg]) -> Vec<Value> {
    t.iter()
        .map(|m| match m {
            Msg::User(x) => json!({"role":"user","content":x}),
            Msg::Assistant { text, calls } => {
                let mut blocks = vec![];
                if !text.is_empty() {
                    blocks.push(json!({"type":"text","text":text}));
                }
                for c in calls {
                    blocks.push(json!({"type":"tool_use","id":c.id,"name":c.name,"input":c.args}));
                }
                json!({"role":"assistant","content":blocks})
            }
            Msg::Results(r) => json!({"role":"user","content":r.iter().map(|(id,_,res)| json!({"type":"tool_result","tool_use_id":id,"content":res})).collect::<Vec<_>>()}),
        })
        .collect()
}

fn openai_messages(system: &str, t: &[Msg]) -> Vec<Value> {
    let mut out = vec![json!({"role":"system","content":system})];
    for m in t {
        match m {
            Msg::User(x) => out.push(json!({"role":"user","content":x})),
            Msg::Assistant { text, calls } => {
                let mut v = json!({"role":"assistant","content": if text.is_empty() { Value::Null } else { json!(text) }});
                if !calls.is_empty() {
                    v["tool_calls"] = json!(calls.iter().map(|c| json!({"id":c.id,"type":"function","function":{"name":c.name,"arguments":c.args.to_string()}})).collect::<Vec<_>>());
                }
                out.push(v);
            }
            Msg::Results(r) => {
                for (id, _, res) in r {
                    out.push(json!({"role":"tool","tool_call_id":id,"content":res}));
                }
            }
        }
    }
    out
}

/// POST with a few patient retries when the provider is busy (429: free tiers share capacity and often answer
/// "try again shortly"), waiting as long as the provider asks (Retry-After) or 5, 15, then 30 seconds.
fn http_post(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, String> {
    let waits = [5u64, 15, 30];
    let mut attempt = 0;
    loop {
        match http_post_once(url, headers, body) {
            Err((Some(retry_after), _)) if attempt < waits.len() => {
                let delay = std::time::Duration::from_secs(retry_after.unwrap_or(waits[attempt]).clamp(1, 60));
                #[cfg(not(target_arch = "wasm32"))]
                crate::platform::thread::sleep(delay);
                #[cfg(target_arch = "wasm32")]
                {
                    let start = crate::platform::time::Instant::now();
                    while start.elapsed() < delay {
                        if crate::web::http::cancelled() { return Err("Request cancelled.".into()); }
                        crate::platform::thread::sleep(std::time::Duration::from_millis(25));
                    }
                }
                attempt += 1;
            }
            Err((_, e)) => return Err(e),
            Ok(v) => return Ok(v),
        }
    }
}

/// One POST. A 429 error carries `Some(retry-after seconds, if the provider said)` so the caller can wait and retry.
#[allow(clippy::type_complexity)]
#[cfg(not(target_arch = "wasm32"))]
fn http_post_once(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, (Option<Option<u64>>, String)> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(150)).build();
    let mut req = agent.post(url).set("content-type", "application/json");
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.send_string(&body.to_string()) {
        Ok(r) => r.into_json::<Value>().map_err(|e| (None, format!("bad response: {e}"))),
        Err(ureq::Error::Status(code, r)) => {
            let retry_after = r.header("retry-after").and_then(|v| v.trim().parse::<u64>().ok());
            let txt = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&txt).ok().and_then(|v| v["error"]["message"].as_str().map(|s| s.to_string()).or_else(|| v["error"].as_str().map(|s| s.to_string()))).unwrap_or(txt);
            Err((
                if code == 429 { Some(retry_after) } else { None },
                match code {
                    401 | 403 => format!("The provider rejected the API key ({code}). Check the key in ⚙ settings. {msg}"),
                    404 => format!("Not found (404): check the model name and base URL. {msg}"),
                    429 => format!("The AI service is busy or out of quota (429), even after waiting. Try again in a minute. {msg}"),
                    _ => format!("The provider returned an error ({code}): {msg}"),
                },
            ))
        }
        Err(e) => Err((None, format!("Could not reach {url}: {e}"))),
    }
}

/// One model turn: returns (assistant text, tool calls).
pub fn model_turn(conf: &Conf, system: &str, transcript: &[Msg], mcp_tools: &[Value]) -> Result<(String, Vec<Call>), String> {
    if conf.anthropic {
        let body = json!({"model":conf.model,"max_tokens":4096,"system":system,"messages":anthropic_messages(transcript),"tools":tools_for(mcp_tools, true)});
        let url = format!("{}/v1/messages", conf.base_url.trim_end_matches('/'));
        let r = http_post(&url, &[("x-api-key", conf.key.clone()), ("anthropic-version", "2023-06-01".into())], &body)?;
        let mut text = String::new();
        let mut calls = vec![];
        for b in r["content"].as_array().ok_or("unexpected response (no content)")? {
            match b["type"].as_str() {
                Some("text") => text.push_str(b["text"].as_str().unwrap_or("")),
                Some("tool_use") => calls.push(Call { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), args: b["input"].clone() }),
                _ => {}
            }
        }
        Ok((text, calls))
    } else {
        let body = json!({"model":conf.model,"messages":openai_messages(system, transcript),"tools":tools_for(mcp_tools, false)});
        let url = format!("{}/chat/completions", conf.base_url.trim_end_matches('/'));
        let mut h = vec![];
        if !conf.key.is_empty() {
            h.push(("authorization", format!("Bearer {}", conf.key)));
        }
        let r = http_post(&url, &h, &body)?;
        let m = &r["choices"][0]["message"];
        if m.is_null() {
            let why = r["error"]["message"].as_str().or_else(|| r["choices"][0]["error"]["message"].as_str()).unwrap_or("no choices");
            return Err(format!("The provider returned an error: {why}"));
        }
        let text = m["content"].as_str().unwrap_or("").to_string();
        let mut calls = vec![];
        for (i, c) in m["tool_calls"].as_array().unwrap_or(&vec![]).iter().enumerate() {
            let args: Value = serde_json::from_str(c["function"]["arguments"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
            calls.push(Call { id: c["id"].as_str().map(|s| s.to_string()).unwrap_or(format!("call{i}")), name: c["function"]["name"].as_str().unwrap_or("").into(), args });
        }
        Ok((text, calls))
    }
}

// ------------------------------------------------------------------------------------------------ agent loop (an in-process MCP client)
fn mcp_call(host: &Host, name: &str, args: &Value) -> (String, bool) {
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    match host.handle_rpc(&req) {
        Some(r) => (r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string(), r["result"]["isError"].as_bool().unwrap_or(false)),
        None => ("no response".into(), true),
    }
}

/// Execute accepted proposals as ONE undoable step (through the MCP layer).
pub fn accept_proposals(host: &Host, chat: &SharedChat) -> Vec<String> {
    let props: Vec<Proposal> = std::mem::take(&mut lock_chat(chat).proposals);
    let calls: Vec<(String, Value)> = props.iter().map(|p| (p.name.clone(), p.args.clone())).collect();
    host.call_batch(&calls).into_iter().map(|r| r.unwrap_or_else(|e| format!("failed: {e}"))).collect()
}

pub fn start_agent(host: Arc<Host>, chat: SharedChat, settings: Settings, key: String, user_text: String) {
    {
        let mut c = lock_chat(&chat);
        if c.busy { return; }
        c.busy = true;
        c.cancel = false;
    }
    crate::platform::thread::spawn(move || run_agent(host, chat, settings, key, user_text));
}

pub fn run_agent(host: Arc<Host>, chat: SharedChat, settings: Settings, key: String, user_text: String) {
    let conf = conf_for(&settings, &key);
    #[cfg(target_arch = "wasm32")]
    let _cancel_scope = crate::web::http::CancelScope::new(chat.clone());
    let _busy = BusyGuard(chat.clone());
    {
        let mut c = lock_chat(&chat);
        c.busy = true;
        #[cfg(not(target_arch = "wasm32"))]
        { c.cancel = false; }
        if c.cancel { return; }
        c.lines.push(Line::User(user_text.clone()));
    }
    let fail = |chat: &SharedChat, e: String| {
        let mut c = lock_chat(&chat);
        c.lines.push(Line::Error(e));
    };
    if conf.key.is_empty() && preset(&settings.provider).needs_key {
        // no key: the offline helper answers what it can instead of an error
        let reply = crate::helper::answer(&host.sim.lock().unwrap_or_else(|e| e.into_inner()), &user_text);
        let mut c = lock_chat(&chat);
        c.lines.push(Line::Assistant(reply));
        let _ = &fail;
        return;
    }
    // discover the tools exactly as any MCP client would
    let _ = host.handle_rpc(&json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{}}));
    let tools: Vec<Value> = host.handle_rpc(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).map(|r| r["result"]["tools"].as_array().cloned().unwrap_or_default()).unwrap_or_default();
    let max_steps = if settings.mode == Mode::Auto { 40 } else { 12 };
    let mut system = SYSTEM_PROMPT.to_string();
    system.push_str(match settings.mode {
        Mode::Teach => "\n\nMode: TEACH. Mutating tools only PROPOSE; tell the learner to review and press Accept.",
        Mode::Build => "\n\nMode: BUILD. Edits apply immediately and can be undone.",
        Mode::Auto => "\n\nMode: AUTO. Edits apply immediately. Carry the task through yourself: run the program, read console and problems, fix, and only stop when done or blocked.",
    });
    let state = crate::mcp::state_text(&host.sim.lock().unwrap_or_else(|e| e.into_inner()));
    lock_chat(&chat).transcript.push(Msg::User(format!("{state}\n\n## Learner\n{user_text}")));
    for _step in 0..max_steps {
        if lock_chat(&chat).cancel {
            break;
        }
        let transcript = lock_chat(&chat).transcript.clone();
        let (text, calls) = match model_turn(&conf, &system, &transcript, &tools) {
            Ok(x) => x,
            Err(e) => return fail(&chat, e),
        };
        if lock_chat(&chat).cancel { break; }
        {
            let mut c = lock_chat(&chat);
            if !text.trim().is_empty() {
                c.lines.push(Line::Assistant(text.clone()));
            }
            c.transcript.push(Msg::Assistant { text, calls: calls.clone() });
        }
        if calls.is_empty() {
            break;
        }
        let mut results = vec![];
        for call in calls {
            if lock_chat(&chat).cancel {
                results.push((call.id, call.name, "Cancelled by the learner; this tool was not executed.".to_string()));
                continue;
            }
            let explain = call.args.get("explain").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let res = if Host::is_mutating(&call.name) && settings.mode == Mode::Teach && !matches!(call.name.as_str(), "circuit_undo" | "circuit_redo" | "project_open" | "app_new") {
                let mut c = lock_chat(&chat);
                c.proposals.push(Proposal { name: call.name.clone(), args: call.args.clone(), explain: explain.clone() });
                c.lines.push(Line::Note(format!("Proposed: {}", if explain.is_empty() { call.name.clone() } else { explain })));
                "Proposed to the learner. It is NOT applied until they press Accept.".to_string()
            } else {
                let (text, is_err) = mcp_call(&host, &call.name, &call.args);
                if Host::is_mutating(&call.name) {
                    lock_chat(&chat).lines.push(Line::Note(if is_err { format!("Failed: {text}") } else if explain.is_empty() { format!("Done: {text}") } else { format!("Done: {explain}") }));
                }
                if is_err { format!("error: {text}") } else { text }
            };
            results.push((call.id.clone(), call.name.clone(), res));
        }
        lock_chat(&chat).transcript.push(Msg::Results(results));
    }
}

#[cfg(target_arch = "wasm32")]
pub fn list_models(settings: &Settings, key: &str) -> Result<Vec<ModelInfo>, String> {
    let conf = conf_for(settings, key);
    let p = preset(&settings.provider);
    if conf.base_url.trim().is_empty() { return Err("Set the Base URL first.".into()); }
    if conf.key.is_empty() && p.needs_key && p.id != "openrouter" { return Err("Add your API key to load models.".into()); }
    let base = conf.base_url.trim_end_matches('/');
    let (url, headers) = if conf.anthropic {
        (format!("{base}/v1/models?limit=1000"), vec![("x-api-key", conf.key), ("anthropic-version", "2023-06-01".into())])
    } else {
        (format!("{base}/models"), if conf.key.is_empty() { vec![] } else { vec![("authorization", format!("Bearer {}", conf.key))] })
    };
    let response = crate::web::http::request("GET", &url, &headers, "", std::time::Duration::from_secs(20))?;
    if matches!(response.status, 401 | 403) { return Err("The provider rejected the API key or browser access. Check your key and provider settings.".into()); }
    if !(200..300).contains(&response.status) { return Err(format!("The provider answered HTTP {}.", response.status)); }
    let value = serde_json::from_str(&response.text).map_err(|_| "The provider returned an invalid model list.".to_string())?;
    parse_model_list(&value, p)
}

#[cfg(target_arch = "wasm32")]
fn http_post_once(url: &str, headers: &[(&str, String)], body: &Value) -> Result<Value, (Option<Option<u64>>, String)> {
    let response = crate::web::http::request("POST", url, headers, &body.to_string(), std::time::Duration::from_secs(150)).map_err(|e| (None, e))?;
    if (200..300).contains(&response.status) {
        return serde_json::from_str(&response.text).map_err(|_| (None, "The provider returned invalid JSON.".into()));
    }
    let message = serde_json::from_str::<Value>(&response.text).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "Check the endpoint and provider settings.".into());
    Err((if response.status == 429 { Some(response.retry_after) } else { None }, match response.status {
        401 | 403 => format!("The provider rejected the API key or browser access ({}). {message}", response.status),
        404 => format!("API endpoint or model not found (404). Check the Base URL and model. {message}"),
        429 => format!("The API is busy or out of quota (429). {message}"),
        status => format!("The API returned HTTP {status}. {message}"),
    }))
}

//! The assistant is an in-process MCP client: a scripted "model" (local OpenAI-compatible server) asks for tools,
//! the app executes them through the MCP layer, and the model sees the results.

use circuitville::ai::{self, Line, Mode, Settings};
use circuitville::mcp::Host;
use circuitville::sim::shared;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

fn mock_server(replies: Vec<Value>) -> (u16, Arc<Mutex<Vec<Value>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for (i, stream) in l.incoming().flatten().enumerate() {
            let mut stream = stream;
            let mut buf = vec![0u8; 1 << 20];
            let mut n = 0;
            loop {
                let k = stream.read(&mut buf[n..]).unwrap();
                n += k;
                let txt = String::from_utf8_lossy(&buf[..n]).to_string();
                if let Some(p) = txt.find("\r\n\r\n") {
                    let cl: usize = txt.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
                    if n >= p + 4 + cl {
                        s2.lock().unwrap().push(serde_json::from_str(&txt[p + 4..p + 4 + cl]).unwrap_or(Value::Null));
                        break;
                    }
                }
            }
            let body = replies.get(i).cloned().unwrap_or(json!({"choices":[{"message":{"content":"done"}}]})).to_string();
            write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{}", body.len(), body).unwrap();
        }
    });
    (port, seen)
}

fn tool_call(id: &str, name: &str, args: Value) -> Value {
    json!({"choices":[{"message":{"content":"Adding it now.","tool_calls":[{"id":id,"type":"function","function":{"name":name,"arguments":args.to_string()}}]}}]})
}

fn settings(port: u16, mode: Mode) -> Settings {
    Settings { provider: "custom".into(), model: "mock".into(), base_url: format!("http://127.0.0.1:{port}/v1"), mode }
}

#[test]
fn build_mode_edits_circuit_through_mcp() {
    let add = json!({"components":[{"key":"pi","type":"rpi"},{"key":"r","type":"resistor","params":{"ohms":330}},{"key":"d","type":"led"}],
        "wires":[["pi.GPIO17","r.a"],["r.b","d.anode"],["d.cathode","pi.GND_9"]],"explain":"LED with a resistor"});
    let (port, seen) = mock_server(vec![tool_call("c1", "circuit_add_many", add), json!({"choices":[{"message":{"content":"All wired!"}}]})]);
    let host = Host::new(shared());
    let chat: ai::SharedChat = Default::default();
    ai::run_agent(host.clone(), chat.clone(), settings(port, Mode::Build), String::new(), "make an LED blink".into());
    let s = host.sim.lock().unwrap();
    assert_eq!(s.circuit.components.len(), 3);
    assert_eq!(s.circuit.wires.len(), 3);
    drop(s);
    let c = chat.lock().unwrap();
    assert!(!c.busy);
    assert!(c.lines.iter().any(|l| matches!(l, Line::Assistant(t) if t.contains("All wired"))));
    // the model was offered the MCP tools and saw the tool result
    let reqs = seen.lock().unwrap();
    assert!(reqs[0]["tools"].as_array().unwrap().len() >= 30);
    let second = reqs[1]["messages"].as_array().unwrap();
    assert!(second.iter().any(|m| m["role"] == "tool" && m["content"].as_str().unwrap().contains("Wired 3")));
}

#[test]
fn teach_mode_only_proposes_until_accepted() {
    let (port, _) = mock_server(vec![tool_call("c1", "circuit_add", json!({"type":"led","explain":"an LED"})), json!({"choices":[{"message":{"content":"Please accept."}}]})]);
    let host = Host::new(shared());
    let chat: ai::SharedChat = Default::default();
    ai::run_agent(host.clone(), chat.clone(), settings(port, Mode::Teach), String::new(), "add an led".into());
    assert_eq!(host.sim.lock().unwrap().circuit.components.len(), 0, "nothing applied before Accept");
    assert_eq!(chat.lock().unwrap().proposals.len(), 1);
    let msgs = ai::accept_proposals(&host, &chat);
    assert!(msgs[0].contains("added"));
    assert_eq!(host.sim.lock().unwrap().circuit.components.len(), 1);
    host.sim.lock().unwrap().undo();
    assert_eq!(host.sim.lock().unwrap().circuit.components.len(), 0, "accept is one undo step");
}

#[test]
fn missing_key_falls_back_to_the_offline_helper() {
    let host = Host::new(shared());
    let chat: ai::SharedChat = Default::default();
    let st = Settings { provider: "anthropic".into(), model: String::new(), base_url: String::new(), mode: Mode::Teach };
    std::env::remove_var("ANTHROPIC_API_KEY");
    ai::run_agent(host, chat.clone(), st, String::new(), "hi".into());
    assert!(chat.lock().unwrap().lines.iter().any(|l| matches!(l, Line::Assistant(a) if a.contains("offline helper"))), "no key: the helper answers instead of an error");
}

#[test]
fn offline_helper_explains_ideas_parts_and_problems() {
    let sim = shared();
    {
        let mut s = sim.lock().unwrap();
        // an LED straight on a GPIO pin: a classic mistake
        let pi = s.edit(|c| c.add_component("rpi", 0.0, 0.0, None, None, None).unwrap());
        let led = s.edit(|c| c.add_component("led", 400.0, 0.0, None, None, None).unwrap());
        s.edit(|c| {
            c.add_wire(&format!("{pi}.GPIO17"), &format!("{led}.anode"));
            c.add_wire(&format!("{led}.cathode"), &format!("{pi}.GND_9"));
        });
    }
    let s = sim.lock().unwrap();
    let a = circuitville::helper::answer(&s, "why does an LED need a resistor?");
    assert!(a.to_lowercase().contains("current"), "{a}");
    let a = circuitville::helper::answer(&s, "what is wrong with my circuit?");
    assert!(a.contains("resistor") || a.contains("found"), "{a}");
    let a = circuitville::helper::answer(&s, "what does a servo do");
    assert!(a.to_lowercase().contains("servo"), "{a}");
    let a = circuitville::helper::answer(&s, "asdkjh qwe");
    assert!(a.contains("could not find"), "{a}");
}

#[test]
fn mcp_http_rejects_browsers_and_serves_tools() {
    let host = Host::new(shared());
    let reservation = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = reservation.local_addr().unwrap().port();
    drop(reservation);
    assert!(host.serve_http(port));
    let post = |extra: &str| -> String {
        let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}).to_string();
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}content-length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    assert!(post("").contains("circuit_add_many"));
    assert!(post("Origin: http://evil.example\r\n").starts_with("HTTP/1.1 403"));
}

#[test]
fn model_list_is_fetched_sorted_and_searchable() {
    // an OpenRouter-style list: prices, tool support, ":free" names
    let list = json!({"data":[
        {"id":"vendor/big-model","name":"Big Model","pricing":{"prompt":"0.000003","completion":"0.000015"},"supported_parameters":["tools","temperature"]},
        {"id":"google/gemma-4-31b-it:free","name":"Gemma 4 31B (free)","pricing":{"prompt":"0","completion":"0"},"supported_parameters":["tools"]},
        {"id":"vendor/no-tools:free","name":"No Tools","pricing":{"prompt":"0","completion":"0"},"supported_parameters":["temperature"]},
        {"id":"openrouter/free","name":"Free Models Router","pricing":{"prompt":"0","completion":"0"},"supported_parameters":["tools"]}
    ]});
    let (port, _seen) = mock_server(vec![list]);
    let s = Settings { provider: "custom".into(), model: String::new(), base_url: format!("http://127.0.0.1:{port}/v1"), mode: Mode::Build };
    let all = ai::list_models(&s, "").expect("list");
    assert_eq!(all.len(), 4);
    // free models first, then alphabetical
    assert!(all[0].free && all[1].free && all[2].free && !all[3].free, "{all:?}");
    // models that cannot call tools are hidden: the Assistant needs tools to build circuits
    let ids = |v: Vec<&ai::ModelInfo>| v.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(ai::filter_models(&all, "", false)), vec!["google/gemma-4-31b-it:free", "openrouter/free", "vendor/big-model"]);
    // any part of the id or the friendly name, any case
    assert_eq!(ids(ai::filter_models(&all, "GEMMA", false)), vec!["google/gemma-4-31b-it:free"]);
    assert_eq!(ids(ai::filter_models(&all, "router", false)), vec!["openrouter/free"]);
    assert_eq!(ids(ai::filter_models(&all, "big", true)), Vec::<String>::new());
    assert_eq!(ids(ai::filter_models(&all, "big", false)), vec!["vendor/big-model"]);
}

#[test]
fn keys_are_trimmed() {
    let s = Settings { provider: "openrouter".into(), model: String::new(), base_url: String::new(), mode: Mode::Build };
    assert_eq!(ai::conf_for(&s, "  sk-or-v1-abc\n").key, "sk-or-v1-abc");
    assert_eq!(ai::conf_for(&s, "").model, "openrouter/free");
}

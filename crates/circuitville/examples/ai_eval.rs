//! Headless evaluation of AI models with Circuitville's Assistant: does a model build a circuit that actually works?
//!
//!   OPENROUTER_API_KEY=... cargo run --release --example ai_eval -- <provider> <model> <task> <mode> <out.json>
//!     task: blink | button | alarm      mode: build | auto
//!
//! The Assistant runs exactly as in the app (same tools, same system prompt), on an empty circuit. Then Circuitville checks
//! the result: which parts, problems (errors / warnings), whether the code parses, and a behaviour test that runs the
//! program and plays the scenario (press the button, wave at the motion sensor, ...) while watching LEDs and buzzers.

use circuitville::ai::{self, Line, Mode, Settings};
use circuitville::mcp::Host;
use circuitville::problems::Sev;
use circuitville::sim::{shared, RunState, Sim};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ALARM: &str = "Build me an intruder alarm for my bedroom: a motion sensor, a switch to turn it on and off, a green LED that shows it is on, and a red LED and a buzzer that go off when someone moves while it is on. Write the Python code too, then run it.";
const BLINK: &str = "Build a circuit with a Raspberry Pi and a red LED with a resistor on GPIO17, and write Python code that makes the LED blink on and off every half second. Then run it.";
const BUTTON: &str = "Build a circuit with a Raspberry Pi, a push button and an LED with a resistor. Write Python code so the LED is on only while the button is held down. Then run it.";

fn lock(sim: &Arc<Mutex<Sim>>) -> std::sync::MutexGuard<'_, Sim> {
    sim.lock().unwrap_or_else(|e| e.into_inner())
}

fn lit(s: &Sim, id: &str) -> bool {
    s.eval.as_ref().and_then(|e| e.comps.get(id)).map(|l| l.lit).unwrap_or(false)
}

fn sounding(s: &Sim, id: &str) -> bool {
    s.eval.as_ref().and_then(|e| e.comps.get(id)).map(|l| l.flag("sounding")).unwrap_or(false)
}

/// Sample `f` every 40 ms for `secs` seconds of wall time (the clock runs at normal speed).
fn sample(sim: &Arc<Mutex<Sim>>, secs: f64, f: impl Fn(&Sim) -> bool) -> Vec<bool> {
    let end = Instant::now() + Duration::from_secs_f64(secs);
    let mut v = vec![];
    while Instant::now() < end {
        v.push(f(&lock(sim)));
        std::thread::sleep(Duration::from_millis(40));
    }
    v
}

fn frac(v: &[bool]) -> f64 {
    if v.is_empty() { 0.0 } else { v.iter().filter(|b| **b).count() as f64 / v.len() as f64 }
}

fn tail<T>(v: &[T]) -> &[T] {
    &v[v.len() / 2..]
}

fn transitions(v: &[bool]) -> usize {
    v.windows(2).filter(|w| w[0] != w[1]).count()
}

struct Parts {
    leds: Vec<(String, String)>,
    buzzers: Vec<String>,
    pir: Option<String>,
    toggles: Vec<(String, String)>,
    buttons: Vec<(String, String)>,
}

fn parts(s: &Sim) -> Parts {
    let mut p = Parts { leds: vec![], buzzers: vec![], pir: None, toggles: vec![], buttons: vec![] };
    for (id, c) in &s.circuit.components {
        let def = circuitville::catalog::part(&c.ty);
        match c.ty.as_str() {
            "led" => p.leds.push((id.clone(), c.params.get("color").and_then(|v| v.as_str()).unwrap_or("red").to_string())),
            t if t.starts_with("buzzer") => p.buzzers.push(id.clone()),
            "pir" => p.pir = Some(id.clone()),
            _ => match (def.and_then(|d| d.interactive.clone()).as_deref(), s.on_key(id)) {
                (Some("momentary"), Some(k)) => p.buttons.push((id.clone(), k)),
                (Some("toggle"), Some(k)) => p.toggles.push((id.clone(), k)),
                _ => {}
            },
        }
    }
    p
}

fn check(name: &str, ok: bool, detail: impl Into<String>) -> Value {
    json!({"check": name, "ok": ok, "detail": detail.into()})
}

/// Play the task's scenario on the running program and return the individual checks.
fn behaviour(task: &str, sim: &Arc<Mutex<Sim>>) -> Vec<Value> {
    let p = parts(&lock(sim));
    let set = |id: &str, k: &str, v: f64| lock(sim).set_state(id, k, v);
    let any_led = |s: &Sim, leds: &[(String, String)]| leds.iter().any(|(id, _)| lit(s, id));
    let mut out = vec![];
    match task {
        "blink" => {
            let Some((led, _)) = p.leds.first().cloned() else { return vec![check("has an LED", false, "no LED")] };
            let v = sample(sim, 4.0, |s| lit(s, &led));
            out.push(check("LED blinks", transitions(&v) >= 3, format!("{} on/off changes in 4 s, on {:.0}% of the time", transitions(&v), frac(&v) * 100.0)));
        }
        "button" => {
            let Some((btn, key)) = p.buttons.first().or(p.toggles.first()).cloned() else { return vec![check("has a button", false, "no button")] };
            if p.leds.is_empty() {
                return vec![check("has an LED", false, "no LED")];
            }
            let leds = p.leds.clone();
            let before = sample(sim, 1.2, |s| any_led(s, &leds));
            set(&btn, &key, 1.0);
            let held = sample(sim, 1.5, |s| any_led(s, &leds));
            set(&btn, &key, 0.0);
            let after = sample(sim, 1.5, |s| any_led(s, &leds));
            out.push(check("LED off before pressing", frac(tail(&before)) < 0.2, format!("lit {:.0}%", frac(tail(&before)) * 100.0)));
            out.push(check("LED on while held", frac(tail(&held)) > 0.8, format!("lit {:.0}%", frac(tail(&held)) * 100.0)));
            out.push(check("LED off after release", frac(tail(&after)) < 0.2, format!("lit {:.0}%", frac(tail(&after)) * 100.0)));
        }
        _ => {
            let green = p.leds.iter().find(|l| l.1 == "green").map(|l| l.0.clone());
            let red = p.leds.iter().find(|l| l.1 == "red").map(|l| l.0.clone());
            let (Some(pir), Some(bz)) = (p.pir.clone(), p.buzzers.first().cloned()) else {
                return vec![check("has a motion sensor and a buzzer", false, format!("pir {:?}, buzzers {:?}", p.pir, p.buzzers))];
            };
            // the on/off control: a toggle switch, or a push button used as a toggle (press = flip)
            let control = p.toggles.first().map(|t| (t.clone(), true)).or_else(|| p.buttons.first().map(|b| (b.clone(), false)));
            let Some(((sw, key), is_toggle)) = control else { return vec![check("has an on/off control", false, "no switch or button")] };
            let flip = |on: bool| {
                if is_toggle {
                    set(&sw, &key, if on { 1.0 } else { 0.0 });
                } else {
                    set(&sw, &key, 1.0);
                    std::thread::sleep(Duration::from_millis(300));
                    set(&sw, &key, 0.0);
                }
            };
            let (g, r, b) = (green.clone(), red.clone(), bz.clone());
            let watch = move |s: &Sim| (g.as_deref().map(|i| lit(s, i)).unwrap_or(false), r.as_deref().map(|i| lit(s, i)).unwrap_or(false), sounding(s, &b));
            let samp = |secs: f64| {
                let end = Instant::now() + Duration::from_secs_f64(secs);
                let mut v = vec![];
                while Instant::now() < end {
                    v.push(watch(&lock(sim)));
                    std::thread::sleep(Duration::from_millis(40));
                }
                v
            };
            out.push(check("green and red LEDs present", green.is_some() && red.is_some(), format!("LED colours: {:?}", p.leds.iter().map(|l| l.1.clone()).collect::<Vec<_>>())));
            // 1. off + motion: nothing happens
            set(&pir, "motion", 1.0);
            let a = samp(1.5);
            set(&pir, "motion", 0.0);
            std::thread::sleep(Duration::from_millis(600));
            let quiet = a.iter().all(|x| !x.1 && !x.2);
            out.push(check("switched off: motion is ignored", quiet, format!("red on {}x, buzzer on {}x", a.iter().filter(|x| x.1).count(), a.iter().filter(|x| x.2).count())));
            // 2. switch on: green lights
            flip(true);
            let b2 = samp(1.2);
            out.push(check("switched on: green LED lights", tail(&b2).iter().filter(|x| x.0).count() * 10 >= tail(&b2).len() * 8, format!("green on {:.0}%", tail(&b2).iter().filter(|x| x.0).count() as f64 * 100.0 / tail(&b2).len().max(1) as f64)));
            // 3. on + motion: red LED and buzzer
            set(&pir, "motion", 1.0);
            let c = samp(2.0);
            out.push(check("motion while on: red LED", c.iter().any(|x| x.1), format!("red on {}x of {}", c.iter().filter(|x| x.1).count(), c.len())));
            out.push(check("motion while on: buzzer", c.iter().any(|x| x.2), format!("buzzer on {}x of {}", c.iter().filter(|x| x.2).count(), c.len())));
            // 4. motion stops and it is switched off: quiet again
            set(&pir, "motion", 0.0);
            std::thread::sleep(Duration::from_millis(400));
            flip(false);
            let d = samp(1.5);
            let dq = tail(&d).iter().all(|x| !x.1 && !x.2);
            out.push(check("switched off again: alarm stops", dq, format!("red on {}x, buzzer on {}x", tail(&d).iter().filter(|x| x.1).count(), tail(&d).iter().filter(|x| x.2).count())));
        }
    }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 6 {
        eprintln!("usage: ai_eval <provider> <model> <blink|button|alarm> <build|auto> <out.json>");
        std::process::exit(2);
    }
    let (provider, model, task, mode, out) = (a[1].clone(), a[2].clone(), a[3].clone(), a[4].clone(), a[5].clone());
    let prompt = match task.as_str() { "blink" => BLINK, "button" => BUTTON, _ => ALARM };
    let sim = shared();
    let host = Host::new(sim.clone());
    // the UI advances the simulation every frame; here a ticker thread does the same
    let ticking = Arc::new(AtomicBool::new(true));
    let (t2, s2) = (ticking.clone(), sim.clone());
    let ticker = std::thread::spawn(move || {
        while t2.load(Ordering::SeqCst) {
            lock(&s2).tick();
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let settings = Settings { provider, model: model.clone(), base_url: String::new(), mode: if mode == "auto" { Mode::Auto } else { Mode::Build } };
    let chat: ai::SharedChat = Default::default();
    let t0 = Instant::now();
    if settings.provider == "project" {
        // calibration: a hand-made project in place of a model's answer, to check the checks themselves
        let p = circuitville::project::find(&model).expect("unknown project id");
        lock(&sim).open_project(p.clone());
    } else {
        ai::run_agent(host.clone(), chat.clone(), settings, String::new(), prompt.to_string());
    }
    let agent_secs = t0.elapsed().as_secs_f64();
    host.stop();
    std::thread::sleep(Duration::from_millis(500));

    let lines: Vec<Value> = chat.lock().unwrap().lines.iter().map(|l| match l {
        Line::User(t) => json!({"user": t}),
        Line::Assistant(t) => json!({"assistant": t}),
        Line::Note(t) => json!({"note": t}),
        Line::Error(t) => json!({"error": t}),
    }).collect();
    let api_error = lines.iter().any(|l| l.get("error").is_some());
    let (comps, wires, errors, warnings, problems, syntax, code, circuit) = {
        let s = lock(&sim);
        let mut types: std::collections::BTreeMap<String, usize> = Default::default();
        for c in s.circuit.components.values() {
            *types.entry(c.ty.clone()).or_default() += 1;
        }
        let ps = s.problems();
        let errors = ps.iter().filter(|p| matches!(p.severity, Sev::Error)).count();
        let warnings = ps.len() - errors;
        let syntax = minipy::check_syntax(&s.code).map(|_| "ok".to_string()).unwrap_or_else(|e| format!("{e:?}"));
        (json!(types), s.circuit.wires.len(), errors, warnings, ps.iter().map(|p| p.message.clone()).collect::<Vec<_>>(), syntax, s.code.clone(), serde_json::to_value(&s.circuit).unwrap_or(Value::Null))
    };

    // behaviour: run the program fresh and play the scenario
    let mut checks = vec![];
    let mut run_note = String::new();
    if !api_error && syntax == "ok" && !code.trim().is_empty() {
        host.run();
        std::thread::sleep(Duration::from_millis(1500));
        let st = lock(&sim).run_state;
        if st == RunState::Running || task == "blink" {
            checks = behaviour(&task, &sim);
        } else {
            run_note = format!("program not running after start: {st:?}");
        }
        let console: Vec<String> = lock(&sim).console.iter().filter(|l| l.is_error).map(|l| l.text.clone()).collect();
        if !console.is_empty() {
            run_note = format!("{run_note} console errors: {}", console.join(" | "));
        }
        host.stop();
    }
    ticking.store(false, Ordering::SeqCst);
    let _ = ticker.join();
    let passed = !checks.is_empty() && checks.iter().all(|c| c["ok"].as_bool() == Some(true)) && errors == 0;
    let r = json!({
        "model": model, "task": task, "mode": mode, "agent_seconds": agent_secs, "api_error": api_error,
        "parts": comps, "wires": wires, "errors": errors, "warnings": warnings, "problems": problems,
        "syntax": syntax, "checks": checks, "run_note": run_note, "passed": passed,
        "chat": lines, "code": code, "circuit": circuit
    });
    std::fs::write(&out, serde_json::to_string_pretty(&r).unwrap()).expect("write result");
    println!("{model:45} {task:7} {} errors={errors} warnings={warnings} checks={}/{} {:.0}s{}",
        if passed { "PASS" } else { "fail" },
        checks.iter().filter(|c| c["ok"].as_bool() == Some(true)).count(), checks.len(), agent_secs,
        if api_error { " (API error)" } else { "" });
    std::process::exit(0);
}

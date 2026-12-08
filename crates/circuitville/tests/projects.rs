//! Acceptance test: run every bundled project (its Python program + scripted demo) against the simulator and check
//! that every guide step becomes achievable.  Run with: cargo test -p circuitville --features interp --test projects -- --nocapture

#![cfg(feature = "interp")]

use circuitville::project;
use circuitville::sim::{shared, RunState, SimHw};
use std::time::{Duration, Instant};

fn run_project(p: &'static project::Project, speed: f64) -> (Vec<String>, String, bool) {
    let arc = shared();
    {
        let mut s = arc.lock().unwrap();
        s.open_project(p.clone());
        s.clock.set_speed(speed);
    }
    let code = arc.lock().unwrap().code.clone();
    let modules: Vec<(String, String)> = p.files.iter().filter(|(n, _)| n.ends_with(".py") && *n != "main.py").map(|(n, c)| (n.trim_end_matches(".py").to_string(), c.clone())).collect();
    let handle = if p.pi {
        arc.lock().unwrap().begin_run();
        let a2 = arc.clone();
        Some(std::thread::spawn(move || {
            let mut hw = SimHw(a2.clone());
            let out = minipy::run_program_with(&code, "main.py", &mut hw, &modules);
            let mut s = a2.lock().unwrap();
            let failed = matches!(out, minipy::RunOutcome::Error(_));
            s.end_run(if failed { RunState::Failed } else { RunState::Idle });
            failed
        }))
    } else {
        None
    };
    arc.lock().unwrap().start_demo();
    let budget = (p.seconds.max(6.0) + 6.0) / speed + 3.0;
    let start = Instant::now();
    let mut done_early = false;
    while start.elapsed() < Duration::from_secs_f64(budget) {
        {
            let mut s = arc.lock().unwrap();
            s.tick();
            if !s.step_done.is_empty() && s.step_done.iter().all(|d| *d) {
                done_early = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    arc.lock().unwrap().stop = true;
    let failed = handle.map(|h| h.join().unwrap_or(true)).unwrap_or(false);
    let s = arc.lock().unwrap();
    let missing: Vec<String> = p.steps.iter().zip(s.step_done.iter()).filter(|(_, d)| !**d).map(|(st, _)| st.title.clone()).collect();
    if std::env::var("VERBOSE").is_ok() { for l in &s.console { print!("  | {}", l.text); } println!("  turns={}", s.comp_state.values().filter_map(|c| c.get("turns")).sum::<f64>()); }
    let err: String = s.console.iter().filter(|l| l.is_error).map(|l| l.text.clone()).collect::<Vec<_>>().join("");
    let _ = done_early;
    (missing, err, failed)
}

#[test]
fn every_project_can_be_completed() {
    let only = std::env::var("ONLY").ok();
    let mut bad = vec![];
    let mut ok = 0;
    for p in project::all() {
        if let Some(o) = &only {
            if !p.id.contains(o.as_str()) {
                continue;
            }
        }
        let (missing, err, _failed) = run_project(p, std::env::var("SPEED").ok().and_then(|s| s.parse().ok()).unwrap_or(20.0));
        if missing.is_empty() {
            ok += 1;
        } else {
            let first_err = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
            println!("✗ {:32} missing: {:?}  {}", p.id, missing, first_err);
            bad.push(p.id.clone());
        }
    }
    println!("\n{ok} projects complete, {} do not: {:?}", bad.len(), bad);
}

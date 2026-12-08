#![allow(dead_code)]
use minipy::mock::MockHardware;
use minipy::{run_program, RunOutcome};

/// Run `src` with a mock that stops after `secs` simulated seconds.
pub fn run_for(src: &str, secs: f64) -> (RunOutcome, MockHardware) {
    let mut hw = MockHardware::with_stop_at(secs);
    let out = run_program(src, "main.py", &mut hw);
    (out, hw)
}

pub fn run(src: &str) -> (RunOutcome, MockHardware) {
    run_for(src, 1000.0)
}

/// Run and return stdout; panics (with the traceback) on error.
pub fn out(src: &str) -> String {
    let (o, hw) = run(src);
    match o {
        RunOutcome::Error(e) => panic!(
            "unexpected error {}: {}\n{}\nstdout so far: {}",
            e.kind, e.message, e.traceback, hw.stdout
        ),
        _ => hw.stdout,
    }
}

/// Run and return the error.
pub fn err(src: &str) -> minipy::RunError {
    let (o, _) = run(src);
    match o {
        RunOutcome::Error(e) => e,
        other => panic!("expected an error, got {:?}", other),
    }
}

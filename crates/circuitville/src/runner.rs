//! Runs the learner's program on a background thread against the simulator.

use crate::sim::{RunState, Sim, SimHw};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use crate::platform::Mutex;

pub struct Runner {
    #[cfg(not(feature = "single-thread"))]
    handle: Option<crate::platform::thread::JoinHandle<()>>,
    /// number of program threads alive; readable without locking the Runner (see `active_count`)
    active: Arc<AtomicUsize>,
}

struct Alive(Arc<AtomicUsize>);
impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Runner {
    pub fn new() -> Runner {
        Runner { #[cfg(not(feature = "single-thread"))] handle: None, active: Arc::new(AtomicUsize::new(0)) }
    }

    pub fn is_running(&self) -> bool {
        self.active.load(Ordering::SeqCst) > 0
    }

    /// A shared counter of live program threads: lets callers ask "is a program running?" without taking any lock.
    pub fn active_count(&self) -> Arc<AtomicUsize> {
        self.active.clone()
    }

    pub fn start(&mut self, sim: &Arc<Mutex<Sim>>, ctx: Option<&egui::Context>) {
        self.stop(sim);
        self.active.fetch_add(1, Ordering::SeqCst);
        let alive = Alive(self.active.clone());
        let (arc, ctx) = (sim.clone(), ctx.cloned());
        // Single-threaded browser build: the program starts once the previous one has unwound, as a coroutine.
        #[cfg(feature = "single-thread")]
        crate::platform::thread::launch(Launch { arc, ctx, alive });
        #[cfg(not(feature = "single-thread"))]
        {
            let (code, modules) = begin(sim);
            self.handle = Some(crate::platform::thread::spawn(move || program_body(arc, ctx, alive, code, modules)));
        }
    }

    #[cfg(not(feature = "single-thread"))]
    pub fn stop(&mut self, sim: &Arc<Mutex<Sim>>) {
        if let Some(h) = self.handle.take() {
            sim.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
            let _ = h.join();
        }
    }

    /// Cannot block on the program: ask it to stop; it unwinds on the next pump tick.
    #[cfg(feature = "single-thread")]
    pub fn stop(&mut self, sim: &Arc<Mutex<Sim>>) {
        if self.is_running() {
            sim.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
        }
    }
}

/// A program waiting to start in the single-threaded browser build. A concrete type, not a boxed closure: the
/// suspend mechanism cannot follow indirect calls, so every call on the path to `sleep` must be direct.
#[cfg(feature = "single-thread")]
pub struct Launch { arc: Arc<Mutex<Sim>>, ctx: Option<egui::Context>, alive: Alive }
#[cfg(feature = "single-thread")]
impl Launch {
    pub fn run(self) {
        let (code, modules) = begin(&self.arc);
        program_body(self.arc, self.ctx, self.alive, code, modules)
    }
}

fn begin(sim: &Arc<Mutex<Sim>>) -> (String, Vec<(String, String)>) {
    let mut s = sim.lock().unwrap_or_else(|e| e.into_inner());
    s.begin_run();
    let mods: Vec<(String, String)> = s.project.as_ref().map(|p| p.files.iter().filter(|(n, _)| n.ends_with(".py") && *n != "main.py").map(|(n, c)| (n.trim_end_matches(".py").to_string(), c.clone())).collect()).unwrap_or_default();
    (s.code.clone(), mods)
}

fn program_body(arc: Arc<Mutex<Sim>>, ctx: Option<egui::Context>, alive: Alive, code: String, modules: Vec<(String, String)>) {
    let _alive = alive;
    let mut hw = SimHw(arc.clone());
    // a bug in the interpreter must not leave the app stuck in "Running" forever
    #[cfg(feature = "single-thread")]
    let outcome = run_program(&code, &modules, &mut hw); // wasm aborts on panic; catch_unwind is an indirect call
    #[cfg(not(feature = "single-thread"))]
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_program(&code, &modules, &mut hw))).unwrap_or_else(|_| {
        arc.lock().unwrap_or_else(|e| e.into_inner()).console.push(crate::sim::ConsoleLine { text: "Internal error: the Python engine stopped unexpectedly.\n".into(), is_error: true });
        Outcome::Failed
    });
    let mut s = arc.lock().unwrap_or_else(|e| e.into_inner());
    let state = match outcome {
        Outcome::Finished => RunState::Finished,
        Outcome::Stopped => RunState::Idle,
        Outcome::Failed => RunState::Failed,
    };
    if state == RunState::Finished {
        s.console.push(crate::sim::ConsoleLine { text: "✓ Program finished.\n".into(), is_error: false });
    } else if state == RunState::Idle {
        s.console.push(crate::sim::ConsoleLine { text: "■ Stopped.\n".into(), is_error: false });
    }
    s.end_run(state);
    if let Some(c) = &ctx {
        c.request_repaint();
    }
}

pub enum Outcome {
    Finished,
    Stopped,
    Failed,
}

#[cfg(feature = "interp")]
fn run_program(code: &str, modules: &[(String, String)], hw: &mut SimHw) -> Outcome {
    match minipy::run_program_with(code, "main.py", hw, modules) {
        minipy::RunOutcome::Finished => Outcome::Finished,
        minipy::RunOutcome::Stopped => Outcome::Stopped,
        minipy::RunOutcome::Error(_) => Outcome::Failed,
    }
}

#[cfg(not(feature = "interp"))]
fn run_program(_code: &str, _m: &[(String, String)], hw: &mut SimHw) -> Outcome {
    use minipy::Hardware;
    hw.console("The Python interpreter is not built into this binary yet.\n", true);
    Outcome::Failed
}

/// Live syntax check for the editor: (line, message).
#[cfg(feature = "interp")]
pub fn check_syntax(code: &str) -> Option<(u32, String)> {
    minipy::check_syntax(code).err().map(|e| (e.line, format!("{}: {}", e.kind, e.message)))
}

#[cfg(not(feature = "interp"))]
pub fn check_syntax(_code: &str) -> Option<(u32, String)> {
    None
}

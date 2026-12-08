//! minipy: a small Python-subset interpreter with gpiozero / RPi.GPIO shims.
//!
//! # Architecture
//!
//! ```text
//!  source --lexer--> tokens --parser--> ast --interp--> side effects on `Hardware`
//! ```
//!
//! * `lexer` / `parser` / `ast`: hand-written tokenizer (INDENT/DEDENT) and precedence-climbing parser.
//!   Errors carry CPython-style messages (`expected ':'`, `unexpected indent`, ...).
//! * `value`: runtime values (`Value`), dictionaries, classes, environments, error types.
//! * `interp`: the tree-walking evaluator (statements, expressions, calls, classes, exceptions).
//!   `ops` holds operators / comparison / subscripting, `builtins` + `methods` the built-in functions and
//!   the methods of str/list/dict/set, `format` the format-spec mini language.
//! * `stdlib`: `time`, `math`, `random`, `signal`, `colorsys`, `sys`, `datetime` and the module tables.
//! * `gpiozero` / `rpigpio`: the hardware shims, implemented natively on top of the `Hardware` trait.
//! * `sched`: the cooperative scheduler.  The interpreter is single threaded; *all* waiting
//!   (`time.sleep`, `wait_for_press`, `signal.pause`, ...) goes through `Interp::wait_loop`, which services
//!   background tasks (blink / pulse / beep run as scheduler tasks ticked at their exact simulated-time
//!   deadlines), polls inputs for edges (when_pressed, ...) and runs user callbacks, then calls
//!   `Hardware::advance` for exactly as long as the next deadline requires.
//! * `mock`: a scriptable `Hardware` for tests.
//!
//! The interpreter runs on a dedicated big-stack thread, so deep Python recursion raises `RecursionError`
//! instead of overflowing the Rust stack.  Panics never escape: they are reported as an internal error.

pub mod ast;
pub mod builtins;
pub mod ext;
pub mod format;
pub mod gpiozero;
pub mod hardware;
pub mod interp;
pub mod lexer;
pub mod methods;
pub mod mock;
pub mod ops;
pub mod parser;
pub mod rpigpio;
pub mod sched;
pub mod stdlib;
pub mod suggest;
pub mod value;

pub use hardware::{Hardware, Pull};

use interp::Interp;
use value::Exc;

#[derive(Debug, Clone, PartialEq)]
pub struct RunError {
    /// "SyntaxError", "NameError", "TypeError", ..., "NotSupported", "GPIOZeroError", ...
    pub kind: String,
    pub message: String,
    pub line: u32,
    /// Python-style multi-line traceback text (ends with a newline)
    pub traceback: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunOutcome {
    Finished,
    /// the user pressed Stop (`hw.stopped()` / `advance()` returned false)
    Stopped,
    Error(RunError),
}

#[cfg(not(target_arch = "wasm32"))]
const STACK_BYTES: usize = 128 * 1024 * 1024;

fn syntax_error(e: &lexer::SynErr, source: &str, filename: &str) -> RunError {
    let traceback = if e.kind == "NotSupported" {
        format!("NotSupported: {}\n", e.msg)
    } else {
        let lines = lexer::source_lines(source);
        let src = lines
            .get((e.line as usize).wrapping_sub(1))
            .map(|s| s.as_str())
            .unwrap_or("");
        let mut s = format!("  File \"{}\", line {}\n", filename, e.line);
        if !src.trim().is_empty() {
            s.push_str(&format!("    {}\n", src.trim()));
        }
        s.push_str(&format!("{}: {}\n", e.kind, e.msg));
        s
    };
    RunError {
        kind: e.kind.to_string(),
        message: e.msg.clone(),
        line: e.line,
        traceback,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn internal_error() -> RunError {
    RunError {
        kind: "InternalError".into(),
        message: "the interpreter hit an internal problem".into(),
        line: 0,
        traceback: "InternalError: the interpreter hit an internal problem\n".into(),
    }
}

/// Parse only (for the editor's live error markers).
#[cfg(not(target_arch = "wasm32"))]
pub fn check_syntax(source: &str) -> Result<(), RunError> {
    let src = source.to_string();
    let r = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            parser::parse_program(&src)
                .map(|_| ())
                .map_err(|e| syntax_error(&e, &src, "main.py"))
        });
    match r {
        Ok(h) => h.join().unwrap_or_else(|_| Err(internal_error())),
        Err(_) => Err(internal_error()),
    }
}

/// Run a program to completion (blocking).  `print()` output and the final traceback go to `hw.console`.
pub fn run_program(source: &str, filename: &str, hw: &mut dyn Hardware) -> RunOutcome {
    run_program_with(source, filename, hw, &[])
}

/// Like `run_program`, with the project's other `.py` files available to `import`: `(module_name, source)`,
/// e.g. `("lcd", "...")` for `lcd.py`.  Each module is executed once, on first import.
pub fn run_program_with(
    source: &str,
    filename: &str,
    hw: &mut dyn Hardware,
    modules: &[(String, String)],
) -> RunOutcome {
    #[cfg(target_arch = "wasm32")]
    let outcome = run_inner(source, filename, hw, modules);
    #[cfg(not(target_arch = "wasm32"))]
    let outcome = std::thread::scope(|s| {
        let b = std::thread::Builder::new().stack_size(STACK_BYTES);
        let h = b.spawn_scoped(s, || run_inner(source, filename, &mut *hw, modules));
        match h {
            Ok(h) => h
                .join()
                .unwrap_or_else(|_| RunOutcome::Error(internal_error())),
            Err(_) => RunOutcome::Error(internal_error()),
        }
    });
    if let RunOutcome::Error(e) = &outcome {
        if e.kind == "InternalError" {
            hw.console(&e.traceback, true);
        }
    }
    outcome
}

fn run_inner(
    source: &str,
    filename: &str,
    hw: &mut dyn Hardware,
    modules: &[(String, String)],
) -> RunOutcome {
    let prog = match parser::parse_program(source) {
        Ok(p) => p,
        Err(e) => {
            let re = syntax_error(&e, source, filename);
            hw.console(&re.traceback, true);
            return RunOutcome::Error(re);
        }
    };
    let mut it = Interp::new(hw, source, filename);
    it.project_modules = modules.to_vec();
    let globals = it.globals.clone();
    let mut res = it.exec_block(&prog, &globals).map(|_| ());
    if res.is_ok() {
        res = it.keep_alive();
    }
    it.gz_cleanup_all();
    it.rpi_cleanup_all();
    // tear the program's variables down without deep recursion (see `value::drop_deep`)
    let vars: Vec<value::Value> = globals.vars.borrow_mut().drain().map(|(_, v)| v).collect();
    vars.into_iter().for_each(value::drop_deep);
    for m in it.modules.values() {
        let vals: Vec<value::Value> = m.attrs.borrow_mut().drain().map(|(_, v)| v).collect();
        vals.into_iter().for_each(value::drop_deep);
    }
    match res {
        Ok(()) => {
            if it.hw.stopped() {
                RunOutcome::Stopped
            } else {
                RunOutcome::Finished
            }
        }
        Err(Exc::Stop) => RunOutcome::Stopped,
        Err(Exc::Raise(e)) => {
            if &*e.kind == "SystemExit" {
                if !e.msg.is_empty() {
                    it.hw.console(&format!("{}\n", e.msg), true);
                }
                return RunOutcome::Finished;
            }
            if &*e.kind == "KeyboardInterrupt" && it.stop_raised {
                return RunOutcome::Stopped;
            }
            let traceback = it.format_traceback(&e);
            it.hw.console(&traceback, true);
            RunOutcome::Error(RunError {
                kind: e.kind.to_string(),
                message: e.msg.clone(),
                line: e.line % interp::FOREIGN_BASE,
                traceback,
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn check_syntax(source: &str) -> Result<(), RunError> {
    parser::parse_program(source).map(|_| ()).map_err(|e| syntax_error(&e, source, "main.py"))
}

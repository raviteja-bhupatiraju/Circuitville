//! Single-threaded browser build: no worker threads or shared memory, so the page can run from file://.
//! `spawn` queues short jobs that the JS pump runs to completion. The learner's program is the one coroutine:
//! the interpreter calls `minipy_yield` after every `Hardware::advance`, Asyncify (run at build time by
//! packaging/build-web-offline.py) unwinds its call stack, and the pump resumes it on the next tick.
//!
//! Asyncify only follows direct calls, so every frame from `circuitville_program` down to `minipy_yield` must be a
//! direct call: no boxed closures, no `catch_unwind`, and JS calls the exports themselves, not a wasm-bindgen closure.
use std::{cell::{Cell, RefCell}, collections::VecDeque, marker::PhantomData, time::Duration};
use wasm_bindgen::prelude::*;
use crate::runner::Launch;

#[wasm_bindgen(module = "/web/coroutine.js")]
extern "C" {
    fn yield_now();
    fn attach(wasm: &JsValue, pointer: usize, bytes: usize);
}

type Job = Box<dyn FnOnce()>;
const UNWIND_BYTES: usize = 32 << 20;

thread_local! {
    static TASKS: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
    static LAUNCHES: RefCell<VecDeque<Launch>> = const { RefCell::new(VecDeque::new()) };
    static YIELDABLE: Cell<bool> = const { Cell::new(false) };
}

pub struct JoinHandle<T>(PhantomData<T>);

/// Queue a short job; it runs on the next pump tick and must not block.
pub fn spawn(job: impl FnOnce() + 'static) -> JoinHandle<()> {
    TASKS.with(|t| t.borrow_mut().push_back(Box::new(job)));
    JoinHandle(PhantomData)
}

/// Queue a program; it starts once the previous one has finished and suspends itself in `minipy_yield`.
pub fn launch(program: Launch) {
    LAUNCHES.with(|l| l.borrow_mut().push_back(program));
}

/// Short jobs never block (the wait that threads need is the pump tick), so sleeping is a no-op.
pub fn sleep(_: Duration) {}

#[no_mangle]
pub fn minipy_yield() {
    if YIELDABLE.get() { yield_now(); }
}

#[wasm_bindgen]
pub fn circuitville_tasks() {
    let outer = YIELDABLE.replace(false);
    while let Some(job) = TASKS.with(|t| t.borrow_mut().pop_front()) { job(); }
    YIELDABLE.set(outer);
}

/// Runs or, after a rewind, resumes the program. Asyncify skips the code before the suspended call on resume.
#[wasm_bindgen]
pub fn circuitville_program() {
    if let Some(program) = LAUNCHES.with(|l| l.borrow_mut().pop_front()) {
        YIELDABLE.set(true);
        program.run();
        YIELDABLE.set(false);
    }
}

/// Start the pump; `wasm` is the instance's export object from `init()`. Call once.
#[wasm_bindgen]
pub fn start_pump(wasm: &JsValue) {
    let buffer = Box::leak(vec![0u8; UNWIND_BYTES].into_boxed_slice());
    attach(wasm, buffer.as_ptr() as usize, UNWIND_BYTES);
}

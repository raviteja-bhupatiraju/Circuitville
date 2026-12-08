// Single-threaded build: suspends the learner's program (see src/web/coroutine.rs). Asyncify, run by
// packaging/build-web-offline.py, rewrites the wasm so that returning from this import can resume the same call stack.
let exports = null, buffer = 0, size = 0, suspended = false;
export function attach(wasm, pointer, bytes) {
    exports = wasm; buffer = pointer; size = bytes;
    setInterval(pump, 10);
}
export function yield_now() {
    if (!exports) return;
    if (exports.asyncify_get_state() === 2) { exports.asyncify_stop_rewind(); return; }
    const view = new Int32Array(exports.memory.buffer, buffer, 2);
    view[0] = buffer + 8; view[1] = buffer + size;
    exports.asyncify_start_unwind(buffer);
}
// One pump tick: run queued short jobs, then run or resume the program until it next suspends.
function pump() {
    exports.circuitville_tasks();
    if (suspended) exports.asyncify_start_rewind(buffer);
    exports.circuitville_program();
    suspended = exports.asyncify_get_state() === 1;
    if (suspended) exports.asyncify_stop_unwind();
}

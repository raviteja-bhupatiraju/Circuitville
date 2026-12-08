import init, {wasm_thread_entry_point} from './pkg/circuitville.js';
self.onmessage = async event => {
    const [module, memory, work] = event.data;
    try {
        const exports = await init({module_or_path: module, memory, thread_stack_size: 33554432});
        wasm_thread_entry_point(work);
        // Must be the final WASM call on this thread: releases its stack and TLS.
        exports.__wbindgen_thread_destroy();
        self.close();
    } catch (error) {
        // Report via an uncaught worker error; never pretend that a program finished.
        console.error('Circuitville worker failed', error);
        setTimeout(() => { throw error; });
    }
};

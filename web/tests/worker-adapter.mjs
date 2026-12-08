// Adapter used only to verify actual shared WASM execution with Node workers.
import {Worker as ThreadWorker, parentPort, isMainThread} from 'node:worker_threads';
export function install() {
    class WebWorker {
        static _$P = true;
        constructor(url, options) {
            // Touch type just as a browser does (also supports wasm_thread's feature probe).
            void options?.type;
            this.worker = new ThreadWorker(new URL(url));
            this.worker.on('message', data => this.onmessage?.({data}));
            this.worker.on('error', error => { console.error(error); process.exitCode = 1; });
        }
        postMessage(data) { this.worker.postMessage(data); }
        terminate() { return this.worker.terminate(); }
    }
    globalThis.Worker = WebWorker;
    globalThis.WorkerGlobalScope = class WorkerGlobalScope {};
    globalThis.DedicatedWorkerGlobalScope = class DedicatedWorkerGlobalScope extends WorkerGlobalScope {};
    globalThis.self = isMainThread ? globalThis : new DedicatedWorkerGlobalScope();
    if (!isMainThread) { self.performance = performance; self.postMessage = data => parentPort.postMessage(data); }
}
if (!isMainThread) {
    install();
    const {default: init, wasm_thread_entry_point} = await import('../../dist/web/pkg/circuitville.js');
    parentPort.once('message', async ([module, memory, pointer]) => {
        const exports = await init({module_or_path: module, memory, thread_stack_size: 33554432});
        wasm_thread_entry_point(pointer);
        exports.__wbindgen_thread_destroy();
        parentPort.close();
    });
}

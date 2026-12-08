// Requires CIRCUITVILLE_WEB_TESTS=1. This exercises actual compiled Rust workers.
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {install} from './worker-adapter.mjs';
process.on('uncaughtException', error => { console.error(error); process.exit(1); });
install();
const mod = await import('../../dist/web/pkg/circuitville.js');
const wasm = await mod.default({module_or_path: await readFile(new URL('../../dist/web/pkg/circuitville_bg.wasm', import.meta.url))});
mod.WebTestHost.configure(new URL('./worker-adapter.mjs', import.meta.url).href);
const host = new mod.WebTestHost();
const untilIdle = async () => {
    const end = Date.now() + 15000;
    while (Date.now() < end) {
        const state = JSON.parse(host.snapshot());
        if (!state.running) return state;
        await new Promise(r => setTimeout(r, 20));
    }
    throw new Error(`Program did not stop: ${host.snapshot()}`);
};
const initial = wasm.memory.buffer.byteLength;
for (let i = 0; i < 8; i++) {
    host.run(`print('reuse ${i}')\n`);
    assert.match((await untilIdle()).console, new RegExp(`reuse ${i}`));
}
assert.ok(wasm.memory.buffer.byteLength <= initial + 128 * 1024 * 1024,
    `Worker stacks leaked: ${initial} -> ${wasm.memory.buffer.byteLength}`);
for (let i = 0; i < 20; i++) {
    host.stop();
    host.run(`from time import sleep\nsleep(.01)\nprint('newest ${i}')\n`);
    assert.match((await untilIdle()).console, new RegExp(`newest ${i}`), 'Old Stop must not cancel the newest Run');
}
console.log('Worker memory reuse and rapid Stop/Run checks passed');

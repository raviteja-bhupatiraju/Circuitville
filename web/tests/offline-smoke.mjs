// Runs the single-thread (offline) build in plain Node: no workers, no shared memory.
// Build first: CIRCUITVILLE_WEB_TESTS=1 python packaging/build-web-offline.py   (OFFLINE_PKG overrides the package dir)
import {readFile} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict';
process.on('uncaughtException', error => { console.error(error); process.exit(1); });
globalThis.Window = class { static [Symbol.hasInstance](value) { return value === globalThis; } };
const stored = new Map();
globalThis.localStorage = {getItem: key => stored.get(key) ?? null, setItem: (key, value) => stored.set(key, String(value))};
const pkg = process.env.OFFLINE_PKG ?? new URL('../../dist/offline/pkg/', import.meta.url).pathname;
const mod = await import(pathToFileURL(`${pkg}/circuitville.js`));
const exports = await mod.default({module_or_path: await readFile(`${pkg}/circuitville_bg.wasm`)});
mod.start_pump(exports);
const host = new mod.WebTestHost();
const until = async predicate => {
    const end = Date.now() + 20000;
    while (Date.now() < end) {
        const s = JSON.parse(host.snapshot());
        if (predicate(s)) return s;
        await new Promise(r => setTimeout(r, 20));
    }
    throw new Error('Timeout ' + host.snapshot());
};
host.run("print('finite')\n");
console.log(await until(s => !s.running && s.console.includes('finite')));
host.run('while True:\n    pass\n');
await until(s => s.state === 'Running');
host.stop();
console.log(await until(s => !s.running));
host.run("from gpiozero import LED\nfrom time import sleep\nled=LED(17)\nwhile True:\n    led.on()\n    sleep(.1)\n    led.off()\n    sleep(.1)\n");
console.log(await until(s => s.high));
console.log(await until(s => !s.high && s.running));
host.stop();
await until(s => !s.running);
host.run("from gpiozero import Button\nbutton=Button(2)\nbutton.wait_for_press()\nprint('button pressed')\n");
await until(s => s.state === 'Running');
host.press_button(true);
console.log(await until(s => !s.running && s.console.includes('button pressed')));
host.press_button(false);
host.run("raise ValueError('expected error')\n");
console.log(await until(s => !s.running && s.console.includes('expected error')));
host.run('while True:\n    pass\n');
await until(s => s.state === 'Running');
host.run("print('restart')\n");
console.log(await until(s => !s.running && s.console.includes('restart')));
console.log('Offline (single-thread) simulation checks passed');
process.exit(0);

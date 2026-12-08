import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {install} from './worker-adapter.mjs';
process.on('uncaughtException', error => { console.error(error); process.exit(1); });
install();
// localStorage adapter for the application persistence boundary; real reload
// persistence is checked separately in the Playwright smoke test.
globalThis.Window = class { static [Symbol.hasInstance](value) { return value === globalThis; } };
const stored = new Map();
globalThis.localStorage = {
    getItem: key => stored.get(key) ?? null,
    setItem: (key, value) => stored.set(key, String(value)),
};
const mod = await import('../../dist/web/pkg/circuitville.js');
await mod.default({module_or_path: await readFile(new URL('../../dist/web/pkg/circuitville_bg.wasm', import.meta.url))});
mod.WebTestHost.configure(new URL('./worker-adapter.mjs', import.meta.url).href);
const host = new mod.WebTestHost();
const until = async predicate => {
    const end = Date.now() + 20000;
    while (Date.now() < end) {
        const s = JSON.parse(host.snapshot());
        if (predicate(s)) return s;
        await new Promise(r => setTimeout(r, 20));
    }
    throw new Error('Timeout '+host.snapshot());
};
host.run("print('finite')\n");
console.log(await until(s => !s.running && s.console.includes('finite')));
host.run('while True:\n    pass\n');
await until(s => s.state === 'Running');
assert.equal(2+2,4);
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
host.run('while True:\n    pass\n');host.stop();await until(s => !s.running);
host.run("print('restart')\n");console.log(await until(s=>!s.running&&s.console.includes('restart')));
assert.equal(host.upload_preserves_saved(), true, 'Invalid upload must preserve an existing saved circuit across reload');
console.log('Shared WASM Worker simulation and upload persistence checks passed');

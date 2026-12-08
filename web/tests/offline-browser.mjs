// Opens dist/offline/circuitville.html from disk (file://, no server) in headless Chrome and checks that Circuitville boots and draws.
// Needs Node >= 20 (run with --experimental-websocket on Node 20) and Chrome/Chromium (CHROME overrides the binary).
import {spawn} from 'node:child_process';
import {mkdtempSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict';

const page = pathToFileURL(process.env.OFFLINE_PAGE ?? new URL('../../dist/offline/circuitville.html', import.meta.url).pathname).href;
const shot = process.env.OFFLINE_SHOT ?? join(tmpdir(), 'circuitville-offline.png');
const port = 9300 + Math.floor(Math.random() * 500);
const chrome = spawn(process.env.CHROME ?? 'google-chrome', ['--headless=new', '--no-sandbox', '--disable-gpu-sandbox', '--enable-unsafe-swiftshader',
    '--use-angle=swiftshader', '--window-size=1400,900', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'circuitville-chrome-'))}`, 'about:blank'], {stdio: 'ignore'});
const done = code => { chrome.kill(); process.exit(code); };
process.on('uncaughtException', error => { console.error(error); done(1); });
const sleep = ms => new Promise(r => setTimeout(r, ms));
let target;
for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    target = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).then(t => t.find(x => x.type === 'page')).catch(() => null);
}
assert.ok(target, 'Chrome did not start');
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise(r => ws.addEventListener('open', r));
let id = 0; const pending = new Map(), problems = [];
ws.addEventListener('message', ({data}) => {
    const m = JSON.parse(data);
    if (m.id) pending.get(m.id)?.(m.result ?? {error: m.error});
    else if (m.method === 'Runtime.exceptionThrown') problems.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    else if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') problems.push(m.params.args.map(a => a.value ?? a.description).join(' '));
});
const send = (method, params = {}) => new Promise(r => { pending.set(++id, r); ws.send(JSON.stringify({id, method, params})); });
const evaluate = async expression => (await send('Runtime.evaluate', {expression, returnByValue: true, awaitPromise: true})).result?.value;
await send('Runtime.enable'); await send('Page.enable');
await send('Page.navigate', {url: page});
let ready = false;
for (let i = 0; i < 150 && !ready; i++) { await sleep(200); ready = await evaluate("document.getElementById('loading')?.hidden === true"); }
console.log('status text:', await evaluate("document.getElementById('status').textContent"));
assert.ok(ready, 'Circuitville did not finish loading from file://: ' + problems.join(' | '));
await sleep(1500);
const {data} = await send('Page.captureScreenshot', {format: 'png'});
writeFileSync(shot, Buffer.from(data, 'base64'));
console.log('screenshot:', shot);
// Real run in the page: close the welcome dialog, press Run (the default blink program loops with sleep), then Stop.
// Coordinates are for the 1400x900 window above and the default layout.
const click = async (x, y) => { for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', {type, x, y, button: 'left', clickCount: 1}); await sleep(250); };
const capture = async name => { const {data} = await send('Page.captureScreenshot', {format: 'png'}); writeFileSync(shot.replace('.png', `-${name}.png`), Buffer.from(data, 'base64')); };
await click(858, 241); // the welcome dialog's close button
await click(446, 57);
await sleep(3000);
await capture('running');
await click(446, 57);
await sleep(1000);
await capture('stopped');
assert.deepEqual(problems, [], 'console errors: ' + problems.join(' | '));
console.log('Offline page booted from file:// without errors');
done(0);

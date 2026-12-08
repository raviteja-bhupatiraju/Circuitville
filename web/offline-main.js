// Entry for the single-file offline page (bundled by packaging/build-web-offline.py): no fetch, no modules, no workers.
import init, {start, start_pump} from './circuitville.js';
const status = document.getElementById('status');
function fail(error) {
    document.getElementById('loading').hidden = false;
    status.textContent = `Circuitville could not start: ${error.message || error}. Try a current desktop browser.`;
    console.error(error);
}
window.addEventListener('unhandledrejection', event => fail(event.reason));
window.addEventListener('error', event => fail(event.error || event.message));
try {
    status.textContent = 'Unpacking Circuitville…';
    const packed = Uint8Array.from(atob(document.getElementById('circuitville-wasm').textContent.trim()), c => c.charCodeAt(0));
    const wasm = await new Response(new Blob([packed]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    status.textContent = 'Loading Circuitville…';
    start_pump(await init({module_or_path: wasm}));
    await start(document.getElementById('circuitville'), '', '');
    document.getElementById('loading').hidden = true;
} catch (error) { fail(error); }

const status = document.getElementById('status');
function fail(error) {
    document.getElementById('loading').hidden = false;
    status.textContent = `Circuitville could not start: ${error.message || error}. Try reloading in a current desktop browser.`;
    console.error(error);
}
window.addEventListener('unhandledrejection', event => fail(event.reason));
window.addEventListener('error', event => fail(event.error || event.message));
// Surface worker startup/runtime failures instead of leaving Run apparently busy.
const BrowserWorker = window.Worker;
window.Worker = class extends BrowserWorker {
    constructor(url, options) {
        super(url, options);
        this.addEventListener('error', event => fail(new Error(`Python worker stopped: ${event.message || 'reload Circuitville to recover'}`)));
    }
};

async function isolated() {
    if (globalThis.crossOriginIsolated && typeof SharedArrayBuffer !== 'undefined') return true;
    if (!window.isSecureContext || !('serviceWorker' in navigator)) {
        throw new Error('This browser needs HTTPS and service workers to run Python safely');
    }
    status.textContent = 'Preparing browser support…';
    const workerUrl = new URL('./isolation-worker.js', import.meta.url);
    const controlled = () => navigator.serviceWorker.controller?.scriptURL === workerUrl.href;
    if (controlled()) {
        throw new Error('Shared WebAssembly memory is unavailable. Enable browser isolation support or use the native app');
    }
    await navigator.serviceWorker.register(workerUrl, {scope: './', updateViaCache: 'none'});
    await navigator.serviceWorker.ready;
    if (!controlled()) {
        await new Promise((resolve, reject) => {
            const timeout = setTimeout(() => reject(new Error('Browser setup timed out')), 15000);
            const changed = () => { if (controlled()) { clearTimeout(timeout); navigator.serviceWorker.removeEventListener('controllerchange', changed); resolve(); } };
            navigator.serviceWorker.addEventListener('controllerchange', changed);
            changed();
        });
    }
    location.reload();
    return false;
}
try {
    if (await isolated()) {
        status.textContent = 'Loading Circuitville…';
        const moduleUrl = new URL('./pkg/circuitville.js', import.meta.url);
        const {default: init, start} = await import(moduleUrl);
        await init();
        await start(document.getElementById('circuitville'), moduleUrl.href, new URL("./thread-worker.js", import.meta.url).href);
        document.getElementById('loading').hidden = true;
    }
} catch (error) { fail(error); }


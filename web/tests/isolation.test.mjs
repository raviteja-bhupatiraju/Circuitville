import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import vm from 'node:vm';

test('Pages isolation worker adds required headers without caching application files', async () => {
    const events = {};
    const source = await readFile(new URL('../isolation-worker.js', import.meta.url), 'utf8');
    vm.runInNewContext(source, {
        self: {addEventListener: (name, handler) => events[name] = handler},
        fetch: async () => new Response('wasm bytes', {status: 200}), Response, Headers, URL,
    });
    let response;
    events.fetch({request: {url: 'https://example.github.io/PSM/pkg/circuitville_bg.wasm', cache:'default',mode:'cors'}, respondWith: p => response = p});
    const result = await response;
    assert.equal(await result.text(), 'wasm bytes');
    assert.equal(result.headers.get('Cross-Origin-Opener-Policy'), 'same-origin');
    assert.equal(result.headers.get('Cross-Origin-Embedder-Policy'), 'require-corp');
});

test('project page replaces an unrelated root service worker and reloads once', async () => {
    let reloaded = 0, registered;
    const status = {}, loading = {};
    const serviceWorker = {
        controller: {scriptURL: 'https://example.github.io/root-worker.js'},
        ready: Promise.resolve(),
        async register(url, options) { registered = [url.href, options]; this.controller = {scriptURL: url.href}; },
    };
    const source = (await readFile(new URL('../app.js', import.meta.url), 'utf8'))
        .replaceAll('import.meta.url', JSON.stringify('https://example.github.io/PSM/app.js'));
    await vm.runInNewContext(`(async () => {${source}\n})()`, {
        document: {getElementById: id => id === 'status' ? status : loading},
        window: {isSecureContext: true, Worker: class {}, addEventListener() {}},
        navigator: {serviceWorker}, URL, console,
        location: {reload: () => reloaded++},
    });
    assert.equal(registered[0], 'https://example.github.io/PSM/isolation-worker.js');
    assert.equal(registered[1].scope, './');
    assert.equal(reloaded, 1);
});

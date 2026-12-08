import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import test from 'node:test';
const wasmFile = new URL('../../dist/web/pkg/circuitville_bg.wasm', import.meta.url);
test('release imports shared memory for Python workers', async () => {
    const module = new WebAssembly.Module(await readFile(wasmFile));
    assert.ok(WebAssembly.Module.imports(module).some(i => i.kind === 'memory'), 'Workers must share imported WASM memory');
    const glue = await readFile(new URL('../../dist/web/pkg/circuitville.js', import.meta.url), 'utf8');
    assert.match(glue, /shared:\s*true/, 'Generated initializer must allocate shared memory');
});

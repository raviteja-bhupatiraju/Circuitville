import test from 'node:test';
import assert from 'node:assert/strict';
import {http_request, abort_http} from '../../crates/circuitville/web/http.js';

test('browser HTTP preserves provider format, adds Anthropic opt-in, and omits cookies', async () => {
    const original = globalThis.fetch;
    try {
        globalThis.fetch = async (url, options) => {
            assert.equal(url, 'https://provider.example/v1/messages');
            assert.equal(options.method, 'POST');
            assert.equal(options.credentials, 'omit');
            assert.equal(options.redirect, 'error');
            assert.equal(options.mode, 'cors');
            assert.equal(options.headers.get('x-api-key'), 'fake-session-key');
            assert.equal(options.headers.get('anthropic-dangerous-direct-browser-access'), 'true');
            assert.deepEqual(JSON.parse(options.body), {model:'mock', messages:[]});
            return new Response('{"content":[]}', {status:200});
        };
        const reply = JSON.parse(await http_request(1, 'POST', 'https://provider.example/v1/messages', JSON.stringify([['x-api-key','fake-session-key'],['anthropic-version','2023-06-01']]), '{"model":"mock","messages":[]}', 1000));
        assert.equal(reply.status, 200);
        assert.deepEqual(JSON.parse(reply.text), {content:[]});
    } finally { globalThis.fetch = original; }
});

test('authentication errors redact credentials and retain retry information', async () => {
    const original = globalThis.fetch;
    try {
        globalThis.fetch = async () => new Response('Rejected fake-session-key', {status:401, headers:{'Retry-After':'3'}});
        const reply = JSON.parse(await http_request(2, 'GET', 'https://provider.example/models', JSON.stringify([['authorization','Bearer fake-session-key']]), '', 1000));
        assert.equal(reply.status, 401);
        assert.equal(reply.retry_after, 3);
        assert.ok(!reply.text.includes('fake-session-key'));
    } finally { globalThis.fetch = original; }
});

test('network and CORS errors explain browser access without exposing secrets', async () => {
    const original = globalThis.fetch;
    try {
        globalThis.fetch = async () => { throw new Error('fake-session-key'); };
        await assert.rejects(http_request(3, 'GET', 'https://provider.example/models', '[]', '', 1000), error => /CORS/.test(error.message) && !error.message.includes('fake-session-key'));
    } finally { globalThis.fetch = original; }
});

test('requests can time out and be cancelled', async () => {
    const original = globalThis.fetch;
    try {
        globalThis.fetch = async (_, options) => new Promise((_, reject) => options.signal.addEventListener('abort', () => reject(new DOMException('Aborted','AbortError'))));
        await assert.rejects(http_request(4,'GET','https://provider.example/models','[]','',10), /timed out/);
        const pending = http_request(5,'GET','https://provider.example/models','[]','',1000);
        abort_http(5);
        await assert.rejects(pending, /cancelled/);
    } finally { globalThis.fetch = original; }
});


test('malformed pasted keys never appear in validation errors', async () => {
    const secret='fake-secret\nembedded';
    await assert.rejects(http_request(6,'GET','https://provider.example/models',JSON.stringify([['authorization',`Bearer ${secret}`]]),'',1000), error=>!error.message.includes('fake-secret')&&/key|header/i.test(error.message));
});

test('HTTP 200 error envelopes cannot echo the key into the assistant', async () => {
    const original=globalThis.fetch;
    try {
        globalThis.fetch=async()=>new Response('{"error":{"message":"fake-session-key"}}',{status:200});
        const response=JSON.parse(await http_request(7,'POST','https://provider.example/chat',JSON.stringify([['authorization','Bearer fake-session-key']]),'{}',1000));
        assert.ok(!response.text.includes('fake-session-key'));
    } finally {globalThis.fetch=original;}
});

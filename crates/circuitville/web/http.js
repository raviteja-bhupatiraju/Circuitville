const controllers = new Map();

export function install_http_pump(callback) {
    const timer = setInterval(callback, 20);
    timer.unref?.(); // Node integration tests should exit when workers finish.
}
export function abort_http(id) { controllers.get(id)?.abort(); }

export async function http_request(id, method, address, headerJson, body, timeout) {
    let url, headers;
    try {
        url = new URL(address);
        headers = new Headers(JSON.parse(headerJson));
    } catch (_) {
        throw new Error('Check the API URL and key format. API keys must be a single line.');
    }
    if (!['https:', 'http:'].includes(url.protocol) || url.username || url.password) {
        throw new Error('Use an HTTP or HTTPS API endpoint without embedded credentials.');
    }
    if (headers.has('anthropic-version')) headers.set('anthropic-dangerous-direct-browser-access', 'true');
    if (method === 'POST') headers.set('content-type', 'application/json');
    const controller = new AbortController();
    controllers.set(id, controller);
    let timedOut = false;
    const timer = setTimeout(() => { timedOut = true; controller.abort(); }, timeout);
    try {
        const response = await fetch(url.href, {
            method, headers, body: method === 'GET' ? undefined : body,
            mode: 'cors', credentials: 'omit', redirect: 'error', cache: 'no-store', signal: controller.signal,
        });
        let text = await response.text();
        for (const name of ['authorization', 'x-api-key']) {
            const secret = headers.get(name)?.replace(/^Bearer\s+/i, '');
            if (secret) text = text.split(secret).join('[redacted]');
        }
        const retry = response.headers.get('retry-after');
        const seconds = retry && /^\d+$/.test(retry.trim()) ? Number(retry.trim()) : null;
        return JSON.stringify({status: response.status, text, retry_after: seconds});
    } catch (_) {
        if (controller.signal.aborted) throw new Error(timedOut ? 'The API request timed out. Try again.' : 'Request cancelled.');
        throw new Error('The browser could not reach the API endpoint. Check the address and connection. The provider must allow browser requests (CORS); otherwise use a CORS-enabled endpoint or proxy.');
    } finally {
        clearTimeout(timer);
        controllers.delete(id);
    }
}

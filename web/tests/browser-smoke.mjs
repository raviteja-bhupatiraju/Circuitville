// Run with a web-tests build and Playwright installed. The page is served below
// a project subpath to catch broken GitHub Pages URLs.
import assert from 'node:assert/strict';
import {chromium} from 'playwright';
const browser = await chromium.launch({headless: true});
try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto('http://127.0.0.1:8080/web/');
    await page.locator('#loading').waitFor({state: 'hidden', timeout: 90000});
    assert.equal(await page.evaluate(() => crossOriginIsolated), true);
    await page.evaluate(async () => {
        const module = await import('./pkg/circuitville.js');
        window.testHost = new module.WebTestHost();
    });
    const run = code => page.evaluate(code => testHost.run(code), code);
    const snapshot = () => page.evaluate(() => JSON.parse(testHost.snapshot()));
    const until = async predicate => {
        const end = Date.now() + 15000;
        while (Date.now() < end) {
            const state = await snapshot();
            if (predicate(state)) return state;
            await new Promise(r => setTimeout(r, 25));
        }
        throw new Error(`Timed out: ${JSON.stringify(await snapshot())}`);
    };
    await run("print('finite program')\n");
    assert.match((await until(s => !s.running && s.console.includes('finite program'))).console, /finite program/);
    await run('while True:\n    pass\n');
    await until(s => s.running);
    assert.equal(await page.evaluate(() => 2 + 2), 4, 'UI must respond during an infinite Python loop');
    await page.evaluate(() => testHost.stop());
    await until(s => !s.running);
    await run("from gpiozero import LED\nfrom time import sleep\nled = LED(17)\nwhile True:\n    led.on()\n    sleep(.1)\n    led.off()\n    sleep(.1)\n");
    await until(s => s.high);
    await until(s => !s.high && s.running);
    await page.evaluate(() => testHost.stop());
    await until(s => !s.running);
    await run("from gpiozero import Button\nbutton=Button(2)\nbutton.wait_for_press()\nprint('button pressed')\n");
    await until(s => s.state === 'Running');
    await page.evaluate(() => testHost.press_button(true));
    await until(s => !s.running && s.console.includes('button pressed'));
    await page.evaluate(() => testHost.press_button(false));
    await run("raise ValueError('test error')\n");
    assert.match((await until(s => !s.running && s.console.includes('test error'))).console, /ValueError/);
    // A queued Run followed immediately by Stop must not start later.
    await page.evaluate(() => { testHost.run('while True:\n    pass\n'); testHost.stop(); });
    await until(s => !s.running);
    await run("print('restart works')\n");
    await until(s => !s.running && s.console.includes('restart works'));
    assert.equal(await page.evaluate(() => testHost.upload_preserves_saved()), true);
    await page.evaluate(() => testHost.save_profile());
    await page.reload();
    await page.locator('#loading').waitFor({state: 'hidden', timeout: 90000});
    const profile = await page.evaluate(() => {
        const files = JSON.parse(localStorage.getItem('circuitville.files.v1'));
        return JSON.parse(new TextDecoder().decode(new Uint8Array(files['/circuitville/profiles/web-test.json'])));
    });
    assert.equal(profile.quest['w1-1-light-it'].stars, 3);
    await page.keyboard.press('Control+Shift+S');
    await page.waitForFunction(async () => (await import('./pkg/circuitville.js')).save_dialog_open());
    assert.deepEqual(errors, []);
    await page.screenshot({path: '.build/browser-smoke.png'});
    console.log('Browser startup, workers, finite/infinite execution, Stop, blink, error, restart and persistence passed.');
} finally { await browser.close(); }

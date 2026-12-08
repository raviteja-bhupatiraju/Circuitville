#!/usr/bin/env python3
"""Build the single-file browser release that opens from disk (file://), with no server.

Independent of build-web.py and the native build: it uses the `single-thread` feature (no worker threads, no shared
memory) and Asyncify so the learner's program can suspend and resume on the page's own thread.
Needs: Rust nightly with the wasm32-unknown-unknown target, the wasm-bindgen CLI matching Cargo.lock, and
binaryen >= 120 (`wasm-opt`; set WASM_OPT to its path if it is not on PATH).
"""
import base64
import gzip
import os
import re
from pathlib import Path
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
lock = tomllib.loads((ROOT / 'Cargo.lock').read_text())
bindgen_version = next(p['version'] for p in lock['package'] if p['name'] == 'wasm-bindgen')
actual = subprocess.check_output(['wasm-bindgen', '--version'], text=True).strip()
if actual != f'wasm-bindgen {bindgen_version}':
    raise SystemExit(f'Install the matching CLI: cargo install wasm-bindgen-cli --version {bindgen_version} --locked')
wasm_opt = os.environ.get('WASM_OPT') or shutil.which('wasm-opt') or ''
found = re.search(r'version[_ ](\d+)', subprocess.check_output([wasm_opt, '--version'], text=True)) if wasm_opt else None
if not found or int(found[1]) < 120:
    raise SystemExit('Need binaryen >= 120 (the wasm-opt crate bundles an older one); set WASM_OPT to its wasm-opt')

env = dict(os.environ, RUSTFLAGS='-C link-arg=-zstack-size=33554432')
features = 'single-thread' + (',web-tests' if os.environ.get('CIRCUITVILLE_WEB_TESTS') == '1' else '')
subprocess.run(['cargo', '+nightly', 'rustc', '--locked', '--release', '-p', 'circuitville', '--lib', '--crate-type', 'cdylib',
                '--target', 'wasm32-unknown-unknown', '--features', features], env=env, check=True)
target = Path(env.get('CARGO_TARGET_DIR', ROOT / 'target'))
out = ROOT / 'dist' / 'offline'
shutil.rmtree(out, ignore_errors=True)
subprocess.run(['wasm-bindgen', str(target / 'wasm32-unknown-unknown/release/circuitville.wasm'), '--target', 'web',
                '--keep-debug', '--out-dir', str(out / 'pkg'), '--out-name', 'circuitville'], check=True)
pkg = out / 'pkg'
snippet = next((pkg / 'snippets').iterdir()).name
# Only the interpreter's call path can suspend: indirect calls are ignored everywhere else, and the listed functions
# (the interpreter, its hardware calls and the coroutine entry) are instrumented together with their direct callers.
subprocess.run([wasm_opt, str(pkg / 'circuitville_bg.wasm'), '-O2', '--asyncify',
                f'--pass-arg=asyncify-imports@./snippets/{snippet}/web/coroutine.js.yield_now',
                '--pass-arg=asyncify-ignore-indirect',
                '--pass-arg=asyncify-addlist@*minipy*,*web::coroutine::circuitville_program*',
                *(['-g'] if os.environ.get('CIRCUITVILLE_KEEP_NAMES') else ['--strip-debug']), '-o', str(pkg / 'circuitville_bg.wasm')], check=True)
print(f'Offline build: {pkg} ({(pkg / "circuitville_bg.wasm").stat().st_size / 1e6:.1f} MB wasm)')

if os.environ.get('CIRCUITVILLE_WEB_TESTS') != '1':
    esbuild = os.environ.get('ESBUILD') or shutil.which('esbuild')
    if not esbuild:
        raise SystemExit('Need esbuild to inline the page (set ESBUILD to its path)')
    shutil.copyfile(ROOT / 'web' / 'offline-main.js', pkg / 'offline-main.js')
    subprocess.run([esbuild, str(pkg / 'offline-main.js'), '--bundle', '--format=esm', '--minify', '--target=es2022',
                    f'--outfile={out / "bundle.js"}', '--log-level=warning'], check=True)
    esc = lambda text: text.replace('</script', '<\\/script')
    wasm = base64.b64encode(gzip.compress((pkg / 'circuitville_bg.wasm').read_bytes(), 9)).decode()
    page = (ROOT / 'web' / 'offline.html').read_text(encoding='utf-8')
    for marker, text in (('/*STYLE*/', (ROOT / 'web' / 'style.css').read_text(encoding='utf-8')),
                         ('/*SCRIPT*/', esc((out / 'bundle.js').read_text(encoding='utf-8'))), ('/*WASM*/', wasm)):
        page = page.replace(marker, text)
    (out / 'circuitville.html').write_text(page, encoding='utf-8')
    shutil.copytree(ROOT / 'tutorial' / 'web', out / 'tutorial')
    (out / 'bundle.js').unlink()
    print(f'Single file: {out / "circuitville.html"} ({(out / "circuitville.html").stat().st_size / 1e6:.1f} MB); keep tutorial/ beside it for the Field Guide')

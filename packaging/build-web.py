#!/usr/bin/env python3
"""Build the additional browser release; native Cargo commands stay unchanged."""
import os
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
env = dict(os.environ)
# Isolate atomics flags and the nightly standard library to the browser build.
env['RUSTFLAGS'] = '-C target-feature=+atomics,+bulk-memory,+mutable-globals -C link-arg=-zstack-size=33554432 -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=1073741824'
subprocess.run(['cargo', '+nightly', 'rustc', '--locked', '--release', '-p', 'circuitville', '--lib', '--crate-type', 'cdylib',
                '--target', 'wasm32-unknown-unknown', *(['--features', 'web-tests'] if os.environ.get('CIRCUITVILLE_WEB_TESTS') == '1' else []), '-Z', 'build-std=std,panic_abort', '--', '-C', 'link-arg=--export=__wasm_init_tls', '-C', 'link-arg=--export=__tls_size', '-C', 'link-arg=--export=__tls_align', '-C', 'link-arg=--export=__tls_base'], env=env, check=True)
out = ROOT / 'dist' / 'web'
out.mkdir(parents=True, exist_ok=True)
for name in ['index.html', 'app.js', 'style.css', 'isolation-worker.js', 'thread-worker.js', 'serve.py', 'start-web.cmd']:
    shutil.copyfile(ROOT / 'web' / name, out / name)
shutil.copytree(ROOT / 'tutorial' / 'web', out / 'tutorial', dirs_exist_ok=True)
target = Path(env.get('CARGO_TARGET_DIR', ROOT / 'target'))
subprocess.run(['wasm-bindgen', str(target / 'wasm32-unknown-unknown/release/circuitville.wasm'),
                '--target', 'web', '--out-dir', str(out / 'pkg'), '--out-name', 'circuitville'], check=True)
(out / '.nojekyll').touch()
print(f'Browser release: {out}\nOpen locally: python dist/web/serve.py')

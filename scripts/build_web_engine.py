"""Rebuild the browser-only practice engine. Requires wasm-bindgen CLI 0.2.131."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from package_reader import notices

ROOT = Path(__file__).resolve().parents[1]
TARGET = 'wasm32-unknown-unknown'
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--check', action='store_true', help='Compare against the shipped browser module')
options = parser.parse_args()
version = subprocess.check_output(['wasm-bindgen', '--version'], text=True).strip()
if version != 'wasm-bindgen 0.2.131':
    raise SystemExit('Install wasm-bindgen-cli 0.2.131 with --locked.')
env = dict(os.environ, CARGO_PROFILE_RELEASE_OPT_LEVEL='s', CARGO_PROFILE_RELEASE_STRIP='debuginfo')
subprocess.run(['cargo', 'build', '--manifest-path', 'src-tauri/Cargo.toml', '-p', 'pusaka-engine',
                '--lib', '--target', TARGET, '--release', '--locked'], cwd=ROOT, env=env, check=True)
build = Path(env.get('CARGO_TARGET_DIR', ROOT / 'src-tauri' / 'target'))
module = build / TARGET / 'release' / 'pusaka_engine.wasm'
metadata = json.loads(subprocess.check_output([
    'cargo', 'metadata', '--locked', '--format-version', '1', '--filter-platform', TARGET,
], cwd=ROOT / 'src-tauri' / 'engine', env=env))
text = [b'Pusaka browser engine. Includes Parano1d code with local application bindings.']
for name in ('NOTICE', 'LICENSE'):
    text.append((ROOT / 'third-party' / 'parano1d' / name).read_text(encoding='utf-8').encode())
text.append(notices(metadata))
notice = ROOT / 'public/licenses/engine.txt'
data = b'\n\n'.join(text) + b'\n'
if options.check:
    if notice.read_bytes() != data:
        raise SystemExit('The browser engine notices have changed. Rebuild after review.')
else:
    notice.write_bytes(data)
with tempfile.TemporaryDirectory() as temp:
    subprocess.run(['wasm-bindgen', '--target', 'web', '--out-dir', temp, '--out-name', 'pusaka',
                    '--no-typescript', module], check=True, cwd=ROOT)
    for filename in ['pusaka.js', 'pusaka_bg.wasm']:
        source = Path(temp) / filename
        dest = ROOT / 'public' / 'engine' / filename
        if options.check:
            if source.read_bytes() != dest.read_bytes():
                raise SystemExit(f'Browser engine differs from the checked-in {filename}. Check the toolchain.')
        else:
            shutil.copyfile(source, dest)
subprocess.run(['node', '--test', 'tests/wasm.test.mjs'], cwd=ROOT, check=True)

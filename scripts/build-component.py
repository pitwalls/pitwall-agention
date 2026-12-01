#!/usr/bin/env python3
"""Copy the actual Cargo-reported component; never guess package/artifact names."""
import json, pathlib, shutil, subprocess, sys, tomllib
from build_env import environment
root = pathlib.Path(__file__).resolve().parent.parent
name = tomllib.loads((root / 'Cargo.toml').read_text())['package']['name']
result = subprocess.run(['cargo', 'build', '--locked', '--release', '--target', 'wasm32-wasip2', '--message-format=json'], cwd=root, env=environment()[0], text=True, stdout=subprocess.PIPE)
outputs = []
for line in result.stdout.splitlines():
    message = json.loads(line)
    if message.get('reason') == 'compiler-message':
        sys.stderr.write(message['message'].get('rendered') or '')
    if message.get('reason') == 'compiler-artifact' and message['target']['name'] == name.replace('-', '_'):
        outputs.extend(p for p in message.get('filenames', []) if p.endswith('.wasm'))
if result.returncode:
    raise SystemExit(result.returncode)
if len(outputs) != 1:
    raise SystemExit('Expected one Cargo-reported component artifact; found ' + repr(outputs))
shutil.copyfile(outputs[0], root / 'tile.wasm')

for private_path in environment()[1]:
    if private_path in (root / "tile.wasm").read_bytes():
        raise SystemExit("Component contains a private build path")

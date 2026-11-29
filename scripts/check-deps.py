#!/usr/bin/env python3
"""Public-SDK boundary; never allow host/core into the guest dependency graph."""
import json, re, subprocess
from pathlib import Path
root = Path(__file__).resolve().parent.parent
pin = (root / '.pitwall-sdk-rev').read_text().strip()
if not re.fullmatch(r'[0-9a-f]{40}', pin):
    raise SystemExit('A final 40-character Pitwall candidate pin is required before resolving/building.')
metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--locked', '--all-features', '--format-version', '1'], cwd=root))
packages = {p['id']: p for p in metadata['packages']}
nodes = {p['id']: p for p in metadata['resolve']['nodes']}
top = metadata['resolve']['root']
errors = []
for dependency in nodes[top]['deps']:
    package = packages[dependency['pkg']]
    name = package['name']
    if name == 'pitwall-extension-test':
        if any(kind['kind'] != 'dev' for kind in dependency['dep_kinds']):
            errors.append('pitwall-extension-test must be dev-only')
    elif name.startswith('pitwall') and name != 'pitwall-extension':
        errors.append('non-public direct Pitwall dependency: ' + name)
    if name in ('pitwall-extension', 'pitwall-extension-test'):
        source = package.get('source') or ''
        if not source.startswith('git+https://github.com/pitwalls/pitwall?rev=' + pin + '#') or not source.endswith('#' + pin):
            errors.append('public SDK/harness must resolve to the exact pinned Pitwall commit: ' + name)
    if package.get('source') is None and not Path(package['manifest_path']).resolve().is_relative_to(root):
        errors.append('path dependency outside this source repository: ' + name)
seen, todo = set(), [top]
while todo:
    package_id = todo.pop()
    if package_id in seen:
        continue
    seen.add(package_id)
    package = packages[package_id]
    name = package['name']
    if package_id != top and name.startswith('pitwall') and name not in ('pitwall-extension', 'pitwall-extension-macros'):
        errors.append('private host dependency reachable from tile.wasm: ' + name)
    if package.get('source') is None and not Path(package['manifest_path']).resolve().is_relative_to(root):
        errors.append('guest path dependency outside this source repository: ' + name)
    for dependency in nodes[package_id]['deps']:
        if any(kind['kind'] != 'dev' for kind in dependency['dep_kinds']):
            todo.append(dependency['pkg'])
if errors:
    raise SystemExit('\n'.join(sorted(set(errors))))
print('Public SDK dependency boundary passes at ' + pin)

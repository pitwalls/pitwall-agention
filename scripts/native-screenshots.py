#!/usr/bin/env python3
"""Capture real native fixture UI in a temporary matching Pitwall worktree.

macOS only. The fixture uses isolated app data and fake HTTP, never OS trust
mutations, live accounts or native server/plugin commands.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--pitwall', required=True, type=Path, help='Existing Pitwall Git checkout; working files stay unchanged')
parser.add_argument('--out', type=Path, default=ROOT / 'target/native-screenshots')
parser.add_argument('--skip-build', action='store_true', help='Use the already built tile.wasm')
args = parser.parse_args()
if sys.platform != 'darwin':
    raise SystemExit('Native publication screenshots currently require macOS.')
pin = (ROOT / '.pitwall-sdk-rev').read_text().strip()
run = lambda argv, **kw: subprocess.run(argv, check=True, **kw)
if not args.skip_build:
    run([sys.executable, str(ROOT / 'scripts/build-component.py')], cwd=ROOT)
with tempfile.TemporaryDirectory(prefix='agention-native-shots-') as temporary:
    checkout = Path(temporary) / 'pitwall'
    run(['git', '-C', str(args.pitwall.resolve()), 'worktree', 'add', '--detach', str(checkout), pin])
    try:
        module = checkout / 'crates/pitwall-app/src/tiles/shipped_tests.rs'
        module.write_text(module.read_text() + '''
#[test]
#[ignore]
fn agention_publication_shots() {
    let source=PathBuf::from(std::env::var("AGENTION_EXTENSION_SOURCE").expect("isolated extension source"));
    run(&source);
}
''')
        env = dict(os.environ, AGENTION_EXTENSION_SOURCE=str(ROOT), PITWALL_TILE_SHOTS=str(args.out.resolve()))
        env.setdefault('CARGO_TARGET_DIR', str(ROOT / 'target/native-host'))
        run(['cargo', 'test', '--locked', '-p', 'pitwall-app', '--lib', 'agention_publication_shots', '--', '--ignored'], cwd=checkout, env=env)
    finally:
        run(['git', '-C', str(args.pitwall.resolve()), 'worktree', 'remove', '--force', str(checkout)])

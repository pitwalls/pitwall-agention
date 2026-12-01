"""One portable compiler environment for builds, tests and their WASM children."""
import os
from pathlib import Path
import shlex

ROOT = Path(__file__).resolve().parent.parent

def environment(root=ROOT, base=None):
    env = dict(os.environ if base is None else base)
    encoded = env.get('CARGO_ENCODED_RUSTFLAGS')
    flags = encoded.split('\x1f') if encoded else shlex.split(env.get('RUSTFLAGS', ''), posix=os.name != 'nt')
    cargo_home = Path(env.get('CARGO_HOME', Path.home() / '.cargo')).expanduser()
    target = Path(env.get('CARGO_TARGET_DIR', root / 'target')).expanduser()
    if not cargo_home.is_absolute():
        cargo_home = Path(root) / cargo_home
    if not target.is_absolute():
        target = Path(root) / target
    mappings = [(Path(root), '/source/agention'), (cargo_home, '/cargo'), (target, '/target')]
    seen = set()
    forbidden = []
    for source, destination in mappings:
        for path in (source.absolute(), source.resolve()):
            raw = str(path)
            if raw not in seen:
                seen.add(raw)
                flags.append('--remap-path-prefix=' + raw + '=' + destination)
                forbidden.append(raw.encode())
    env['CARGO_ENCODED_RUSTFLAGS'] = '\x1f'.join(flags)
    return env, forbidden

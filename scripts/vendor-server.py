#!/usr/bin/env python3
"""Vendor the exact published Agention server, with all notices; never run npm."""
import base64
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import tarfile
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
VERSION = '0.9.0'
URL = 'https://registry.npmjs.org/@wayfarerlabs/agention/-/agention-0.9.0.tgz'
SHA256 = '75e25351d237014cfeeb95d4ab03ca8796ac140075c4d77c4f34f51a3fe4f807'
SHA512 = 'OV1TY0BjWFsVX0Cra4yyztkR/yAUN2yzegvqeqP3sOmjxh6g1ZYuZaho7+SjlzwNE4xhyI+dGLNootGZvBLAxQ=='

def main():
    with urllib.request.urlopen(URL, timeout=30) as response:
        archive = response.read((8 << 20) + 1)
    assert len(archive) <= 8 << 20
    assert hashlib.sha256(archive).hexdigest() == SHA256
    assert base64.b64encode(hashlib.sha512(archive).digest()).decode() == SHA512
    destination = ROOT / 'vendor' / ('agention-' + VERSION)
    files = []
    seen = set()
    with tarfile.open(fileobj=io.BytesIO(archive), mode='r:gz') as package:
        for member in package.getmembers():
            assert member.isfile() and member.name.startswith('package/')
            name = member.name.removeprefix('package/')
            path = PurePosixPath(name)
            assert not path.is_absolute() and '..' not in path.parts and '\\' not in name
            assert name.casefold() not in seen and member.size <= 8 << 20
            seen.add(name.casefold())
            contents = package.extractfile(member).read()
            assert len(contents) == member.size
            target = destination / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(contents)
            files.append({'path': name, 'bytes': len(contents), 'sha256': hashlib.sha256(contents).hexdigest()})
    assert len(files) == 19 and sum(f['bytes'] for f in files) == 10308934
    files.sort(key=lambda f: f['path'])
    receipt = {'package': '@wayfarerlabs/agention', 'version': VERSION, 'url': URL, 'archiveSha256': SHA256,
               'npmIntegrity': 'sha512-' + SHA512, 'license': 'MIT', 'files': files}
    (ROOT / 'vendor' / 'agention-server.json').write_text(json.dumps(receipt, indent=2) + '\n')
    lines = ['// Generated from the pinned npm distribution by scripts/vendor-server.py.',
             'pub const FILES: &[(&str, &[u8], &str)] = &[']
    for f in files:
        lines.append('    (' + json.dumps(f['path']) + ', include_bytes!(' +
                     json.dumps('../vendor/agention-' + VERSION + '/' + f['path']) + '), ' + json.dumps(f['sha256']) + '),')
    lines.append('];\n')
    (ROOT / 'src' / 'bundled_server_files.rs').write_text('\n'.join(lines))
    notice = ('This extension includes @wayfarerlabs/agention ' + VERSION + ', published by WayfarerLabs.\n'
              'The included server/web distribution is MIT-licensed and has no external runtime npm dependencies.\n'
              'Source: https://github.com/WayfarerLabs/agention/tree/v' + VERSION + '\n'
              'Published archive SHA-256: ' + SHA256 + '\n\n'
              + (destination / 'LICENSE').read_text() + '\n\nThird-party notices for the bundled server and web UI:\n\n'
              + (destination / 'dist/THIRD-PARTY-NOTICES.txt').read_text())
    (ROOT / 'NOTICE').write_text(notice)
    print(f'Vendored {len(files)} verified server files; {sum(f["bytes"] for f in files):,} bytes; MIT and third-party notices retained.')

if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Repackage verified official Node binaries, without npm, for private runtimes.
No source archive is executed. Keep official license text beside each artifact.
"""
import argparse, concurrent.futures, gzip, hashlib, io, json, tarfile, urllib.request, zipfile
from pathlib import Path
VERSION = "24.23.0"
PINS = {
    "darwin-arm64.tar.gz": "fceeebf57c1f4f18aa6aa92114e60e3a55fa8a31210fffac52a2886b24a957c6",
    "darwin-x64.tar.gz": "fea7684ed898b204119a840a8283e7062eb61c5a185c1965996d2ebfc36ef666",
    "linux-arm64.tar.gz": "bf65da170e4379961830989f2ae8e56cc537797ff836568da955ea66a267a7fd",
    "linux-x64.tar.gz": "87245483164e626bcc267117435d5642609c53df37a26cc51d9545cc9956b49a",
    "win-arm64.zip": "aae1d7736df4a9ba8d29aa4e15690b067f3444d19c1988ffddc9edfa7e9fc348",
    "win-x64.zip": "7f8cb5585b380e593928948c25f94dedea987f5f5a8d51fbbf3b2a1511cc8772",
}
TARGETS = {"darwin-arm64":"macos-aarch64", "darwin-x64":"macos-x86_64", "linux-arm64":"linux-aarch64", "linux-x64":"linux-x86_64", "win-arm64":"windows-aarch64", "win-x64":"windows-x86_64"}
def build(item, out):
    archive, expected = item
    name = "node-v" + VERSION + "-" + archive
    source = "https://nodejs.org/dist/v" + VERSION + "/" + name
    with urllib.request.urlopen(source, timeout=120) as response:
        data = response.read((128 << 20) + 1)
    assert len(data) <= 128 << 20 and hashlib.sha256(data).hexdigest() == expected, name
    stem = archive.removesuffix(".tar.gz").removesuffix(".zip")
    prefix = "node-v" + VERSION + "-" + stem + "/"
    if archive.endswith(".zip"):
        with zipfile.ZipFile(io.BytesIO(data)) as package:
            executable = package.read(prefix + "node.exe")
            license_text = package.read(prefix + "LICENSE")
    else:
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as package:
            executable = package.extractfile(prefix + "bin/node").read()
            license_text = package.extractfile(prefix + "LICENSE").read()
    assert 0 < len(executable) <= 128 << 20
    target = TARGETS[stem]
    artifact = "node-v" + VERSION + "-" + target + ".gz"
    packed = gzip.compress(executable, compresslevel=9, mtime=0)
    assert len(packed) <= 50 << 20
    (out / artifact).write_bytes(packed)
    (out / (target + "-LICENSE")).write_bytes(license_text)
    row = {"target":target,"url":source,"archiveSha256":expected,"binarySha256":hashlib.sha256(executable).hexdigest(),"binaryBytes":len(executable),"asset":artifact,"sha256":hashlib.sha256(packed).hexdigest(),"bytes":len(packed),"licenseSha256":hashlib.sha256(license_text).hexdigest()}
    print(json.dumps(row), flush=True)
    return row
if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--out",type=Path,required=True);args=parser.parse_args();args.out.mkdir(parents=True,exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        rows=list(pool.map(lambda item:build(item,args.out),PINS.items()))
    (args.out / "receipt.json").write_text(json.dumps({"version":VERSION,"runtimes":rows},indent=2)+"\n")

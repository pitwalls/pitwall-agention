#!/usr/bin/env python3
"""Run the pinned private runtime/server in isolated temporary data, with no PATH.
No user databases, keys, global runtimes or Tailscale settings are touched.
"""
import argparse, gzip, hashlib, json, os, platform, socket, ssl, subprocess, tempfile, time, urllib.request
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--artifacts",type=Path,required=True);parser.add_argument("--openssl",type=Path,required=True);args=parser.parse_args()
os_name={"Darwin":"macos","Windows":"windows","Linux":"linux"}[platform.system()]
arch={"arm64":"aarch64","aarch64":"aarch64","AMD64":"x86_64","x86_64":"x86_64"}[platform.machine()]
receipt=json.loads((ROOT/"vendor/node-runtime.json").read_text());asset=next(a for a in receipt["runtimes"] if a["target"]==os_name+"-"+arch)
packed=(args.artifacts/asset["asset"]).read_bytes();assert hashlib.sha256(packed).hexdigest()==asset["sha256"]
binary=gzip.decompress(packed);assert len(binary)<=128<<20 and hashlib.sha256(binary).hexdigest()==asset["binarySha256"]
with tempfile.TemporaryDirectory(prefix="pitwall-private-server-smoke-") as temporary:
    data=Path(temporary);node=data/("node.exe" if os_name=="windows" else "node");node.write_bytes(binary);node.chmod(0o700)
    empty_path_env={"PATH":""}
    # Windows needs its system library directory, without exposing other values.
    if os_name=="windows" and "SystemRoot" in os.environ:empty_path_env["SystemRoot"]=os.environ["SystemRoot"]
    runtime_version=subprocess.check_output([str(node),"--version"],env=empty_path_env,text=True).strip();assert runtime_version=="v24.23.0"
    entry=ROOT/"vendor/agention-0.9.1/dist/agention.js"
    server_version=subprocess.check_output([str(node),str(entry),"version"],env=empty_path_env,text=True).strip();assert server_version=="agention 0.9.1"
    cert=data/"cert.pem";key=data/"test-only-key.pem"
    subprocess.run([str(args.openssl),"req","-x509","-newkey","rsa:2048","-nodes","-keyout",str(key),"-out",str(cert),"-days","1","-subj","/CN=localhost","-addext","subjectAltName=DNS:localhost"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True)
    with socket.socket() as port_socket:port_socket.bind(("127.0.0.1",0));port=port_socket.getsockname()[1]
    origin="https://localhost:"+str(port)
    with (data/"server-output.log").open("wb") as log:
        server=subprocess.Popen([str(node),str(entry),"serve","--data",str(data/"state"),"--origin",origin,"--listen","127.0.0.1:"+str(port),"--tls-cert",str(cert),"--tls-key",str(key)],env=empty_path_env,stdout=log,stderr=log)
        try:
            trust=ssl.create_default_context(cafile=str(cert));deadline=time.monotonic()+20
            while True:
                assert server.poll() is None,"The isolated server exited; user data was not used."
                try:
                    with urllib.request.urlopen(origin+"/api/web/session",context=trust,timeout=1) as response:session=json.load(response)
                    assert session["operator_exists"] is False
                    break
                except (OSError,urllib.error.URLError):
                    if time.monotonic()>=deadline:raise RuntimeError("The isolated HTTPS server did not become ready.")
                    time.sleep(0.1)
        finally:
            server.terminate()
            try:server.wait(timeout=5)
            except subprocess.TimeoutExpired:server.kill();server.wait()
    print(json.dumps({"runtime":runtime_version,"server":server_version,"target":asset["target"],"globalPathEmpty":True,"httpsLoopbackReady":True,"isolatedData":True}))

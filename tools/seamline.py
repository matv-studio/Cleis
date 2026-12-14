#!/usr/bin/env python3
"""The servers Cleis ships with (D-257): taken from the server archive of the Seamline version
named in Cargo.toml (`seamline-server = { git = …, tag = "vX.Y.Z" }`), checked against its
SHA256SUMS. The version must be published on github.com/matv-studio/Seamline.

Usage: python3 tools/seamline.py fetch DEST       (or: python3 tools/seamline.py version)
With SEAMLINE_FROM=DIR (its SHA256SUMS and the archive, e.g. from `gh release download`, which
also reads a draft), nothing is downloaded.

DEST/server/     the files Cleis sends to a NAS or another machine, named as nas.rs asks
                 (seamline-server-x86_64, seamline-server-arm_64, SeamlineServer_*.qpkg,
                 seamline-server-macos-x86_64, seamline-server-macos-arm_64, seamline-server.exe)
DEST/windows-x64/seamline-server.exe, DEST/macos-arm64/seamline-server,
DEST/macos-x64/seamline-server   the server of this computer, beside Cleis
DEST/SERVER.md   the server's guide; DEST/THIRD_PARTY_LICENSES.txt its licences
"""
import hashlib
import io
import os
import pathlib
import re
import sys
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RELEASES = "https://github.com/matv-studio/Seamline/releases/download"


def version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'seamline-server\s*=\s*\{[^}]*tag\s*=\s*"v([0-9.]+)"', text)
    if not m:
        sys.exit("no Seamline tag in Cargo.toml")
    return m.group(1)


def get(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "cleis-build"})
    with urllib.request.urlopen(req, timeout=300) as r:
        return r.read()


def fetch(dest: pathlib.Path) -> None:
    ver = version()
    base = f"{RELEASES}/v{ver}"
    local = os.environ.get("SEAMLINE_FROM")
    read = (lambda n: (pathlib.Path(local) / n).read_bytes()) if local else (lambda n: get(f"{base}/{n}"))
    sums = read("SHA256SUMS").decode()
    line = next((l for l in sums.splitlines()
                 if re.match(rf"^[0-9a-f]{{64}}\s+\*?Seamline-Server-{re.escape(ver)}-[0-9a-f]+\.zip$", l)), None)
    if not line:
        sys.exit(f"no server archive in Seamline v{ver}")
    digest, name = line.split()[0], line.split()[-1].lstrip("*")
    data = read(name)
    if hashlib.sha256(data).hexdigest() != digest:
        sys.exit(f"{name}: SHA-256 differs from SHA256SUMS")
    top = name[: -len(".zip")]
    z = zipfile.ZipFile(io.BytesIO(data))

    def put(entry: str, to: pathlib.Path) -> None:
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_bytes(z.read(f"{top}/{entry}"))
        to.chmod(0o755)

    server = dest / "server"
    put("linux-x64/seamline-server", server / "seamline-server-x86_64")
    put("linux-arm64/seamline-server", server / "seamline-server-arm_64")
    put("macos-x64/seamline-server", server / "seamline-server-macos-x86_64")
    put("macos-arm64/seamline-server", server / "seamline-server-macos-arm_64")
    put("windows-x64/seamline-server.exe", server / "seamline-server.exe")
    for n in z.namelist():
        if n.startswith(f"{top}/qnap/") and n.endswith(".qpkg"):
            put(n[len(top) + 1:], server / pathlib.PurePosixPath(n).name)
    put("windows-x64/seamline-server.exe", dest / "windows-x64" / "seamline-server.exe")
    put("macos-arm64/seamline-server", dest / "macos-arm64" / "seamline-server")
    put("macos-x64/seamline-server", dest / "macos-x64" / "seamline-server")
    put("README.md", dest / "SERVER.md")
    put("THIRD_PARTY_LICENSES.txt", dest / "THIRD_PARTY_LICENSES.txt")
    print(f"Seamline v{ver}: {name} -> {dest}")
    for p in sorted(server.iterdir()):
        print(f"  server/{p.name}")


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "version":
        print(version())
    elif len(sys.argv) == 3 and sys.argv[1] == "fetch":
        fetch(pathlib.Path(sys.argv[2]))
    else:
        sys.exit(__doc__)

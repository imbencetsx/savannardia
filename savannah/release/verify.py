"""Produce or verify the matched set of tested desktop packages."""
import argparse
import hashlib
import json
import pathlib
import subprocess

# What each package's own job says about its signature, in savannardia-SYSTEM.signing.
SIGNING = {"macos": ("ad-hoc", "developer-id", "notarized"), "windows": ("unsigned", "authenticode")}
FILES = ("savannardia-macos-arm64.dmg", "savannardia-windows-x64.exe",
         "savannardia-linux-x64.deb", "savannardia-linux-x64.tar.gz")


def digest(path):
    if path.is_symlink() or not path.is_file() or not path.stat().st_size:
        raise ValueError(f"Missing or empty candidate: {path}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def signing(folder):
    said = {system: (folder / f"savannardia-{system}.signing").read_text().strip() for system in SIGNING}
    check_signing(said)
    return said


def check_signing(said):
    if set(said) != set(SIGNING) or any(said[system] not in known for system, known in SIGNING.items()):
        raise ValueError(f"Unknown signing: {said}")


def verify(folder, record=False):
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    version = dict(line.split("=", 1) for line in pathlib.Path("version.env").read_text().splitlines()
                   if "=" in line)["ARDIA_VERSION"]
    expected = {"commit": sha, "version": version, "sha256": {name: digest(folder / name) for name in FILES}}
    path = folder / "SHA256.json"
    if record:
        path.write_text(json.dumps({**expected, "signing": signing(folder)}, indent=2) + "\n")
        for system in SIGNING:
            (folder / f"savannardia-{system}.signing").unlink()
    found = json.loads(path.read_text())
    check_signing(found.get("signing", {}))
    if {key: value for key, value in found.items() if key != "signing"} != expected:
        raise SystemExit("Wrong commit, version or installer checksum")
    return found


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=pathlib.Path)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    print(json.dumps(verify(args.folder, args.record), indent=2))

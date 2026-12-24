"""Produce or verify a matched pair of tested desktop installers."""
import argparse
import hashlib
import json
import pathlib
import subprocess

FILES = ("savannardia-linux-x64.tar.gz", "savannardia-windows-x64.exe")


def digest(path):
    if path.is_symlink() or not path.is_file() or not path.stat().st_size:
        raise ValueError(f"Missing or empty candidate: {path}")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def manifest(folder, commit, version):
    return {"commit": commit, "version": version,
            "sha256": {name: digest(folder / name) for name in FILES}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=pathlib.Path)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    version = dict(line.split("=", 1) for line in pathlib.Path("version.env").read_text().splitlines()
                   if "=" in line)["ARDIA_VERSION"]
    expected = manifest(args.folder, sha, version)
    record = args.folder / "SHA256.json"
    if args.record:
        record.write_text(json.dumps(expected, indent=2) + "\n")
    if json.loads(record.read_text()) != expected:
        raise SystemExit("Wrong commit, version or installer checksum")
    print(json.dumps(expected, indent=2))

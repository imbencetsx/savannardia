"""Put a release together from verified candidates: notes.py CANDIDATES SOURCES TAG OUT

OUT/notes.md is the text and OUT/files is everything to attach."""
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys

import verify

REPO = "https://github.com/imbencetsx/savannardia"
CAPTIONS = {"mac-light": "Light", "mac-dark": "Dark"}


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def pictures(folder, files, address):
    """The Mac app's pictures, light and dark first. None is fine."""
    found = sorted((p for p in folder.glob("*.png") if not p.name.startswith(("linux", "windows"))), key=lambda p: (list(CAPTIONS).index(p.stem) if p.stem in CAPTIONS else 9, p.name))
    if not found:
        return ""
    shown = []
    for path in found:
        shutil.copyfile(path, files / path.name)
        caption = CAPTIONS.get(path.stem, path.stem.replace("-", " ").capitalize())
        shown.append(f"**{caption}**\n\n![{caption}]({address}/{path.name})")
    return "\n\n".join(["## Pictures", "All of them show the Mac app. Windows and Linux look a little different.", *shown])


def changes(tag):
    """What was changed in our folder since the release before this one."""
    before = [t for t in git("tag", "--list", "savannardia-v*", "--merged", "HEAD", "--sort=-creatordate").splitlines() if t != tag]
    if not before:
        return ""
    lines = git("log", "--no-merges", "--max-count=100", "--format=- %s", f"{before[0]}..HEAD", "--", "savannah", "savannah.sh")
    return "\n\n".join(["## Every change", lines or "None in savannah/, only in Ardia.",
                        f"[The same, with the code]({REPO}/compare/{before[0]}...{tag})"])


def text(source, manifest, address, shown):
    body = re.sub(r"\A<!--.*?-->\n", "", source, flags=re.S)

    def part(match):
        system, how, inside = match.groups()
        if how not in verify.SIGNING.get(system, ()):
            raise SystemExit(f"notes.md asks for an unknown signing: {system} {how}")
        return inside if manifest["signing"][system] == how else ""

    body = re.sub(r"<!-- if (\S+) (\S+) -->\n(.*?)<!-- end -->\n", part, body, flags=re.S)
    for name, value in {"files": address, "version": manifest["version"], "pictures": shown}.items():
        body = body.replace("{{" + name + "}}", value)
    if left := re.findall(r"\{\{.*?\}\}|<!--.*?-->", body):
        raise SystemExit(f"notes.md has something nobody fills in: {left}")
    return re.sub(r"\n{3,}", "\n\n", body).strip()


def main(candidates, sources, tag, out):
    manifest = verify.verify(candidates)
    commit = manifest["commit"]
    if not re.fullmatch(rf"savannardia-v{re.escape(manifest['version'])}-[1-9][0-9]*", tag):
        raise SystemExit(f"{tag} isn't a release of Ardia {manifest['version']}")
    files = out / "files"
    files.mkdir(parents=True)
    for name in (*verify.FILES, "SHA256.json"):
        shutil.copyfile(candidates / name, files / name)
    engine = sorted(sources.glob("*.tar.xz"))
    if len(engine) != 2:
        raise SystemExit(f"Expected the engine's two source archives in {sources}")
    for path in engine:
        shutil.copyfile(path, files / path.name)

    address = f"{REPO}/releases/download/{tag}"
    here = pathlib.Path(__file__).resolve().parent
    body = text((here / "notes.md").read_text(), manifest, address, pictures(here.parent / "pictures", files, address))
    sums = "".join(f"{verify.digest(path)}  {path.name}\n" for path in sorted(files.iterdir()))
    (files / "SHA256SUMS").write_text(sums)
    parts = [body, changes(tag), f"""## Check your download

```
{sums.strip()}
```

GitHub also keeps a signed record of where each package was built:

```sh
gh attestation verify savannardia-macos-arm64.dmg --repo imbencetsx/savannardia --source-ref refs/tags/{tag}
```

## Source and licences

Built from commit [`{commit}`]({REPO}/tree/{commit}), which is the tag `{tag}`. It holds all of our source, Ardia's, and the engine's patches and build scripts. The other sources the engine is built from are attached: {" and ".join(f"[{p.name}]({address}/{p.name})" for p in engine)}. Chromium's own is named in the README inside them.

savannardia is distributed under the [GNU GPL v3]({REPO}/blob/{commit}/LICENSE), without any warranty. Every package has the licences and notices in a folder called Licenses."""]
    body = "\n\n".join(p for p in parts if p) + "\n"
    for name in re.findall(re.escape(address) + r"/([^)\s]+)", body):
        if not (files / name).is_file():
            raise SystemExit(f"The notes link to {name}, which isn't attached")
    (out / "notes.md").write_text(body)
    print(f"{tag}: {len(list(files.iterdir()))} files, {len(body)} characters of notes")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit(__doc__)
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3], pathlib.Path(sys.argv[4]))

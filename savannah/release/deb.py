"""Make a .deb of the savannardia that install.sh put on this machine: deb.py ARDIA_SOURCES VERSION OUT.deb

It holds what install.sh installed and nothing else, in the places a package may use. Only for a fresh machine."""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sources, version, out = sys.argv[1:]
sys.path.insert(0, str(pathlib.Path(sources) / "scripts/linux"))
import linux_formats as ardia  # noqa: E402  Ardia knows which packages its libraries come in.

here = pathlib.Path(__file__).resolve().parent
app = pathlib.Path("/opt/savannardia")
local = pathlib.Path("/usr/local")

with tempfile.TemporaryDirectory(prefix="savannardia-deb-") as scratch:
    tree = pathlib.Path(scratch) / "tree"
    ours = tree / app.relative_to("/")
    shutil.copytree(app, ours, symlinks=True)
    # postinst puts these two in place: the first only where AppArmor knows its rules, the second unless Ardia's is there.
    shutil.copyfile("/etc/apparmor.d/savannardia", ours / "apparmor")
    shutil.copyfile("/usr/share/polkit-1/actions/dev.ardia.linux.policy", ours / "policy")
    for path in sorted((local / "share").rglob("savannardia*")):
        if path.is_file():
            to = tree / "usr/share" / path.relative_to(local / "share")
            to.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, to)
    (tree / "usr/bin").mkdir(parents=True)
    (tree / "usr/bin/savannardia").symlink_to((local / "bin/savannardia").readlink())
    docs = tree / "usr/share/doc/savannardia"
    docs.mkdir(parents=True)
    licences = ours / "lib/ardia/Licenses"
    (docs / "copyright").write_text("\n\n".join([
        (licences / "NOTICE.savannardia").read_text(), (licences / "SOURCE").read_text(),
        "The full licences are in /opt/savannardia/lib/ardia/Licenses.\n"
        "The GNU General Public License version 3 is also in /usr/share/common-licenses/GPL-3.\n"]))
    for path in [tree, *tree.rglob("*")]:
        if not path.is_symlink():
            path.chmod(0o755 if path.is_dir() or path.stat().st_mode & 0o111 else 0o644)
    control = tree / "DEBIAN"
    control.mkdir()
    size = sum(p.stat().st_size for p in tree.rglob("*") if p.is_file() and not p.is_symlink()) // 1024
    (control / "control").write_text(f"""Package: savannardia
Version: {version}
Architecture: amd64
Maintainer: savannardia <savannah@localhost>
Installed-Size: {size}
Depends: {", ".join(ardia.deb_depends(ours / "lib/ardia"))}
Recommends: {", ".join(ardia.DEB_RECOMMENDS)}
Section: web
Priority: optional
Homepage: https://github.com/imbencetsx/savannardia
Description: Ardia, a web browser on Chromium, with Savannah's changes
 It goes beside an installed Ardia and keeps its own profile in
 ~/.local/share/savannardia, which stays when the package is removed.
 .
 Experimental on Linux: usable, but not ready to be your everyday browser yet.
""")
    (control / "md5sums").write_text(ardia.deb_md5sums(tree))
    for script in ("preinst", "postinst", "prerm"):
        shutil.copyfile(here / "deb" / script, control / script)
        (control / script).chmod(0o755)
    # SIGN is there for a release, or trying one. A package that is only tested needn't be the smallest.
    squeeze = ["-Zxz"] if os.environ.get("SIGN") else ["-Zzstd", "-z3"]
    subprocess.run(["dpkg-deb", "--root-owner-group", *squeeze, "--build", tree, out], check=True)

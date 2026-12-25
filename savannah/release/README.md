# Verify a desktop candidate

Use the [Savannah workflow](https://github.com/imbencetsx/savannardia/actions/workflows/savannah.yml).
A push to main or a savannah/ branch, or **Run workflow** on that branch, tests that exact commit.
The daily run tries the newest stable Ardia in a temporary merge and never produces release downloads.

## What must pass

| Check | Evidence in the run |
| --- | --- |
| Source | The Ardia tag is an ancestor, all patches apply, and the plugin and maintenance tests pass. |
| macOS | Rust and Swift tests, optimized build, signature verification, exact engine and a scratch browser answering the Savannah commands. |
| Ubuntu 24.04 x64 | Exact engine, terminal tests, extracted archive installed under /opt, installed tree comparison and a real sandboxed launch under Xvfb. |
| Windows x64 | A shell run through the AI terminal with nothing left behind it, pinned engine hash, host DLL build, dependency scan, Inno Setup install, version handshake, local page load and enabled Savannah plugin. |
| Verify release candidates | Both packages and their SHA-256 digests tied to the same Git commit and Ardia version. |

Use only the combined **savannardia-COMMIT** artifact from a successful run. The separate tested-* uploads are intermediate files. The combined download expires after 30 days. A failed, cancelled or skipped platform cannot qualify a release. No job publishes a release or accesses your computers.

## Use it from your Mac

```sh
./savannah.sh try windows      # or linux; add minutes, 5 to 120, for more or less than 30
./savannah.sh try stop
```

This installs the newest tested build on a free GitHub machine and opens its desktop in a browser tab. It takes one to two minutes and nothing is stored on the Mac. It uses this commit's build if there is one, or else the branch's newest, and says which. Unpushed changes are never in it. It needs `gh` signed in, and Node.

The machine is deleted when the time is up. The repository is public, so its address reaches your Mac encrypted and the run's log never shows it. The picture goes through Cloudflare. Don't sign in to your own accounts there. There is no sound and no graphics card, so judge smoothness and video on a real computer. How it works: `savannah/try/`.

## Verify from your Mac

Extract the combined download into a folder named candidates outside your checkout. From a checkout at the exact tested commit, compare the first command's output with the SHA256.json digest in the successful job summary, then verify both packages with Python 3.11 or newer.

```sh
shasum -a 256 ../candidates/SHA256.json
python3 savannah/release/verify.py ../candidates
```

A downloaded manifest alone cannot establish provenance. Get its digest from the trusted workflow run. To install on rog-01, close Savannardia there first, then use the same digest in this command. The script rechecks the download, transfers it over SSH, checks it again and compares the installed files. It leaves the browser closed.

```sh
savannah/release/deploy-linux.sh ../candidates MANIFEST_SHA256 rog-01
```

For a local Linux install, extract the verified tarball into an empty directory and run `sudo ./app/install.sh ./app`. On Windows run the verified setup EXE. The installer uses a per-user folder and the profile is under `%LOCALAPPDATA%\savannardia`. The AI terminal opens with Ctrl+Win+T there. Its agents can't see or use the browser yet, since Ardia has no `ardia` command for Windows. The Windows application binary retains the upstream name Ardia.exe.

## Before publishing

These are internal candidates. CI does not Authenticode-sign Windows installers or notarize a Mac distribution. The Mac job tests a local app and does not upload it. The fork uses manual updates. Never point it at Ardia’s update feed.

Before distributing to others, review the agent permission defaults, test a real upgrade and uninstall on each target, verify existing profiles and stock Ardia stay separate, and check the bundled notices and corresponding source for the exact build. Test screen sharing, keyboard shortcuts, terminal sessions where supported and hardware rendering on physical machines. Record the run URL, tested commit, checksums and manual results with the release. Publish only after review.

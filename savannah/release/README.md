# Release savannardia

The [Savannah workflow](https://github.com/eefochu/savannardia/actions/workflows/savannah.yml) builds, tests and packages Linux, Windows and the Mac on every push, in a build that is quick to make and not optimized. A release is optimized; before one, your Mac checks that build with `./savannah.sh mac`. A `savannardia-v…` tag on main makes it put a **draft** release together. You read the draft and publish it.

The Mac app is the main one. Windows and Linux ship as **experimental**: they have to install, start, load pages, keep their data apart from a stock Ardia's and uninstall cleanly. Smaller gaps don't hold a release up, but belong under Known limits in the notes.

## Make a release

1. Change "What's new" in [notes.md](notes.md), merge everything to main, wait for its green run, and run `./savannah.sh mac` on it.
2. On an up to date main:

   ```sh
   git switch main && git pull --ff-only
   ./savannah.sh release         # checks, and says what would happen
   ./savannah.sh release --yes   # tags the commit on GitHub
   ```

   It refuses uncommitted files, another branch, a main that differs from GitHub's, a commit without a green run or one that wasn't checked on the Mac, and one that is released already. The tag is Ardia's version and our own counter, such as `savannardia-v0.2.53-1`, then `-2`.
3. The tag builds and tests that commit again, for all three systems. Then open [Releases](https://github.com/eefochu/savannardia/releases), read the draft, and click **Publish release**, or:

   ```sh
   gh release edit savannardia-v0.2.53-1 --repo eefochu/savannardia --draft=false
   ```

The pictures and download links in the text have the addresses the files get when it is published, so they are broken in the draft. If a run fails before the draft, fix it on main and release again; the next counter is used. A job that failed for no reason of ours can be run again. If there is a draft already, delete it first.

**Try it without releasing:** choose **Run workflow** and tick the dry run, or `gh workflow run savannah.yml --ref BRANCH -f dry_run=true`. It does all of the above but the release: the finished text is on the run's page and in the `release-notes` artifact, everything it would attach in `release-files`. Its build provenance is published in GitHub's public record under the branch's name, so the check in the notes, which asks for the tag, refuses it.

## What a release holds

| File | How it is made and what CI does with it |
| --- | --- |
| `savannardia-macos-arm64.dmg` | `mac.sh`. Marked as downloaded, mounted, the app copied out, its signature checked, what Gatekeeper says recorded (`downloaded.sh`), allowed as in the notes and opened on a scratch profile. |
| `savannardia-windows-x64.exe` | `windows.ps1`, `setup.iss`. Installed, opened, a local page loaded, removed. |
| `savannardia-linux-x64.tar.gz` | `unix.sh`. Extracted, installed in `/opt/savannardia`, opened in its sandbox under Xvfb, removed; the profile is still there. |
| `savannardia-linux-x64.deb` | `deb.py`, from exactly what the tarball's `install.sh` installed. Put over a tarball install, compared, opened, removed; the profile is still there. |
| `SHA256SUMS`, `SHA256.json` | Checksums of everything, and the packages tied to the commit, Ardia's version and how they are signed. |
| `*-source.tar.xz` | `sources.sh`. What Ardia's engine is built from besides this repository, as Ardia publishes it. The GPL asks for it. |
| `*.png` | `savannah/pictures/`. All show the Mac app. Without any, the release has none. |

Every package has a `Licenses` folder (`licences.sh`) with the GPL, Ardia's and our notices, and the exact commit. `notes.py` fills in `notes.md`, adds our changes since the last release, the checksums and where the source is, and refuses links to files that aren't attached. Each package also gets GitHub's signed build provenance.

Only the job that makes the draft may write to the repository. Ardia's own `v…` tags start nothing.

## Signing

There are no certificates, so the Mac app is signed ad-hoc and the Windows installer isn't signed. That is what is tested and shipped, and the notes say how to open them.

With these repository secrets a tag or dry run signs instead, and the notes leave those steps out. **This has never run with a real certificate**, so make a dry run first.

| Secret | |
| --- | --- |
| `MAC_CERTIFICATE`, `MAC_CERTIFICATE_PASSWORD` | A Developer ID Application certificate with its key: a .p12 in base64, and its password. |
| `NOTARY_KEY`, `NOTARY_KEY_ID`, `NOTARY_ISSUER` | An App Store Connect API key: the .p8 in base64, and its two IDs. Without them the app is signed but not notarized. |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | A code signing certificate with its key: a .pfx in base64, and its password. It signs Ardia.exe, Savannardia.exe and the installer. |

## Test a commit

A push to main or a savannah/ branch, or **Run workflow** on that branch, tests that exact commit. The daily run tries the newest stable Ardia in a temporary merge and never produces downloads.

| Check | Evidence in the run |
| --- | --- |
| Source | The Ardia tag is an ancestor, all patches apply, and the plugin, release and maintenance tests pass. A release's tag fits Ardia's version and is on main. |
| macOS (optimized for a release, and by `./savannah.sh mac`) | Rust and Swift tests, exact engine, and the app out of the DMG answering the Savannah commands. |
| Ubuntu 24.04 x64 | Exact engine, terminal tests, and both packages installed, opened and removed. |
| Windows x64, compiled on one machine and then tested on two others | AI terminal shell smoke test, pinned engine hash, host DLL build, dependency scan, Inno Setup install, version handshake, local page load and enabled Savannah plugin. |
| Verify release candidates, for a release | All four packages and their SHA-256 digests tied to the same Git commit and Ardia version. |

The **tested-*** artifacts of a run hold its packages for 30 days. A release, or a dry run of one (`gh workflow run savannah.yml -f dry_run=true --ref main`), also gives the combined **savannardia-COMMIT**. A push that changes nothing the app is made of, such as the plugin, a test or an installer, gets the app an earlier run of any branch compiled and tests that ([kept.sh](kept.sh)). Otherwise it starts from everything cargo made of main, and compiles only what differs ([warm.sh](warm.sh)). Only main saves that, so it always compiles; a new Ardia starts it again and takes longer. To save it for a branch too: `gh workflow run savannah.yml --ref BRANCH -f seed=true`. A release is compiled anew, with `sccache.sh` for the crates that didn't change. A push that only touches one system's own files runs only there ([affected.sh](affected.sh)), and one that only changes the docs builds nothing.

**Machines.** Windows is compiled on Blacksmith's machine with 8 cores. The repository's variables `WINDOWS_RUNNER`, `LINUX_RUNNER` and `MACOS_RUNNER` name another machine, without a commit: `gh variable set WINDOWS_RUNNER --body windows-2025` goes back to GitHub's free one, such as when the month's free minutes are used up. Windows' tests need a desktop, so they always run on GitHub's.

## Use it from your Mac

```sh
./savannah.sh try windows      # or linux; add minutes, 5 to 120, for more or less than 30
./savannah.sh try stop
```

This installs the newest tested build on a free GitHub machine and opens its desktop in a browser tab. It takes one to two minutes and nothing is stored on the Mac. It uses this commit's build if there is one, or else the branch's newest, and says which. Unpushed changes are never in it. It needs `gh` signed in, and Node.

The machine is deleted when the time is up. The repository is public, so its address reaches your Mac encrypted and the run's log never shows it. The picture goes through Cloudflare. Don't sign in to your own accounts there. There is no sound and no graphics card, so judge smoothness and video on a real computer. How it works: `savannah/try/`.

## Verify from your Mac

Extract the combined download into a folder named candidates outside your checkout. From a checkout at the exact tested commit, compare the first command's output with the SHA256.json digest in the successful job summary, then verify the packages with Python 3.11 or newer.

```sh
shasum -a 256 ../candidates/SHA256.json
python3 savannah/release/verify.py ../candidates
```

A downloaded manifest alone cannot establish provenance. Get its digest from the trusted workflow run. To install on rog-01, close Savannardia there first, then use the same digest in this command. The script rechecks the download, transfers it over SSH, checks it again and compares the installed files. It leaves the browser closed.

```sh
savannah/release/deploy-linux.sh ../candidates MANIFEST_SHA256 rog-01
```

For a local install, see [notes.md](notes.md).

On Windows, Ctrl+Win+A opens the AI terminal. Its agents can work in the terminal. The browser command is unavailable on Windows.

## Before publishing

CI can't judge some things. On real computers, try an upgrade and an uninstall on each system, that existing profiles and stock Ardia stay separate, screen sharing, keyboard shortcuts, the terminal, and hardware rendering. The fork is updated by hand; never point it at Ardia's update feed.

# savannardia

A desktop fork of [Ardia](https://github.com/ardia-browser/ardia).
The Ardia team built the browser, including its Rust interface and Chromium engine.

This fork adds adjustable navigation icons, a loading glow, a color wheel
for profile themes, a compact site panel, Spoof Mode, Type Clipboard and
timed tab reloads. The changes live in [savannah](../savannah/).

## Desktop builds

| Platform | Package | Status |
| --- | --- | --- |
| macOS on Apple silicon | Local app | Build and test on Mac |
| Ubuntu 24.04 x64 | .deb or tarball | **Experimental** |
| Windows x64 | Per-user setup EXE | **Experimental**. Terminal agents can’t access the browser yet |

Experimental means usable, but not ready to be your everyday browser yet.

[Check the workflow](https://github.com/imbencetsx/savannardia/actions/workflows/savannah.yml) and [verify both installers](../savannah/release/README.md) before installing.
Windows candidates are unsigned. The fork has no automatic updater.

**Agent permissions**. The optional AI terminal starts agents with **Never ask** enabled by default. They can act in logged-in tabs and browser tools may save files outside the agent folder. Turn this off in Settings → Automations before using untrusted sites. Restart existing agents to apply the change.

## Build on macOS

Install Xcode 26 or newer, the [pinned Rust toolchain](../rust-toolchain.toml)
with rustup, Node 24 and pnpm 12. From the repository root, run

```sh
pnpm install
./savannah.sh build
```

The result is `build/app.noindex/[savannardia].app`. To merge the latest stable Ardia
release, build and install in one step, run `./savannah.sh update`.

Open the [owner’s guide](../savannah/guide.html) locally in a browser.

Ardia ships under the [GNU GPL v3](../LICENSE). Ardia’s own source files
use [Apache 2.0](../LICENSE.Apache-2.0).

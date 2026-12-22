# savannardia

A personal macOS fork of [Ardia](https://github.com/ardia-browser/ardia).
The Ardia team built the browser, including its Rust interface and Chromium engine.

This fork adds adjustable navigation icons, a loading glow, a Liquid Glass
sidebar per profile, a compact site panel, Spoof Mode, Type Clipboard and
timed tab reloads. The changes live in [savannah](../savannah/).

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

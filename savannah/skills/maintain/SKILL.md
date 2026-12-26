---
name: maintain
description: Keep savannardia (this fork of Ardia) running - bring in a new Ardia release, repair a patch that no longer applies, fix a compile error in savannah/src after an update, go back to the version before, drop one of our features, or check where things stand. Use for "update savannardia", "a new Ardia is out", "BROKEN 20-loading-glow", "the update stopped", "the Savannah workflow failed", "roll back", "remove the glow", "does Ardia already do this itself", or any ./savannah.sh command that failed. Not for Ardia's own releases (that is the release skill).
---

# Maintain savannardia

Ardia's files stay untouched on `main`. Ours are in `savannah/`. At build time `savannah.sh` lays
`savannah/patches/*.patch` over a copy of Ardia in `build/tree`, compiles it with `savannah/src`, and
bundles the plugin. So nearly every repair is one of two things: a patch that lost its place, or our
Rust calling something Ardia renamed.

Read `savannah/AGENTS.md` first; its rules win. Run everything from the repository root.
`./savannah.sh help` lists the commands.

## First, see where things stand

```sh
git status --short
git -C build/tree status --short
./savannah.sh status
```

`status` changes no files, tries every patch and prints the next command. Then pick:

| What you see | Go to |
| --- | --- |
| Newer release, all patches `ok` | [Update](#update) |
| `BROKEN NN-name` | [A patch no longer fits](#a-patch-no-longer-fits) |
| `error` in `build/build.log`, or `it doesn't compile` | [Our Rust no longer compiles](#our-rust-no-longer-compiles) |
| Ardia now ships the same feature | [Drop a feature](#drop-a-feature) |
| The new version is bad | [Go back](#go-back) |
| The GitHub run failed | [The daily check failed](#the-daily-check-failed) |

**If `build/tree` has edits you didn't make, stop and say so.** Another session or the user may be in the
middle of something. `save` folds *every* edit there into the one patch you name, and `build` and
`compile` include them. Never clear them with `reset --hard` or `clean` unless the user says to.

## Ask before

- **Installing.** `update` and `install` replace `/Applications/[savannardia].app`, and no copy of the old
  one is kept. Being asked to update covers it; being asked to repair or check doesn't.
- **Quitting the installed app.** If install stops because it is open, ask the user to quit it, then run
  `./savannah.sh install`. The build is already done.
- **Committing**, unless they asked for the whole update. Show the diff first. No attribution lines.

To see the Windows or Linux build from the Mac: `./savannah.sh try windows` (or `linux`), see
`savannah/release/README.md`.

Never test on the live profile. `./savannah.sh run` starts the built app hidden on
`~/.savannardia-scratch`; `./savannah.sh stop` quits it. One cargo job at a time.

## Update

1. The working folder must be clean, or sync says `commit your changes first`.
2. Mark the way back, with a name that isn't taken: `git branch savannah-before-YYYY-MM-DD HEAD`
3. `./savannah.sh update`. A first build is long (engine download, all of Rust), so run it in the
   background and act when it exits; `build/build.log` has the details. A new worktree on the Mac starts from what the
   main folder has compiled (`savannah/seed.mjs`).

It fetches Ardia, merges the highest `v*` tag without a hyphen, tries the patches, builds, signs and
installs. Three things that look odd but are fine:

- `already has vX` skips the patch check. Run `./savannah.sh check` if you want one.
- `the installed app is up to date` compares commit IDs only. To repackage the same commit, run
  `build` and `install` yourself.
- A broken patch stops the update *after* the merge, and the merge stays. Repair forward from there. Only
  a failed merge is undone, and that means an Ardia file was edited on `main`: `check` names it, and the
  edit belongs in a patch.

To look ahead without merging: `./savannah.sh check upstream/main`. It doesn't fetch, so run
`git fetch upstream` first.

After a repair: review, commit, and run `./savannah.sh update` again.

## A patch no longer fits

Take the first `BROKEN` one; later ones often stand on it.

```sh
./savannah.sh fix 20-loading-glow
```

- `conflict: build/tree/...`: keep Ardia's new logic, put our call back, remove the markers.
- `not placed: ...`: that code moved or is gone. Find what replaced it in `build/tree` and add the call by
  hand. `what it should do:` and the patch's header say what it is for.

Keep the hook as small as it was: a `crate::savannah::...` call in a small, old function. If the function
is gone because Ardia redid the feature, check first whether ours is still needed. Edit only this patch's
feature, then:

```sh
./savannah.sh save 20-loading-glow
./savannah.sh check
```

`save` rewrites the later patches and `BASE` too, so review all of `savannah/patches/`. Repeat until
every line is `ok`, then run `compile`: a patch can apply and still not compile.

## Our Rust no longer compiles

Find the first `error` and the file under it, in the output of `compile` or in `build/build.log`.

- In `savannah/src`: find how Ardia calls it now in `build/tree/crates`, and edit our real file.
  `build/tree/savannah` is a link to it, so there is nothing to save.
- In `build/tree/crates`, on a line of ours: edit it there and `save` that patch.
- `wheel.rs` is built from the parts of Ardia's own theme editor, so it is the likeliest to break.

```sh
./savannah.sh compile
./savannah.sh test --rust
```

## Drop a feature

Nothing warns you when Ardia ships the same thing; an `ok` patch can leave two controls for it. Compare
what each does, say what would be lost, and let the user decide.

[references/features.md](references/features.md) lists the files, patch, setting and catches of each.
Start with no edits in `build/tree`, then remove together:

1. the patch and its file in `savannah/src/ui/`, with its `pub mod` line in `mod.rs`
2. its setting: `savannah/src/theme.rs`, and `schema.ts` and the settings row in the plugin's `src/`
3. what `savannah/test/` and the tests in `savannah/src` say about it
4. its entry in `references/features.md` and in `savannah/guide.html`

Search for the setting's name and the module's name to find the rest. Never remove `00-core.patch`. Then:

```sh
./savannah.sh check && ./savannah.sh compile && ./savannah.sh test --rust
```

## Go back

Build the marked version in a folder of its own, so `main` keeps the merge. Quit the app first (ask).

```sh
git worktree add --detach ../savannah-before savannah-before-YYYY-MM-DD
cd ../savannah-before
./savannah.sh build && ./savannah.sh install
```

Don't run `update` there; it would bring the release back. This restores the app, not its data: a profile
the newer engine has opened may not work in the older one. Try it with `run` before installing, and tell
the user. With no marked branch, find the commit before the `Ardia vX` merge in `git log --first-parent`.

## The daily check failed

`.github/workflows/savannah.yml` previews the newest release daily. Pushes to main and savannah/ branches and manual runs test the exact checkout; a push that only changes the docs starts none. So a failure usually means the *next* update needs a repair; the installed app is fine.

- **patches**: the log names the patch. Merge with `./savannah.sh sync`, then repair it as above.
- **first**: only for the daily run and a release: is there anything to build? It names a patch that no longer applies, too.
- **desktop**, **windows**: inspect the failed platform’s build and launch log. See `savannah/release/README.md` for verification and installation. Only a successful combined candidate run qualifies for internal distribution.
- **"And so does the Ardia after that"**: an early warning about unreleased Ardia. Nothing to do yet.
- **quiet** switches Ardia's own workflows off, because they need paid runners. Leave them off.

## Change or add something

`savannah/AGENTS.md` says where it goes: plugin first, then our Rust, then a patch.

- Plugin and `savannah/src` files: edit them in place.
- A hook: `./savannah.sh tree`, edit `build/tree`, `./savannah.sh save NN-name "why it is there"`, `check`.
- Try it: `./savannah.sh build --fast && ./savannah.sh run`
- Where Ardia keeps things: `crates/ardia-ui` draws, `ardia-theme` has colours and sizes, `ardia-app` runs
  windows and tabs, `ardia-state` holds what is saved, `ardia-engine` talks to Chromium, `ardia-shell` runs
  plugins. More in `.agents/guides/architecture.md` and `spec/plugins-v3.md`.
- A new, renamed or removed feature also changes `references/features.md` and `savannah/guide.html`.

## Not bugs

- Ardia's updater is off on purpose: it would put Ardia back over this app.
- macOS may ask for permissions again after an update when the app is signed ad hoc. `SAVANNAH_SIGN`
  picks a signing identity.
- A hidden test copy can't open the Mac's own popover, so the site panel shows a flat stand-in. It can't
  get Screen Recording permission either.
- Spoof Mode can miss the earliest inline script in a frame from another site.

## When done

Report what was merged (version), what was repaired and why it broke, which checks passed, and whether the
app was installed or still waits for that. Give the name of the branch that leads back.

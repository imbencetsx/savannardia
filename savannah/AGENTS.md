# savannardia: rules for agents

This repo is Ardia (`ardia-browser/ardia`) with our work laid over it. Everything of ours is in
`savannah/`, plus `savannah.sh`. **Never edit an Ardia file on main**: that is what keeps new Ardias
merging without conflicts. Ardia's own process (issues first, videos, CI gates, Kani, parity
matrix) is for its contributors. Skip it here.

## Pull requests

Use a topic branch and open a pull request against `eefochu/savannardia` on `main`.
Check the target before publishing. `origin` is our fork and `upstream` is Ardia.
Keep unrelated local commits out of the PR. Include the checks you ran and link the PR
in your reply. Leave merging to the user unless they ask you to merge.

Write the description, also when you update one, in short factual paragraphs under these headings:
`Closes #N` first if there is an issue. **Problem**: what is wrong now, and the PR or run it comes from.
**Change**: what this does and what stays as it was, with a small table if there are values to list.
**Verification**: what was checked and the evidence for it, such as run numbers. End with
`Not run:` and what was not tested.

## Where a change goes, first that fits

1. **The plugin**, `savannah/plugin/savannah/`: page behaviour, shortcuts, settings, any of Ardia's
   53 UI slots (`spec/plugins-v3.md`). No patch, no Rust build.
2. **Our Rust**, `savannah/src/`: native drawing the plugin can't reach. `theme.rs` is the settings,
   `app.rs` the start, `ui/<feature>.rs` one file per feature.
3. **A patch**, `savannah/patches/NN-feature.patch`: only the line that calls into `savannah/src`.

One feature is one `ui/` file and one patch. A patch line should read `crate::savannah::...` and do
nothing else. Hook inside a small, old function, not in a list of modules, settings or match arms.

## Changing a patch

`./savannah.sh tree`, edit `build/tree`, `./savannah.sh save NN-feature "why it is there"`.
`build/tree/savannah` is a link to the real `savannah/`, so our own files need no save.

## When Ardia moves

`./savannah.sh update`. If it stops on a patch: `./savannah.sh fix NAME`, finish the marked places in
`build/tree`, `./savannah.sh save NAME`, `./savannah.sh update` again. If it stops on a compile error
in `savannah/src`, follow the renamed API there. If Ardia now does the same thing itself, delete
our patch and file.

The whole procedure, with going back and dropping a feature, is the `maintain` skill:
`savannah/skills/maintain/SKILL.md` (`.agents/skills/maintain` links to it).

## Laws

[LAWS.md](LAWS.md) says what always holds here, and which test fails when it doesn't. Read it before you change
code. A fixed bug leaves a test that failed before the fix, and a law if its kind can come back elsewhere.

## Settings

One file, `<data>/savannah.json`. Native code reads it through `ardia_theme::savannah::get()`; the
plugin writes it. Unknown keys are kept by both.

## Working fast

- **Smallest check that can fail first.** `./savannah.sh quick` after every edit: the laws, the plugin
  and the settings, in about 8 s, and it doesn't wait for another agent's build. Then, for our other Rust,
  `./savannah.sh compile` and `test --rust`, which take their turn. Only to look at it: `build --fast`. The full `build` runs once, at
  the end, for something that will be installed. All the tests still run before a PR,
  the Mac's by `./savannah.sh mac` on the commit you push: GitHub checks a quick build of all three on every push, and the optimized one only for a release.
- **Never sleep or poll for a build.** Run it in the background and act when it exits, or wait on its own PID.
  Searching the process list for its name finds the search too. For GitHub, watch the PR instead of asking again.
- **After two failed guesses, stop building.** Get a trace, a log or a failing test that shows the cause first.
- **Compare the two ends first** when looking for the commit that broke or slowed something, and write down each
  result with its commit so that none is measured twice.
- **Before a picture**, check that the screen is on; this prints `0` or `false` when it is:
  `osascript -l JavaScript -e 'ObjC.import("CoreGraphics"); $.CGDisplayIsAsleep($.CGMainDisplayID())'`.
  `savannah.sh` keeps the Mac awake while it builds, not its screen.
- **Two or three agents at once are allowed** here without asking, when the parts don't share files. Agree on the
  interface first, give each a worktree, and let one agent put it together. Builds still take turns.
- **Reasoning effort**: low for questions, text, lookups and one-file edits; medium for ordinary code; high only once
  medium got stuck, or for a race, a crash or a design that is hard to undo. Don't start at xhigh or max.
- **One subject per thread.** For an unrelated task suggest a new one, and carry over the goal, the files, the
  failing case and the last green check. Leave the same four in your last message whenever you stop halfway.

## Limits

- Never open, quit or write to the installed Ardia, `[savannardia]`, or their data folders. Test
  with `./savannah.sh run`, which is hidden and on its own profile.
- One cargo at a time; this Mac has 16 GB. Only `quick` runs beside it, with under 300 MB. `savannah.sh` queues the
  rest across all worktrees. Run any other cargo
  through the same queue: `AC_CARGO_BUILD_SLOTS=1 build/tree/scripts/agent/locked cargo -- cargo ...`
- Commits carry no agent attribution lines (Ardia's rule, kept).

# savannardia: rules for agents

This repo is Ardia (`ardia-browser/ardia`) with our work laid over it. Everything of ours is in
`savannah/`, plus `savannah.sh`. **Never edit an Ardia file on main**: that is what keeps new Ardias
merging without conflicts. Ardia's own process (issues first, videos, CI gates, Kani, parity
matrix) is for its contributors. Skip it here.

## Pull requests

Use a topic branch and open a pull request against `imbencetsx/savannardia` on `main`.
Check the target before publishing. `origin` is our fork and `upstream` is Ardia.
Keep unrelated local commits out of the PR. Include the checks you ran and link the PR
in your reply. Leave merging to the user unless they ask you to merge.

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

## Settings

One file, `<data>/savannah.json`. Native code reads it through `ardia_theme::savannah::get()`; the
plugin writes it. Unknown keys are kept by both.

## Limits

- Never open, quit or write to the installed Ardia, `[savannardia]`, or their data folders. Test
  with `./savannah.sh run`, which is hidden and on its own profile.
- One cargo at a time; this Mac has 16 GB.
- Commits carry no agent attribution lines (Ardia's rule, kept).

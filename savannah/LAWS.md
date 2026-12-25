# Laws

What always holds in `savannah/`, for people and agents alike. A law is here only if a test fails when
it is broken, and `savannah/test/laws.test.mjs` fails if a law names a test that isn't there.

`./savannah.sh quick` checks most in about 8 s, and never waits for a build. `./savannah.sh test --rust` checks
all. CI runs that on Linux.

**Changing one.** A bug gets a test that fails before the fix. If the same kind of bug could come back
somewhere else, it gets a law. Never loosen a check to get a change through: say which law is in the way,
and ask.

**Trusting a test.** Undo the fix and see the test fail, then put the fix back. A test that passes both ways, or
fails only when the timing is bad, checks nothing: hold the lock, or pass the time in, and make it certain.

**Writing the code.** Put a decision in a function that takes values and gives a value, away from windows,
files and clocks. Then try every case of a small world on it, not a few examples: every list of three
rules, every order of five presses. Say what is true after it, and check that. If it needs no window, put it with the
settings (`src/theme.rs`): there its tests take seconds, and in `src/ui` they wait for Ardia's 5000.

## 1. A setting means the same to all who read it

`savannah.json` is read by native code (`theme.rs`), the plugin (`schema.ts`) and the extension's worker
(`ext/model.js`). A new setting, or a new odd value for one, goes into
[settings-cases.json](test/fixtures/settings-cases.json), which all of them are held to.

- Check: `the shared cases read as they say`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `the_shared_cases_read_as_they_say`, in [theme.rs](src/theme.rs)
- Check: `the page's script starts with the switches the settings show`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `every slider has the range and standard native code has`, in [plugin.test.mjs](test/plugin.test.mjs)

## 2. What is shown as on is on

A site is the whole host of the page, `www.` included, and only `site_of` and `hostOf` say what it is.
Never use Ardia's `host_of` for it. After a site is turned on, every reader has it on. After it is turned
off, every reader has it off, or shows the parent's rule that keeps it on. No other site changes.

- Check: `every reader has Spoof Mode on for the same pages`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `a site turned on is on, one turned off is off unless its parent has it, and no other changes`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `a site typed in Settings is one every reader takes, under the page's own name`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `nothing of ours asks Ardia for a page's site, which drops its www.`, in [laws.test.mjs](test/laws.test.mjs)
- Check: `spoof_mode_turned_on_is_on_and_turned_off_is_off`, in [theme.rs](src/theme.rs)
- Check: `a_site_is_the_whole_host_of_a_web_page_only`, in [theme.rs](src/theme.rs)
- Check: `pressing_the_masks_saves_spoof_mode_and_shows_it`, in [panel/tests.rs](src/ui/panel/tests.rs)

## 3. A write loses nothing

Whoever writes `savannah.json` keeps the keys it doesn't know, writes a file beside it and puts that in its
place, and leaves a file it can't read alone.

- Check: `changes_keep_unknown_keys_and_broken_files_change_nothing`, in [theme.rs](src/theme.rs)
- Check: `changes keep every key they don't touch`, in [plugin.test.mjs](test/plugin.test.mjs)
- Check: `a broken file changes nothing and is never overwritten`, in [plugin.test.mjs](test/plugin.test.mjs)

## 4. Settings never go back, and no lock is held while others are told

A read that began before a change doesn't show after it. A listener may read and change the settings itself.

- Check: `a_listener_may_change_the_settings_and_nothing_older_comes_back`, in [theme.rs](src/theme.rs)

## 5. What begins ends

A button told down is told up, by its own number, before another. A drag that can't end any more is over.

- Check: `each_mouse_button_told_down_is_told_up_before_another`, in [grid.rs](src/ui/terminal/grid.rs)
- Check: `closed_while_its_edge_is_dragged_it_has_the_width_in_the_settings_again`, in [terminal.rs](src/ui/terminal.rs)

## 6. What comes from outside is read whole or not at all

A line from the terminal's program, a file, a page: one wrong part and all of it is left.

- Check: `what_the_program_says_is_read_or_left`, in [grid.rs](src/ui/terminal/grid.rs)
- Check: `anything_else_means_nothing`, in [link.rs](terminal/program/src/link.rs)

## 7. Our code never stops the browser

No `unwrap`, `expect`, `panic!` or `assert!` in Rust that ships. Where something can be missing, go without it.

- Check: `no shipped Rust can stop the browser on purpose`, in [laws.test.mjs](test/laws.test.mjs)

## 8. Unsafe code stays where another language is called

The compiler refuses it anywhere else in the browser's half. A new file with it is a decision for the owner.

- Check: `unsafe code is only where another language is called`, in [laws.test.mjs](test/laws.test.mjs)

## 9. A patch only calls ours

At most 16 added lines. The six that were longer when this became a law, two of them not merged yet, may only get
shorter.

- Check: `a patch is short, and those that are longer only get shorter`, in [laws.test.mjs](test/laws.test.mjs)

## 10. A law has a check

- Check: `every law names checks that exist, and every check here is in a law`, in [laws.test.mjs](test/laws.test.mjs)

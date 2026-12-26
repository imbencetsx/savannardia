# Our features, and what each is made of

Native files are in `savannah/src/ui/`, patches in `savannah/patches/`, plugin files in
`savannah/plugin/savannah/`. A setting is its key in `savannah.json`; the switches are listed in
`src/schema.ts` and read in `savannah/src/theme.rs`. Their rows are in `src/appearance.tsx`, except where
noted. If this list and the folders disagree, the folders are right: fix the list.

| Feature | Native file | Patch | Setting |
| --- | --- | --- | --- |
| Shared start and modules | `../app.rs`, `../theme.rs`, `mod.rs` | `00-core` | keep, always |
| Navigation icon size | `nav.rs` | `10-nav-icons` | `navIconSize` (null is Ardia's) |
| Glow while loading | `glow.rs` | `20-loading-glow` | `loadingGlow` |
| Accent colours | `../accent.rs` | `25-accent` | `accentColors` |
| Colour wheel | `wheel.rs` | `35-color-wheel` | `wheelProfiles`, `colorWheel` |
| Compact site panel | `panel.rs`, `panel.swift`, `panel/` | `40-site-panel` | `compactSitePanel` |
| Share row in Spoof Mode | `share.rs` | `45-share-as` | `spoof.shareAs`, `spoof.features.screenshare` |
| Hidden helper extension | none | `50-hide-helper` | none |
| Pop-in animations | `pop.rs` | `60-pop-in` | `popIn` |
| Address in the sidebar by default, on a Mac and on Windows | none | `55-address-place` | Ardia's: Address bar |
| Longer address bar | `address.rs` | `65-long-address` | `longAddress` |
| Pop-ups | `popup.rs` | `70-pop-ups` | `popUps`, `tintedGlass` |
| New tab bar | `bar.rs` | `75-new-tab-bar` | `newTabBar` |
| App icon, its choices and tint | `../icon.rs`, `../desktop_icon.rs`, art in `savannah/icons/` | `97-icons` | Ardia's: App Icon and its tint |
| AI terminal | `../terminal.rs`, `../terminal_drawn.rs`, `terminal.rs`, `terminal.swift`, `terminal/` | `80-terminal` | `terminal`, `terminalWidth`, `terminalAgents`, `terminalNeverAsks` |
| Windows: the window's buttons, out of sight | `caption.rs` | `97-caption-buttons`, `98-caption-reveal` | none |
| Windows: the sidebar on the right | `right.rs`, `../right_width.rs` | `98-right-sidebar` | Ardia's: Sidebar on Right |
| Windows: the page's round corners | `src/ui/round_page.rs` | `98-round-page` | Ardia's: Page frame |
| Windows: the shadow of the tab you are on | `tab_shadow.rs` | `98-tab-shadow` | Ardia's: the selected tab's glow |
| Linux and Windows: no outlines around tiles and fields, out of the box | none | `96-no-outlines` | Ardia's: Outlines around tiles and fields |
| Spoof Mode | none | uses `45` and `50` | `spoof` |
| Type Clipboard | none | none | `typing.speed` |
| Reload Every | none | none | none, lives with the tab |

Numbers to tune (sizes, springs, amounts of colour) are the constants at the top of each native file.

## On Linux and Windows

`savannah/linux/README.md` and `savannah/windows/README.md` say what differs. `savannah/test/desktop.mjs` uses
the installed app on both, on GitHub, and saves pictures as `screenshots-linux` and `screenshots-windows`.
`../launcher.rs` and `96-windows-profile` are Windows' own names and launcher, and `90-beside-ardia` is the
same for Linux. Keep those. Type Clipboard's keys for each system are in the plugin's `src/platform.ts`.

## Catches when removing one

- **Navigation icons**: its patch holds a `keep_live(cx)` call, which redraws windows when *any* setting
  changes. Move that call to another patch on a path that is always drawn first. Two rows go, the size and
  "Ardia's navigation icons".
- **Accent colours**: the module line is `pub mod accent;` in `savannah/src/theme.rs`, not `mod.rs`.
- **Colour wheel**: no line in `mod.rs` (the patch declares it) and no row in `appearance.tsx`. The choice
  is made per profile, in the theme editor.
- **Compact site panel**: Swift draws the native popover; Rust picks its content and draws the stand-in.
  It also holds the Spoof Mode action. The patch adds `Savannah.swift` among Ardia's popovers.
- **Share row**: also `share_starts` in `savannah/src/app.rs`, the page's side in `ext/page/sharing.js`,
  and two switches in `src/spoof-mode.tsx`.
- **App icon**: all art comes from `icons/savannah.icon` through `icons/make.py`; run it after changing either.
  `icon_into` in `savannah.sh` puts it in the Mac app and must name it `AppIcon`: under Ardia's `AppIcon-Dev` the
  picker and the tint do nothing. Linux: `linux/commands.sh`, `linux/install.sh`; a pick there goes into the
  person's own desktop entries. Windows: `release/windows.ps1`, `release/setup.iss`. The tint is for the Mac only.
- **Pop-in**: covers the new tab bar, the site panel and downloads. The last two use the Mac's own popover
  animation, which the patch turns on.
- **Pop-ups**: two rows, one for shape and place, one for the tint. It reaches into many of Ardia's views,
  so check the find bar, toasts, share window, permission questions, dialogs and hover cards afterwards.
- **AI terminal**: the programs in `savannah/terminal/` (Swift for the Mac, `program/` for Linux and Windows), their
  build lines in both `cmd_build`s, `release/windows.ps1` and the workflow, and `src/terminal.tsx`. On Windows its
  agents can't see or use the browser until Ardia has a command there (`command` in `program/src/windows.rs`).
- **The page on Windows** is a window of the engine's over Ardia's own, not a part of Ardia's picture. Anything of
  ours that is drawn over it needs a `page_hole`, and nothing done in GPUI's renderer changes how it looks.
- **The window's buttons on Windows**: `98-round-page` also calls into `caption.rs`, for how round. The page must
  never be made smaller when the card goes down (`rested`), or every page is laid out anew each time.
- **Spoof Mode**: `src/spoof.ts` and its start in `src/main.ts`, `ext/` and its registration in
  `plugin.json`, `45-share-as` and `50-hide-helper` with what belongs to them, the panel's action, and its
  rows in `src/spoof-mode.tsx`. Type Clipboard works only on Spoof Mode's sites: keep the site list for it,
  or drop it too.
- **Type Clipboard**: `src/typing.ts`, `src/keystrokes.ts`, the start in `src/main.ts`, the speed group in
  `src/spoof-mode.tsx`, the command in `plugin.json` and the keys in `src/platform.ts`.
- **Reload Every**: `src/reload-menu.tsx`, `src/reload.ts`, `src/reloads.ts`, the start in `src/main.ts`,
  the page menu entry and the `savannah.reload.*` commands in `plugin.json`.

# savannardia's website

Static pages. Open `index.html`, or this folder with any web server, such as `python3 -m http.server`.

- `pages/` is what to edit: `shell.html` is around every page (the bar, the dunes, the footer), and the others are one page each, its `<head>` lines above `---`. `python3 make.py` puts them together, draws the headings and writes the `.html` files here (needs a Mac with Xcode).
- `page.js` moves the day along as you scroll. `hours` at its top holds every colour and position, and a section's `data-t` says which hour it is.
- The pictures are savannardia's own.
- The download buttons become real downloads once a GitHub release has files with the names in `data-file`. Until then the Windows and Linux ones lead to the newest test build.

`<h1>`, `<h2>` and `<strong>` are drawn as letters. Use `<b>` for bold text.

## The puffy serif

The headings are Savannah's (`WelcomeSerif.swift`): Instrument Serif Regular, "inflated".

| Setting | Value |
| --- | --- |
| Outline | a stroke in the text's own colour, 5.9% of the font size, round joins and caps |
| Letter spacing | −0.6% of the size (−4.9% for the app's welcome title) |
| Coming in | stroke from 0 to full and scale from 0.84 to 1, letter by letter, on a spring (response 0.62, damping 0.52) |

Fonts: Instrument Serif and DM Sans, both under the SIL Open Font License (`fonts/OFL.txt`).

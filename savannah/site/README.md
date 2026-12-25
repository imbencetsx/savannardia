# savannardia's website

A static page. Open this folder with any web server, such as `python3 -m http.server`.

- `page.html` is the page to edit. `python3 make.py` draws its headings and writes `index.html` (needs a Mac with Xcode).
- `page.js` moves the day along as you scroll. `hours` at its top holds every colour and position.
- The pictures are savannardia's own.
- The download buttons become real downloads once a GitHub release has files with the names in `data-file`. Until then the Windows and Linux ones lead to the newest test build.

## The puffy serif

The headings are Savannah's (`WelcomeSerif.swift`): Instrument Serif Regular, "inflated".

| Setting | Value |
| --- | --- |
| Outline | a stroke in the text's own colour, 5.9% of the font size, round joins and caps |
| Letter spacing | −0.6% of the size (−4.9% for the app's welcome title) |
| Coming in | stroke from 0 to full and scale from 0.84 to 1, letter by letter, on a spring (response 0.62, damping 0.52) |

Fonts: Instrument Serif and DM Sans, both under the SIL Open Font License (`fonts/OFL.txt`).

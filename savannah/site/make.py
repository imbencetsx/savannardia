#!/usr/bin/env python3
"""Draws page.html's headings in the inflated Instrument Serif and writes index.html.

Needs a Mac with Xcode's swiftc. Run it after changing page.html:  python3 make.py
"""
import json, pathlib, re, subprocess, tempfile

HERE = pathlib.Path(__file__).parent
INFLATE = 0.059    # the round stroke, a share of the size (WelcomeSerif.inflate)
TRACKING = -0.006  # between letters (WelcomeSerif.looser)

page = (HERE / "page.html").read_text()
heads = re.findall(r"<(h[12]|strong)>(.+?)</\1>", page)
with tempfile.TemporaryDirectory() as tmp:
    tool = f"{tmp}/letters"
    subprocess.run(["swiftc", "-swift-version", "5", str(HERE / "letters.swift"), "-o", tool], check=True)
    out = subprocess.run([tool, str(HERE / "fonts/InstrumentSerif-Regular.ttf"), str(TRACKING)],
                         input="".join(text + "\n" for _, text in heads), capture_output=True, text=True, check=True).stdout
for (tag, text), words in zip(heads, json.loads(out)):
    drawn, n = "", 0
    for word in words:
        paths = "".join(f'<path style="--n:{n + i}" d="{d}"/>' for i, d in enumerate(word["letters"]))
        n += len(word["letters"])
        drawn += (f'<span class="word" aria-hidden="true" style="width:{word["wide"] / 1000:.4f}em;margin-right:{word["gap"] / 1000:.4f}em">'
                  f'<svg viewBox="0 -760 {word["wide"]:.1f} 760">{paths}</svg></span>')
    page = page.replace(f"<{tag}>{text}</{tag}>",
                        f'<{tag} style="--inflate:{INFLATE * 1000:g}"><span class="read">{text}</span>{drawn}</{tag}>', 1)
(HERE / "index.html").write_text(page)
print(f"index.html: {len(heads)} headings drawn")

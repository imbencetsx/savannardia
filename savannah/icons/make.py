#!/usr/bin/env python3
"""Draws every icon of ours from savannah.icon, the Icon Composer document beside this file.

  python3 savannah/icons/make.py          needs Xcode 27 (ictool, iconutil) and Pillow with numpy
  python3 savannah/icons/make.py --sheet  also build/icons-sheet.png, to look at

What it makes is committed, so building the app needs none of this. A colour is in LOOKS.
"""
import copy, io, json, pathlib, shutil, subprocess, sys, tempfile

import numpy as np
from PIL import Image, ImageChops, ImageCms, ImageDraw, ImageFilter

here = pathlib.Path(__file__).resolve().parent
root = here.parents[1]
source = here / "savannah.icon"
ICTOOL = "Applications/Icon Composer.app/Contents/Executables/ictool"

# Ardia's id: our name, then the plate, the dunes and the sun, each from top to bottom.
# The first two are the document itself, in its light and its dark look; theirs are for the painted ones.
LOOKS = {
    "default": ("Default", ("#ffe97a", "#fba63a"), ("#a8662c", "#f08d3f"), ("#bca546", "#fb5c43")),
    "midnight": ("Night", ("#262019", "#0f0c09"), ("#4a2f1b", "#a5633a"), ("#d6c03a", "#3f6612")),
    "daylight": ("Noon", ("#fffaf0", "#fbe2ae"), ("#c98a45", "#f3c98c"), ("#f7cf55", "#f0903c")),
    "plum": ("Dusk", ("#6f2a4c", "#ee8747"), ("#3c1526", "#a23f34"), ("#ffd884", "#ff6a42")),
    "ocean": ("Dawn", ("#ffdccb", "#f6a184"), ("#8a4440", "#e88962"), ("#fff3c0", "#ffc061")),
    "mono": ("Mono", ("#f5f2ed", "#cfcac2"), ("#4a4743", "#9b968e"), ("#b0aba3", "#6c6862")),
    "noir": ("Ember", ("#30130c", "#120605"), ("#64200f", "#df5628"), ("#ffb84a", "#e2331f")),
}
SIDE = 1024


def rgb(colour):
    return tuple(int(colour[at : at + 2], 16) for at in (1, 3, 5))


def between(top, bottom, at):
    return tuple(round(a + (b - a) * at) for a, b in zip(rgb(top), rgb(bottom)))


# ---- the shapes, as the document places them


def placed(name):
    """A layer's alpha on the icon's own square, from the document's position."""
    document = json.loads((source / "icon.json").read_text())
    layer = next(l for g in document["groups"] for l in g["layers"] if l["image-name"] == name)
    x, y = layer["position"]["translation-in-points"]
    alpha = Image.open(source / "Assets" / name).convert("RGBA").getchannel("A")
    return alpha.point(lambda a: 255 if a > 127 else 0), SIDE / 2 + x - alpha.width / 2, SIDE / 2 + y - alpha.height / 2


def parts(mask):
    """Its separate pieces, the largest first, without specks."""
    left, found = np.array(mask) > 0, []
    while left.any():
        y, x = np.argwhere(left)[0]
        filled = Image.fromarray((left * 255).astype("uint8")).copy()
        ImageDraw.floodfill(filled, (int(x), int(y)), 128)
        piece = np.array(filled) == 128
        left &= ~piece
        if piece.sum() > 150:
            found.append(piece)
    return sorted(found, key=lambda piece: -piece.sum())


def outline(piece):
    """The corners round one piece, going from edge to edge of its pixels."""
    padded = np.pad(piece, 1)
    steps = {}
    for y, x in np.argwhere(padded):
        for (dy, dx), a, b in (((-1, 0), (x, y), (x + 1, y)), ((0, 1), (x + 1, y), (x + 1, y + 1)),
                               ((1, 0), (x + 1, y + 1), (x, y + 1)), ((0, -1), (x, y + 1), (x, y))):
            if not padded[y + dy, x + dx]:
                steps.setdefault((int(a[0]), int(a[1])), []).append((int(b[0]), int(b[1])))
    loops = []
    while steps:
        start = at = next(iter(steps))
        loop, came = [], None
        while True:
            options = steps[at]
            # Where two corners touch, keep to this piece's own side.
            to = options[0] if len(options) == 1 else max(options, key=lambda o: came[0] * (o[1] - at[1]) - came[1] * (o[0] - at[0]))
            options.remove(to)
            if not options:
                del steps[at]
            going = (to[0] - at[0], to[1] - at[1])
            if going != came:
                loop.append(at)
            came, at = going, to
            if at == start:
                break
        loops.append([(x - 1, y - 1) for x, y in loop])
    return max(loops, key=len)


def straight(corners, least):
    """Without the jogs a drawn staircase has: edges shorter than `least` go."""
    corners = [list(c) for c in corners]
    while len(corners) > 4:
        n = len(corners)
        lengths = [abs(corners[i][0] - corners[(i + 1) % n][0]) + abs(corners[i][1] - corners[(i + 1) % n][1]) for i in range(n)]
        i = min(range(n), key=lengths.__getitem__)
        if lengths[i] >= least:
            break
        a, b, after = corners[i], corners[(i + 1) % n], corners[(i + 2) % n]
        # The edge after it moves onto the line of the one before.
        axis = 0 if a[0] != b[0] else 1
        after[axis] = a[axis]
        for gone in sorted((i, (i + 1) % n), reverse=True):
            del corners[gone]
        kept = []
        for at, c in enumerate(corners):
            before, behind = corners[at - 1], corners[(at + 1) % len(corners)]
            if c != before and not (before[0] == c[0] == behind[0] or before[1] == c[1] == behind[1]):
                kept.append(c)
        corners = kept
    return [tuple(c) for c in corners]


def path(loops):
    said = []
    for loop in loops:
        said.append(f"M{round(loop[0][0])} {round(loop[0][1])}")
        for a, b in zip(loop, loop[1:]):
            said.append(f"H{round(b[0])}" if a[1] == b[1] else f"V{round(b[1])}")
        said.append("Z")
    return "".join(said)


def shapes():
    """The sun, the dune behind and the dunes in front, as closed loops on the icon's square."""
    found = {}
    for key, name in (("sun", "Image 2.png"), ("dunes", "Image.png")):
        mask, x, y = placed(name)
        loops = [straight(outline(piece), 6) for piece in parts(mask)]
        found[key] = [[(px + x, py + y) for px, py in loop] for loop in loops if len(loop) >= 4]
    top = min(found["dunes"], key=lambda loop: min(y for _, y in loop))
    behind = [top] + [loop for loop in found["dunes"] if len(loop) < 6]
    return {"sun": found["sun"][:1], "back": behind, "front": [loop for loop in found["dunes"] if loop not in behind]}


def drawn(loops, side, box=(0, 0, SIDE)):
    """Loops as a mask, `box` being the corner and side of what is seen."""
    scale = 4 * side / box[2]
    mask = Image.new("L", (side * 4, side * 4))
    for loop in loops:
        ImageDraw.Draw(mask).polygon([((x - box[0]) * scale, (y - box[1]) * scale) for x, y in loop], fill=255)
    return mask.resize((side, side), Image.BOX)


# ---- the two styles


def ictool(document, rendition, side):
    developer = subprocess.run(["xcode-select", "-p"], capture_output=True, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        shutil.copytree(source, folder / "a.icon")
        (folder / "a.icon/icon.json").write_text(json.dumps(document))
        subprocess.run([pathlib.Path(developer).parent / ICTOOL, folder / "a.icon", "--export-image", "--output-file", folder / "a.png",
                        "--platform", "macOS", "--rendition", rendition, "--width", str(side), "--height", str(side), "--scale", "1"],
                       check=True, stdout=subprocess.DEVNULL)
        image = Image.open(folder / "a.png")
        image.load()
    # The app reads the numbers as sRGB, whatever the file says they are.
    profile = image.info.get("icc_profile")
    if profile:
        alpha = image.getchannel("A")
        flat = ImageCms.profileToProfile(image.convert("RGB"), ImageCms.ImageCmsProfile(io.BytesIO(profile)), ImageCms.createProfile("sRGB"))
        flat.putalpha(alpha)
        image = flat
    clean = Image.new("RGBA", image.size)
    clean.paste(image)
    return clean


def glass(look, side):
    """Icon Composer's own drawing, in this look's colours."""
    document = json.loads((source / "icon.json").read_text())
    if look == "default":
        return ictool(document, "Default", side)
    if look == "midnight":
        return ictool(document, "Dark", side)

    def ramp(colours, alphas=(1, 1)):
        said = [",".join(f"{c / 255:.5f}" for c in rgb(colour)) for colour in colours]
        return {"linear-gradient": [f"srgb:{text},{alpha:.5f}" for text, alpha in zip(said, alphas)]}

    _, plate, dunes, sun = LOOKS[look]
    document = copy.deepcopy(document)
    document["fill"] = ramp(plate)
    for layer in document["groups"][0]["layers"]:
        for key in ("fill", "fill-specializations", "blend-mode-specializations"):
            layer.pop(key, None)
        layer["fill"] = ramp(sun) if layer["image-name"] == "Image 2.png" else ramp(dunes, (0.72, 1))
    return ictool(document, "Default", side)


def painted(look, shape, tile, side):
    """Flat colour in bands, as a small picture of whole pixels would have it."""
    _, plate, dunes, sun = LOOKS[look]
    image = Image.new("RGBA", (side, side))
    draw = ImageDraw.Draw(image)
    for band in range(6):
        draw.rectangle((0, side * band // 6, side, side * (band + 1) // 6), fill=between(*plate, band / 5))

    def lay(loops, colours, bands):
        ys = [y for loop in loops for _, y in loop]
        top, bottom = min(ys) * side / SIDE, min(max(ys), SIDE) * side / SIDE
        colour = Image.new("RGB", (side, side), between(*colours, 1))
        for band in range(bands):
            ImageDraw.Draw(colour).rectangle((0, top + (bottom - top) * band / bands, side, bottom), fill=between(*colours, band / max(1, bands - 1)))
        image.paste(colour, (0, 0), drawn(loops, side))

    lay(shape["sun"], sun, 5)
    front = sorted(shape["front"], key=lambda loop: min(y for _, y in loop))
    lay(shape["back"], (dunes[0], dunes[0]), 1)
    for at, loop in enumerate(front):
        colour = "#%02x%02x%02x" % between(*dunes, (at + 1) / len(front))
        lay([loop], (colour, colour), 1)
    image.putalpha(tile)
    return image


# ---- where they stand


def on_mac(face, side):
    """In the Mac's grid: 824 of 1024 points across, over a soft shadow."""
    small = face.resize((round(side * 412 / 512),) * 2, Image.LANCZOS)
    at = (side - small.width) // 2
    shade = Image.new("L", (side, side))
    shade.paste(small.getchannel("A"), (at, at + round(side * 3 / 512)))
    shade = shade.filter(ImageFilter.GaussianBlur(7 * side / 512)).point(lambda a: round(a * 0.3))
    out = Image.new("RGBA", (side, side))
    out.putalpha(shade)
    out.alpha_composite(small, (at, at))
    return out


def save(image, to):
    to = here / to
    to.parent.mkdir(parents=True, exist_ok=True)
    image.save(to, optimize=True)


def small(face, side):
    """Under 48 pixels the glass's hairlines are noise, so those come from further down in one step."""
    return face.resize((side, side), Image.LANCZOS if side >= 48 else Image.BOX)


def icns(face, to):
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder) / "a.iconset"
        folder.mkdir()
        for points, scale in ((16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2)):
            on_mac(face, points * scale).save(folder / f"icon_{points}x{points}{'@2x' if scale == 2 else ''}.png")
        subprocess.run(["iconutil", "-c", "icns", folder, "-o", here / to], check=True)


def sun_mask(shape):
    """The visible sun in the 512-pixel app icon, with the nearer dunes cut out."""
    sun = drawn(shape["sun"], SIDE)
    dunes = drawn(shape["back"] + shape["front"], SIDE)
    visible = ImageChops.subtract(sun, dunes).resize((412, 412), Image.LANCZOS)
    mask = Image.new("L", (512, 512))
    mask.paste(visible, (50, 50))
    return mask


def main():
    shape = shapes()
    save(sun_mask(shape), "sun-mask.png")
    faces = {look: glass(look, SIDE) for look in LOOKS}
    tile = faces["default"].getchannel("A")
    face = faces["default"]

    for look in LOOKS:
        if look != "default":
            save(on_mac(faces[look], 512), f"choices/{look}.png")
        save(on_mac(painted(look, shape, tile, SIDE), 512), f"choices/{look}-flat.png")
    save(on_mac(face, 512), "default.png")
    save(face.resize((512, 512), Image.LANCZOS), "tile.png")
    for side in (16, 24, 32, 48, 64, 128, 256, 512):
        save(small(face, side), f"hicolor/{side}x{side}/apps/savannardia.png")
    sides = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
    frames = [small(face, side) for side in sides]
    frames[-1].save(here / "savannah.ico", sizes=[(s, s) for s in sides], append_images=frames[:-1])
    icns(face, "AppIcon.icns")

    # The mark, without a plate: the dunes whole, as far as they reach.
    loops = [loop for part in shape.values() for loop in part]
    xs, ys = [x for loop in loops for x, _ in loop], [y for loop in loops for _, y in loop]
    across = max(xs) - min(xs)
    box = (min(xs), (min(ys) + max(ys) - across) / 2, across)
    said = "".join(f'pub const {key.upper()}: &str = "{path(shape[key])}";\n' for key in ("sun", "back", "front"))
    (root / "savannah/src/icon/shape.rs").write_text(
        "// Written by savannah/icons/make.py from savannah.icon.\n\n" + said
        + f'/// The corner and the side of the square the whole mark stands in.\npub const MARK: [i32; 3] = [{round(box[0])}, {round(box[1])}, {round(box[2])}];\n')
    mask = ImageChops.lighter(drawn(shape["sun"], 64, box), drawn(shape["back"] + shape["front"], 64, box))
    mark = Image.new("RGBA", (64, 64))
    mark.putalpha(mask)
    save(mark, "new-tab.png")
    _, _, dunes, sun = LOOKS["default"]
    ramps = "".join(
        f'<linearGradient id="{key}" x1="0" y1="{top}" x2="0" y2="{foot}" gradientUnits="userSpaceOnUse">'
        f'<stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
        for key, (a, b), top, foot in (("s", sun, 254, 711), ("d", dunes, 574, max(ys))))
    (here / "mark.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{round(box[0])} {round(box[1])} {round(across)} {round(across)}" width="1024" height="1024">'
        f'<defs>{ramps}</defs><path d="{path(shape["sun"])}" fill="url(#s)"/><path d="{path(shape["back"] + shape["front"])}" fill="url(#d)"/></svg>\n')

    if "--sheet" in sys.argv:
        sheet()


def sheet():
    sizes, looks = (512, 128, 32, 16), [l + f for f in ("", "-flat") for l in LOOKS]
    page = Image.new("RGBA", (len(LOOKS) * 330 + 20, 2 * 520 + 700), "#8a8a8a")
    draw = ImageDraw.Draw(page)
    for at, look in enumerate(looks):
        image = Image.open(here / (f"choices/{look}.png" if look != "default" else "default.png")).convert("RGBA")
        x, y = 10 + at % 7 * 330, at // 7 * 520
        draw.text((x + 6, y + 4), LOOKS[look.removesuffix("-flat")][0] + (" painted" if "flat" in look else ""), fill="white", font_size=22)
        page.alpha_composite(image.resize((320, 320), Image.LANCZOS), (x, y + 24))
        for side, dx in ((128, 0), (32, 150), (16, 200)):
            page.alpha_composite(image.resize((side, side), Image.LANCZOS), (x + dx, y + 360))
    y, x = 1050, 10
    page.alpha_composite(Image.open(here / "tile.png"), (x, y))
    x += 530
    for side in (256, 128, 64, 48, 32, 24, 16):
        page.alpha_composite(Image.open(here / f"hicolor/{side}x{side}/apps/savannardia.png"), (x, y))
        x += side + 16
    x = 560
    for side in (32, 24, 16):
        image = Image.open(here / f"hicolor/{side}x{side}/apps/savannardia.png").resize((side * 6, side * 6), Image.NEAREST)
        page.alpha_composite(image, (x, y + 280))
        x += side * 6 + 16
    mark = Image.open(here / "new-tab.png")
    page.alpha_composite(mark.resize((256, 256)), (x + 20, y + 280))
    page.alpha_composite(mark.resize((16, 16), Image.LANCZOS), (x + 300, y + 280))
    to = root / "build/icons-sheet.png"
    to.parent.mkdir(exist_ok=True)
    page.save(to)
    print(to)


main()

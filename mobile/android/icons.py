#!/usr/bin/env python3
"""Android launcher icons, made from assets/icons/icon.png (read only). Needs Pillow.
Writes mobile/android/res; with an argument, also a preview of the three usual masks there."""
import sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
RES = HERE / "res"
BACK = (20, 20, 20, 255)  # the app's own background
src = Image.open(HERE.parents[1] / "assets/icons/icon.png").convert("RGBA")

# Adaptive icon: a 108 dp layer whose middle 66 dp circle is never cut. All drawn at 432 px.
S, SAFE = 432, 132
alpha = src.getchannel("A").point(lambda a: 255 if a > 16 else 0)
box = alpha.getbbox()
cx, cy = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
px = alpha.load()
reach = max(((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
            for y in range(box[1], box[3]) for x in range(box[0], box[2]) if px[x, y])
scale = SAFE / reach


def place(layer):
    small = layer.resize((round(layer.width * scale), round(layer.height * scale)), Image.LANCZOS)
    out = Image.new("RGBA", (S, S))
    out.alpha_composite(small, (round(S / 2 - cx * scale), round(S / 2 - cy * scale)))
    return out


def mono():
    """White shape for themed icons: the three faces in three strengths, the pin cut free."""
    w, h = src.size
    l, t, r, b = box
    q = (b - t) / 4
    top, mid, bottom = (cx, t), (cx, cy), (cx, b)
    ul, ur, ll, lr = (l, t + q), (r, t + q), (l, b - q), (r, b - q)
    shade = Image.new("L", (w, h))
    d = ImageDraw.Draw(shade)
    d.polygon([top, ur, mid, ul], fill=255)
    d.polygon([ul, mid, bottom, ll], fill=120)
    d.polygon([mid, ur, lr, bottom], fill=180)
    for edge in ((ul, mid), (mid, ur), (mid, bottom)):
        d.line(edge, fill=0, width=12)
    red, green, blue, _ = src.split()
    pin = ImageChops.multiply(ImageChops.multiply(
        red.point(lambda v: 255 if v > 140 else 0), green.point(lambda v: 255 if v < 90 else 0)),
        blue.point(lambda v: 255 if v < 90 else 0))
    pin = pin.filter(ImageFilter.MedianFilter(5))
    # the outline with the hole filled, grown: the gap between pin and cube
    filled = pin.copy()
    ImageDraw.floodfill(filled, (0, 0), 128)
    filled = filled.point(lambda v: 0 if v == 128 else 255)
    shade.paste(0, mask=filled.filter(ImageFilter.MaxFilter(25)))
    shade.paste(255, mask=pin)
    out = Image.new("RGBA", (w, h), (255, 255, 255, 0))
    out.putalpha(ImageChops.multiply(shade, alpha))
    return out


fore, one = place(src), place(mono())
full = Image.new("RGBA", (S, S), BACK)
full.alpha_composite(fore)
view = full.crop((72, 72, 360, 360))  # the 72 dp a launcher shows


def mask(shape, n=288):
    big = Image.new("L", (n * 4, n * 4))
    d = ImageDraw.Draw(big)
    if shape == "round":
        d.ellipse((0, 0, n * 4 - 1, n * 4 - 1), fill=255)
    else:
        d.rounded_rectangle((0, 0, n * 4 - 1, n * 4 - 1), n * 4 * (0.36 if shape == "squircle" else 0.08), fill=255)
    return big.resize((n, n), Image.LANCZOS)


def masked(shape):
    out = view.copy()
    out.putalpha(mask(shape))
    return out


for name, factor in (("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)):
    folder = RES / f"mipmap-{name}"
    folder.mkdir(parents=True, exist_ok=True)
    layer = round(108 * factor)
    fore.resize((layer, layer), Image.LANCZOS).save(folder / "ic_launcher_foreground.png")
    one.resize((layer, layer), Image.LANCZOS).save(folder / "ic_launcher_monochrome.png")
    old = round(48 * factor)  # before Android 8
    masked("square").resize((old, old), Image.LANCZOS).save(folder / "ic_launcher.png")
    masked("round").resize((old, old), Image.LANCZOS).save(folder / "ic_launcher_round.png")

(RES / "mipmap-anydpi-v26").mkdir(exist_ok=True)
xml = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background"/>
    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
    <monochrome android:drawable="@mipmap/ic_launcher_monochrome"/>
</adaptive-icon>
"""
for f in ("ic_launcher.xml", "ic_launcher_round.xml"):
    (RES / "mipmap-anydpi-v26" / f).write_text(xml)
(RES / "values").mkdir(exist_ok=True)
(RES / "values/ic_launcher_background.xml").write_text(
    '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n    <color name="ic_launcher_background">#141414</color>\n</resources>\n')
# the status bar icon: white on transparent, 24 dp
(RES / "drawable-xxhdpi").mkdir(exist_ok=True)
one.crop(one.getbbox()).resize((66, round(66 * (box[3] - box[1]) / (box[2] - box[0]))), Image.LANCZOS).save(RES / "drawable-xxhdpi/ic_stat_arnis.png")

if len(sys.argv) > 1:
    themed = Image.new("RGBA", (288, 288), (40, 70, 110, 255))
    themed.alpha_composite(one.crop((72, 72, 360, 360)))
    themed.putalpha(mask("round"))
    sheet = Image.new("RGBA", (4 * 328 + 40, 368), (230, 230, 230, 255))
    for i, (label, im) in enumerate([("round", masked("round")), ("squircle", masked("squircle")),
                                     ("square", masked("square")), ("themed", themed)]):
        sheet.alpha_composite(im, (40 + i * 328, 40))
        ImageDraw.Draw(sheet).text((40 + i * 328, 345), label, fill=(0, 0, 0, 255))
    sheet.save(sys.argv[1])

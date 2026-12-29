"""Makes the Windows app's icons: the box from icons-src/icon.svg, drawn again here so that the small sizes can have
thicker seams. Needs Pillow. Run it from the top folder after changing that picture."""
import io, struct
from PIL import Image, ImageDraw

YELLOW, BLACK, BIG = "#ffd84d", "#161616", 2048


def draw(size):
    seam, scale = (40, 1.3) if size <= 24 else (32, 1.22) if size <= 40 else (22, 1.16) if size <= 48 else (16, 1.1)
    k = BIG / 512
    at = lambda x, y: ((256 + (x - 256) * scale) * k, (256 + (y - 256) * scale) * k)
    i = Image.new("RGBA", (BIG, BIG))
    d = ImageDraw.Draw(i)
    d.rounded_rectangle((0, 0, BIG - 1, BIG - 1), 96 * k, YELLOW)
    d.polygon([at(*p) for p in [(128, 178), (256, 116), (384, 178), (384, 334), (256, 396), (128, 334)]], BLACK)
    w = round(seam * scale * k)
    for line in [[(128, 178), (256, 240), (384, 178)], [(256, 240), (256, 396)]] + ([[(192, 147), (320, 209)]] if size > 24 else []):
        d.line([at(*p) for p in line], YELLOW, w, joint="curve")
    return i.resize((size, size), Image.LANCZOS)


to = "src-tauri/icons/"
for name, size in [("32x32", 32), ("64x64", 64), ("128x128", 128), ("128x128@2x", 256), ("icon", 512)]:
    draw(size).save(f"{to}{name}.png", optimize=True)
draw(1024).save(to + "icon.icns")


def layers(sizes, kind):
    """Icon layers as (the 16 bytes that describe them, their picture)."""
    f = io.BytesIO()
    all = [draw(n) for n in sorted(sizes)]
    all[-1].save(f, "ICO", sizes=[i.size for i in all], append_images=all[:-1], bitmap_format=kind)
    b = f.getvalue()
    heads = [b[6 + 16 * n:22 + 16 * n] for n in range(len(all))]
    return {(h[0] or 256): (h, b[struct.unpack("<I", h[12:])[0]:][:struct.unpack("<I", h[8:12])[0]]) for h in heads}


# Only the largest layer may be a PNG, and Tauri takes the first one for the window, so that is 32.
found = layers([16, 20, 24, 32, 40, 48, 64, 128], "bmp") | layers([256], "png")
order = [32, 16, 20, 24, 40, 48, 64, 128, 256]
at, heads, pictures = 6 + 16 * len(order), b"", b""
for n in order:
    head, picture = found[n]
    heads += head[:12] + struct.pack("<I", at + len(pictures))
    pictures += picture
with open(to + "icon.ico", "wb") as f:
    f.write(struct.pack("<3H", 0, 1, len(order)) + heads + pictures)

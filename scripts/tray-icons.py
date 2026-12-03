"""Draws Loudio's tray icons from the logo: microphone on a stand, with the
"i" speech bubble. Monochrome for macOS (template, black) and Linux (white),
full colour for Windows."""
import sys

from PIL import Image, ImageDraw

K = 16          # supersampling
U = 44          # design grid, in units

def u(v):
    return round(v * K)

def mask(recording=False):
    m = Image.new("L", (u(U), u(U)), 0)
    d = ImageDraw.Draw(m)
    w = u(3.2)
    # Microphone head: an outlined capsule.
    d.rounded_rectangle([u(10), u(3), u(24), u(25)], radius=u(7), outline=255, width=w)
    # Mesh hint: two short bars inside the head.
    for y in (10, 15):
        d.line([u(14.5), u(y), u(19.5), u(y)], fill=255, width=u(2.2))
    # Stand: a U around the head, the stem and the base.
    d.arc([u(5), u(10), u(29), u(32)], start=0, end=180, fill=255, width=w)
    d.line([u(17), u(32), u(17), u(38)], fill=255, width=w)
    d.line([u(11), u(39.4), u(23), u(39.4)], fill=255, width=w)
    # Speech bubble with an "i", overlapping the head on the right: first cut
    # a clear ring so the shapes stay apart at small sizes.
    cx, cy, r = 32.5, 25.5, 8.6
    d.ellipse([u(cx - r - 2.4), u(cy - r - 2.4), u(cx + r + 2.4), u(cy + r + 2.4)], fill=0)
    if recording:
        d.ellipse([u(cx - r), u(cy - r), u(cx + r), u(cy + r)], fill=255)
    else:
        d.ellipse([u(cx - r), u(cy - r), u(cx + r), u(cy + r)], outline=255, width=w)
        d.ellipse([u(cx - 1.7), u(cy - 5.6), u(cx + 1.7), u(cy - 2.2)], fill=255)
        d.rounded_rectangle([u(cx - 1.5), u(cy - 0.8), u(cx + 1.5), u(cy + 5.2)], radius=u(0.8), fill=255)
    # Tail, bottom left of the bubble.
    d.polygon([(u(cx - 6.6), u(cy + 4.4)), (u(cx - 9.6), u(cy + 9.6)), (u(cx - 2.6), u(cy + 7.8))], fill=255)
    return m

def render(m, size, colour):
    small = m.resize((size, size), Image.LANCZOS)
    if colour == "gradient":
        # The logo's cyan to magenta, left to right and a little downward.
        g = Image.new("RGBA", (size, size))
        px = g.load()
        for y in range(size):
            for x in range(size):
                t = min(1, max(0, (x * 0.8 + y * 0.4) / (size * 1.1)))
                a, b = (56, 214, 255), (200, 76, 255)
                px[x, y] = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)
        g.putalpha(small)
        return g
    out = Image.new("RGBA", (size, size), colour + (0,))
    out.putalpha(small)
    solid = Image.new("RGBA", (size, size), colour + (255,))
    solid.putalpha(small)
    return solid

# Usage: python3 scripts/tray-icons.py src-tauri/icons/tray
out = sys.argv[1]
for recording in (False, True):
    name = "tray-recording" if recording else "tray"
    m = mask(recording)
    # macOS tints a black template image to suit the menu bar.
    render(m, 44, (0, 0, 0)).save(f"{out}/{name}-macos.png")
    # Linux panels do not tint icons, and most are dark.
    render(m, 44, (255, 255, 255)).save(f"{out}/{name}-linux.png")
    render(m, 64, "gradient").save(f"{out}/{name}-windows.png")

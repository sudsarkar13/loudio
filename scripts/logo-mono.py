"""Draws the one-colour Loudio logo from the colour one.

The colour logo is bright shapes (microphone, sound waves, lettering, ring)
on a dark circle. The bright shapes become solid shapes of one colour on a
transparent background; the dark circle goes. Writes a white version, for
dark backgrounds, and a black one, for light backgrounds.

    python3 scripts/logo-mono.py
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "public" / "loudio-logo.png"

# Brightness (0 to 255) below which a pixel is the dark circle, and above
# which it is fully part of a shape; between, partly see-through edges.
DARK = 70
BRIGHT = 150


def mask(image: Image.Image) -> Image.Image:
    rgba = image.convert("RGBA")
    out = Image.new("L", rgba.size, 0)
    source = rgba.load()
    target = out.load()
    for y in range(rgba.height):
        for x in range(rgba.width):
            r, g, b, a = source[x, y]
            # The brightest channel, so coloured strokes count as bright.
            level = max(r, g, b)
            strength = min(1.0, max(0.0, (level - DARK) / (BRIGHT - DARK)))
            target[x, y] = int(strength * a)
    return out


def main() -> None:
    shape = mask(Image.open(SOURCE))
    for name, colour in (("loudio-logo-mono-light.png", (255, 255, 255)), ("loudio-logo-mono-dark.png", (17, 17, 17))):
        logo = Image.new("RGBA", shape.size, colour + (0,))
        logo.putalpha(shape)
        logo.save(ROOT / "public" / name, optimize=True)
        print("wrote", name)


if __name__ == "__main__":
    main()

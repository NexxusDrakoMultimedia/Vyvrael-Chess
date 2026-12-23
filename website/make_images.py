# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Nexxus Drako Multimedia
"""Makes the avatar, the icons and the share image from Lilith's render.

    python3 website/make_images.py --font Orbitron.ttf

Run by hand, and only when the artwork changes: the results are committed.
It needs Pillow, which nothing else in the project uses, and Orbitron as a
TrueType file for the words of the share image. The site's own build
(build.py) needs neither.

The mark follows the Nexxus Drako Multimedia design system: the full-colour
render on maroon inside a gold ring, flat colour, no gradient or shadow.
"""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

BRANDING = Path(__file__).resolve().parents[1] / "branding"
MAROON = (0x7F, 0x00, 0x00)
GOLD = (0xFF, 0xD9, 0x00)

# The square of the render that shows head and shoulders: left, top, side.
CROP = (217, 98, 490)
RING = 0.06  # the ring's width as a share of the mark's
SMOOTH = 4  # shapes are drawn this many times larger, then reduced


def mark(render: Image.Image, size: int, ground: tuple | None) -> Image.Image:
    """The ringed portrait, on `ground` or, with None, on nothing."""
    big = size * SMOOTH
    left, top, side = CROP
    portrait = Image.new("RGBA", (big, big), MAROON + (255,))
    figure = render.crop((left, top, left + side, top + side))
    portrait.alpha_composite(figure.resize((big, big), Image.Resampling.LANCZOS))
    ImageDraw.Draw(portrait).ellipse(
        (0, 0, big - 1, big - 1), outline=GOLD, width=round(big * RING))
    disc = Image.new("L", (big, big), 0)
    ImageDraw.Draw(disc).ellipse((0, 0, big - 1, big - 1), fill=255)
    canvas = Image.new("RGBA", (big, big), (ground or (0, 0, 0)) + (255 if ground else 0,))
    canvas.paste(portrait, (0, 0), disc)
    return canvas.resize((size, size), Image.Resampling.LANCZOS)


def on_square(render: Image.Image, size: int) -> Image.Image:
    """The mark with a margin on a full maroon square, for icons."""
    square = Image.new("RGB", (size, size), MAROON)
    inner = round(size * 0.92)
    ring = mark(render, inner, MAROON)
    square.paste(ring, ((size - inner) // 2,) * 2, ring)
    return square


def share_image(render: Image.Image, font_path: str) -> Image.Image:
    """1200 by 630: the mark, the name and what it is, gold on maroon."""
    image = Image.new("RGB", (1200, 630), MAROON)
    ring = mark(render, 440, MAROON)
    image.paste(ring, (60, 95), ring)
    draw = ImageDraw.Draw(image)

    def line(text: str, top: int, size: int, colour: tuple) -> None:
        font = ImageFont.truetype(font_path, size)
        width = draw.textlength(text, font=font)
        if width > 600:
            raise SystemExit(f"{text!r} is {width:.0f} pixels wide, over 600")
        draw.text((550, top), text, font=font, fill=colour)

    line("VYVRÆL", 212, 100, GOLD)
    line("AUSTRALIAN CHESS ENGINE", 350, 34, (255, 255, 255))
    line("AI MADE, OPEN SOURCE", 402, 34, (255, 255, 255))
    return image


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--font", required=True, help="Orbitron as a .ttf file")
    options = parser.parse_args()
    render = Image.open(BRANDING / "vyvrael-lilith.webp").convert("RGBA")
    web = BRANDING / "web"
    web.mkdir(exist_ok=True)
    on_square(render, 512).save(BRANDING / "vyvrael-avatar.png", optimize=True)
    mark(render, 400, None).save(web / "avatar-ring.webp", quality=88, method=6)
    on_square(render, 192).save(web / "icon-192.png", optimize=True)
    on_square(render, 180).save(web / "apple-touch-icon.png", optimize=True)
    on_square(render, 48).save(web / "favicon.ico", sizes=[(48, 48), (32, 32), (16, 16)])
    share_image(render, options.font).save(web / "share-1200x630.png", optimize=True)


if __name__ == "__main__":
    main()

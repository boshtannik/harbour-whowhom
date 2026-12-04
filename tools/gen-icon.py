#!/usr/bin/env python3
"""Launcher icons for «Кто кому».

The Sailfish leaf outline is shared with the other harbour-* apps; the glyph
is three coins lying in a triangle: the debt ledger.

    python3 tools/gen-icon.py
"""

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

SIZES = (86, 108, 128, 172)
ROOT = Path(__file__).resolve().parent.parent

# blue → indigo, distinct from the green translator icon.
PALETTE = ("#2563eb", "#4f46e5")
ACCENT = "#1e3a8a"

# Exact Sailfish silhouette from harbour-opencode.svg (86x86 viewBox).
LEAF_PATH = [
    ("M", (84.277, 0.4)),
    ("L", (43, 0.4)),
    ("C", ((43, 0.4), (19.417, 0.4), (0.3, 19.466), (0.3, 42.995))),
    ("L", (0.3, 84.18)),
    ("C", ((0.3, 84.18), (0.3, 84.964), (0.937, 85.6), (1.723, 85.6))),
    ("L", (43, 85.6)),
    ("C", ((43, 85.6), (66.583, 85.6), (85.7, 66.524), (85.7, 42.994))),
    ("L", (85.7, 1.82)),
    ("C", ((85.7, 1.82), (85.7, 1.035), (85.063, 0.4), (84.277, 0.4))),
]


def bezier(p0, p1, p2, p3, steps=48):
    for i in range(1, steps + 1):
        t = i / steps
        u = 1 - t
        yield (
            u**3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t**3 * p3[0],
            u**3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t**3 * p3[1],
        )


def leaf_mask(size: int) -> Image.Image:
    scale = size / 86
    points = []
    for kind, value in LEAF_PATH:
        if kind in ("M", "L"):
            points.append(value)
        else:
            points.extend(bezier(*value))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).polygon(
        [(round(x * scale), round(y * scale)) for x, y in points], fill=255
    )
    return mask


def diagonal_gradient(size: int) -> Image.Image:
    c1 = np.array([int(PALETTE[0][i : i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)
    c2 = np.array([int(PALETTE[1][i : i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)
    axis = np.linspace(0, 1, size, dtype=np.float32)
    t = ((axis[:, None] + axis[None, :]) / 2)[..., None]
    pixels = (c1[None, None, :] * (1 - t) + c2[None, None, :] * t).clip(0, 255)
    return Image.fromarray(pixels.astype(np.uint8), "RGB")


def coin(draw, cx: float, cy: float, radius: float, accent, s: float) -> None:
    """One white coin with a thin rim and an inner ring."""
    box = [cx - radius, cy - radius, cx + radius, cy + radius]
    outline = max(2, int(0.018 * s))
    draw.ellipse(box, fill=(255, 255, 255, 255), outline=accent, width=outline)

    inner = radius * 0.58
    draw.ellipse(
        [cx - inner, cy - inner, cx + inner, cy + inner],
        outline=accent,
        width=max(1, int(0.010 * s)),
    )


def coins(canvas: Image.Image, s: float) -> None:
    """Three coins lying in a triangle: two below, one resting on top."""
    draw = ImageDraw.Draw(canvas)
    accent = tuple(int(ACCENT[i : i + 2], 16) for i in (1, 3, 5)) + (255,)

    back = 0.145 * s
    front = 0.170 * s
    coin(draw, 0.355 * s, 0.585 * s, back, accent, s)
    coin(draw, 0.645 * s, 0.585 * s, back, accent, s)
    coin(draw, 0.500 * s, 0.425 * s, front, accent, s)


def render(size: int) -> Image.Image:
    background = diagonal_gradient(size).convert("RGBA")
    glyph = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    coins(glyph, size)

    icon = Image.alpha_composite(background, glyph)
    icon.putalpha(leaf_mask(size))
    return icon


def main() -> None:
    for size in SIZES:
        target = ROOT / "icons" / f"{size}x{size}" / "harbour-whowhom.png"
        target.parent.mkdir(parents=True, exist_ok=True)
        render(size).save(target)
        print(target)


if __name__ == "__main__":
    main()

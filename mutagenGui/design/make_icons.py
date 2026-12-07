#!/usr/bin/env python3
"""Draws the app icon (design/icon.png, 1024 px) and the tray icons (app/src-tauri/icons/tray/*.png).

The motif: two arrows chasing each other round a circle (sync), with a small node on each side (the two
endpoints). Run it, then `cd app && npx tauri icon ../design/icon.png` for the bundle icons.
"""
import math
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SS = 4  # supersampling


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(len(a)))


def arc_arrows(draw, cx, cy, r, width, color, head):
    """Two arcs, each ending in an arrowhead, leaving gaps at top-right and bottom-left."""
    for start in (195, 15):
        span = 128
        bbox = [cx - r, cy - r, cx + r, cy + r]
        draw.arc(bbox, start=start, end=start + span, fill=color, width=width)
        # arrowhead at the end of the arc, pointing along the direction of travel (clockwise in screen space)
        end = math.radians(start + span)
        ex, ey = cx + r * math.cos(end), cy + r * math.sin(end)
        tx, ty = -math.sin(end), math.cos(end)  # tangent, clockwise
        nx, ny = math.cos(end), math.sin(end)  # outward normal
        bx, by = ex - tx * head * 0.15, ey - ty * head * 0.15
        tip = (ex + tx * head * 1.1, ey + ty * head * 1.1)
        left = (bx + nx * head, by + ny * head)
        right = (bx - nx * head, by - ny * head)
        draw.polygon([tip, left, right], fill=color)


def app_icon(size=1024):
    S = size * SS
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # tile: rounded square, diagonal gradient deep indigo -> teal
    tile = Image.new("RGBA", (S, S))
    top, bottom = (49, 46, 129), (13, 148, 136)
    px = tile.load()
    for y in range(S):
        for x in range(0, S):
            t = (x * 0.35 + y * 0.65) / S
            px[x, y] = lerp(top, bottom, t) + (255,)
    mask = Image.new("L", (S, S), 0)
    m = int(S * 0.039)
    ImageDraw.Draw(mask).rounded_rectangle([m, m, S - m, S - m], radius=int(S * 0.2), fill=255)
    img.paste(tile, (0, 0), mask)

    d = ImageDraw.Draw(img)
    cx = cy = S / 2
    arc_arrows(d, cx, cy, S * 0.25, int(S * 0.075), (255, 255, 255, 255), S * 0.1)
    return img.resize((size, size), Image.LANCZOS)


def tray_icon(color, size=64):
    S = size * SS
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    pad = S * 0.04
    d.ellipse([pad, pad, S - pad, S - pad], fill=color + (255,))
    arc_arrows(d, S / 2, S / 2, S * 0.25, int(S * 0.11), (255, 255, 255, 255), S * 0.15)
    return img.resize((size, size), Image.LANCZOS)


if __name__ == "__main__":
    app_icon().save(HERE / "icon.png")
    out = ROOT / "app" / "src-tauri" / "icons" / "tray"
    out.mkdir(parents=True, exist_ok=True)
    for name, color in {
        "ok": (22, 163, 74),
        "busy": (37, 99, 235),
        "warn": (217, 119, 6),
        "error": (220, 38, 38),
        "off": (113, 113, 122),
    }.items():
        tray_icon(color).save(out / f"{name}.png")
    print("icons written")

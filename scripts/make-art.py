#!/usr/bin/env python3
"""The app's icon and banner, drawn procedurally (no generated images, no assets to fetch).

Usage: python3 scripts/make-art.py [--out share]
Writes share/fm1-icon.png (512x512) and share/fm1-banner.png (1280x720).
Deterministic: the same code makes the same pixels, on any machine.
"""
import argparse
import math
import sys

try:
    from PIL import Image, ImageDraw, ImageFont
except ImportError:
    sys.exit("needs Pillow: pip install pillow")


def font(size):
    for p in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    ):
        try:
            return ImageFont.truetype(p, size)
        except OSError:
            pass
    return ImageFont.load_default()


# the colors, as the panel theme has them
BG = (32, 33, 36)
BODY_TOP = (0x5E, 0x61, 0x66)
BODY_BOT = (0x4A, 0x4D, 0x52)
TRAY = (0x2B, 0x2C, 0x2F)
LCD = (0x9C, 0xB8, 0x8A)
LCD_INK = (0x2E, 0x3A, 0x2A)
KEY = (0x6A, 0x55, 0x57)
KEY_HI = (0x8F, 0x7C, 0x7E)
KNOB = (0x9C, 0x9A, 0x94)


def device(w, h):
    """One FM-1: rounded body, LCD with a waveform, keys, two knobs, the wordmark."""
    r = h * 0.14
    body = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    bd = ImageDraw.Draw(body)
    # body: a vertical blend from the light top to the darker bottom
    for i in range(h):
        t = i / h
        col = tuple(int(BODY_TOP[c] + (BODY_BOT[c] - BODY_TOP[c]) * t) for c in range(3))
        bd.line([(0, i), (w, i)], fill=col + (255,))
    bd.rounded_rectangle((0, 0, w - 1, h - 1), radius=r, outline=TRAY + (255,), width=max(2, w // 128))
    # the tray (the darker bottom band where the keys sit)
    ty = h - int(h * 0.34)
    for i in range(ty, h):
        bd.line([(0, i), (w, i)], fill=TRAY + (255,))
    # LCD
    mx = int(w * 0.10)
    my = int(h * 0.12)
    lw = int(w * 0.80)
    lh = int(h * 0.40)
    bd.rounded_rectangle((mx, my, mx + lw, my + lh), radius=max(2, lh // 12), fill=LCD + (255,))
    bd.rounded_rectangle((mx, my, mx + lw, my + lh), radius=max(2, lh // 12), outline=LCD_INK + (255,), width=max(1, w // 256))
    # a waveform on the LCD
    mid = my + lh // 2
    amp = lh // 5
    pts = []
    for px in range(mx + lw // 8, mx + lw - lw // 8):
        u = (px - (mx + lw // 8)) / (lw * 0.75)
        pts.append((px, mid + int(amp * math.sin(u * math.pi * 4))))
    bd.line(pts, fill=LCD_INK + (255,), width=max(1, w // 512))
    # keys: one row of the panel's maroon keys
    ky = ty + int(h * 0.06)
    kh = int(h * 0.16)
    n = 8
    gap = int(w * 0.04)
    kw = (lw - gap * (n - 1)) // n
    for i in range(n):
        kx = mx + i * (kw + gap)
        bd.rounded_rectangle((kx, ky, kx + kw, ky + kh), radius=max(2, kw // 10), fill=KEY + (255,))
        bd.line([(kx + kw // 4, ky + 2), (kx + kw // 4, ky + kh - 2)], fill=KEY_HI + (255,), width=max(1, kw // 24))
    # the two encoders
    kr = int(w * 0.055)
    for cx in (mx + kr, mx + lw - kr):
        cy = my - int(h * 0.02)
        bd.ellipse((cx - kr, cy - kr, cx + kr, cy + kr), fill=KNOB + (255,), outline=TRAY + (255,), width=max(1, w // 256))
        bd.line([(cx, cy), (cx + int(kr * 0.6), cy - int(kr * 0.6))], fill=TRAY + (255,), width=max(1, kr // 4))
    # the wordmark
    f = font(max(8, int(h * 0.09)))
    t = "FM-1"
    bb = bd.textbbox((0, 0), t, font=f)
    tw, th = bb[2] - bb[0], bb[3] - bb[1]
    bd.text(((w - tw) / 2 - bb[0], h * 0.62), t, font=f, fill=KEY_HI + (255,))
    return body


def icon(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # the rounded app background
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=size // 8, fill=BG + (255,))
    # the device, centered and sized to ~80% of the tile
    dw = int(size * 0.80)
    dh = int(dw * 0.62)
    body = device(dw, dh)
    img.alpha_composite(body, ((size - dw) // 2, int(size * 0.20)))
    return img


def banner(w=1280, h=720):
    img = Image.new("RGBA", (w, h), BG + (255,))
    d = ImageDraw.Draw(img)
    # a soft key light from the left
    for i in range(h):
        t = i / h
        col = tuple(int(c + (40 - c) * t * 0.4) for c in BG)
        d.line([(0, i), (w, i)], fill=col)
    # the device, at a slight angle, right of center
    dw, dh = int(w * 0.52), int(w * 0.52 * 0.62)
    body = device(dw, dh).rotate(6, expand=True, resample=Image.BICUBIC)
    bw, bh = body.size
    img.alpha_composite(body, (int(w * 0.42), int(h * 0.50) - bh // 2))
    # the wordmark, lower left
    f = font(int(h * 0.075))
    d.text((int(w * 0.05), int(h * 0.84)), "FM-1 · the FM-1 synthesizer, on your Deck", font=f, fill=KEY_HI)
    f2 = font(int(h * 0.04))
    d.text((int(w * 0.05), int(h * 0.84) + int(h * 0.09)), "emulator · firmwares · recording · layering", font=f2, fill=KNOB)
    return img


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="share")
    a = ap.parse_args()
    a.out +="/"
    import os

    os.makedirs(a.out, exist_ok=True)
    icon().convert("RGBA").save(a.out + "fm1-icon.png")
    banner().save(a.out + "fm1-banner.png")
    print("wrote " + a.out + "fm1-icon.png and " + a.out + "fm1-banner.png")


if __name__ == "__main__":
    main()

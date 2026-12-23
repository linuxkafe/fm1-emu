#!/usr/bin/env python3
"""Read a PNG (square) and write a Rust source file with a `&[u64]` array expression.
Usage: python3 png2argb.py path/to/icon.png path/to/out.rs
The output is a Rust array of u64 values, each little‑endian ARGB, suitable for `include!`.
"""
import sys
from pathlib import Path
from PIL import Image

if len(sys.argv) != 3:
    sys.exit("Usage: png2argb.py <in.png> <out.rs>")

in_path = Path(sys.argv[1])
out_path = Path(sys.argv[2])

im = Image.open(in_path).convert("RGBA")
width, height = im.size
if width != height:
    sys.exit("icon must be square for X11")

pixels = list(im.getdata())
words = []
for (r, g, b, a) in pixels:
    # ARGB little‑endian u32 -> u64 for the trait
    word = (a << 24) | (r << 16) | (g << 8) | b
    words.append(word)

with out_path.open("w") as f:
    f.write("&[\n")
    for i, w in enumerate(words):
        f.write(f"    0x{w:016x},\n")
    f.write("]")
print(f"wrote {len(words)} ARGB entries to {out_path}")

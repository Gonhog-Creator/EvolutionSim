#!/usr/bin/env python3
"""Generate white silhouette PNGs for food buds that can be tinted by Bevy's sprite color."""

import struct
import zlib
import math

SIZE = 64


def write_png(filename, width, height, pixels):
    sig = b'\x89PNG\r\n\x1a\n'
    ihdr = struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0)
    ihdr_chunk = struct.pack('>I', len(ihdr)) + b'IHDR' + ihdr
    ihdr_crc = struct.pack('>I', zlib.crc32(ihdr_chunk[4:]) & 0xffffffff)
    raw = b''.join(b'\x00' + bytes(p for px in row for p in px) for row in pixels)
    compressed = zlib.compress(raw)
    idat_chunk = struct.pack('>I', len(compressed)) + b'IDAT' + compressed
    idat_crc = struct.pack('>I', zlib.crc32(idat_chunk[4:]) & 0xffffffff)
    iend = struct.pack('>I', 0) + b'IEND'
    iend_crc = struct.pack('>I', zlib.crc32(b'IEND') & 0xffffffff)
    with open(filename, 'wb') as f:
        f.write(sig + ihdr_chunk + ihdr_crc + idat_chunk + idat_crc + iend + iend_crc)


def blank():
    return [[(0, 0, 0, 0)] * SIZE for _ in range(SIZE)]


def set_px(pixels, x, y, r=255, g=255, b=255, a=255):
    if 0 <= x < SIZE and 0 <= y < SIZE:
        pixels[y][x] = (r, g, b, a)


def fill_circle(pixels, cx, cy, radius, r=255, g=255, b=255, a=255):
    for y in range(SIZE):
        for x in range(SIZE):
            dx = x - cx
            dy = y - cy
            if dx * dx + dy * dy <= radius * radius:
                set_px(pixels, x, y, r, g, b, a)


def fill_ellipse(pixels, cx, cy, rx, ry, r=255, g=255, b=255, a=255):
    for y in range(SIZE):
        for x in range(SIZE):
            dx = (x - cx) / rx if rx > 0 else 0
            dy = (y - cy) / ry if ry > 0 else 0
            if dx * dx + dy * dy <= 1.0:
                set_px(pixels, x, y, r, g, b, a)


def antialias_edge(pixels, cx, cy, radius, r=255, g=255, b=255):
    """Smooth the edge of a circle for better scaling at small sizes."""
    for y in range(SIZE):
        for x in range(SIZE):
            dx = x - cx
            dy = y - cy
            dist = math.sqrt(dx * dx + dy * dy)
            if radius - 1 < dist < radius + 1:
                alpha = max(0, min(255, int(255 * (radius + 0.5 - dist))))
                if alpha > 0:
                    old = pixels[y][x]
                    if old[3] < alpha:
                        set_px(pixels, x, y, r, g, b, alpha)


def gen_plant_food():
    """A clean spore-like orb — white silhouette, no stem or leaf."""
    pixels = blank()
    cx, cy = 32, 32
    radius = 22
    # Main body: smooth circle
    fill_circle(pixels, cx, cy, radius)
    antialias_edge(pixels, cx, cy, radius)
    # Subtle organic bumps around the edge for a natural spore look
    import math as m
    for i in range(5):
        angle = i * m.tau / 5.0 + 0.3
        bx = cx + int(m.cos(angle) * radius * 0.85)
        by = cy + int(m.sin(angle) * radius * 0.85)
        fill_circle(pixels, bx, by, 5)
    # Re-smooth the overall edge
    antialias_edge(pixels, cx, cy, radius + 2)
    return pixels


def gen_meat_food():
    """A clean spore-like chunk — slightly irregular orb, white silhouette."""
    pixels = blank()
    cx, cy = 32, 32
    radius = 20
    # Main body: smooth circle
    fill_circle(pixels, cx, cy, radius)
    antialias_edge(pixels, cx, cy, radius)
    # Subtle irregular bumps for a meaty chunk look
    import math as m
    for i in range(4):
        angle = i * m.tau / 4.0 + 0.7
        bx = cx + int(m.cos(angle) * radius * 0.8)
        by = cy + int(m.sin(angle) * radius * 0.8)
        fill_circle(pixels, bx, by, 6)
    # Re-smooth
    antialias_edge(pixels, cx, cy, radius + 2)
    return pixels


def main():
    import os
    out_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "foods")
    os.makedirs(out_dir, exist_ok=True)

    write_png(f"{out_dir}/plant_food.png", SIZE, SIZE, gen_plant_food())
    write_png(f"{out_dir}/meat_food.png", SIZE, SIZE, gen_meat_food())

    print(f"Generated: {out_dir}/plant_food.png")
    print(f"Generated: {out_dir}/meat_food.png")


if __name__ == "__main__":
    main()

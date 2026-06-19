#!/usr/bin/env python3
"""Generate placeholder seamless material textures for the ONI-style mesh system."""

import random
import struct
import zlib
import math

SIZE = 512


def write_png(filename, width, height, pixels):
    """Write RGBA pixels (list of rows, each row is list of (r,g,b,a) ints) as PNG."""
    sig = b'\x89PNG\r\n\x1a\n'

    # IHDR
    ihdr = struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0)
    ihdr_chunk = struct.pack('>I', len(ihdr)) + b'IHDR' + ihdr
    ihdr_crc = struct.pack('>I', zlib.crc32(ihdr_chunk[4:]) & 0xffffffff)

    # IDAT
    raw = b''.join(b'\x00' + bytes(p for px in row for p in px) for row in pixels)
    compressed = zlib.compress(raw)
    idat_chunk = struct.pack('>I', len(compressed)) + b'IDAT' + compressed
    idat_crc = struct.pack('>I', zlib.crc32(idat_chunk[4:]) & 0xffffffff)

    # IEND
    iend = struct.pack('>I', 0) + b'IEND'
    iend_crc = struct.pack('>I', zlib.crc32(b'IEND') & 0xffffffff)

    with open(filename, 'wb') as f:
        f.write(sig + ihdr_chunk + ihdr_crc + idat_chunk + idat_crc + iend + iend_crc)


def make_value_noise_grid(size, seed):
    """Precompute a size x size grid of random values. Fast."""
    random.seed(seed)
    return [[random.random() for _ in range(size)] for _ in range(size)]


def sample_grid(grid, x, y):
    """Bilinear sample from grid with wrap (tileable)."""
    s = len(grid)
    ix = int(x) % s
    iy = int(y) % s
    ix1 = (ix + 1) % s
    iy1 = (iy + 1) % s
    fx = x - int(x)
    fy = y - int(y)
    fx = fx * fx * (3 - 2 * fx)
    fy = fy * fy * (3 - 2 * fy)
    n00 = grid[iy][ix]
    n10 = grid[iy][ix1]
    n01 = grid[iy1][ix]
    n11 = grid[iy1][ix1]
    return n00 * (1 - fx) * (1 - fy) + n10 * fx * (1 - fy) + n01 * (1 - fx) * fy + n11 * fx * fy


def fbm_fast(grid, x, y, octaves):
    """Fractal Brownian Motion using a precomputed grid."""
    value = 0.0
    amplitude = 1.0
    frequency = 1.0
    max_val = 0.0
    for _ in range(octaves):
        value += sample_grid(grid, x * frequency, y * frequency) * amplitude
        max_val += amplitude
        amplitude *= 0.5
        frequency *= 2.0
    return value / max_val


def generate_texture(base_r, base_g, base_b, seed, noise_amount=40, contrast=0.6, octaves=4):
    """Generate a 512x512 seamless noise texture."""
    grid = make_value_noise_grid(32, seed)
    pixels = []
    for y in range(SIZE):
        row = []
        for x in range(SIZE):
            nx = x / SIZE * 8
            ny = y / SIZE * 8
            n = fbm_fast(grid, nx, ny, octaves)
            n = (n - 0.5) * contrast + 0.5
            r = max(0, min(255, int(base_r + (n - 0.5) * noise_amount)))
            g = max(0, min(255, int(base_g + (n - 0.5) * noise_amount)))
            b = max(0, min(255, int(base_b + (n - 0.5) * noise_amount)))
            row.append((r, g, b, 255))
        pixels.append(row)
    return pixels


import os

def main():
    out_dir = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "tiles")
    os.makedirs(out_dir, exist_ok=True)

    # Fluid textures (for possible future use; currently fluids are animated sprites)
    write_png(f"{out_dir}/water.png", SIZE, SIZE, generate_texture(25, 70, 110, seed=1, noise_amount=30))
    write_png(f"{out_dir}/brine.png", SIZE, SIZE, generate_texture(15, 45, 85, seed=2, noise_amount=25))
    write_png(f"{out_dir}/polluted.png", SIZE, SIZE, generate_texture(40, 55, 25, seed=3, noise_amount=35))

    # Solid textures
    write_png(f"{out_dir}/sand.png", SIZE, SIZE, generate_texture(210, 185, 145, seed=10, noise_amount=25, contrast=0.5))
    write_png(f"{out_dir}/coral.png", SIZE, SIZE, generate_texture(220, 140, 130, seed=11, noise_amount=30, contrast=0.7))
    write_png(f"{out_dir}/ice.png", SIZE, SIZE, generate_texture(210, 240, 250, seed=12, noise_amount=15, contrast=0.4))
    write_png(f"{out_dir}/basalt.png", SIZE, SIZE, generate_texture(45, 40, 38, seed=13, noise_amount=20, contrast=0.8))
    write_png(f"{out_dir}/slime.png", SIZE, SIZE, generate_texture(120, 165, 70, seed=14, noise_amount=35, contrast=0.6))
    write_png(f"{out_dir}/salt.png", SIZE, SIZE, generate_texture(230, 225, 210, seed=15, noise_amount=15, contrast=0.5))
    write_png(f"{out_dir}/glowstone.png", SIZE, SIZE, generate_texture(255, 200, 90, seed=16, noise_amount=40, contrast=0.8))
    write_png(f"{out_dir}/magma.png", SIZE, SIZE, generate_texture(220, 60, 20, seed=17, noise_amount=50, contrast=0.9))

    # Edge transition overlay (grayscale jagged line mask)
    edge_pixels = []
    for y in range(64):
        row = []
        for x in range(64):
            # Create a jagged diagonal transition
            jitter = int(math.sin(x * 0.5 + y * 0.3) * 6)
            mid = 32 + jitter
            if y < mid - 3:
                a = 0
            elif y > mid + 3:
                a = 255
            else:
                a = int((y - (mid - 3)) / 6 * 255)
            row.append((255, 255, 255, a))
        edge_pixels.append(row)
    write_png(f"{out_dir}/edge_transition.png", 64, 64, edge_pixels)

    print("Generated textures:")
    print(f"  {out_dir}/water.png")
    print(f"  {out_dir}/brine.png")
    print(f"  {out_dir}/polluted.png")
    print(f"  {out_dir}/sand.png")
    print(f"  {out_dir}/coral.png")
    print(f"  {out_dir}/ice.png")
    print(f"  {out_dir}/basalt.png")
    print(f"  {out_dir}/slime.png")
    print(f"  {out_dir}/salt.png")
    print(f"  {out_dir}/glowstone.png")
    print(f"  {out_dir}/magma.png")
    print(f"  {out_dir}/edge_transition.png")


if __name__ == "__main__":
    main()

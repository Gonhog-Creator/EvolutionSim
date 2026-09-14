"""Procedural plant part sprites for EvolutionSim.

Generates pre-shaded, tintable plant part sprites with vein detail:
- Leaf (elongated oval with central vein and side veins)
- Kelp frond (long wavy blade with central rib)
- Glowfern frond (feathery branching pattern)
- Tubeworm tentacle (thin waving tendril with tip)
- Stalactite tip (pointed icicle with mineral texture)
- Base block (organic root mass)

All sprites are greyscale white with a 1px dark outline, designed to be
tinted by the runtime sprite color (multiply blend).
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter


def _shaded(mask, size=128, outline=3, light_dir=(-0.4, -0.7)):
    """Convert a greyscale mask into a pre-shaded sprite with outline."""
    mask = mask.convert("L")
    expanded = mask.filter(ImageFilter.MaxFilter(outline * 2 + 1))
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    pixels = image.load()
    mask_pixels = mask.load()
    edge_pixels = expanded.load()
    # Normalized light direction (already normalized-ish).
    lx, ly = light_dir
    for y in range(size):
        for x in range(size):
            if edge_pixels[x, y] and not mask_pixels[x, y]:
                pixels[x, y] = (28, 35, 42, edge_pixels[x, y])
            elif mask_pixels[x, y]:
                # Simple directional shading: brighter toward the light.
                dx = (x - size * 0.5) / (size * 0.5)
                dy = (y - size * 0.5) / (size * 0.5)
                light = max(0.0, min(1.0, 0.5 + 0.3 * (dx * lx + dy * ly)))
                val = int(80 + 140 * light)
                pixels[x, y] = (val, val, val, mask_pixels[x, y])
    return image


def _mask_with_polygon(points, size=128):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    return mask


def _mask_with_ellipse(bbox, size=128):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).ellipse(bbox, fill=255)
    return mask


def leaf(size=128):
    """Elongated oval leaf with central vein and side veins."""
    mask = _mask_with_ellipse((16, 30, 112, 98), size)
    # Sharpen the leaf tip
    tip_mask = _mask_with_polygon([(96, 64), (112, 58), (112, 70)], size)
    from PIL import ImageChops
    mask = ImageChops.add(mask, tip_mask)
    image = _shaded(mask, size)
    draw = ImageDraw.Draw(image)
    # Central vein
    draw.line([(20, 64), (108, 64)], fill=(45, 52, 58, 200), width=3)
    # Side veins
    for i in range(1, 5):
        x = 24 + i * 20
        y_offset = 12 + i * 2
        draw.line([(x, 64), (x + 8, 64 - y_offset)], fill=(55, 62, 68, 160), width=2)
        draw.line([(x, 64), (x + 8, 64 + y_offset)], fill=(55, 62, 68, 160), width=2)
    return image


def kelp_frond(size=128):
    """Long wavy kelp blade with central rib."""
    # Build a wavy blade shape
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    # Wavy outline
    points = []
    for i in range(33):
        t = i / 32.0
        x = 8 + t * 112
        wave = (t * 6.0).sin if hasattr(t, "sin") else 0
        # Manual wave
        wave_y = 8 * (x * 0.08).__float__() if False else 0
        # Use math
        import math
        wave_y = 10 * math.sin(x * 0.08)
        half_h = 10 + 4 * (1 - t)  # taper
        points.append((x, 64 + wave_y - half_h))
    for i in range(32, -1, -1):
        t = i / 32.0
        x = 8 + t * 112
        import math
        wave_y = 10 * math.sin(x * 0.08)
        half_h = 10 + 4 * (1 - t)
        points.append((x, 64 + wave_y + half_h))
    draw.polygon(points, fill=255)
    image = _shaded(mask, size)
    draw = ImageDraw.Draw(image)
    # Central rib following the wave
    for i in range(30):
        import math
        x0 = 10 + i * 3.6
        x1 = 10 + (i + 1) * 3.6
        y0 = 64 + 10 * math.sin(x0 * 0.08)
        y1 = 64 + 10 * math.sin(x1 * 0.08)
        draw.line([(x0, y0), (x1, y1)], fill=(45, 52, 58, 180), width=2)
    return image


def glowfern_frond(size=128):
    """Feathery branching bioluminescent frond."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    # Central stem
    draw.line([(64, 8), (64, 120)], fill=255, width=6)
    # Branches
    import math
    for i in range(8):
        y = 16 + i * 13
        length = 30 - i * 2
        angle = -0.5 + (i % 2) * 1.0  # alternate sides
        dx = math.cos(angle) * length
        dy = math.sin(angle) * length * 0.3
        draw.line([(64, y), (64 + dx, y + dy)], fill=255, width=4)
        # Sub-branches
        for j in range(3):
            t = (j + 1) / 4.0
            bx = 64 + dx * t
            by = y + dy * t
            sub_len = 12 - j * 2
            sub_angle = angle + (0.3 if j % 2 == 0 else -0.3)
            sdx = math.cos(sub_angle) * sub_len
            sdy = math.sin(sub_angle) * sub_len * 0.3
            draw.line([(bx, by), (bx + sdx, by + sdy)], fill=255, width=3)
    # Blur slightly for organic look
    mask = mask.filter(ImageFilter.GaussianBlur(1.5))
    image = _shaded(mask, size)
    # Add glow dots at branch tips
    draw = ImageDraw.Draw(image)
    for i in range(8):
        y = 16 + i * 13
        length = 30 - i * 2
        angle = -0.5 + (i % 2) * 1.0
        dx = math.cos(angle) * length
        dy = math.sin(angle) * length * 0.3
        tip_x = int(64 + dx)
        tip_y = int(y + dy)
        draw.ellipse(
            (tip_x - 3, tip_y - 3, tip_x + 3, tip_y + 3),
            fill=(200, 240, 220, 220),
        )
    return image


def tubeworm_tentacle(size=128):
    """Thin waving tendril with a bulbous tip."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    import math
    # Wavy curve
    points = []
    for i in range(40):
        t = i / 39.0
        x = 20 + t * 88
        y = 64 + 18 * math.sin(t * 3.5)
        thickness = 3.0 + 2.0 * (1 - t)
        points.append((x, y - thickness))
    for i in range(39, -1, -1):
        t = i / 39.0
        x = 20 + t * 88
        y = 64 + 18 * math.sin(t * 3.5)
        thickness = 3.0 + 2.0 * (1 - t)
        points.append((x, y + thickness))
    draw.polygon(points, fill=255)
    # Bulbous tip
    tip_x = 108
    tip_y = int(64 + 18 * math.sin(3.5))
    draw.ellipse((tip_x - 7, tip_y - 7, tip_x + 7, tip_y + 7), fill=255)
    image = _shaded(mask, size)
    return image


def stalactite_tip(size=128):
    """Pointed icicle with mineral texture lines."""
    mask = _mask_with_polygon(
        [(64, 8), (96, 64), (80, 100), (64, 120), (48, 100), (32, 64)],
        size,
    )
    image = _shaded(mask, size, light_dir=(-0.3, -0.8))
    draw = ImageDraw.Draw(image)
    # Mineral striations
    for i in range(4):
        offset = (i - 1.5) * 8
        draw.line(
            [(64 + offset, 16), (64 + offset * 0.5, 110)],
            fill=(50, 55, 60, 120),
            width=2,
        )
    # Highlight on one side
    draw.line([(64, 14), (52, 100)], fill=(180, 190, 195, 100), width=3)
    return image


def base_block(size=128):
    """Organic root mass / base block."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    # Irregular blob
    import math
    cx, cy = 64, 64
    points = []
    for i in range(16):
        angle = (i / 16.0) * math.tau
        r = 38 + 8 * math.sin(angle * 3.0)
        points.append((cx + math.cos(angle) * r, cy + math.sin(angle) * r))
    draw.polygon(points, fill=255)
    # Root tendrils
    for i in range(5):
        angle = (i / 5.0) * math.tau + 0.3
        start = (cx + math.cos(angle) * 36, cy + math.sin(angle) * 36)
        end = (cx + math.cos(angle) * 52, cy + math.sin(angle) * 52)
        draw.line([start, end], fill=255, width=6)
        draw.ellipse(
            (end[0] - 4, end[1] - 4, end[0] + 4, end[1] + 4),
            fill=255,
        )
    mask = mask.filter(ImageFilter.GaussianBlur(1.0))
    image = _shaded(mask, size, light_dir=(-0.3, -0.6))
    return image


def generate(output):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    leaf().save(output / "leaf.png")
    kelp_frond().save(output / "kelp_leaf.png")
    glowfern_frond().save(output / "glowfern_frond.png")
    tubeworm_tentacle().save(output / "tubeworm_tentacle.png")
    stalactite_tip().save(output / "stalactite_tip.png")
    base_block().save(output / "base_block.png")
    # Stem texture (tileable along one axis)
    _stem_texture().save(output / "stem_texture.png")


def _stem_texture(size=256):
    """Tileable stem texture strip for ribbon meshes."""
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    # Vertical fiber pattern
    for x in range(0, size, 4):
        shade = 120 + (x % 8) * 5
        draw.line([(x, 0), (x, size)], fill=(shade, shade, shade, 200), width=2)
    # Horizontal growth rings
    for y in range(0, size, 32):
        draw.line([(0, y), (size, y)], fill=(80, 85, 90, 100), width=1)
    # Make tileable by wrapping edges
    from PIL import ImageChops
    left = image.crop((0, 0, 8, size))
    right = image.crop((size - 8, 0, size, size))
    blend = Image.blend(right, left, 0.5)
    image.paste(blend, (size - 8, 0))
    return image


if __name__ == "__main__":
    generate(Path(__file__).resolve().parents[3] / "assets" / "plants")

"""Procedural food and microbe sprites for EvolutionSim.

Generates pre-shaded, tintable food/microbe sprites:
- Plant food bud (with highlight and rim)
- Meat chunk with 4 decay frames (fresh, slight, moderate, advanced)
- Spore (with soft glow)
- Microbe type 1: phototroph (green membrane, chloroplast dots)
- Microbe type 2: chemotroph (dark membrane, chemical vesicles)

All sprites are greyscale white with a 1px dark outline, designed to be
tinted by the runtime sprite color (multiply blend), except the decay
frames which carry their own color shifts.
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter


def _shaded(mask, size=64, outline=2, light_dir=(-0.4, -0.7)):
    """Convert a greyscale mask into a pre-shaded sprite with outline."""
    mask = mask.convert("L")
    expanded = mask.filter(ImageFilter.MaxFilter(outline * 2 + 1))
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    pixels = image.load()
    mask_pixels = mask.load()
    edge_pixels = expanded.load()
    lx, ly = light_dir
    for y in range(size):
        for x in range(size):
            if edge_pixels[x, y] and not mask_pixels[x, y]:
                pixels[x, y] = (28, 35, 42, edge_pixels[x, y])
            elif mask_pixels[x, y]:
                dx = (x - size * 0.5) / (size * 0.5)
                dy = (y - size * 0.5) / (size * 0.5)
                light = max(0.0, min(1.0, 0.5 + 0.3 * (dx * lx + dy * ly)))
                val = int(80 + 140 * light)
                pixels[x, y] = (val, val, val, mask_pixels[x, y])
    return image


def _mask_ellipse(bbox, size=64):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).ellipse(bbox, fill=255)
    return mask


def plant_food(size=64):
    """Plant food bud with highlight and rim."""
    mask = _mask_ellipse((8, 8, 56, 56), size)
    image = _shaded(mask, size)
    draw = ImageDraw.Draw(image)
    # Rim
    draw.ellipse((8, 8, 56, 56), outline=(60, 70, 50, 180), width=2)
    # Highlight
    draw.ellipse((14, 12, 28, 24), fill=(200, 220, 200, 160))
    return image


def meat_food(size=64):
    """Fresh meat chunk."""
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    # Irregular chunk shape
    points = [
        (12, 20), (20, 10), (38, 8), (52, 16),
        (56, 30), (50, 46), (38, 54), (22, 52),
        (10, 40), (8, 28),
    ]
    draw.polygon(points, fill=255)
    image = _shaded(mask, size, light_dir=(-0.3, -0.5))
    draw = ImageDraw.Draw(image)
    # Muscle fiber lines
    for i in range(3):
        y = 20 + i * 10
        draw.line([(16, y), (48, y + 2)], fill=(60, 30, 30, 120), width=2)
    # Highlight
    draw.ellipse((16, 14, 28, 22), fill=(200, 180, 180, 100))
    return image


def meat_decay_1(size=64):
    """Slightly decayed meat chunk."""
    image = meat_food(size)
    draw = ImageDraw.Draw(image)
    # Greenish tint spots
    for x, y in [(20, 30), (40, 20), (35, 42)]:
        draw.ellipse((x - 4, y - 4, x + 4, y + 4), fill=(80, 100, 60, 100))
    return image


def meat_decay_2(size=64):
    """Moderately decayed meat chunk."""
    image = meat_food(size)
    draw = ImageDraw.Draw(image)
    # More decay spots, darker
    for x, y in [(18, 28), (38, 18), (35, 42), (28, 48), (48, 35)]:
        draw.ellipse((x - 5, y - 5, x + 5, y + 5), fill=(60, 80, 40, 140))
    # Overall darkening
    overlay = Image.new("RGBA", (size, size), (40, 50, 30, 40))
    mask = _mask_ellipse((8, 8, 56, 56), size)
    return Image.composite(overlay, image, mask)


def meat_decay_3(size=64):
    """Advanced decay meat chunk."""
    image = meat_food(size)
    draw = ImageDraw.Draw(image)
    # Heavy decay
    for x, y in [(16, 26), (38, 16), (35, 40), (28, 46), (48, 33), (22, 18)]:
        draw.ellipse((x - 6, y - 6, x + 6, y + 6), fill=(40, 60, 30, 160))
    overlay = Image.new("RGBA", (size, size), (30, 40, 20, 80))
    mask = _mask_ellipse((8, 8, 56, 56), size)
    return Image.composite(overlay, image, mask)


def spore(size=64):
    """Spore with soft glow."""
    mask = _mask_ellipse((20, 20, 44, 44), size)
    image = _shaded(mask, size, outline=1)
    # Add soft glow
    glow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(glow)
    draw.ellipse((10, 10, 54, 54), fill=(180, 200, 220, 60))
    draw.ellipse((16, 16, 48, 48), fill=(200, 220, 240, 80))
    glow = glow.filter(ImageFilter.GaussianBlur(4))
    return Image.alpha_composite(glow, image)


def microbe_phototroph(size=64):
    """Phototrophic microbe with green membrane and chloroplast dots."""
    mask = _mask_ellipse((6, 6, 58, 58), size)
    image = _shaded(mask, size)
    draw = ImageDraw.Draw(image)
    # Membrane outline (thicker)
    draw.ellipse((6, 6, 58, 58), outline=(40, 60, 40, 200), width=3)
    # Chloroplast dots
    for x, y in [(20, 22), (40, 24), (24, 40), (42, 42), (32, 32)]:
        draw.ellipse((x - 4, y - 4, x + 4, y + 4), fill=(60, 80, 50, 180))
    # Nucleus
    draw.ellipse((26, 26, 38, 38), fill=(70, 70, 70, 160))
    return image


def microbe_chemotroph(size=64):
    """Chemotrophic microbe with dark membrane and chemical vesicles."""
    mask = _mask_ellipse((6, 6, 58, 58), size)
    image = _shaded(mask, size)
    draw = ImageDraw.Draw(image)
    # Dark membrane
    draw.ellipse((6, 6, 58, 58), outline=(50, 40, 40, 200), width=3)
    # Chemical vesicles (reddish)
    for x, y in [(20, 22), (40, 24), (24, 40), (42, 42), (32, 32)]:
        draw.ellipse((x - 4, y - 4, x + 4, y + 4), fill=(80, 50, 50, 180))
    # Nucleus
    draw.ellipse((26, 26, 38, 38), fill=(60, 50, 50, 160))
    return image


def generate(output):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    plant_food().save(output / "plant_food.png")
    meat_food().save(output / "meat_food.png")
    meat_decay_1().save(output / "meat_decay_1.png")
    meat_decay_2().save(output / "meat_decay_2.png")
    meat_decay_3().save(output / "meat_decay_3.png")
    spore().save(output / "spore.png")
    microbe_phototroph().save(output / "microbe_phototroph.png")
    microbe_chemotroph().save(output / "microbe_chemotroph.png")


if __name__ == "__main__":
    generate(Path(__file__).resolve().parents[3] / "assets" / "foods")

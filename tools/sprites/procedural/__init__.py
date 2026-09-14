import math
import random

from PIL import Image, ImageDraw, ImageFilter


def generate(prompt: str, size: int, seed: int) -> Image.Image:
    random.seed(seed)
    text = prompt.lower()
    silhouette = "silhouette" in text or "transparent background" in text
    tileable = "seamless" in text or "tileable" in text
    caustics = "caustic" in text
    stem = "stem" in text and "texture" in text
    edge = "edge strip" in text
    corner = "corner piece" in text
    if isinstance(size, (list, tuple)):
        width, height = size
        image = Image.new("RGBA", (width, height), (0, 0, 0, 0))
        if "surface" in text:
            top, bottom = (105, 205, 220), (20, 80, 115)
        elif "abyss" in text:
            top, bottom = (8, 28, 52), (2, 7, 18)
        else:
            top, bottom = (24, 86, 105), (8, 34, 54)
        pixels = image.load()
        for y in range(height):
            fraction = y / max(1, height - 1)
            color = tuple(round(a + (b - a) * fraction) for a, b in zip(top, bottom))
            for x in range(width):
                noise = round((math.sin(x * 0.013 + seed) + math.sin((x + y) * 0.007)) * 3)
                pixels[x, y] = tuple(max(0, min(255, channel + noise)) for channel in color) + (235,)
        haze = Image.new("RGBA", (width, height), (0, 0, 0, 0))
        draw = ImageDraw.Draw(haze, "RGBA")
        for _ in range(18):
            x = random.randrange(width)
            y = random.randrange(height)
            radius_x = random.randrange(80, 260)
            radius_y = random.randrange(30, 120)
            draw.ellipse(
                (x - radius_x, y - radius_y, x + radius_x, y + radius_y),
                fill=(80, 180, 170, 24),
            )
        if "surface" in text:
            for x in range(-width // 4, width, width // 5):
                draw.polygon(
                    [(x, 0), (x + width // 12, 0), (x + width // 4, height), (x, height)],
                    fill=(210, 250, 235, 16),
                )
        haze = haze.filter(ImageFilter.GaussianBlur(radius=70))
        return Image.alpha_composite(image, haze)
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    if "bubble ring" in text:
        draw = ImageDraw.Draw(image)
        margin = max(2, size // 8)
        draw.ellipse((margin, margin, size - margin, size - margin), outline=(235, 250, 255, 190), width=max(1, size // 12))
    elif "plankton mote" in text:
        draw = ImageDraw.Draw(image)
        center = size // 2
        draw.ellipse((center - 4, center - 4, center + 4, center + 4), fill=(170, 255, 215, 220))
        draw.ellipse((center - 9, center - 9, center + 9, center + 9), outline=(100, 240, 200, 80), width=2)
    elif "sediment fleck" in text:
        draw = ImageDraw.Draw(image)
        center = size // 2
        draw.polygon([(center, 5), (size - 6, center), (center, size - 5), (6, center)], fill=(180, 155, 120, 190))
    elif edge:
        draw = ImageDraw.Draw(image)
        points = []
        for y in range(size):
            width = size * (0.16 + random.random() * 0.08)
            center = size * 0.5 + math.sin(y * 0.18 + seed) * size * 0.05
            points.append((center - width, y))
        for y in range(size - 1, -1, -1):
            width = size * (0.16 + random.random() * 0.08)
            center = size * 0.5 + math.sin(y * 0.18 + seed) * size * 0.05
            points.append((center + width, y))
        draw.polygon(points, fill=(235, 235, 235, 230))
    elif corner:
        draw = ImageDraw.Draw(image)
        radius = size * 0.72
        draw.ellipse((-radius, size - radius, radius, size + radius), fill=(235, 235, 235, 230))
    elif stem:
        pixels = image.load()
        for y in range(size):
            for x in range(size):
                fiber = 0.7 + 0.2 * math.sin(x * 0.8 + seed * 0.01)
                value = int(max(0.3, min(1.0, fiber + random.gauss(0, 0.08))) * 255)
                pixels[x, y] = (value, value, value, 255)
    elif silhouette:
        draw = ImageDraw.Draw(image)
        cx, cy = size / 2, size / 2
        if any(word in text for word in ("leaf", "frond", "blade")):
            lobes = random.randint(2, 4)
            points = []
            for index in range(50):
                angle = index / 50 * 2 * math.pi
                factor = 1.0 + 0.08 * math.sin(angle * lobes)
                rx = size * 0.45 * factor + random.gauss(0, size * 0.01)
                ry = size * 0.18 * factor + random.gauss(0, size * 0.01)
                points.append((cx + rx * math.cos(angle), cy + ry * math.sin(angle)))
            draw.polygon(points, fill=(255, 255, 255, 255))
        elif "tentacle" in text or "tendril" in text:
            points = []
            for index in range(60):
                t = index / 60.0
                x = cx + (t - 0.5) * size * 0.7
                y = cy + math.sin(t * math.pi * 3 + seed * 0.1) * size * 0.15
                points.append((x - size * 0.06 * (1.0 - t * 0.5), y))
            for index in range(60):
                t = 1.0 - index / 60.0
                x = cx + (t - 0.5) * size * 0.7
                y = cy + math.sin(t * math.pi * 3 + seed * 0.1) * size * 0.15
                points.append((x + size * 0.06 * (1.0 - t * 0.5), y))
            draw.polygon(points, fill=(255, 255, 255, 255))
        elif any(word in text for word in ("stalactite", "icicle", "pointed")):
            draw.polygon(
                [(cx, size * 0.1), (size * 0.25, size * 0.85), (size * 0.75, size * 0.85)],
                fill=(255, 255, 255, 255),
            )
        else:
            lobes = random.randint(5, 8) if "root" in text or "base block" in text else random.randint(3, 6)
            variation = 0.25 if "root" in text or "base block" in text else 0.15
            noise = size * (0.03 if "root" in text or "base block" in text else 0.02)
            points = []
            for index in range(50 if variation == 0.25 else 40):
                angle = index / (50 if variation == 0.25 else 40) * 2 * math.pi
                base_radius = 0.38 if variation == 0.25 else 0.4
                radius = size * base_radius * (1.0 + variation * math.sin(angle * lobes)) + random.gauss(0, noise)
                points.append((cx + radius * math.cos(angle), cy + radius * math.sin(angle)))
            draw.polygon(points, fill=(255, 255, 255, 255))
        image = image.filter(ImageFilter.GaussianBlur(radius=size * 0.02))
        image = image.point(lambda value: 255 if value > 60 else 0)
        alpha = image.split()[-1] if image.mode == "RGBA" else None
        image = image.convert("RGBA")
        if alpha:
            image.putalpha(alpha)
    elif caustics:
        pixels = image.load()
        for y in range(size):
            for x in range(size):
                value = 0.5 + 0.3 * math.sin(x * 0.05 + seed * 0.1) * math.cos(y * 0.07)
                value += 0.2 * math.sin((x + y) * 0.03 + seed * 0.2)
                pixels[x, y] = (200, 230, 255, int(max(0, min(1, value)) * 120))
    elif tileable:
        grid_size = 32
        grid = [[random.random() for _ in range(grid_size)] for _ in range(grid_size)]

        def sample(gx, gy):
            ix, iy = int(gx) % grid_size, int(gy) % grid_size
            fx, fy = gx - int(gx), gy - int(gy)
            fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
            return (
                grid[iy][ix] * (1 - fx) * (1 - fy)
                + grid[iy][(ix + 1) % grid_size] * fx * (1 - fy)
                + grid[(iy + 1) % grid_size][ix] * (1 - fx) * fy
                + grid[(iy + 1) % grid_size][(ix + 1) % grid_size] * fx * fy
            )

        color = (128, 128, 128)
        choices = [
            (("stone", "grey"), (80, 78, 75)), (("dirt", "brown"), (140, 115, 90)),
            (("sand", "tan"), (210, 185, 145)), (("ice", "frost"), (210, 240, 250)),
            (("basalt", "igneous"), (45, 40, 38)), (("slime", "gooey"), (120, 165, 70)),
            (("glowstone", "glowing"), (255, 200, 90)),
            (("magma", "molten", "lava"), (220, 60, 20)),
            (("coral", "pink"), (220, 140, 130)),
        ]
        if "polluted" in text or "murky" in text:
            color = (40, 55, 25)
        elif "brine" in text or "turquoise" in text:
            color = (30, 55, 62)
        elif "semi-transparent" in text or "water surface" in text:
            color = (25, 70, 110)
        elif "salt" in text and "crystal" in text:
            color = (230, 225, 210)
        else:
            for words, candidate in choices:
                if any(word in text for word in words):
                    color = candidate
                    break
        water = any(word in text for word in ("water", "polluted", "brine", "semi-transparent"))
        spread = 50 if any(word in text for word in ("magma", "molten")) else 40 if "glowstone" in text else 30
        pixels = image.load()
        for y in range(size):
            for x in range(size):
                value = (sample(x / size * 8, y / size * 8) - 0.5) * 0.6 + 0.5
                rgb = tuple(max(0, min(255, int(channel + (value - 0.5) * spread))) for channel in color)
                pixels[x, y] = (*rgb, 180 if water else 255)
    else:
        ImageDraw.Draw(image).ellipse(
            [size * 0.1, size * 0.1, size * 0.9, size * 0.9], fill=(255, 255, 255, 255)
        )
    return image

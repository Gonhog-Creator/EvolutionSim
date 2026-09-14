from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter


def shaded(mask, size=128, outline=3):
    mask = mask.convert("L")
    expanded = mask.filter(ImageFilter.MaxFilter(outline * 2 + 1))
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    pixels = image.load()
    mask_pixels = mask.load()
    edge_pixels = expanded.load()
    for y in range(size):
        for x in range(size):
            if edge_pixels[x, y] and not mask_pixels[x, y]:
                pixels[x, y] = (28, 35, 42, edge_pixels[x, y])
            elif mask_pixels[x, y]:
                light = int(120 + 115 * (1.0 - (x + y) / (size * 2)))
                pixels[x, y] = (light, light, light, mask_pixels[x, y])
    return image


def mask_with_polygon(points, size=128):
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).polygon(points, fill=255)
    return mask


def body(aspect, size=128):
    mask = Image.new("L", (size, size), 0)
    draw = ImageDraw.Draw(mask)
    width = size * 0.78
    height = width / aspect
    draw.ellipse(
        ((size - width) / 2, (size - height) / 2, (size + width) / 2, (size + height) / 2),
        fill=255,
    )
    return shaded(mask.filter(ImageFilter.GaussianBlur(1.2)), size)


def segment(style, size=128):
    if style == "armored":
        mask = mask_with_polygon([(18, 64), (32, 28), (88, 22), (111, 64), (88, 106), (32, 100)])
    elif style == "soft":
        mask = Image.new("L", (size, size), 0)
        ImageDraw.Draw(mask).rounded_rectangle((18, 34, 110, 94), radius=28, fill=255)
    else:
        mask = Image.new("L", (size, size), 0)
        ImageDraw.Draw(mask).ellipse((20, 28, 108, 100), fill=255)
    return shaded(mask, size)


def tail(style, size=128):
    if style == "forked":
        points = [(14, 64), (105, 15), (82, 56), (108, 108), (14, 72)]
    elif style == "whip":
        points = [(10, 59), (112, 48), (125, 64), (112, 68), (10, 71)]
    elif style == "fan":
        points = [(12, 60), (103, 15), (118, 64), (103, 113), (12, 70)]
    else:
        points = [(12, 54), (88, 26), (116, 64), (88, 102), (12, 74)]
    return shaded(mask_with_polygon(points), size)


def fin(style, size=128):
    if style == "pointed":
        points = [(12, 72), (112, 18), (74, 104)]
    elif style == "frill":
        points = [(8, 80), (32, 28), (50, 62), (72, 18), (84, 62), (116, 34), (92, 106)]
    else:
        points = [(12, 76), (48, 26), (104, 38), (112, 82), (68, 104)]
    return shaded(mask_with_polygon(points), size)


def eye(size=64):
    sclera = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(sclera)
    draw.ellipse((4, 8, 60, 56), fill=(224, 234, 230, 255), outline=(22, 28, 34, 255), width=4)
    iris = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(iris)
    draw.ellipse((13, 13, 51, 51), fill=(105, 190, 185, 255), outline=(18, 26, 30, 255), width=3)
    draw.ellipse((25, 20, 43, 44), fill=(5, 10, 14, 255))
    draw.ellipse((29, 22, 35, 28), fill=(240, 255, 250, 220))
    return sclera, iris


def mouth(style, size=64):
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    if style == "carnivore":
        draw.polygon([(5, 19), (58, 16), (47, 32), (58, 49), (5, 45), (18, 32)], fill=(36, 20, 24, 255))
        for x in range(15, 52, 12):
            draw.polygon([(x, 19), (x + 6, 30), (x + 11, 18)], fill=(235, 225, 190, 255))
            draw.polygon([(x, 45), (x + 6, 34), (x + 11, 46)], fill=(235, 225, 190, 255))
    elif style == "omnivore":
        draw.ellipse((5, 18, 58, 47), fill=(56, 28, 34, 255), outline=(20, 18, 24, 255), width=3)
    else:
        draw.arc((5, 14, 59, 50), 15, 165, fill=(24, 30, 34, 255), width=6)
    return image


def gland(size=64):
    image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.ellipse((7, 7, 57, 57), fill=(175, 235, 220, 190), outline=(28, 52, 58, 255), width=3)
    draw.ellipse((20, 15, 37, 31), fill=(235, 255, 245, 180))
    return image.filter(ImageFilter.GaussianBlur(0.6))


def generate(output):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    for name, aspect in {"round": 1.0, "streamlined": 1.55, "flat": 2.1, "long": 2.8}.items():
        body(aspect).save(output / f"body_{name}.png")
    for name in ("round", "armored", "soft"):
        segment(name).save(output / f"segment_{name}.png")
    for name in ("paddle", "forked", "whip", "fan"):
        tail(name).save(output / f"tail_{name}.png")
    for name in ("round", "pointed", "frill"):
        fin(name).save(output / f"fin_{name}.png")
    sclera, iris = eye()
    sclera.save(output / "eye_sclera.png")
    iris.save(output / "eye_iris.png")
    for name in ("grazer", "omnivore", "carnivore"):
        mouth(name).save(output / f"mouth_{name}.png")
    gland().save(output / "gland.png")
    gland().filter(ImageFilter.GaussianBlur(4)).save(output / "glow_spot.png")


if __name__ == "__main__":
    generate(Path(__file__).resolve().parents[3] / "assets" / "creatures" / "parts")

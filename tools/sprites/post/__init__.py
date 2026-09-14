from PIL import Image

from .seamless import make_seamless


def silhouette(image: Image.Image, target_size: int) -> Image.Image:
    grey = image.convert("L")
    bbox = grey.getbbox()
    if bbox:
        image = image.crop(bbox)
    width, height = image.size
    dimension = max(width, height)
    canvas = Image.new("RGBA", (dimension, dimension), (0, 0, 0, 0))
    canvas.paste(image, ((dimension - width) // 2, (dimension - height) // 2), image)
    return canvas.resize((target_size, target_size), Image.LANCZOS)


def tile(image: Image.Image, target_size: int) -> Image.Image:
    image = image.resize((target_size, target_size), Image.LANCZOS)
    width, height = image.size
    shifted = Image.new("RGBA", (width, height))
    shifted.paste(image, (-width // 4, -height // 4))
    shifted.paste(image, (width // 4, height // 4), image)
    return Image.blend(image, shifted, 0.3)


def effect(image: Image.Image, target_size: int) -> Image.Image:
    return image.resize((target_size, target_size), Image.LANCZOS)


def apply(name: str, image: Image.Image, size, operations=None, kind=None) -> Image.Image:
    if kind == "background":
        return image.resize(tuple(size), Image.LANCZOS)
    if kind in ("edge", "corner"):
        return image.resize((size, size), Image.LANCZOS)
    if operations:
        for operation in operations:
            if operation == "trim" or operation == "center":
                continue
            if operation == "seamless":
                image = make_seamless(image.resize((size, size), Image.LANCZOS))
        return image
    if "creatures/" in name:
        return silhouette(image, size)
    if "effects/" in name:
        return effect(image, size)
    return tile(image, size)

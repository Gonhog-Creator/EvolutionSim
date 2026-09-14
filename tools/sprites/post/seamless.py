from PIL import Image, ImageChops


def edge_discontinuity(image: Image.Image) -> float:
    image = image.convert("RGB")
    width, height = image.size
    pixels = image.load()
    difference = 0
    samples = 0
    for y in range(height):
        difference += sum(abs(a - b) for a, b in zip(pixels[0, y], pixels[width - 1, y]))
        samples += 3
    for x in range(width):
        difference += sum(abs(a - b) for a, b in zip(pixels[x, 0], pixels[x, height - 1]))
        samples += 3
    return difference / samples


def make_seamless(image: Image.Image, blend_fraction: float = 0.08) -> Image.Image:
    image = image.convert("RGBA")
    width, height = image.size
    shifted = ImageChops.offset(image, width // 2, height // 2)
    pixels = shifted.load()
    vertical_radius = max(2, int(width * blend_fraction))
    horizontal_radius = max(2, int(height * blend_fraction))
    center_x = width // 2
    center_y = height // 2

    for distance in range(vertical_radius):
        left = center_x - distance - 1
        right = center_x + distance
        weight = 1.0 - distance / vertical_radius
        for y in range(height):
            average = tuple((pixels[left, y][channel] + pixels[right, y][channel]) // 2 for channel in range(4))
            pixels[left, y] = tuple(
                round(pixels[left, y][channel] * (1.0 - weight) + average[channel] * weight)
                for channel in range(4)
            )
            pixels[right, y] = tuple(
                round(pixels[right, y][channel] * (1.0 - weight) + average[channel] * weight)
                for channel in range(4)
            )

    for distance in range(horizontal_radius):
        top = center_y - distance - 1
        bottom = center_y + distance
        weight = 1.0 - distance / horizontal_radius
        for x in range(width):
            average = tuple((pixels[x, top][channel] + pixels[x, bottom][channel]) // 2 for channel in range(4))
            pixels[x, top] = tuple(
                round(pixels[x, top][channel] * (1.0 - weight) + average[channel] * weight)
                for channel in range(4)
            )
            pixels[x, bottom] = tuple(
                round(pixels[x, bottom][channel] * (1.0 - weight) + average[channel] * weight)
                for channel in range(4)
            )

    for y in range(height):
        average = tuple((pixels[0, y][channel] + pixels[width - 1, y][channel]) // 2 for channel in range(4))
        pixels[0, y] = average
        pixels[width - 1, y] = average
    for x in range(width):
        average = tuple((pixels[x, 0][channel] + pixels[x, height - 1][channel]) // 2 for channel in range(4))
        pixels[x, 0] = average
        pixels[x, height - 1] = average
    return shifted

"""Procedural UI icon set for EvolutionSim.

Generates 24px and 16px greyscale icons for the egui UI:
- pause, play, speed_x1, speed_x3, speed_x10
- save, load, settings
- analytics, inspect, tile_painter, layers
- warning, species, food_types, brain levels 1-5

All icons are greyscale white on transparent, designed to be tinted
by the egui theme at runtime.
"""

from pathlib import Path

from PIL import Image, ImageDraw


def _new(size):
    return Image.new("RGBA", (size, size), (0, 0, 0, 0))


def _draw(size, icon_fn):
    img = _new(size)
    draw = ImageDraw.Draw(img)
    icon_fn(draw, size)
    return img


def _circle(draw, size, r_frac, fill=255, width=0, outline=None):
    cx = size // 2
    r = int(size * r_frac)
    if outline is not None:
        draw.ellipse(
            (cx - r, cx - r, cx + r, cx + r), fill=fill, outline=outline, width=width
        )
    else:
        draw.ellipse((cx - r, cx - r, cx + r, cx + r), fill=fill, width=width)


def _rect(draw, x0, y0, x1, y1, fill=255, width=0, outline=None):
    if outline is not None:
        draw.rectangle((x0, y0, x1, y1), fill=fill, outline=outline, width=width)
    else:
        draw.rectangle((x0, y0, x1, y1), fill=fill, width=width)


def _line(draw, points, fill=255, width=2):
    draw.line(points, fill=fill, width=width)


def _icon_pause(draw, size):
    s = size // 4
    cx = size // 2
    bar_w = max(2, size // 10)
    _rect(draw, cx - s, s, cx - s + bar_w, size - s)
    _rect(draw, cx + s - bar_w, s, cx + s, size - s)


def _icon_play(draw, size):
    s = size // 4
    cx = size // 2
    points = [(cx - s // 2, s), (cx - s // 2, size - s), (cx + s, size // 2)]
    draw.polygon(points, fill=255)


def _icon_speed(draw, size, bars):
    cx = size // 2
    bar_h = size // 3
    spacing = size // (bars + 2)
    for i in range(bars):
        x = spacing + i * spacing
        h = bar_h * (i + 1) / bars
        _rect(draw, x, cx - h // 2, x + max(2, spacing // 3), cx + h // 2)


def _icon_speed_x1(draw, size):
    _icon_speed(draw, size, 1)


def _icon_speed_x3(draw, size):
    _icon_speed(draw, size, 3)


def _icon_speed_x10(draw, size):
    _icon_speed(draw, size, 4)


def _icon_save(draw, size):
    s = size // 4
    _rect(draw, s, s, size - s, size - s, outline=255, width=max(2, size // 12))
    _rect(draw, s + s // 2, s, size - s - s // 2, size // 2)
    _rect(draw, size // 3, size // 2 + 2, 2 * size // 3, size - s - 2)


def _icon_load(draw, size):
    s = size // 4
    _rect(draw, s, s, size - s, size - s, outline=255, width=max(2, size // 12))
    # Down arrow inside
    cx = size // 2
    _line(draw, [(cx, s + 2), (cx, size // 2)], width=max(2, size // 10))
    _line(
        draw,
        [(cx - s // 2, size // 3), (cx, size // 2), (cx + s // 2, size // 3)],
        width=max(2, size // 10),
    )


def _icon_settings(draw, size):
    cx = size // 2
    r_outer = int(size * 0.35)
    r_inner = int(size * 0.15)
    # Gear body
    _circle(draw, size, 0.35, fill=0, width=0)
    _circle(draw, size, 0.35, outline=255, width=max(2, size // 10))
    _circle(draw, size, 0.15, fill=0, width=0)
    # Teeth
    import math
    for i in range(8):
        angle = i * math.tau / 8
        x0 = cx + math.cos(angle) * r_outer
        y0 = cx + math.sin(angle) * r_outer
        x1 = cx + math.cos(angle) * (r_outer + size // 6)
        y1 = cx + math.sin(angle) * (r_outer + size // 6)
        _line(draw, [(x0, y0), (x1, y1)], width=max(2, size // 8))


def _icon_analytics(draw, size):
    s = size // 4
    bar_w = max(2, size // 8)
    for i, h_frac in enumerate([0.4, 0.6, 0.35, 0.8]):
        x = s + i * bar_w * 2
        h = int((size - 2 * s) * h_frac)
        _rect(draw, x, size - s - h, x + bar_w, size - s)


def _icon_inspect(draw, size):
    cx = size // 2
    r = int(size * 0.3)
    _circle(draw, size, 0.3, outline=255, width=max(2, size // 10))
    _line(draw, [(cx + r, cx + r), (size - 2, size - 2)], width=max(2, size // 8))


def _icon_tile_painter(draw, size):
    s = size // 4
    _rect(draw, s, s, size - s, size - s, outline=255, width=max(1, size // 12))
    _line(draw, [(cx := size // 2, s), (cx, size - s)], width=1)
    _line(draw, [(s, cx), (size - s, cx)], width=1)
    # Brush
    _line(draw, [(size - s, size - s), (size - 2, size - 2)], width=max(2, size // 8))


def _icon_layers(draw, size):
    cx = size // 2
    s = size // 4
    for i, y_offset in enumerate([0, s // 2, s]):
        points = [
            (cx, s + y_offset),
            (size - s, cx + y_offset),
            (cx, size - s + y_offset),
            (s, cx + y_offset),
        ]
        draw.polygon(points, outline=255, width=max(1, size // 12))


def _icon_warning(draw, size):
    s = size // 4
    points = [(cx := size // 2, s), (size - s, size - s), (s, size - s)]
    draw.polygon(points, outline=255, width=max(2, size // 10))
    _line(draw, [(cx, size // 2 - 1), (cx, size - s - 4)], width=max(2, size // 10))
    _circle(draw, size, 0.04, fill=255)


def _icon_species(draw, size):
    cx = size // 2
    # DNA double helix
    import math
    for i in range(0, size - 4, 2):
        t = i / (size - 4)
        offset = math.sin(t * math.pi * 2) * (size // 6)
        _line(draw, [(cx - offset, i + 2), (cx + offset, i + 2)], width=1)


def _icon_food(draw, size):
    cx = size // 2
    r = int(size * 0.3)
    _circle(draw, size, 0.3, fill=255)
    _circle(draw, size, 0.12, fill=0)


def _icon_brain(draw, size, level):
    cx = size // 2
    r = int(size * 0.3)
    _circle(draw, size, 0.3, outline=255, width=max(2, size // 10))
    # Level dots
    import math
    for i in range(level):
        angle = math.pi / 2 + i * math.tau / max(level, 1)
        x = cx + math.cos(angle) * r * 0.5
        y = cx - math.sin(angle) * r * 0.5
        _circle(draw, size, 0.06, fill=255)


ICONS = {
    "pause": _icon_pause,
    "play": _icon_play,
    "speed_x1": _icon_speed_x1,
    "speed_x3": _icon_speed_x3,
    "speed_x10": _icon_speed_x10,
    "save": _icon_save,
    "load": _icon_load,
    "settings": _icon_settings,
    "analytics": _icon_analytics,
    "inspect": _icon_inspect,
    "tile_painter": _icon_tile_painter,
    "layers": _icon_layers,
    "warning": _icon_warning,
    "species": _icon_species,
    "food": _icon_food,
    "brain_1": lambda d, s: _icon_brain(d, s, 1),
    "brain_2": lambda d, s: _icon_brain(d, s, 2),
    "brain_3": lambda d, s: _icon_brain(d, s, 3),
    "brain_4": lambda d, s: _icon_brain(d, s, 4),
    "brain_5": lambda d, s: _icon_brain(d, s, 5),
}


def generate(output, sizes=(24, 16)):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    for name, icon_fn in ICONS.items():
        for size in sizes:
            img = _draw(size, icon_fn)
            img.save(output / f"{name}_{size}.png")


if __name__ == "__main__":
    generate(Path(__file__).resolve().parents[3] / "assets" / "ui" / "icons")

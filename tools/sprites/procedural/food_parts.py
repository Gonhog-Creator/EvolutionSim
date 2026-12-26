"""Procedural food and microbe sprites for EvolutionSim.

Every sprite is a small height field lit from the upper left, rendered at four
times the output size and reduced. Results are close to greyscale because the
runtime multiplies them with a tint. Decay frames add a slight colour shift.
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 128
SCALE = 4
LIGHT = np.array([-0.48, -0.62, 0.62])
LIGHT = LIGHT / np.linalg.norm(LIGHT)


def _grid():
    n = SIZE * SCALE
    axis = (np.arange(n) + 0.5) / n * 2 - 1
    return np.meshgrid(axis, axis)


def _step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def _noise(x, y, scale, seed):
    """Smooth value noise in [0, 1] from a fixed random lattice."""
    lattice = np.random.RandomState(seed).random_sample((64, 64))
    u, v = x * scale + 20, y * scale + 20
    i, j = np.floor(u).astype(int), np.floor(v).astype(int)
    f, g = u - i, v - j
    f, g = f * f * (3 - 2 * f), g * g * (3 - 2 * g)
    at = lambda a, b: lattice[b % 64, a % 64]
    top = at(i, j) * (1 - f) + at(i + 1, j) * f
    low = at(i, j + 1) * (1 - f) + at(i + 1, j + 1) * f
    return top * (1 - g) + low * g


def _fbm(x, y, scale, seed):
    return sum(_noise(x, y, scale * 2**k, seed + k) * 0.5 ** (k + 1) for k in range(3)) / 0.875


def _light(height, gloss=0.5, tight=24, relief=1.0):
    """Diffuse and specular light on a height field in sprite units."""
    step = 2 / height.shape[0]
    gy, gx = np.gradient(height * relief, step)
    normal = np.stack([-gx, -gy, np.ones_like(gx)])
    normal /= np.linalg.norm(normal, axis=0)
    diffuse = np.clip(np.tensordot(LIGHT, normal, 1), 0, 1)
    half = LIGHT + np.array([0, 0, 1.0])
    half /= np.linalg.norm(half)
    shine = np.clip(np.tensordot(half, normal, 1), 0, 1) ** tight * gloss
    return 0.30 + 0.72 * diffuse, shine


def _sprite(rgb, alpha):
    """Reduce with premultiplied alpha so edges do not darken or fringe."""
    if rgb.ndim == 2:
        rgb = np.stack([rgb] * 3)
    data = np.concatenate([np.clip(rgb, 0, 1) * alpha, alpha[None]])
    data = data.reshape(4, SIZE, SCALE, SIZE, SCALE).mean((2, 4))
    safe = np.maximum(data[3], 1e-6)
    data[:3] = np.where(data[3] > 0, data[:3] / safe, 0)
    return Image.fromarray(np.round(data * 255).astype(np.uint8).transpose(1, 2, 0), "RGBA")


def _outline(value, distance, width=0.055):
    """Darken towards the silhouette. Distance is positive inside."""
    return value * (0.34 + 0.66 * _step(0, width, distance))


def plant_food():
    """Ripe bud: glossy, faintly ribbed, with a calyx scar."""
    x, y = _grid()
    r, a = np.hypot(x, y), np.arctan2(y, x)
    edge = 0.84 + 0.010 * np.cos(a * 5 + 0.6)
    dome = np.sqrt(np.clip(1 - (r / edge) ** 2, 0, 1))
    ribs = 0.018 * np.cos(a * 5 + 0.6) * _step(0.12, 0.6, r)
    scar = np.hypot(x - 0.10, y - 0.16)
    height = dome * 0.72 + ribs * dome - 0.10 * np.exp(-((scar / 0.10) ** 2))
    light, shine = _light(height, 0.75, 60)
    glow = 0.20 * _step(0.30, 0.95, x * 0.5 + y * 0.7 + 0.2) * _step(0.45, 0.8, r)
    speck = _step(0.70, 0.80, _noise(x, y, 11, 5)) * 0.10
    value = _outline(light * (0.86 - speck) + glow, edge - r) + shine
    return _sprite(value, _step(0, 0.012, edge - r))


def _meat(decay):
    x, y = _grid()
    r, a = np.hypot(x, y * 1.12), np.arctan2(y, x)
    ragged = _fbm(np.cos(a) * 1.3, np.sin(a) * 1.3, 1.6, 11) - 0.5
    fray = (_fbm(x, y, 5.5, 17) - 0.5) * (0.03 + 0.16 * decay)
    edge = 0.80 - 0.10 * decay + ragged * 0.30 * _step(0.05, 0.75, r)
    inside = edge - r + fray
    # Bites and rot open holes once decay sets in.
    holes = _fbm(x, y, 3.2, 23) + 0.36 * decay
    inside = np.minimum(inside, (1.12 - holes) * 1.1)
    bulk = np.sqrt(1 - (1 - np.clip(inside / 0.85, 0, 1)) ** 2)
    # Muscle fibres sweep around a fat seam.
    flow = y * 1.0 + 0.55 * x * x + 0.30 * _fbm(x, y, 1.6, 31)
    fibre = np.sin(flow * 34 + 3 * _noise(x, y, 5, 37))
    seam = np.exp(-(((flow - 0.18 + 0.12 * np.sin(x * 5)) / 0.055) ** 2))
    fat = np.clip(seam + _step(0.71, 0.80, _fbm(x * 0.55, flow * 1.5, 4.5, 41)), 0, 1)
    height = bulk * 0.50 + fibre * 0.0032 + fat * 0.012 + (_noise(x, y, 3.5, 43) - 0.5) * 0.10
    light, shine = _light(height, 0.60 * (1 - decay), 26)
    value = light * (0.80 + 0.10 * fibre * (1 - fat))
    red = np.stack([value, value * 0.92, value * 0.92])
    pale = np.stack([light * 1.12, light * 1.22, light * 1.12])
    color = red * (1 - fat * 0.75) + pale * fat * 0.75
    rot = np.clip(_step(0.62, 0.42, _fbm(x, y, 3.8, 47) + 0.42 * (1 - decay)) * decay * 1.5, 0, 1)
    color = color * (1 - 0.35 * decay)
    color = color * (1 - rot) + np.stack([light * 0.24, light * 0.44, light * 0.30]) * rot
    return _sprite(_outline(color, inside, 0.07) + shine, _step(0, 0.015, inside))


def meat_food():
    """Fresh flesh with fibres and a seam of fat."""
    return _meat(0.0)


def meat_decay_1():
    return _meat(0.33)


def meat_decay_2():
    return _meat(0.66)


def meat_decay_3():
    return _meat(1.0)


def spore():
    """Translucent capsule in a halo of fine bristles."""
    x, y = _grid()
    r, a = np.hypot(x, y), np.arctan2(y, x)
    ray = _step(0.72, 1.0, np.cos(a * 14)) * _step(0.86, 0.36, r) * (r > 0.34)
    halo = 0.42 * np.exp(-((np.clip(r - 0.36, 0, 2) / 0.22) ** 2))
    edge = 0.42
    dome = np.sqrt(np.clip(1 - (r / edge) ** 2, 0, 1))
    light, shine = _light(dome * 0.40, 0.8, 40)
    core = np.exp(-((np.hypot(x - 0.05, y - 0.06) / 0.16) ** 2))
    rim = np.exp(-(((r - edge + 0.035) / 0.035) ** 2))
    body = _step(0, 0.015, edge - r)
    value = body * (light * 0.62 + 0.35 * core + 0.30 * rim + shine) + (1 - body) * 0.92
    alpha = np.maximum(body * (0.80 + 0.20 * np.maximum(core, rim)), np.maximum(halo, ray * 0.55))
    return _sprite(value, alpha * _step(1.0, 0.92, r))


def _cell(distance, organelles, wall):
    """Translucent cell. Organelles are (height, brightness) pairs."""
    bulk = np.sqrt(np.clip(distance / 0.50, 0, 1))
    height, value = bulk * 0.42, np.full(distance.shape, 0.60)
    cover = np.zeros(distance.shape)
    for bump, shade in organelles:
        mask = _step(0, 0.35, bump)
        height = height + bump * 0.10
        value = value * (1 - mask) + shade * mask
        cover = np.maximum(cover, mask)
    light, shine = _light(height, 0.55, 46)
    membrane = np.exp(-(((distance - wall) / (wall * 0.55)) ** 2))
    out = light * value + membrane * 0.42 + shine
    inside = _step(0, 0.012, distance)
    alpha = inside * np.clip(0.70 + 0.30 * np.maximum(cover, membrane), 0, 1)
    return _outline(out, distance, 0.035), alpha


def _bump(x, y, cx, cy, rx, ry, turn=0.0):
    c, s = np.cos(turn), np.sin(turn)
    u, v = (x - cx) * c + (y - cy) * s, -(x - cx) * s + (y - cy) * c
    return np.sqrt(np.clip(1 - (u / rx) ** 2 - (v / ry) ** 2, 0, 1)), u


def microbe_phototroph():
    """Round alga: stacked chloroplasts around a pale nucleus."""
    x, y = _grid()
    r, a = np.hypot(x, y), np.arctan2(y, x)
    edge = 0.86 + 0.012 * np.cos(a * 9)
    parts = []
    for k in range(7):
        turn = k * 2 * np.pi / 7 + 0.35
        bump, u = _bump(x, y, 0.55 * np.cos(turn), 0.55 * np.sin(turn), 0.21, 0.135, turn + 1.57)
        parts.append((bump, 0.96 + 0.16 * np.sin(u * 58)))
    nucleus, _ = _bump(x, y, 0.03, 0.02, 0.21, 0.21)
    nucleolus, _ = _bump(x, y, 0.07, 0.05, 0.075, 0.075)
    parts += [(nucleus, 0.46), (nucleolus, 0.92)]
    return _sprite(*_cell(edge - r, parts, 0.055))


def microbe_chemotroph():
    """Rod-shaped cell with storage granules, coiled DNA and fine pili."""
    x, y = _grid()
    c, s = np.cos(-0.6), np.sin(-0.6)
    u, v = x * c - y * s, x * s + y * c
    distance = 0.43 - np.hypot(np.maximum(np.abs(u) - 0.40, 0), v)
    parts = []
    for cu, cv, size in [
        (-0.56, -0.10, 0.12), (-0.40, 0.19, 0.09), (0.55, 0.12, 0.13),
        (0.38, -0.20, 0.09), (-0.66, 0.15, 0.06), (0.66, -0.12, 0.06),
    ]:
        parts.append((_bump(u, v, cu, cv, size, size)[0], 1.08))
    coil = np.abs(v - 0.13 * np.sin(u * 15)) + np.abs(v + 0.13 * np.sin(u * 15 + 0.7))
    parts.insert(0, (_step(0.20, 0.08, coil) * _step(0.36, 0.26, np.abs(u)), 0.92))
    value, alpha = _cell(distance, parts, 0.055)
    along = np.arctan2(v, np.sign(u) * np.maximum(np.abs(u) - 0.40, 0)) * 0.43
    along = along + np.where(np.abs(u) < 0.40, u, 0)
    pili = _step(0.80, 1.0, np.cos(along * 46 + 3 * distance)) * _step(-0.13, -0.02, distance)
    pili = pili * (distance <= 0)
    return _sprite(np.where(distance > 0, value, 0.75), np.maximum(alpha, pili * 0.6))


SPRITES = [
    plant_food,
    meat_food,
    meat_decay_1,
    meat_decay_2,
    meat_decay_3,
    spore,
    microbe_phototroph,
    microbe_chemotroph,
]


def generate(output):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    for sprite in SPRITES:
        sprite().save(output / f"{sprite.__name__}.png")


if __name__ == "__main__":
    generate(Path(__file__).resolve().parents[3] / "assets" / "foods")

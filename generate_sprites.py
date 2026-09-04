#!/usr/bin/env python3
"""AI-driven sprite generation pipeline for EvolutionSim.

Supports multiple backends:
  --backend openai    : OpenAI DALL-E 3 API (requires OPENAI_API_KEY)
  --backend stability : Stability AI API (requires STABILITY_API_KEY)
  --backend sd        : Local Stable Diffusion via Automatic1111 API (no key needed)
  --backend procedural: Fallback procedural generation with PIL (no API needed)

Usage:
  python generate_sprites.py --all                          # generate everything in prompts.yaml
  python generate_sprites.py --only creatures/microbe_base  # generate specific sprite
  python generate_sprites.py --list                         # list all defined sprites
  python generate_sprites.py --backend procedural --all     # procedural fallback

The script reads sprite_prompts.yaml, generates images via the selected backend,
post-processes them (normalize, trim, resize), and writes PNGs to assets/.
"""

import argparse
import base64
import io
import os
import sys
from pathlib import Path

try:
    import yaml
except ImportError:
    print("PyYAML required: pip install pyyaml")
    sys.exit(1)

try:
    from PIL import Image, ImageOps, ImageFilter
except ImportError:
    print("Pillow required: pip install Pillow")
    sys.exit(1)

ROOT = Path(__file__).parent
ASSETS = ROOT / "assets"
PROMPTS_FILE = ROOT / "sprite_prompts.yaml"


# ─── Backend: OpenAI DALL-E ───────────────────────────────────────────

def generate_openai(prompt: str, size: int, seed: int) -> Image.Image:
    import openai
    client = openai.OpenAI()
    result = client.images.generate(
        model="dall-e-3",
        prompt=prompt,
        size="1024x1024",
        quality="standard",
        n=1,
        response_format="b64_json",
    )
    img_data = base64.b64decode(result.data[0].b64_json)
    return Image.open(io.BytesIO(img_data)).convert("RGBA")


# ─── Backend: Stability AI ────────────────────────────────────────────

def generate_stability(prompt: str, size: int, seed: int) -> Image.Image:
    import requests
    api_key = os.environ.get("STABILITY_API_KEY", "")
    if not api_key:
        raise RuntimeError("STABILITY_API_KEY not set")
    response = requests.post(
        "https://api.stability.ai/v1/generation/stable-diffusion-xl-v1-0/text-to-image",
        headers={"Authorization": f"Bearer {api_key}", "Accept": "application/json"},
        json={
            "text_prompts": [{"text": prompt, "weight": 1.0}],
            "cfg_scale": 7,
            "width": size,
            "height": size,
            "samples": 1,
            "seed": seed,
            "steps": 30,
        },
    )
    if response.status_code != 200:
        raise RuntimeError(f"Stability API error: {response.status_code} {response.text}")
    data = response.json()
    img_data = base64.b64decode(data["artifacts"][0]["base64"])
    return Image.open(io.BytesIO(img_data)).convert("RGBA")


# ─── Backend: Local Stable Diffusion (Automatic1111) ──────────────────

def generate_sd(prompt: str, size: int, seed: int) -> Image.Image:
    import requests
    response = requests.post(
        "http://127.0.0.1:7860/sdapi/v1/txt2img",
        json={
            "prompt": prompt,
            "seed": seed,
            "width": size,
            "height": size,
            "steps": 25,
            "cfg_scale": 7,
            "sampler_name": "DPM++ 2M Karras",
        },
    )
    if response.status_code != 200:
        raise RuntimeError(f"SD API error: {response.status_code}")
    data = response.json()
    img_data = base64.b64decode(data["images"][0])
    return Image.open(io.BytesIO(img_data)).convert("RGBA")


# ─── Backend: Procedural fallback ─────────────────────────────────────

def generate_procedural(prompt: str, size: int, seed: int) -> Image.Image:
    """Generate a simple procedural sprite as fallback when no AI API is available."""
    import random
    import math
    random.seed(seed)

    prompt_lower = prompt.lower()
    is_silhouette = "silhouette" in prompt_lower or "transparent" in prompt_lower
    is_tileable = "seamless" in prompt_lower or "tileable" in prompt_lower
    is_caustics = "caustic" in prompt_lower
    is_stem_texture = "stem" in prompt_lower and "texture" in prompt_lower

    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    if is_stem_texture:
        # Tileable vertical fiber texture for plant stems (greyscale, tintable)
        pixels = img.load()
        for y in range(size):
            for x in range(size):
                # Vertical fibers with horizontal noise
                fiber = 0.7 + 0.2 * math.sin(x * 0.8 + seed * 0.01)
                noise_val = random.gauss(0, 0.08)
                v = max(0.3, min(1.0, fiber + noise_val))
                val = int(v * 255)
                pixels[x, y] = (val, val, val, 255)
    elif is_silhouette:
        # White blobby silhouette on transparent background
        from PIL import ImageDraw
        draw = ImageDraw.Draw(img)
        cx, cy = size / 2, size / 2

        # Shape variety based on prompt keywords
        if "leaf" in prompt_lower or "frond" in prompt_lower or "blade" in prompt_lower:
            # Elongated leaf shape
            num_lobes = random.randint(2, 4)
            points = []
            for i in range(50):
                angle = (i / 50) * 2 * math.pi
                # Stretch horizontally for leaf shape
                rx = size * 0.45
                ry = size * 0.18
                lobe_factor = 1.0 + 0.08 * math.sin(angle * num_lobes)
                r_x = rx * lobe_factor + random.gauss(0, size * 0.01)
                r_y = ry * lobe_factor + random.gauss(0, size * 0.01)
                points.append((cx + r_x * math.cos(angle), cy + r_y * math.sin(angle)))
            draw.polygon(points, fill=(255, 255, 255, 255))
        elif "tentacle" in prompt_lower or "tendril" in prompt_lower:
            # Thin wavy tentacle
            points = []
            for i in range(60):
                t = i / 60.0
                x = cx + (t - 0.5) * size * 0.7
                y = cy + math.sin(t * math.pi * 3 + seed * 0.1) * size * 0.15
                w = size * 0.06 * (1.0 - t * 0.5)  # taper
                points.append((x - w, y))
            for i in range(60):
                t = 1.0 - i / 60.0
                x = cx + (t - 0.5) * size * 0.7
                y = cy + math.sin(t * math.pi * 3 + seed * 0.1) * size * 0.15
                w = size * 0.06 * (1.0 - t * 0.5)
                points.append((x + w, y))
            draw.polygon(points, fill=(255, 255, 255, 255))
        elif "stalactite" in prompt_lower or "icicle" in prompt_lower or "pointed" in prompt_lower:
            # Pointed icicle shape (triangle with rounded base)
            draw.polygon([
                (cx, size * 0.1),  # tip at top
                (size * 0.25, size * 0.85),
                (size * 0.75, size * 0.85),
            ], fill=(255, 255, 255, 255))
        elif "root" in prompt_lower or "base block" in prompt_lower:
            # Irregular blobby root mass
            num_lobes = random.randint(5, 8)
            points = []
            for i in range(50):
                angle = (i / 50) * 2 * math.pi
                lobe_factor = 1.0 + 0.25 * math.sin(angle * num_lobes)
                r = (size * 0.38) * lobe_factor + random.gauss(0, size * 0.03)
                points.append((cx + r * math.cos(angle), cy + r * math.sin(angle)))
            draw.polygon(points, fill=(255, 255, 255, 255))
        else:
            # Default blobby organic shape
            num_lobes = random.randint(3, 6)
            points = []
            for i in range(40):
                angle = (i / 40) * 2 * math.pi
                lobe_factor = 1.0 + 0.15 * math.sin(angle * num_lobes)
                r = (size * 0.4) * lobe_factor + random.gauss(0, size * 0.02)
                points.append((cx + r * math.cos(angle), cy + r * math.sin(angle)))
            draw.polygon(points, fill=(255, 255, 255, 255))

        # Slight blur for organic look
        img = img.filter(ImageFilter.GaussianBlur(radius=size * 0.02))
        # Re-threshold to keep crisp edges
        img = img.point(lambda p: 255 if p > 60 else 0)
        # Convert back to RGBA
        alpha = img.split()[-1] if img.mode == "RGBA" else None
        img = img.convert("RGBA")
        if alpha:
            img.putalpha(alpha)
    elif is_caustics:
        # Caustics pattern: wavy light lines
        pixels = img.load()
        for y in range(size):
            for x in range(size):
                v = 0.5 + 0.3 * math.sin(x * 0.05 + seed * 0.1) * math.cos(y * 0.07)
                v += 0.2 * math.sin((x + y) * 0.03 + seed * 0.2)
                v = max(0, min(1, v))
                alpha = int(v * 120)
                pixels[x, y] = (200, 230, 255, alpha)
    elif is_tileable:
        # Noise texture
        grid_size = 32
        grid = [[random.random() for _ in range(grid_size)] for _ in range(grid_size)]

        def sample_bilinear(gx, gy):
            ix = int(gx) % grid_size
            iy = int(gy) % grid_size
            ix1 = (ix + 1) % grid_size
            iy1 = (iy + 1) % grid_size
            fx = gx - int(gx)
            fy = gy - int(gy)
            fx = fx * fx * (3 - 2 * fx)
            fy = fy * fy * (3 - 2 * fy)
            return (grid[iy][ix] * (1-fx) * (1-fy) + grid[iy][ix1] * fx * (1-fy) +
                    grid[iy1][ix] * (1-fx) * fy + grid[iy1][ix1] * fx * fy)

        # Extract base color from prompt keywords
        base_r, base_g, base_b = 128, 128, 128
        if "stone" in prompt_lower or "grey" in prompt_lower:
            base_r, base_g, base_b = 80, 78, 75
        elif "dirt" in prompt_lower or "brown" in prompt_lower:
            base_r, base_g, base_b = 140, 115, 90
        elif "sand" in prompt_lower or "tan" in prompt_lower:
            base_r, base_g, base_b = 210, 185, 145
        elif "ice" in prompt_lower or "frost" in prompt_lower:
            base_r, base_g, base_b = 210, 240, 250
        elif "basalt" in prompt_lower or "igneous" in prompt_lower:
            base_r, base_g, base_b = 45, 40, 38
        elif "slime" in prompt_lower or "gooey" in prompt_lower:
            base_r, base_g, base_b = 120, 165, 70
        elif "salt" in prompt_lower and "crystal" in prompt_lower:
            base_r, base_g, base_b = 230, 225, 210
        elif "glowstone" in prompt_lower or "glowing" in prompt_lower:
            base_r, base_g, base_b = 255, 200, 90
        elif "magma" in prompt_lower or "molten" in prompt_lower or "lava" in prompt_lower:
            base_r, base_g, base_b = 220, 60, 20
        elif "polluted" in prompt_lower or "murky" in prompt_lower:
            base_r, base_g, base_b = 40, 55, 25
        elif "brine" in prompt_lower or "turquoise" in prompt_lower:
            base_r, base_g, base_b = 30, 55, 62
        elif "water" in prompt_lower or "blue" in prompt_lower:
            base_r, base_g, base_b = 25, 70, 110
        elif "coral" in prompt_lower or "pink" in prompt_lower:
            base_r, base_g, base_b = 220, 140, 130

        is_water_type = any(k in prompt_lower for k in ["water", "polluted", "brine", "semi-transparent"])
        pixels = img.load()
        for y in range(size):
            for x in range(size):
                nx = x / size * 8
                ny = y / size * 8
                n = sample_bilinear(nx, ny)
                n = (n - 0.5) * 0.6 + 0.5
                noise = 30
                if "magma" in prompt_lower or "molten" in prompt_lower:
                    noise = 50
                elif "glowstone" in prompt_lower:
                    noise = 40
                r = max(0, min(255, int(base_r + (n - 0.5) * noise)))
                g = max(0, min(255, int(base_g + (n - 0.5) * noise)))
                b = max(0, min(255, int(base_b + (n - 0.5) * noise)))
                a = 180 if is_water_type else 255
                pixels[x, y] = (r, g, b, a)
    else:
        # Generic: white circle
        from PIL import ImageDraw
        draw = ImageDraw.Draw(img)
        draw.ellipse([size*0.1, size*0.1, size*0.9, size*0.9], fill=(255, 255, 255, 255))

    return img


BACKENDS = {
    "openai": generate_openai,
    "stability": generate_stability,
    "sd": generate_sd,
    "procedural": generate_procedural,
}


# ─── Post-processing ──────────────────────────────────────────────────

def postprocess_silhouette(img: Image.Image, target_size: int) -> Image.Image:
    """Normalize a silhouette sprite: trim whitespace, center, resize."""
    # Convert to greyscale for normalization
    grey = img.convert("L")
    # Auto-trim transparent borders
    bbox = grey.getbbox()
    if bbox:
        img = img.crop(bbox)
    # Make square with padding
    w, h = img.size
    max_dim = max(w, h)
    canvas = Image.new("RGBA", (max_dim, max_dim), (0, 0, 0, 0))
    canvas.paste(img, ((max_dim - w) // 2, (max_dim - h) // 2), img)
    # Resize to target
    canvas = canvas.resize((target_size, target_size), Image.LANCZOS)
    return canvas


def postprocess_tile(img: Image.Image, target_size: int) -> Image.Image:
    """Normalize a tileable texture: resize, ensure seamless edges."""
    img = img.resize((target_size, target_size), Image.LANCZOS)
    # Make edges seamless by wrapping and blending
    w, h = img.size
    overlay = img.copy()
    # Shift by half and blend to reduce seam artifacts
    shifted = Image.new("RGBA", (w, h))
    shifted.paste(overlay, (-w // 4, -h // 4))
    shifted.paste(overlay, (w // 4, h // 4), overlay)
    result = Image.blend(img, shifted, 0.3)
    return result


def postprocess_effect(img: Image.Image, target_size: int) -> Image.Image:
    """Normalize an effect overlay texture."""
    return img.resize((target_size, target_size), Image.LANCZOS)


# ─── Main pipeline ────────────────────────────────────────────────────

def load_prompts() -> dict:
    with open(PROMPTS_FILE) as f:
        return yaml.safe_load(f)


def generate_one(name: str, spec: dict, backend: str, skip_existing: bool) -> Path | None:
    out_rel = spec.get("output", f"{name}.png")
    out_path = ASSETS / out_rel
    if skip_existing and out_path.exists():
        print(f"  SKIP {name} (exists)")
        return out_path

    out_path.parent.mkdir(parents=True, exist_ok=True)

    prompt = spec["prompt"]
    size = spec.get("size", 128)
    seed = spec.get("seed", 0)

    gen_fn = BACKENDS[backend]
    print(f"  GEN  {name} ({backend}, {size}x{size}, seed={seed})")
    try:
        img = gen_fn(prompt, size, seed)
    except Exception as e:
        print(f"  ERR  {name}: {e}")
        return None

    # Post-process based on type
    if "creatures/" in name:
        img = postprocess_silhouette(img, size)
    elif "effects/" in name:
        img = postprocess_effect(img, size)
    else:
        img = postprocess_tile(img, size)

    img.save(out_path, "PNG")
    print(f"  OK   {out_path.relative_to(ROOT)}")
    return out_path


def main():
    parser = argparse.ArgumentParser(description="Generate sprites for EvolutionSim")
    parser.add_argument("--all", action="store_true", help="Generate all sprites")
    parser.add_argument("--only", nargs="+", help="Generate specific sprites by name")
    parser.add_argument("--list", action="store_true", help="List all defined sprites")
    parser.add_argument("--backend", default="procedural",
                        choices=["openai", "stability", "sd", "procedural"],
                        help="Image generation backend")
    parser.add_argument("--skip-existing", action="store_true",
                        help="Skip sprites that already exist")
    args = parser.parse_args()

    prompts = load_prompts()

    if args.list:
        for name, spec in prompts.items():
            size = spec.get("size", 128)
            seed = spec.get("seed", 0)
            print(f"  {name:40s}  {size}x{size}  seed={seed}")
        return

    if not args.all and not args.only:
        parser.print_help()
        return

    print(f"Backend: {args.backend}")
    print(f"Output:  {ASSETS}/")
    print()

    targets = list(args.only) if args.only else list(prompts.keys())

    generated = 0
    failed = 0
    for name in targets:
        if name not in prompts:
            print(f"  WARN unknown sprite '{name}', skipping")
            continue
        result = generate_one(name, prompts[name], args.backend, args.skip_existing)
        if result:
            generated += 1
        else:
            failed += 1

    print()
    print(f"Done: {generated} generated, {failed} failed")


if __name__ == "__main__":
    main()

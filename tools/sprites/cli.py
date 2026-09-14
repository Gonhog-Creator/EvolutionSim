import argparse
import shutil
from pathlib import Path

import yaml
from PIL import Image

from .backends import BACKENDS
from .post import apply

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"
SPECS = ROOT / "sprite_prompts.yaml"
PALETTE = ASSETS / "style" / "palette.yaml"
STYLE = ASSETS / "style" / "style.yaml"
TILE_CATALOG = ASSETS / "style" / "tile_assets.yaml"
ENVIRONMENT_CATALOG = ASSETS / "style" / "environment_assets.yaml"
TILE_PROMPT_PREFIX = "side-view cross-section, painterly, no text, flat lighting, no vignette"


def load_specs():
    with SPECS.open(encoding="utf-8") as file:
        specs = yaml.safe_load(file)
    with TILE_CATALOG.open(encoding="utf-8") as file:
        catalog = yaml.safe_load(file)
    with ENVIRONMENT_CATALOG.open(encoding="utf-8") as file:
        specs.update(yaml.safe_load(file))
    for material, tile in catalog.items():
        for variant in range(3):
            specs.setdefault(
                f"tiles/{material}_v{variant}",
                {
                    "kind": "tile",
                    "prompt": f"seamless tileable texture, {tile['prompt']}",
                    "post": ["seamless", "palette_lock"],
                    "size": 512,
                    "seed": tile["seed"] + variant,
                },
            )
        specs[f"tiles/{material}_edge"] = {
            "kind": "edge",
            "prompt": f"white greyscale edge strip matching {tile['prompt']}",
            "post": [],
            "size": 64,
            "seed": tile["seed"] + 100,
        }
        specs[f"tiles/{material}_corner"] = {
            "kind": "corner",
            "prompt": f"white greyscale corner piece matching {tile['prompt']}",
            "post": [],
            "size": 64,
            "seed": tile["seed"] + 200,
        }
    return specs


def normalized_spec(name, spec):
    result = dict(spec)
    if "kind" not in result:
        if name.startswith("creatures/") or name.startswith("plants/"):
            result["kind"] = "silhouette"
        elif name.startswith("effects/"):
            result["kind"] = "effect"
        else:
            result["kind"] = "tile"
    result.setdefault("post", ["seamless"] if result["kind"] == "tile" else [])
    if result["kind"] == "tile" and TILE_PROMPT_PREFIX not in result["prompt"]:
        result["prompt"] = f"{TILE_PROMPT_PREFIX}, {result['prompt']}"
    result.setdefault("seed", 0)
    result.setdefault("size", 128)
    result.setdefault("generation_size", 1024 if result["kind"] == "tile" else result["size"])
    result.setdefault("output", f"{name}.png")
    return result


def generate_one(name, spec, backend="procedural", skip_existing=False, output_root=ASSETS):
    spec = normalized_spec(name, spec)
    output = output_root / spec["output"]
    if skip_existing and output.exists():
        print(f"  SKIP {name} (exists)")
        return output
    output.parent.mkdir(parents=True, exist_ok=True)
    print(
        f"  GEN  {name} ({backend}, {spec['generation_size']}px -> {spec['size']}px, "
        f"seed={spec['seed']})"
    )
    try:
        image = BACKENDS[backend](spec["prompt"], spec["generation_size"], spec["seed"])
        image = apply(name, image, spec["size"], spec["post"] or None, spec["kind"])
        image.save(output, "PNG")
    except Exception as error:
        print(f"  ERR  {name}: {error}")
        return None
    print(f"  OK   {output.relative_to(ROOT) if output.is_relative_to(ROOT) else output}")
    return output


def colors(value):
    if isinstance(value, dict):
        for child in value.values():
            yield from colors(child)
    elif isinstance(value, str) and len(value) == 7 and value.startswith("#"):
        yield tuple(int(value[index:index + 2], 16) for index in (1, 3, 5))


def validate(specs):
    with PALETTE.open(encoding="utf-8") as file:
        palette = list(colors(yaml.safe_load(file)))
    with STYLE.open(encoding="utf-8") as file:
        limits = yaml.safe_load(file)["validation"]
    failures = 0
    for name, raw_spec in specs.items():
        spec = normalized_spec(name, raw_spec)
        path = ASSETS / spec["output"]
        if not path.exists():
            print(f"  MISS {path.relative_to(ROOT)}")
            failures += 1
            continue
        image = Image.open(path).convert("RGBA")
        image.thumbnail((128, 128), Image.LANCZOS)
        pixels = image.get_flattened_data() if hasattr(image, "get_flattened_data") else image.getdata()
        opaque = [pixel[:3] for pixel in pixels if pixel[3] >= 32]
        if not opaque:
            print(f"  FAIL {path.relative_to(ROOT)} has no visible pixels")
            failures += 1
            continue
        matching = sum(
            min(sum((channel - target) ** 2 for channel, target in zip(pixel, color)) ** 0.5
                for color in palette) <= float(limits["palette_distance"])
            for pixel in opaque
        )
        coverage = matching / len(opaque)
        passed = coverage >= float(limits["minimum_palette_coverage"])
        print(f"  {'PASS' if passed else 'FAIL'} {path.relative_to(ROOT)} palette {coverage:.1%}")
        failures += not passed
    return failures == 0


def parser():
    value = argparse.ArgumentParser(description="Generate sprites for EvolutionSim")
    value.add_argument("--all", action="store_true")
    value.add_argument("--only", nargs="+")
    value.add_argument("--list", action="store_true")
    value.add_argument("--validate", action="store_true")
    value.add_argument("--backend", default="procedural", choices=sorted(BACKENDS))
    value.add_argument("--skip-existing", action="store_true")
    value.add_argument("--output-root", type=Path, default=ASSETS)
    return value


def main(argv=None):
    args = parser().parse_args(argv)
    specs = load_specs()
    if args.list:
        for name, raw_spec in specs.items():
            spec = normalized_spec(name, raw_spec)
            print(f"  {name:40s}  {spec['size']}x{spec['size']}  seed={spec['seed']}  {spec['kind']}")
        return 0
    if args.validate:
        return 0 if validate(specs) else 1
    if not args.all and not args.only:
        parser().print_help()
        return 0
    targets = list(args.only) if args.only else list(specs)
    failures = 0
    for name in targets:
        if name not in specs:
            print(f"  WARN unknown sprite '{name}', skipping")
            failures += 1
            continue
        failures += generate_one(name, specs[name], args.backend, args.skip_existing, args.output_root) is None
    print(f"Done: {len(targets) - failures} succeeded, {failures} failed")
    return int(failures > 0)

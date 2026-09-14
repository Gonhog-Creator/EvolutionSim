#!/usr/bin/env python3
import argparse
import shutil
import sys
from pathlib import Path

try:
    import numpy as np
    import yaml
    from PIL import Image
except ImportError as error:
    raise SystemExit(f"visual_check requires Pillow, numpy, and PyYAML: {error}")

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "test_output"
BASELINES = ROOT / "visual_baselines"
THRESHOLDS = BASELINES / "thresholds.yaml"


def source_images():
    return sorted(
        path
        for path in OUTPUT.glob("*.png")
        if not path.name.startswith("diff_") and path.name != "overview.png"
    )


def load_thresholds():
    with THRESHOLDS.open(encoding="utf-8") as file:
        values = yaml.safe_load(file) or {}
    defaults = values.get("default", {})
    return values.get("images", {}), float(defaults.get("mean_abs_diff", 2.0)), float(
        defaults.get("block_score", 0.98)
    )


def block_score(actual, expected):
    height = min(actual.shape[0], expected.shape[0]) // 8 * 8
    width = min(actual.shape[1], expected.shape[1]) // 8 * 8
    if height == 0 or width == 0:
        return 0.0
    actual_luma = actual[:height, :width, :3].mean(axis=2).reshape(height // 8, 8, width // 8, 8)
    expected_luma = expected[:height, :width, :3].mean(axis=2).reshape(
        height // 8, 8, width // 8, 8
    )
    actual_blocks = actual_luma.transpose(0, 2, 1, 3).reshape(-1, 64)
    expected_blocks = expected_luma.transpose(0, 2, 1, 3).reshape(-1, 64)
    mean_a = actual_blocks.mean(axis=1)
    mean_b = expected_blocks.mean(axis=1)
    variance_a = actual_blocks.var(axis=1)
    variance_b = expected_blocks.var(axis=1)
    covariance = ((actual_blocks - mean_a[:, None]) * (expected_blocks - mean_b[:, None])).mean(
        axis=1
    )
    c1 = 6.5025
    c2 = 58.5225
    score = ((2 * mean_a * mean_b + c1) * (2 * covariance + c2)) / (
        (mean_a**2 + mean_b**2 + c1) * (variance_a + variance_b + c2)
    )
    return float(np.clip(score, 0.0, 1.0).mean())


def compare(path, image_limits, default_mad, default_score):
    baseline = BASELINES / path.name
    if not baseline.exists():
        print(f"{path.name:<24} MISSING BASELINE")
        return False
    actual_image = Image.open(path).convert("RGBA")
    expected_image = Image.open(baseline).convert("RGBA")
    if actual_image.size != expected_image.size:
        print(f"{path.name:<24} SIZE {actual_image.size} != {expected_image.size}")
        return False
    actual = np.asarray(actual_image, dtype=np.float32)
    expected = np.asarray(expected_image, dtype=np.float32)
    difference = np.abs(actual - expected)
    mad = float(difference.mean())
    score = block_score(actual, expected)
    limits = image_limits.get(path.name, {})
    max_mad = float(limits.get("mean_abs_diff", default_mad))
    min_score = float(limits.get("block_score", default_score))
    passed = mad <= max_mad and score >= min_score
    heatmap = np.zeros_like(actual, dtype=np.uint8)
    heatmap[:, :, :3] = np.clip(difference[:, :, :3] * 4.0, 0, 255).astype(np.uint8)
    heatmap[:, :, 3] = 255
    Image.fromarray(heatmap, "RGBA").save(OUTPUT / f"diff_{path.name}")
    print(
        f"{path.name:<24} MAD {mad:7.3f}/{max_mad:<7.3f} "
        f"BLOCK {score:.5f}/{min_score:.5f} {'PASS' if passed else 'FAIL'}"
    )
    return passed


def bless(paths):
    BASELINES.mkdir(parents=True, exist_ok=True)
    for path in paths:
        target = BASELINES / path.name
        shutil.copy2(path, target)
        print(f"blessed {target.relative_to(ROOT)}")


def compose_sheet(paths):
    if not paths:
        raise SystemExit("no preview PNGs found in test_output")
    width = 2048
    cell_width = 512
    thumbnails = []
    for path in paths:
        image = Image.open(path).convert("RGB")
        image.thumbnail((cell_width, 512), Image.Resampling.LANCZOS)
        thumbnails.append(image)
    rows = (len(thumbnails) + 3) // 4
    sheet = Image.new("RGB", (width, rows * 512), (8, 14, 24))
    for index, image in enumerate(thumbnails):
        x = index % 4 * cell_width + (cell_width - image.width) // 2
        y = index // 4 * 512 + (512 - image.height) // 2
        sheet.paste(image, (x, y))
    output = OUTPUT / "overview.png"
    sheet.save(output)
    print(output.relative_to(ROOT))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bless", action="store_true")
    parser.add_argument("--sheet", action="store_true")
    args = parser.parse_args()
    paths = source_images()
    if not paths:
        raise SystemExit("no preview PNGs found in test_output")
    if args.bless:
        bless(paths)
    if args.sheet:
        compose_sheet(paths)
    if args.bless:
        return
    image_limits, default_mad, default_score = load_thresholds()
    if not all(compare(path, image_limits, default_mad, default_score) for path in paths):
        raise SystemExit(1)


if __name__ == "__main__":
    main()

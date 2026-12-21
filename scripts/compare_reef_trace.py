"""Find first divergent ticks in two same-build REEF_TRACE logs."""
import argparse
from pathlib import Path


def read_trace(path):
    data = path.read_bytes()
    encoding = "utf-16" if data.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    rows = {}
    for line in data.decode(encoding, errors="replace").splitlines():
        if line.startswith("trace,"):
            try:
                seed, minute, step, rng, count, digest = map(int, line.split(",")[1:])
            except ValueError:
                raise ValueError(f"{path}: malformed trace row {line!r}") from None
            key = seed, (minute - 1) * 3600 + step
            if key in rows:
                raise ValueError(f"{path}: duplicate {key}")
            rows[key] = rng, count, digest
    return rows


def compare(left, right):
    if not left or left.keys() != right.keys():
        detail = "empty trace"
        missing = sorted(set(left) ^ set(right))
        if missing:
            seed, tick = missing[0]
            detail = f"first differing tick seed {seed} tick {tick}"
        raise ValueError(f"missing or mismatched trace rows ({detail})")
    first = {}
    for key in sorted(left):
        seed, tick = key
        for i, name in enumerate(("rng_word", "position_count", "state_digest")):
            if left[key][i] != right[key][i]:
                first.setdefault((seed, name), tick)
    return first


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs=2, type=Path)
    try:
        left, right = map(read_trace, parser.parse_args().logs)
        first = compare(left, right)
    except ValueError as exc:
        parser.error(str(exc))
    for (seed, field), tick in first.items():
        print(seed, field, tick)
    if not first:
        print(f"{len(left)} trace rows match")
    return int(bool(first))


if __name__ == "__main__":
    raise SystemExit(main())

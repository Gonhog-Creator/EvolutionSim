"""Find the first differing entity and field in two REEF_TRACE trow logs.

trow rows are printed for the first 90 ticks when REEF_TRACE is set:
  trow,seed,tick,entity_bits,x_bits,y_bits,energy_bits,food_bits
Energy/food use Option<u32> debug formatting (Some/None).
"""
import argparse
from pathlib import Path


def read_rows(path):
    data = path.read_bytes()
    encoding = "utf-16" if data.startswith((b"\xff\xfe", b"\xfe\xff")) else "utf-8-sig"
    state = {}
    for line in data.decode(encoding, errors="replace").splitlines():
        if not line.startswith("trow,"):
            continue
        parts = line.split(",")
        seed, tick = int(parts[1]), int(parts[2])
        entity = parts[3]
        x, y = parts[4], parts[5]
        energy, food = parts[6], parts[7]
        state.setdefault((seed, tick), {})[entity] = (x, y, energy, food)
    return state


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs=2, type=Path)
    left, right = map(read_rows, parser.parse_args().logs)
    if not left or left.keys() != right.keys():
        parser.error("missing or mismatched trow rows")
    names = ("x", "y", "energy", "food")
    found = False
    for key in sorted(left):
        a, b = left[key], right[key]
        if a == b:
            continue
        found = True
        seed, tick = key
        only_left = sorted(set(a) - set(b))
        only_right = sorted(set(b) - set(a))
        print(f"seed {seed} tick {tick}: "
              f"{len(only_left)} left-only, {len(only_right)} right-only entities")
        for entity in only_left[:8]:
            print(f"  L-only {entity}: {a[entity]}")
        for entity in only_right[:8]:
            print(f"  R-only {entity}: {b[entity]}")
        shared = sorted(set(a) & set(b))
        changed = [(e, a[e], b[e]) for e in shared if a[e] != b[e]]
        print(f"  {len(changed)} shared entities differ")
        for entity, va, vb in changed[:12]:
            fields = [names[i] for i in range(4) if va[i] != vb[i]]
            print(f"  {entity}: {','.join(fields)}")
            print(f"    L {va}")
            print(f"    R {vb}")
        break
    if not found:
        print(f"{len(left)} trow ticks match")
    return int(found)


if __name__ == "__main__":
    raise SystemExit(main())

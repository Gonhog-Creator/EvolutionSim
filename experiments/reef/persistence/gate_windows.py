"""Summarize complete one-second intervals within individuals. Run with assertions."""
import csv
from collections import defaultdict
from pathlib import Path
import sys

FIELDS = "reserve maximum cost credit tile microbe plant meat paid checks near affordable".split()


def read(path):
    with path.open("rb") as stream:
        encoding = "utf16" if stream.read(2) == b"\xff\xfe" else "utf8"
    return path.read_text(encoding=encoding).splitlines()


def reference(lines):
    assert any("test result: ok. 1 passed" in line for line in lines)
    rows = []
    for line in lines:
        if line.startswith(("family,", "budget,", "faudit,")):
            rows.append(line)
        elif line.startswith("reef,"):
            a = line.split(",")
            rows.append(",".join(a[:13] + a[15:]))
    assert len(rows) >= 60 + 384 * 3
    return rows


def summarize(folder, mode, flag):
    lines = read(folder / f"probe_{flag}.log")
    assert reference(lines) == reference(read(folder / f"ten_{flag}.log"))
    groups = defaultdict(list)
    outcomes = {}
    for line in lines:
        if line.startswith("probe_seed,"):
            seed = int(line.split(",")[1])
        elif line.startswith("family,seed"):
            names = line.split(",")
        elif line.startswith("family,"):
            r = dict(zip(names, line.split(","), strict=True))
            outcomes[int(r["seed"]), int(r["root"])] = r
        elif line.startswith("gate,"):
            _, tick, root, entity, *values = line.split(",")
            if 3600 <= int(tick) <= 25200:
                r = dict(zip(FIELDS, map(float, values), strict=True))
                groups[seed, int(root), entity].append((int(tick), r))
    assert len(outcomes) == 384
    for (seed, root, entity), samples in sorted(groups.items()):
        if len(samples) < 2:
            continue
        (start, a), (end, b) = samples[0], samples[-1]
        assert end - start == 60 * (len(samples) - 1)
        assert all(v["cost"] == a["cost"] and v["maximum"] == a["maximum"] for _, v in samples)
        delta = {k: b[k] - a[k] for k in FIELDS[3:]}
        assert delta["checks"] == end - start
        assert 0 <= delta["affordable"] <= delta["near"] <= delta["checks"]
        # Pre-payment endpoints include credits in (start, end] and payments
        # in [start, end). The remainder covers all non-birth expenses.
        assert abs(delta["paid"] / a["cost"] - round(delta["paid"] / a["cost"])) < 0.001
        expense = delta["credit"] - delta["paid"] + a["reserve"] - b["reserve"]
        assert expense > -0.001
        status = outcomes[seed, root]
        cohort = "alive" if int(status["living"]) else (
            "minute8" if 420 < float(status["ended"]) <= 480 else "other")
        yield dict(mode=mode, seed=seed, root=root, entity=entity, cohort=cohort,
                   start=start//60, end=end//60, maximum=a["maximum"], cost=a["cost"],
                   initial=a["reserve"], final=b["reserve"],
                   peak_fraction=max(v["reserve"] for _, v in samples)/a["cost"],
                   expense=expense, **delta)


def main(folder):
    rows = []
    for mode, flag in [("closed", 1), ("open", 0)]:
        data = list(summarize(folder, mode, flag))
        rows.extend(data)
        for cohort in ("alive", "minute8", "other"):
            selected = [r for r in data if r["cohort"] == cohort]
            roots = {(r["seed"], r["root"]) for r in selected}
            near = {(r["seed"], r["root"]) for r in selected if r["near"]}
            never_near = roots - near
            print("roots never near", len(never_near))
            print(mode, cohort, len(selected), len(roots), len(near),
                  {k: round(sum(r[k] for r in selected), 2) for k in
                   ("checks", "near", "affordable", "paid", "credit", "expense", "tile")})
    with (folder / "gate_windows.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow({k: round(v, 6) if isinstance(v, float) else v for k,v in row.items()})


if __name__ == "__main__":
    main(Path(sys.argv[1]))

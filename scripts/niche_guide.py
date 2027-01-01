"""Make one self-contained interactive report from the checked observations."""
import argparse
import csv
import json
import math
from collections import defaultdict
from pathlib import Path
from statistics import fmean

from niche_report import BASE, MINUTES, ROOTS, check, write


def load(folder, stem):
    def value(key, v):
        if key in ("band", "brain", "source", "food", "mode", "screen", "absolute") or key.startswith("result_"):
            return v
        if key in ("widths", "points", "amounts"):
            return [float(x) for x in v.split()]
        return float(v) if "." in v or "e" in v else int(v)

    with (folder / f"{stem}.csv").open() as f:
        return [{k: value(k, v) for k, v in row.items()} for row in csv.DictReader(f)]


def verify_frames(shots, features, observed):
    check(set(shots) == {(r, s) for r in ROOTS for s in ("cells", "plankton")}, "missing film")
    for (root, source), frames in shots.items():
        ids = sorted(r["id"] for r in features if r["root"] == root and r["minute"] == 70)
        i = ids[len(ids)//2]
        clocks = [f["tick"] for f in frames]
        check(clocks == [0, 1, *range(6, 241, 6)], "clip too short or out of order")
        start = frames[0]["reserve"]
        last = [1.5]*25
        for f in frames:
            check(f["id"] == i and len(f["points"]) == 2*(len(f["widths"])+1), "wrong body")
            check(all(math.isfinite(x) for x in f["points"] + f["widths"]), "invalid coordinates")
            check(len(f["amounts"]) == 25 and all(0 <= x <= y for x, y in zip(f["amounts"], last)),
                  "unexpected food")
            last = f["amounts"]
            check(abs(f["reserve"]-start-f["paid"]+f["work"]+f["rest"]) < .003,
                  "replay reserve mismatch")
        check(frames[0]["points"][-2:] == [0., 4.], "misplaced starting mouth")
        if observed:
            row = observed[root, i, source]
            check(abs(frames[-1]["reserve"]-start-row["net"]) < 0.0001, "different endpoint")
            check(abs(37.5-sum(last)-row["removed"]) < .001, "different plate")
            check(abs(frames[-1]["paid"]-row["absorbed"]+row["overflow"]) < .0001, "different meal")


def build(data, output, raw=None):
    traits = load(data, "traits")
    individuals = load(data, "individuals")
    check([(r["minute"], r["id"]) for r in sorted(traits, key=lambda r: (r["minute"], r["id"]))]
          == sorted((r["minute"], r["id"]) for r in individuals), "wrong trait table")
    check(len(individuals) == len({i["id"] for i in individuals}) == 378, "wrong donor IDs")
    shots = defaultdict(list)
    for f in load(data, "frames"):
        shots[f["root"], f["source"]].append(f)
    observed = {}
    if raw:
        observed = {(r["root"], r["id"], r["source"]): r for r in load(raw, "acute")
                    if r["minute"] == 70 and r["dose"] == 1.5 and r["pose"] == 1}
        check(len(observed) == 188, "missing comparison")
    verify_frames(shots, traits, observed)
    clips = {}
    for (root, source), frames in shots.items():
        d = next(r for r in traits if r["id"] == frames[0]["id"])
        clip = dict(id=d["id"], gen=d["generation"], reach=d["reach"], links=d["links"],
                    spans=frames[0]["widths"], capacity=d["capacity"], frames=[])
        for f in frames:
            clip["frames"].append([f["tick"], *[round(f[k], 5) for k in
                                    ("reserve", "action", "paid", "work", "rest")],
                                   f["points"], {j: v for j, v in enumerate(f["amounts"]) if v < 1.5}])
        clips[str(root)+source] = clip

    def table(stem, columns, keep=lambda _r: True):
        return [[round(r[k], 7) if isinstance(r[k], float) else r[k] for k in columns.split()]
                for r in load(data, stem) if keep(r)]

    track = "seed food rare second root alive births paid_by_children"
    groups = [("usual", "census"), ("usual", "layouts"), ("rich", "rich"),
              ("rich", "rich_layouts"), ("fast", "fast")]
    outcomes = [[*r, band] for band, name in groups for r in table(name, track)]
    pack = dict(clips=clips, wild=table("history", "minute root alive cells plankton other exposure"),
                meals=table("meals", "minute root mode dose source fraction donors positive",
                            lambda r: r["source"] != "empty"),
                prices=table("intervention", "dose donors cells_net plankton_net crossover profitable",
                             lambda r: r["minute"] == 0),
                populations=outcomes,
                follow=table("duration", "seed rare first_loss_tick lost"),
                pairs=table("pairs", "seed food result_19 result_629 both band"))
    html = (BASE / "guide.html.in").read_text(encoding="utf8")
    check(html.count("/*OBSERVATIONS*/") == 1, "missing placeholder")
    payload = json.dumps(pack, separators=(",", ":"), allow_nan=False).replace("<", "\\u003c")
    output.parent.mkdir(exist_ok=True, parents=True)
    output.write_text(html.replace("/*OBSERVATIONS*/", payload), encoding="utf8")
    print(f"Wrote {output} from four verified clips and {len(individuals)} animals.")


def summarize(folder):
    traits = load(folder, "traits")
    fields = ("links", "length", "head", "width", "reach", "gape", "pump", "bite", "gut",
              "metabolism", "thermal_pref", "capacity", "investment", "nodes", "edges", "latches")
    for minute in MINUTES:
        for root in ROOTS:
            group = [r for r in traits if (r["minute"], r["root"]) == (minute, root)]
            yield dict(minute=minute, root=root, count=len(group),
                       neat=sum(r["brain"] == "neat" for r in group),
                       **{k: fmean(r[k] for r in group) for k in fields})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=BASE / "data")
    parser.add_argument("--raw", type=Path, help="also compare filmed and scored meals")
    parser.add_argument("--output", type=Path, default=Path("target/EvolutionSim-Bay61002.html"))
    parser.add_argument("--summarize", action="store_true", help="write trait means beside data")
    args = parser.parse_args()
    build(args.data, args.output, args.raw)
    if args.summarize:
        write(args.data/"bodies.csv", summarize(args.data))

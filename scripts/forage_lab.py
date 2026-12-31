"""Headless, paired desktop experiments. Python 3.10+, standard library.

Run 'python scripts/forage_lab.py --help' from the checkout. Each job drives one
Rust test executable in a fresh process. Only a complete, validated job can be
skipped on resume. The report command does not need Cargo.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import itertools
import json
import math
import os
import platform
import subprocess
import sys
import time
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict, dataclass
from pathlib import Path
from statistics import median

import forage_lab_diets as food

ROOT = Path(__file__).resolve().parents[1]
TEST = "forage_trial::measure"
HZ = 60
ARMS = ("own", "no_ram", "drift", "bare")
LAYOUTS = ("native", "patch", "scatter", "pulse")
CUTOFFS = ("open", "animal", "both")
FLAGS = dict.fromkeys(("FIRST_SEA JOINTED ENERGY WARMTH CURRENTS TIDES MICROBES "
                       "COLONIES ENGULF PLANKTON MINERALS ROOTS CLING").split(), "1")
FLAGS["DISSOLVED"] = "0"
OTHER = "YOUNG SIZES SINK BLOBS SQUEEZE GIVEN SWALLOW FORMS SETTLED BARE SHAPE".split()
INTEGER = set("""seed tick ticks animals roots largest marked either origins born breeders
died empty capped animal_ticks cap total_births total_deaths energy_reject space_reject missed low samples attempts exposed
attempts_here positive cross_tile at_limit blocks trace step_us elapsed_us""".split())
REAL = set("""mouth body sense pump_offer full_offer intake clipped plankton cells plants
carrion meat upkeep muscles travel made eaten stock roughness residual""".split())
TAGS = {"arm", "layout", "cutoff"}
LIFE = ("id root parent mate generation born last_seen alive marked "
        "paying_children forage_credit muscle_cost travel").split()


@dataclass(frozen=True)
class Case:
    seed: int
    arm: str
    layout: str
    cutoff: str

    def key(self):
        return f"{self.seed}-{self.arm}-{self.layout}-{self.cutoff}"


def environment(case, plan):
    env = os.environ.copy()
    for key in OTHER:
        env.pop(key, None)
    env.update(FLAGS)
    env.update(SHAPE=plan["shape"], LAB_WARM=str(plan["warm"]), LAB_SPAN=str(plan["span"]),
               LAB_LIVES=str(int(plan["lives"])), RAYON_NUM_THREADS=str(plan["threads"]))
    env.update({"LAB_" + k.upper(): str(v) for k, v in asdict(case).items()})
    return env


def require(condition, message):
    if not condition:
        raise ValueError(message)


def parse_window(line):
    pairs = [s.split("=", 1) for s in line.strip().split(",")[1:]]
    r = dict(pairs)
    require(len(r) == len(pairs) and r.keys() == (INTEGER | REAL | TAGS), "invalid window schema")
    for key in INTEGER:
        r[key] = int(r[key])
        require(r[key] >= 0, f"negative {key}")
    for key in REAL:
        r[key] = float(r[key])
        require(math.isfinite(r[key]), f"nonfinite {key}")
    return r


def check_window(row, case, warm, end, prev=None):
    require(all(row[k] == v for k, v in asdict(case).items()), "unexpected treatment or seed")
    last = prev["tick"] if prev else 0
    boundary = warm if last < warm else end
    step = min(HZ * 60, boundary - last)
    require(step > 0 and row["tick"] == last + step and row["ticks"] == step, "tick gap")
    births = (prev["total_births"] if prev else 0) + row["born"] + row["origins"]
    deaths = (prev["total_deaths"] if prev else 0) + row["died"]
    require((births, deaths, births - deaths) ==
            (row["total_births"], row["total_deaths"], row["animals"]), "population mismatch")
    require(0 <= row["marked"] <= row["either"] <= row["animals"] and
            row["breeders"] <= row["born"], "invalid cohort counts")
    require(row["roots"] <= row["animals"] and row["largest"] <= row["animals"]
            and (row["roots"] == 0) == (row["animals"] == 0), "invalid roots")
    if last >= warm and case.cutoff != "open":
        require(row["origins"] == 0, "new founder after cutoff")
        require(row["marked"] == row["animals"], "lost paid ancestry")
    if row["tick"] == warm:
        require(row["marked"] == row["animals"], "incomplete resident census")
    require(0 <= row["residual"] <= 1e-7 and row["stock"] >= 0, "failed mass balance")
    require(max(row["empty"], row["capped"]) <= step, "bad occupancy duration")
    require(row["samples"] == (0 if case.arm == "bare" else row["animal_ticks"]),
            "mismatched live exposure")
    require(row["positive"] <= row["attempts"] <= row["samples"]
            and row["at_limit"] <= row["attempts_here"] <= row["exposed"] <= row["samples"]
            and row["missed"] <= row["attempts"] and row["low"] <= row["samples"]
            and row["attempts_here"] <= row["attempts"] and row["cross_tile"] <= row["samples"],
            "invalid feeding sequence")
    require(row["full_offer"] >= row["pump_offer"] >= 0, "bad encounter estimate")
    require((row["blocks"] > 0) == (last >= warm and case.layout != "native"),
            "wrong redistribution state")
    if case.arm == "no_ram" and last >= warm:
        require(row["full_offer"] == row["pump_offer"], "velocity still used by feeding")
    if case.arm == "drift" and last >= warm:
        require(row["muscles"] == 0, "relaxed motor still consuming energy")


def read_log(path, case, plan):
    warm = plan["warm"] * HZ
    end = warm + plan["span"] * HZ
    rows, ocean, done = [], None, None
    lives = survivors = paid = children = 0
    family = {}
    with path.open(encoding="utf8", errors="replace") as stream:
        for line in stream:
            if line.startswith("ocean,"):
                require(ocean is None, "duplicate setup")
                ocean = list(map(int, line.strip().split(",")[1:]))
                require(len(ocean) == 3 and min(ocean) > 0, "bad startup metadata")
            elif line.startswith("lab,"):
                require(ocean is not None and done is None, "misplaced window")
                row = parse_window(line)
                check_window(row, case, warm, end, rows[-1] if rows else None)
                if plan["lives"] and case.arm != "bare":
                    require(all(k[0] == row["tick"] for k in family), "wrong family timestamp")
                    for measure, key in [("exposure", "samples"), ("attempts", "attempts"),
                                         ("misses", "missed"), ("births", "born")]:
                        require(sum(f[measure] for f in family.values()) == row[key],
                                f"family {measure} mismatch")
                    family.clear()
                rows.append(row)
            elif line.startswith("family,"):
                require(plan["lives"] and case.arm != "bare" and done is None, "unexpected families")
                f = food.family_row(line)
                key = f["tick"], f["root"]
                require(key not in family, "duplicate family window")
                family[key] = f
            elif line.startswith("life,"):
                data = line.strip().split(",")[1:]
                require(plan["lives"] and done is None and len(data) == len(LIFE)
                        and data[7] in ("0", "1") and data[8] in ("0", "1") and
                        all(math.isfinite(float(x)) for x in data), "invalid life record")
                actor, root, parent, mate, generation, born, seen, alive, marked, young = map(int, data[:10])
                require(min(actor, root, born) > 0 and min(parent, mate, generation, young) >= 0
                        and born <= seen <= end and alive == int(seen == end), "invalid life span")
                if born <= warm:
                    require(marked == int(seen >= warm), "wrong resident status")
                elif case.cutoff != "open":
                    require(parent and marked, "missing resident parent")
                paid += int(bool(parent))
                children += young
                lives += 1
                survivors += alive
            elif line.startswith("done,"):
                require(done is None, "duplicate completion")
                done = list(map(int, line.strip().split(",")[1:]))
    require(not family, "orphan family rows")
    require(rows and rows[-1]["tick"] == end and done and len(done) == 2 and done[0] == end,
            "incomplete trial or Rust filter matched zero tests")
    expected = (rows[-1]["total_births"], rows[-1]["animals"]) if plan["lives"] else (0, 0)
    require((lives, survivors) == expected, "missing lifetime rows")
    if plan["lives"]:
        require(paid == children == sum(r["born"] for r in rows), "parent and child totals disagree")
    return rows, dict(width=ocean[0], height=ocean[1], setup_us=ocean[2], process_us=done[1])


def ratio(n, d):
    return n / d if d else None


def summarize(case, rows, plan):
    anchor = next(i for i, row in enumerate(rows) if row["tick"] == plan["warm"] * HZ)
    start, observed = rows[anchor], rows[anchor + 1:]
    last = observed[-1]

    def total(k):
        return sum(row[k] for row in observed)

    seconds = total("animal_ticks") / HZ
    samples = total("samples")
    gained = total("intake")
    work = total("muscles")
    data = dict(**asdict(case), start=start["animals"], end=last["animals"],
                roots=last["roots"], paid_residents=last["marked"], either_residents=last["either"],
                births=total("born"), new_origins=total("origins"), deaths=total("died"),
                breeders=total("breeders"), empty_s=total("empty") / HZ,
                at_cap_s=total("capped") / HZ, animal_s=seconds,
                young_per_1000s=ratio(total("born") * 1000, seconds),
                strain_base_s=ratio(total("plankton"), seconds),
                microbe_base_s=ratio(total("cells"), seconds),
                plant_base_s=ratio(total("plants"), seconds),
                all_meat_base_s=ratio(total("meat"), seconds),
                muscle_s=ratio(work, seconds), basal_s=ratio(total("upkeep"), seconds),
                plankton_made=total("made"), plankton_removed=total("eaten"),
                contrast=ratio(total("roughness"), 7 * total("blocks")),
                max_residual=last["residual"], trace=last["trace"],
                observed_ticks_s=ratio(total("ticks") * 1e6, total("elapsed_us")))
    measured = dict(
        gross_carrion_s=ratio(total("carrion"), seconds),
        gross_hunt_s=ratio(total("meat") - total("carrion"), seconds),
        food_kept_s=ratio(gained, seconds), overflow_s=ratio(total("clipped"), seconds),
        food_less_work_s=ratio(gained - work, seconds),
        travel_s=ratio(total("travel"), seconds), mouth_stock=ratio(total("mouth"), samples),
        body_stock=ratio(total("body"), samples), separate_tile=ratio(total("cross_tile"), samples),
        low_reserve=ratio(total("low"), samples),
        miss_fraction=ratio(total("missed"), total("attempts")),
        reject_energy=total("energy_reject"), reject_space=total("space_reject"),
        attempts=ratio(total("attempts"), samples),
        credit_when_attempting=ratio(total("positive"), total("attempts")),
        nominal_limit=ratio(total("at_limit"), total("attempts_here")),
        speed_offer_share=ratio(total("full_offer") - total("pump_offer"), total("full_offer")))
    data.update({k: None if case.arm == "bare" else v for k, v in measured.items()})
    return data


def validate_pairs(records, plan):
    """Catch changed initial conditions, observer effects and swapped treatments."""
    warm, reference = {}, {}
    for case, (rows, meta) in records.items():
        key = case.seed
        first = tuple(r["trace"] for r in rows if r["tick"] <= plan["warm"] * HZ)
        signature = (meta["width"], meta["height"], first)
        require(warm.setdefault(key, signature) == signature, f"{case.key()}: pre-treatment mismatch")
        if case.arm in ("own", "bare"):
            identity = case.seed, case.layout, case.cutoff
            trace = tuple(r["trace"] for r in rows)
            require(reference.setdefault(identity, trace) == trace, f"{case.key()}: observer mismatch")


METRICS = ("food_less_work_s", "food_kept_s", "muscle_s", "travel_s", "strain_base_s",
           "microbe_base_s", "gross_carrion_s", "young_per_1000s", "end", "breeders")


def contrasts(summaries):
    by_case = {Case(**{k: row[k] for k in ("seed", *sorted(TAGS))}): row for row in summaries}
    for case, ref in by_case.items():
        alternatives = []
        if case.arm == "own":
            alternatives.extend(Case(case.seed, a, case.layout, case.cutoff) for a in ("no_ram", "drift"))
        if case.layout == "patch":
            alternatives.extend(Case(case.seed, case.arm, a, case.cutoff) for a in ("scatter", "pulse"))
        for cutoff in CUTOFFS[CUTOFFS.index(case.cutoff) + 1:]:
            alternatives.append(Case(case.seed, case.arm, case.layout, cutoff))
        for other in alternatives:
            if other not in by_case:
                continue
            second = by_case[other]
            out = dict(seed=case.seed, first=case.key().split("-", 1)[1],
                       second=other.key().split("-", 1)[1])
            for metric in METRICS:
                a, b = ref[metric], second[metric]
                out[metric] = None if a is None or b is None else a - b
            yield out


def write_csv(path, rows):
    with path.with_suffix(".tmp").open("w", encoding="utf8", newline="") as out:
        writer = None
        for row in rows:
            if writer is None:
                writer = csv.DictWriter(out, fieldnames=list(row), lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)
    path.with_suffix(".tmp").replace(path)


def report(folder, plan):
    results = {}
    for args in plan["cases"]:
        case = Case(**args)
        path = folder / (case.key() + ".log")
        if path.is_file():
            results[case] = read_log(path, case, plan)
    validate_pairs(results, plan)
    summary = [dict(**summarize(c, rows, plan), **meta) for c, (rows, meta) in results.items()]
    pairs = list(contrasts(summary))
    write_csv(folder / "windows.csv", (row for rows, _ in results.values() for row in rows))
    write_csv(folder / "endpoints.csv", summary)
    write_csv(folder / "paired.csv", pairs)
    if plan["lives"]:
        groups, hits = [], []
        for case, (rows, _) in results.items():
            if case.arm != "bare":
                group, pairs_found = food.diets(folder / (case.key() + ".log"), case, plan, rows)
                groups.extend(group)
                hits.extend(pairs_found)
        write_csv(folder / "families.csv", groups)
        write_csv(folder / "diet_leads.csv", hits)
    complete = len(results) == len(plan["cases"])
    heading = "Complete" if complete else "INCOMPLETE"
    lines = [
        "# Desktop foraging trial", "",
        f"**{heading}** · {len(results)} of {len(plan['cases'])} worlds validated · "
        f"{plan['shape']} · {plan['warm']} s before treatment · {plan['span']} s under treatment.",
        "",
        "Food measures reserve gains during foraging. The margin subtracts muscle work. "
        "It excludes attack income, upkeep and other costs. Young counts paid births per "
        "1,000 living animal-seconds. New breeders count marked descendants born after the "
        "cutoff who have paid for their first child. Empty exposure gives an unmeasured rate.",
        "",
        "| Seed | Arm | Water | Founding | Start → end | New origins | Paid young | "
        "New breeders | Food/s | Work/s | Margin/s | Young rate |",
        "|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]

    def show(value):
        return "—" if value is None else f"{value:.5g}"

    for r in summary:
        rates = [show(r[m]) for m in ("food_kept_s", "muscle_s", "food_less_work_s", "young_per_1000s")]
        lines.append(f"| {r['seed']} | {r['arm']} | {r['layout']} | {r['cutoff']} | "
                     f"{r['start']} → {r['end']} | {r['new_origins']} | {r['births']} | "
                     f"{r['breeders']} | " + " | ".join(rates) + " |")
    if plan["lives"]:
        leads = sum(int(x["review_final_two_hours"]) for x in hits)
        lines.extend(["", "## Family diets", "",
                      ("This run is too short for three full 30-minute blocks. " if
                       plan["span"] * HZ < 3 * food.BLOCK else "") +
                      f"{len(groups)} root-block records, {len(hits)} candidate pairs including "
                      f"partial blocks, {leads} repeated screens in the last two hours. "
                      "These use absorbed income before storage limits and family roots. "
                      "Inspect overflow, opportunities and within-family differences before interpretation."])
    if complete and pairs:
        lines.extend(["", "## Within-seed differences", "",
                      "First minus second. Each seed has one vote. Positive counts exclude ties. "
                      "Use the paired table to inspect missing values and the scatter across seeds.",
                      "", "| First | Second | Metric | Measured / paired | Positive | Median | Range |",
                      "|---|---|---|---:|---:|---:|---:|"])
        groups = defaultdict(list)
        for pair in pairs:
            groups[pair["first"], pair["second"]].append(pair)
        for (a, b), group in groups.items():
            for metric in METRICS:
                xs = [g[metric] for g in group if g[metric] is not None]
                if xs:
                    lines.append(f"| {a} | {b} | {metric} | {len(xs)}/{len(group)} | "
                                 f"{sum(x > 0 for x in xs)} | {show(median(xs))} | "
                                 f"{show(min(xs))} to {show(max(xs))} |")
    lines.extend(["", "Use the experiment protocol before inferring an adaptation. "
                  "A short trial measures opportunity and immediate return. "
                  "Persistent specialization requires branch diets, descendants and controls.", ""])
    (folder / "report.md").write_text("\n".join(lines), encoding="utf8")
    print(lines[2])
    return complete


def split_choices(value, options):
    parts = value.split(",")
    require(parts and len(set(parts)) == len(parts) and set(parts) <= set(options),
            "choose unique comma-separated values from " + ", ".join(options))
    return parts


def seeds(value):
    ids = []
    for group in value.split(","):
        start, sep, stop = group.partition(":")
        a, b = int(start), int(stop) if sep else int(start)
        require(0 <= a <= b < 2 ** 64, "invalid seed range")
        ids.extend(range(a, b + 1))
    require(len(ids) == len(set(ids)), "duplicate seed")
    return ids


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def compile_test(profile):
    cmd = ["cargo", "test", "--locked", "--all-features", "--lib", "--no-run",
           "--message-format=json-render-diagnostics"]
    if profile == "release":
        cmd.append("--release")
    messages = command(*cmd)
    bins = []
    for line in messages.splitlines():
        item = json.loads(line)
        if (item.get("reason") == "compiler-artifact" and item.get("executable")
                and item["target"]["name"] == "evolution_sim" and item["profile"]["test"]):
            bins.append(Path(item["executable"]))
    require(len(bins) == 1 and bins[0].is_file(), "cannot identify desktop test binary")
    return bins[0]


def digest(path):
    value = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def edits():
    """Fingerprint tracked edits and untracked model files without staging anything."""
    scope = ("Cargo.toml", "Cargo.lock", "src", "assets", "experiments/ocean",
             "scripts/forage_lab*.py")
    changed = subprocess.check_output(["git", "diff", "--binary", "HEAD", "--", *scope], cwd=ROOT)
    extra = subprocess.check_output(
        ["git", "ls-files", "--others", "--exclude-standard", "-z", "--", *scope], cwd=ROOT)
    if not (changed or extra):
        return None
    value = hashlib.sha256(changed)
    for name in sorted(extra.split(b"\0")):
        if name:
            value.update(name + b"\0" + digest(ROOT / os.fsdecode(name)).encode())
    return value.hexdigest()


def prepare(args):
    cases = list(itertools.product(seeds(args.seeds), split_choices(args.arms, ARMS),
                                   split_choices(args.layouts, LAYOUTS),
                                   split_choices(args.cutoffs, CUTOFFS)))
    require(min(args.warm, args.span, args.jobs, args.threads) > 0, "positive settings required")
    require((args.warm + args.span) * HZ < 2 ** 64, "trial too long")
    revision = command("git", "rev-parse", "HEAD")
    dirty = edits()
    if dirty:
        print("Development build with local edits. Keep the source alongside this run.", file=sys.stderr)
    exe = compile_test(args.profile)
    require((revision, dirty) == (command("git", "rev-parse", "HEAD"), edits()),
            "source changed during compilation, retry with a stable checkout")
    plan = dict(version=2, commit=revision, edits_sha256=dirty, binary_sha256=digest(exe),
                machine=platform.machine(), logical_cpus=os.cpu_count(), python=platform.python_version(),
                profile=args.profile, platform=platform.platform(), rustc=command("rustc", "-Vv"),
                hz=HZ, warm=args.warm, span=args.span, shape=args.shape, flags=FLAGS,
                lives=args.lives, threads=args.threads, jobs=args.jobs,
                cases=[asdict(Case(*t)) for t in cases])
    return plan, exe


def execute(case, exe, folder, plan):
    target = folder / (case.key() + ".log")
    if target.exists():
        read_log(target, case, plan)
        return case.key() + " verified"
    # A failed or interrupted trial stays visible and is never read as a success.
    tmp = target.with_suffix(f".{time.time_ns()}.partial")
    cmd = [str(exe), TEST, "--exact", "--ignored", "--nocapture"]
    with tmp.open("xb") as out:
        result = subprocess.run(cmd, cwd=ROOT, env=environment(case, plan),
                                stdout=out, stderr=subprocess.STDOUT, check=False)
    require(result.returncode == 0, f"{case.key()} returned {result.returncode}, see {tmp}")
    read_log(tmp, case, plan)
    tmp.replace(target)
    return case.key() + " completed"


def run(args):
    folder = args.out.resolve()
    plan, exe = prepare(args)
    folder.mkdir(exist_ok=True, parents=True)
    manifest = folder / "manifest.json"
    if manifest.is_file():
        require(json.loads(manifest.read_text(encoding="utf8")) == plan,
                "different build or design, choose a fresh output directory")
    else:
        require(not any(folder.iterdir()), "new experiment requires an empty directory")
        manifest.write_text(json.dumps(plan, indent=2) + "\n", encoding="utf8")
    cases = [Case(**t) for t in plan["cases"]]
    print(f"{len(cases)} worlds, {(args.warm + args.span) * HZ:,} ticks each. {folder}", flush=True)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = [pool.submit(execute, c, exe, folder, plan) for c in cases]
        for item in futures:
            try:
                print(item.result(), flush=True)
            except (OSError, ValueError) as e:
                print(e, file=sys.stderr, flush=True)
    return report(folder, plan)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="action", required=True)
    go = sub.add_parser("run", help="compile once, run or resume, summarize")
    go.add_argument("--out", type=Path, required=True)
    go.add_argument("--seeds", default="61001", help="e.g. 61001:61008,61010 (inclusive)")
    go.add_argument("--warm", type=int, default=60, help="seconds of shared history")
    go.add_argument("--span", type=int, default=60, help="seconds after treatment starts")
    go.add_argument("--shape", choices=("volcano", "terraces", "chimneys"), default="volcano")
    go.add_argument("--arms", default="own,no_ram,drift", help="comma-separated " + ", ".join(ARMS))
    go.add_argument("--layouts", default="native", help="comma-separated " + ", ".join(LAYOUTS))
    go.add_argument("--cutoffs", default="open", help="comma-separated " + ", ".join(CUTOFFS))
    go.add_argument("--lives", action="store_true", help="also stream completed and censored animals")
    go.add_argument("--profile", choices=("release", "test"), default="release")
    go.add_argument("--jobs", type=int, default=1, help="maximum concurrent oceans")
    go.add_argument("--threads", type=int, default=2, help="Rayon threads per ocean")
    summary = sub.add_parser("report", help="validate logs and regenerate all tables offline")
    summary.add_argument("--out", type=Path, required=True)
    args = cli.parse_args()
    if args.action == "run":
        return run(args)
    return report(args.out, json.loads((args.out / "manifest.json").read_text(encoding="utf8")))


if __name__ == "__main__":
    try:
        sys.exit(0 if main() else 1)
    except (OSError, ValueError, subprocess.CalledProcessError) as err:
        sys.exit(str(err))

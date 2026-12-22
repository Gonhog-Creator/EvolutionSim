"""Compare one- and ten-minute reef_trial logs. See docs/ecology.md."""
import csv
import statistics
import sys
from pathlib import Path

SEEDS = (42, 777, 2026, 7, 99, 31337)


def table(lines, tag):
    rows = [s for s in lines if s.startswith(tag + ",")]
    assert rows and rows[0].startswith(tag + ",seed,")
    return list(csv.DictReader([rows[0], *(r for r in rows[1:] if r != rows[0])]))


def parse(path, minutes):
    raw = path.read_bytes()
    lines = raw.decode("utf16" if raw.startswith(b"\xff\xfe") else "utf8").splitlines()
    assert any("test result: ok. 1 passed" in s for s in lines), path
    reef = table(lines, "reef")
    assert len(reef) == minutes * len(SEEDS)
    checkpoints = {(int(r["seed"]), int(r["minute"])): r for r in reef}
    roots = {}
    for tag in ("family", "budget", "faudit"):
        rows = table(lines, tag)
        keyed = {(int(r["seed"]), int(r["root"])): r for r in rows}
        assert len(rows) == len(keyed) == 64 * len(SEEDS)
        roots[tag] = keyed
    return checkpoints, roots


def summarize(folder, mode, flag):
    first, early = parse(folder / f"fixed_{flag}.log", 1)
    series, final = parse(folder / f"ten_{flag}.log", 10)
    for seed in SEEDS:
        start = first[seed, 1]
        for k in start.keys() - {"mean_us", "p95_us"}:
            assert start[k] == series[seed, 1][k], (mode, seed, k)
        minutes = [series[seed, m] for m in range(1, 11)]
        end = minutes[-1]
        keys = [(seed, i) for i in range(1, 65)]
        fam = [final["family"][i] for i in keys]
        bites = [float(r["first_bite_s"]) for r in fam if r["first_bite_s"]]
        for i in keys:
            a, b = early["family"][i], final["family"][i]
            assert not a["first_bite_s"] or a["first_bite_s"] == b["first_bite_s"]
            assert int(b["living"]) == 1 + int(b["births"]) - sum(
                int(b[k]) for k in ("starved", "aged", "combat"))
            assert final["budget"][i]["animal_ticks"] == final["faudit"][i]["observed"]
            assert bool(b["first_bite_s"]) == (int(final["faudit"][i]["ingestions"]) > 0)
        assert sum(int(r["living"]) > 0 for r in fam) == int(end["original_roots"])
        assert flag == 0 or int(end["new_founders"]) == 0
        row = dict(mode=mode, seed=seed, animals=end["animals"],
                   arrivals=end["new_founders"], all_births=end["offspring"],
                   all_combat=end["combat"], all_starved=end["starved"],
                   all_aged=end["aged"], fed=len(bites),
                   median_bite_s=statistics.median(bites), fed_by_1s=sum(x <= 1 for x in bites))
        for m, point in enumerate(minutes, 1):
            row[f"roots_{m}"] = int(point["original_roots"])
        for suffix, data in [("1", early), ("10", final)]:
            for field in ("living", "births", "starved", "aged", "combat", "rejected_energy", "rejected_crowded"):
                row[f"{field}_{suffix}"] = sum(int(data["family"][i][field]) for i in keys)
            row[f"ticks_{suffix}"] = sum(int(data["budget"][i]["animal_ticks"]) for i in keys)
        cliff = [i for i in keys if 420 < float(final["family"][i]["ended"] or 0) <= 480]
        row["lost_minute8"] = len(cliff)
        assert len(cliff) == row["roots_7"] - row["roots_8"]
        row["ended_450_1"] = sum(final["family"][i]["ended"] == "450.1" for i in cliff)
        row["had_age_death"] = sum(int(final["family"][i]["aged"]) > 0 for i in cliff)
        row["births_after_min1_in_lost"] = sum(
            int(final["family"][i]["births"]) - int(early["family"][i]["births"]) for i in cliff)
        row["lost_with_early_birth"] = sum(int(early["family"][i]["births"]) > 0 for i in cliff)
        row["lost_with_early_meal"] = sum(bool(early["family"][i]["first_bite_s"]) for i in cliff)
        row["lost_already_single"] = sum(int(early["family"][i]["living"]) == 1 for i in cliff)
        row["survivors_fed_by_1s"] = sum(
            int(r["living"]) > 0 and bool(r["first_bite_s"]) and float(r["first_bite_s"]) <= 1
            for r in fam)
        row["survivors_new_generation"] = sum(int(r["living_generation"]) > 0 for r in fam)
        row["mean_us"] = round(statistics.mean(int(p["mean_us"]) for p in minutes), 1)
        row["worst_minute_p95_us"] = max(int(p["p95_us"]) for p in minutes)
        yield row


def main(folder):
    results = []
    for mode, flag in [("closed", 1), ("open", 0)]:
        rows = list(summarize(folder, mode, flag))
        results.extend(rows)
        totals = {k: sum(int(r[k]) for r in rows) for k in rows[0] if k not in
                  ("mode", "seed", "median_bite_s", "mean_us", "worst_minute_p95_us")}
        print(mode, totals)
        for key in ("starved", "births"):
            early, full = totals[key + "_1"], totals[key + "_10"]
            ticks, total = totals["ticks_1"], totals["ticks_10"]
            print(key, "per animal-minute, first / remaining / full",
                  early*3600/ticks, (full-early)*3600/(total-ticks), full*3600/total)
    winners = []
    losses = []
    for mode, flag in [("closed", 1), ("open", 0)]:
        _, early = parse(folder / f"fixed_{flag}.log", 1)
        _, final = parse(folder / f"ten_{flag}.log", 10)
        for i, r in sorted(final["family"].items()):
            if 420 < float(r["ended"] or 0) <= 480:
                before = early["family"][i]
                loss = dict(mode=mode, seed=i[0], root=i[1], ended=r["ended"],
                            living_1=before["living"], births_1=before["births"],
                            aged=r["aged"], first_bite_s=r["first_bite_s"])
                for tag, keys in [("family", ("births", "starved", "combat", "rejected_energy",
                                             "rejected_crowded")),
                                  ("budget", ("animal_ticks", "credited", "drag", "maintenance")),
                                  ("faudit", ("food_microbe", "food_tile", "low_reserve", "ingestions"))]:
                    for key in keys:
                        loss["later_" + key] = round(float(final[tag][i][key]) - float(early[tag][i][key]), 6)
                losses.append(loss)
            if int(r["living"]):
                diet = final["faudit"][i]
                winners.append(dict(mode=mode, **{k: r[k] for k in (
                    "seed", "root", "living", "births", "living_generation", "first_bite_s",
                    "food_plant", "food_meat")}, **{k: diet[k] for k in (
                    "food_microbe", "food_tile", "observed", "low_reserve", "missed_low_reserve")}))
    with (folder / "minute8_losses.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=losses[0] if losses else ["mode", "seed", "root"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(losses)
    with (folder / "living_roots.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=winners[0] if winners else ["mode", "seed", "root"], lineterminator="\n")
        writer.writeheader()
        writer.writerows(winners)
    with (folder / "persistence.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=results[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)


if __name__ == "__main__":
    main(Path(sys.argv[1]))

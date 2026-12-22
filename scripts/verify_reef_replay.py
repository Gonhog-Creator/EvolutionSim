"""Run independent open/closed reef replays from a single compiled test binary."""
import argparse
import json
import shutil
import os
from pathlib import Path
import subprocess
import tempfile

from compare_reef_trace import compare, read_trace

SEEDS = (42, 777, 2026)


def validate(path, minutes, closed):
    trace = read_trace(path)
    if len(trace) != len(SEEDS) * minutes * 3600:
        raise ValueError(f"{path}: incomplete trace for {minutes} minutes")
    for seed in SEEDS:
        for tick in range(1, minutes * 3600 + 1):
            if (seed, tick) not in trace:
                raise ValueError(f"{path}: missing seed {seed} tick {tick}")
    with path.open("rb") as stream:
        encoding = "utf-16" if stream.read(2) in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig"
    observations = {}
    complete = False
    with path.open(encoding=encoding, errors="replace") as stream:
        for line in stream:
            if line.startswith("test result: ok. 1 passed"):
                complete = True
            if not line.startswith(("reef,", "family,", "faudit,", "idle,")):
                continue
            fields = line.strip().split(",")
            if fields[1] == "seed":
                continue
            kind, seed, index = fields[0], int(fields[1]), int(fields[2])
            key = kind, seed, index
            if key in observations:
                raise ValueError(f"{path}: duplicate {key}")
            if kind == "reef":
                if len(fields) != 19:
                    raise ValueError(f"{path}: unexpected reef schema")
                living, born, deaths, imports = (int(fields[i]) for i in (3, 5, 7, 15))
                if closed and imports:
                    raise ValueError(f"{path}: closed run introduced animals")
                if living + deaths != 64 + born + imports:
                    raise ValueError(f"{path}: unbalanced population at {key}")
                del fields[13:15]  # mean and p95 timing vary across processes
            elif kind == "idle":
                if len(fields) != 19 or any(int(v) < 0 for v in fields[3:]):
                    raise ValueError(f"{path}: invalid idle source counts")
            elif kind == "faudit":
                if len(fields) != 17:
                    raise ValueError(f"{path}: unexpected faudit schema")
            elif len(fields) < 5:
                raise ValueError(f"{path}: truncated family record")
            observations[key] = fields[3:]
    expected = {(kind, seed, i) for seed in SEEDS
                for kind, count in (("reef", minutes), ("family", 64), ("faudit", 64), ("idle", 64))
                for i in range(1, count + 1)}
    if not complete or observations.keys() != expected:
        raise ValueError(f"{path}: incomplete trial or unexpected family IDs")
    return trace, observations


def check(a, b, minutes, closed):
    left, before = validate(a, minutes, closed)
    right, after = validate(b, minutes, closed)
    differences = compare(left, right)
    for (seed, field), tick in differences.items():
        print(f"seed {seed}: first {field} difference at tick {tick}")
    changed = sorted(key for key in before if before[key] != after[key])
    if changed:
        print(f"{len(changed)} differing summaries, first {changed[0]}")
    if differences or changed:
        return False
    print(f"Matched {len(left)} ticks and {len(before)} non-timing summaries")
    return True


def build():
    result = subprocess.run(
        ["cargo", "test", "--locked", "--release", "--lib", "--no-run",
         "--message-format=json-render-diagnostics"],
        stdout=subprocess.PIPE, text=True, encoding="utf8", check=True,
    )
    for line in result.stdout.splitlines():
        event = json.loads(line)
        if (event.get("reason") == "compiler-artifact"
                and event["target"]["name"] == "evolution_sim"
                and event.get("executable")):
            return Path(event["executable"])
    raise ValueError("Cargo did not return the evolution_sim library test binary")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="use an existing release test executable")
    parser.add_argument("--minutes", type=int, default=1)
    args = parser.parse_args()
    if args.minutes < 1 or (args.binary and not args.binary.is_file()):
        parser.error("provide a library test binary and a positive duration")
    root = Path("logs")
    root.mkdir(exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="replay-", dir=root))
    print(f"Replay logs: {folder}", flush=True)
    with tempfile.TemporaryDirectory(dir=folder) as scratch:
        return run_trials(parser, args, folder, Path(scratch))


def run_trials(parser, args, folder, scratch):
    # A concurrent Cargo build may replace the original between runs.
    try:
        binary = args.binary or build()
        snapshot = scratch / ("reef" + binary.suffix)
        shutil.copy2(binary, snapshot)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    ok = True
    for closed in (False, True):
        mode = "closed" if closed else "open"
        paths = [folder / f"{mode}-{i}.log" for i in (1, 2)]
        env = dict(os.environ, REEF_TRACE="1", REEF_CLOSED=str(int(closed)),
                   REEF_MINUTES=str(args.minutes))
        for path in paths:
            with path.open("xb") as log:
                result = subprocess.run([str(snapshot.resolve()), "reef_trial",
                                         "--ignored", "--nocapture"],
                                        env=env, stdout=log, stderr=subprocess.STDOUT)
            if result.returncode:
                parser.error(f"trial failed, see {path}")
        print(mode, flush=True)
        try:
            ok &= check(*paths, args.minutes, closed)
        except (ValueError, IndexError) as error:
            parser.error(str(error))
    return int(not ok)


if __name__ == "__main__":
    raise SystemExit(main())

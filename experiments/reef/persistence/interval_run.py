"""Run from scratch beside trial after applying both observers."""
import concurrent.futures
import json
import os
from pathlib import Path
import subprocess

SEEDS = (42,777,2026,7,99,31337,13,101,509,1024,4099,65537)
MODES = {"base":0, "fast":60, "slow":120, "closed":60}


def run(name):
    env = dict(os.environ, REEF_INTERVAL=str(MODES[name]), REEF_MINUTES="10",
               REEF_SEEDS=",".join(map(str, SEEDS)), REEF_BUDGET="1",
               REEF_CLOSED=str(int(name=="closed")))
    env.pop("REEF_TRACE", None)
    with Path(f"interval_{name}.log").open("wb") as f:
        subprocess.run([binary, "sim::tests::reef_trial", "--exact", "--ignored", "--nocapture"],
                       cwd="trial", env=env, stdout=f, stderr=subprocess.STDOUT, check=True)


if __name__ == "__main__":
    build = subprocess.check_output(["cargo","test","--release","--locked","--offline","--lib",
                                     "--no-run","--message-format=json"], cwd="trial")
    binary, = [a["executable"] for a in map(json.loads, build.splitlines())
               if a.get("executable") and a["profile"]["test"]]
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(run, MODES))

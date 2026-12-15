#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset OCEAN_REFUGE OCEAN_INTERVAL
src=experiments/ocean/main.rs
rustfmt --edition 2024 --check "$src"
rustc --edition 2024 -D warnings -O --test "$src" -o "$work/tests"
"$work/tests"
rustc --edition 2024 -D warnings -O "$src" -o "$work/ocean"
for n in 5000 10000; do "$work/ocean" bench "$n" 600; done
if [[ ${1:-} == --overnight ]]; then
  "$work/ocean" run 7 1 64 > "$work/sample"
  echo "refuge,interval_seconds,seed,$(head -1 "$work/sample")" > "$work/results.csv"
  for refuge in 1 8; do
    for seed in 7 42 91; do
      for interval in 0 10 300; do
        if [[ $interval == 300 && $refuge == 1 ]]; then continue; fi
        OCEAN_REFUGE=$refuge OCEAN_INTERVAL=$interval "$work/ocean" run "$seed" 240 64 > "$work/tank.csv"
        echo "$refuge,$interval,$seed,$(tail -1 "$work/tank.csv")" >> "$work/results.csv"
      done
    done
  done
  cat "$work/results.csv"
fi

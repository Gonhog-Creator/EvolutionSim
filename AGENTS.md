# Working on EvolutionSim

Check [who is working on what](roadmap.md#who-is-working-on-what) before you edit, and add your own row. For desktop ecology, start with [the active task](roadmap.md#resume-desktop-development), [the handoff](docs/ecology.md#microbial-founding-investigation) and [the baseline](experiments/reef/results.csv).

Read [the current plan](docs/ocean.md) and the relevant subsystem before changing a simulation rule. Keep the desktop game and standalone ocean experiment clearly distinguished in reports.

- Reproduce the problem with a seed and tick count. Preserve failing seeds.
- Use fixed simulation time. Camera, rendering and diagnostics may observe the world without consuming simulation randomness.
- Keep identity, family membership, species classification and neural inheritance distinct. Test capture and both restore paths when adding persistent state.
- Report balances, rejected mutations, and artificial caps. A tank replenished by new founders can hide extinction of every prior lineage.
- Inspect golden differences before proposing new baselines. Never rewrite an old migration fixture to pass a new test.

Run the relevant checks from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features --lib --tests
DETERMINISTIC_SOAK_MINUTES=3 ECOSYSTEM_STRESS_MINUTES=3 cargo test --locked --lib -- --ignored
bash scripts/check_ocean.sh
```

For a change to experimental ecology, use the additional `--overnight` flag on the last command and compare the final rows to [the baseline](experiments/ocean/results.csv). Explain deviations. Give desktop UI changes a manual smoke test and report any untested paths.

## Local development on Windows

Use `Play EvolutionSim.cmd` from the checkout for the desktop game. Keep saves in the project folder. For small coding or review jobs on a machine with the local models installed, prefer [the local agent](docs/local-agents.md) when delegation is authorized. Use scripts for repeatable checks and reserve hosted reasoning for complex tasks. Review generated diffs before applying. Never assume inference is available or send jobs to an external fallback.

# EvolutionSim review · e9f4def

Review base is codex/living-ocean-foundations. These are source findings and proposed regression tests. No simulation rules, fixtures or baselines changed.

## 1. Swimmer Lab · newborns can see a phantom target

[Lab::step](../src/lab.rs#L53) observes the reef on multiples of six. [Grazer::prepare](../experiments/ocean/model.rs#L135) evaluates brains on a different schedule, when (tick + ID) is divisible by six. A new [controller](../src/lab/control.rs#L209) starts with neighbors = None. Until the next observation, [update](../src/lab/control.rs#L252) interprets that as ordinary mode. Present eyes encode 1 and missing eyes 0. In reef mode those values mean maximum contrast and no contrast respectively. A false observation can affect later recurrent state.

**Regression case.** Seed 42, fixed controller, one eye, empty field of view. Insert ID 5 after tick 0 observation, then prepare at tick 1. Inspect inputs 22–25 before forwarding. Expect [0, -1, -1, -1] in reef mode and [1, 0, 0, 0] in ordinary mode. Repeat for an arriving founder. Keep the mode independent of sample availability. Test all six ID phases. Avoid calling observe again to initialize eyes because it also transfers reserve.

## 2. Persistent game · recurrent connection limit can be exceeded

[Adding an edge](../src/neat.rs#L900) checks the eight-edge cap. [Toggling](../src/neat.rs#L1047) checks feedforward cycles but enables dormant recurrent edges without checking capacity. The [birth path](../src/sim.rs#L985) runs both operations over successive generations.

**Regression case.** Disable one of eight recurrent edges, add a different recurrent edge, then re-enable the first without disabling any others. The count reaches nine. Use a deterministic toggle mask or a targeted unit fixture. Check the count at each enable, including multiple attempts in the same batch. Preserve RNG draw order and inspect golden differences. The existing randomized test starts minimal and need not visit this boundary.

The earlier main-branch save cache issue is already addressed here. [The derived order is skipped](../src/neat.rs#L218) and a legacy cache test exists. Keep that coverage.

## 3. Standalone ocean · separate population recovery from family survival

I checked the 15 committed [eight-hour rows](../experiments/ocean/results.csv). Founders plus births minus deaths equals live population in every row. With a founder attempt every 10 seconds all six tanks ended populated and **zero** retained an original family. With refuge 8 and arrivals disabled, seeds 7, 42 and 91 ended with 56, 10 and 0 survivors. These are standalone results. They do not establish survival rates for neural swimmers or the persistent game.

Keep original-family survivors beside total population in any UI revision. Record the first tick of original-family extinction in future trials. Endpoint counts cannot tell players when replacement occurred.

## 4. Test coverage for the working branch

[Ocean checks](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/50658189031) and [Desktop playtest](https://github.com/Gonhog-Creator/EvolutionSim/actions/runs/50658189029) passed on this revision. The former tests the standalone model and the latter builds release binaries. Neither runs the Lab contact test. [CI](../.github/workflows/ci.yml) targets main and master for push and PR events. Add a library test job for PRs targeting the working branch, including the two cases above.

Local verification covered CSV accounting and the six controller phases. Rust and Cargo were unavailable. No live seed run, desktop smoke test or golden regeneration was performed.

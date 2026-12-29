# Can a family survive the night?

The original CLI experiment below uses uniform bodies and rhythm alone. See [desktop results](#desktop-neural-trials) for inherited anatomy and neural control.

Fifteen runs, each beginning with 64 swimmers and lasting 28,800 simulated seconds. We varied the living microbial biomass protected in each patch and the time between attempts to form new swimmers from that biomass. All runs started with the same three seeds in the order 7, 42, 91. [Final observations](../experiments/ocean/results.csv) include all failures.

| Protected biomass | Founder attempts | Living swimmers at 8 h | From initial families | Living families | Highest generation ever |
|---|---|---|---|---|---|
| 1 | Off | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 4 / 7 / 4 |
| 1 | Every 10 s | 7 / 7 / 25 | 0 / 0 / 0 | 4 / 5 / 10 | 11 / 12 / 6 |
| 8 | Off | 56 / 10 / 0 | 56 / 10 / 0 | 1 / 1 / 0 | 385 / 357 / 7 |
| 8 | Every 10 s | 41 / 33 / 42 | 0 / 0 / 0 | 10 / 10 / 8 | 45 / 35 / 32 |
| 8 | Every 300 s | 31 / 23 / 60 | 30 / 22 / 0 | 2 / 2 / 2 | 381 / 375 / 235 |

**Seed 91 is worth replaying.** With stronger protection and no additional founders, the population ended after 75 births. Occasional founders yielded 60 living swimmers after eight hours. Every one belonged to a newer family. In seeds 7 and 42, almost every surviving swimmer came from the initial population under the same rule.

Recurring founders can both rescue a world and conceal failed inheritance. A protected reservoir gives producers room to recover after grazing. The threshold also changes when founders can form. These trials cannot separate all effects, and three seeds cannot establish a universal optimum. High generation counts alone say little about adaptation. Track whether descendants outperform ancestors in the same habitat, with shuffled controllers and inactive joints as controls.

**The first families go early.** `initial_lost_second` in the results says when the last descendant of the first 64 died. It is empty while one lives. In 11 of 15 runs that came within 13 minutes of the eight hours, and with attempts every 10 seconds always within 11. A tank that looks healthy at the end has mostly been full of strangers since the first minutes.

## Reproduce

Run from the project root in PowerShell with Rust installed.

```powershell
rustc --edition 2024 -O experiments/ocean/main.rs -o ocean.exe
$env:OCEAN_REFUGE = "8"
$env:OCEAN_INTERVAL = "300"
.\ocean.exe run 91 240 64 > recovery.csv
.\ocean.exe run 91 240 64 closed > control.csv
.\ocean.exe bench 10000 600
```

On Linux or macOS use `bash scripts/check_ocean.sh --overnight`. A day lasts 120 seconds. Run arguments are seed, days and initial population. The optional closed flag disables new founders only. Gas and donor exchange continue. Default refuge is 1 and interval is 10 seconds. Zero disables founder attempts. The CSV gives cumulative events and a sample every day. An empty final population and a temporary crash are different outcomes. Reproduction is deterministic on the tested build. Floating-point trajectories can diverge on other platforms.

## What runs

Three rigid links move through directional drag. Two joint drives inherit amplitudes, frequency and phase difference with mutation. The mouth must reach a shifting food zone. Maintenance, muscle use and work consume reserves. Each child receives 0.6 from a mature parent. New founders withdraw the same amount from producers. Death returns remaining reserves to detritus. The experiment checks population identity and carbon, phosphorus and oxygen budgets every simulated day. Rates and units are illustrative.

Each patch begins with 12 producer units. The refuge represents inaccessible biomass. The world wraps and grows with initial population. Patches exchange gases with an external reservoir. There is no diffusion between patches. Grazers compete in iteration order, a potential advantage for incumbents. The population cap is twice the initial count. The next experiments should randomize access reproducibly and replace the hard refuge with crevices and spatial refuges.

## Throughput

An optimized single-process run in this workspace took 2.24 ms per tick at 5,000 and 4.20 ms at 10,000 over 600 ticks. Each 60 Hz tick includes two mechanical substeps. This ten-second window ends before maturity. No rendering, neural networks, body collisions, sensing, or interactive history are included. Use the [scale plan](scale.md) before setting a desktop population limit.

## Desktop lab and scale

The desktop lab and CLI share the step function in [model.rs](../experiments/ocean/model.rs). Desktop defaults are seed 42, 36 swimmers, refuge 8 and a founder attempt every 10 seconds. Use the same starting count when comparing treatments because it also sets the tank area. The CLI defaults to refuge 1. Setting OCEAN_REFUGE=8 matches the refuge parameter only. Its uniform rods and rhythm-only controller preserve the reference experiment.

A second optimized CLI sample over 600 ticks measured 2.18, 4.04 and 42.92 ms per tick at 5,000, 10,000 and 100,000 initial swimmers respectively. These are short throughput measurements on a shared machine. At 100,000 the model alone exceeds the 16.67 ms budget for real-time 60 Hz simulation. The desktop offers up to 10,000 initial swimmers and caps live animals at twice the starting count.

At low magnification, marks show body orientation. Zoom follows the selected animal across periodic boundaries and culls distant bodies before joint rendering. Camera changes never affect the physics. The lab stops scheduling additional steps once it has spent 10 ms stepping in a frame. A single step can exceed that budget. Under load the lab discards excess wall time and flags the slowdown. Compare experiments at equal simulated times.

## Desktop neural trials

Reproduce with `cargo test --locked --lib lab::tests::compare_controllers -- --ignored --nocapture`. The output prepends starting population, seed, founder interval in seconds, mode and ms/tick to the CLI data columns. Elapsed times exclude scene creation, rendering and UI. The sample below used a shared Linux workspace with nine available logical CPUs and an optimized development build. The brain runs at 10 Hz per animal with the updates staggered. Physics runs at 120 Hz. Above 1,023 animals, Rayon can split sensing and swimming across workers. Feeding and reproduction stay ordered.

| Initial animals | Mixed | Fixed | NEAT | Rhythm only |
|---|---:|---:|---:|---:|
| 5,000 | 1.73 ms | 2.03 ms | 2.20 ms | 1.01 ms |
| 10,000 | 3.01 ms | 3.09 ms | 3.14 ms | 1.81 ms |

These 600-tick samples use seed 42 with the first extra founder attempt at the end. They exclude offspring and growing NEAT topologies. Treat small timing differences as noise. Frame rate and sustained overnight performance remain unmeasured.

### Survival after 20 simulated minutes

Each mixed run started with 64 swimmers. Entries show the remaining population by seed. The original founding families were extinct in **all nine** runs. A founder attempt at exactly 1,200 seconds can contribute the only survivor. Record the ages and births before interpreting the final count.

| Founder attempts | Seed 7 | Seed 42 | Seed 91 |
|---|---:|---:|---:|
| Off | 0 | 0 | 0 |
| Every 10 seconds | 31 | 45 | 33 |
| Every 300 seconds | 1 | 1 | 26 |

With seed 42 and 10-second attempts, mixed, fixed, NEAT and rhythm-only runs ended with 45, 23, 35 and 46 swimmers. Matching founder bodies across treatments still allows later births and food consumption to diverge. One seed cannot rank controllers. Family 88 in the mixed tank produced swimmer 488 at generation 10. Compared with its founder it gained a fourth eye and lost its tail fin pair. A controlled replay would be needed to attribute survival to those changes.

Next, measure food encounters and the energy needed to mature by family, and compare siblings with identical bodies and different controllers. Increasing founder supply alone can hide the loss of inherited adaptations.

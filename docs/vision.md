# Seeing a swimmer

## Try it

From Home open **Swimmer Lab → Size / restart…**. Choose 64 swimmers, seed 42, Mixed controllers, a founder attempt every 10 seconds and **Reef vision and contact bites**. Start the experiment. A restart replaces this session. Returning Home suspends it. Quitting discards it.

1. Select a swimmer and open **Camouflage and sight**. A new founder has a single gray value on both sides. Follow a descendant to compare its back and belly with the founder.
2. Switch between **Family**, **Back** and **Belly**. The last two show surface reflectance. The eye bars show the strongest nearby swimmer signal for each eye. These are different quantities. The camera and overlays never change detection.
3. Watch the bite counter and reserve transfer. Try the same seed with new arrivals off. Surviving immigrants can mask the extinction of all initial families.

**New Ocean** is the persistent game. It still has at most two directional eyes, nearest targets, a proximity cue and a color contrast cue against the terrain. The movement channel is zero. Blending into the terrain does not remove the proximity cue. Neither the lab experiment nor its data changes existing save files.

## What an eye can see

An observer above a swimmer sees more of its back against the bed. An observer underneath sees more of the belly against surface light. Reflected brightness depends on illumination as well as pigment. A white belly can still cast a silhouette. [Aquatic prey use countershading camouflage to match the visual background](https://academic.oup.com/beheco/article-abstract/28/5/1314/3943833) motivates the background comparison. The coefficients are game parameters without physical units.

The lab estimates viewing angle from planar displacement and an independent fixed height drawn at birth in the interval from −0.8 to +0.8. No animal can yet dive or roll. The scene has two uniform backgrounds. There is no occlusion, spectral color, pattern recognition or retinal image. Cosmetic markings do not influence detection.

Every sixth physics tick (10 times per simulated second), a wrapped grid gathers candidates within five units. Each of one to four cones retains its strongest signal. Water haze attenuates contrast with distance. At night signal amplitude drops to 18%. Fixed networks and NEAT receive per-eye strengths in slots 22–25, with −1 for absent eyes. Near and far food probes remain separate. Ordinary lab mode retains the eye presence flags.

A mouth must get close to a visible swimmer whose trunk is narrower than the mouth. This reflex also works in rhythm-only mode. No controller gets automatic pursuit. A bite moves up to 0.012 reserve units times signal, bounded by half the target's reserve and the consumer's available room below 2. Competing contacts resolve in population order. No direct fitness score rewards a particular color.

## Isolate the selection pressure

The standalone experiment uses the same optical calculation with virtual observers. It holds population at 512, samples steep views above and below and gives more visible candidates fewer opportunities to reproduce. Blank founders start with equal back and belly values. Each side mutates independently with equal rules, clamped to [0, 1]. There is no swimming, food or founder immigration in this test.

From the repo root run the batch study, or build a local interactive page with Python and Rust.

```sh
rustc --edition 2024 -O -D warnings experiments/vision/main.rs -o study
./study
rustup target add wasm32-unknown-unknown
python3 experiments/vision/build.py
```

Open EvolutionSim-Optics.html locally. Reverse the light after a gradient has evolved. Then reset and disable predation to see how much variation remains through drift.

Across seeds 1–32 at generation 150, the means were

| Condition | Back | Belly | Runs with lighter mean belly |
|---|---:|---:|---:|
| Bright surface | 0.218 | 0.834 | 32/32 |
| Bright bed | 0.839 | 0.217 | 0/32 |
| Equal lighting | 0.842 | 0.841 | 17/32 |
| No predation | 0.478 | 0.498 | 15/32 |

Reversal checks that the model responds to light direction. It does not show that free swimmers have enough encounters to evolve the same pattern.

## Live Swimmer Lab

Run the contact test and optional benchmark with

```sh
cargo test --locked --lib lab::vision::tests -- --include-ignored --nocapture
```

Mixed controllers, 64 starting animals, capacity 128, refuge 8, new founder attempts every 10 seconds. Each run covers 72,000 ticks (20 simulated minutes). The light-belly column counts living descendants, excluding generation zero. Relatives share traits, so these are not independent trials.

| Seed | Alive | Living families | Alive from original families | Births | Bites | Reserve moved | Lighter belly |
|---|---:|---:|---:|---:|---:|---:|---:|
| 7 | 50 | 10 | 0 | 458 | 892 | 3.524 | 29/43 |
| 42 | 47 | 11 | 0 | 440 | 1,290 | 4.739 | 16/43 |
| 91 | 58 | 9 | 0 | 438 | 2,488 | 7.667 | 35/52 |

All three lost every initial family. Total bite transfers were about 0.5–1.2% of the amount eaten from microbes. A stable population count would hide both the turnover and weak dependence on predation. The largest relative balance error was 2.36 × 10⁻¹³. Pigment mutations clamp at the endpoints without rejection. These trials do not count rejected neural mutations.

In short 600-tick runs with seed 42 and reef vision enabled, 5,000 starters averaged 2.285 ms per tick and 10,000 averaged 4.104 ms on a shared Linux AMD EPYC 9V74 worker. This measures simulation only in the optimized test profile. No births happened during those ten simulated seconds. These numbers cannot predict interactive frame rate or overnight performance.

### Does reversing the light reverse live camouflage?

[128 live tank results](../experiments/vision/paired.csv) from a local comparison harness using the same 64-animal settings. For each seed 1–64, repeat the trial with sky and bed values exchanged in Reef::observe. Only the visual background and illumination change. Microbial cycles remain the same. This switch is not a desktop control. At the end, exclude generation zero, average belly minus back within each living root family with descendants, then give each such family equal weight within its tank.

| Final measure | Bright surface | Bright bed |
|---|---:|---:|
| Mean difference in reflectance | −0.0063 | −0.0089 |
| Tanks with a positive difference | 21/64 | 26/64 |
| Tanks retaining any initial family | 2/64 | 7/64 |

The paired shift was +0.0026 with a standard error of 0.0046 across seeds. Only 35 of 64 pairs shifted in the predicted direction. The maximum balance error was below 8 × 10⁻¹³. This is weak evidence at best for directional selection in the tank. The next useful comparison is lifetime food acquisition and reproduction by birth cohort, with matched founder intervals and a control without bites. Determine how long families survive and how often prey encounter an observer above or below before changing visual sensitivity.

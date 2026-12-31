# What would prove an overnight ocean works?

[Roadmap](../../roadmap.md#resume-desktop-development) · [Previous evidence](evidence.md) · [Resource tests](science.md) · [Runtime budgets](performance.md)

Use three separate verdicts. **Reliable** means a player can leave a running machine and recover an advancing ocean. **Self-sustaining** means established descendants can keep reproducing when new origins are removed. **Diversifying** means multiple inherited ways of living persist and provide a measurable advantage under different conditions. An ocean may pass any one and fail the others.

These are proposed engineering and design gates. Freeze them in the run manifest before balancing. They are not biological constants. Publish negative findings. Never adjust a test, seed list or cutoff to rescue a result.

## Reproduce the short baseline

From a clean checkout and shell, build once, then run one job at a time. These commands are for Bash. In PowerShell set the same variables only in the child process. Check [the constructor](../../src/testing.rs), [the actual desktop preset](../../src/ui/menu.rs) and [life_trial](../../src/life_trial.rs) if flags change. A launcher should eventually consume one serialized preset shared by the menu, preview and runner.

```bash
set -eu
git rev-parse HEAD
rustc -Vv
cargo test --locked --release --lib --no-run
out=$(mktemp -d)
echo "$out"
(
  unset SHAPE YOUNG SIZES SINK BLOBS SQUEEZE GIVEN SWALLOW FORMS SETTLED BARE
  unset GAIT ORPHANS AIR FOSTER CELLS PEACE CLOSE LINKS NATURAL TARGET
  export FIRST_SEA=1 JOINTED=1 ENERGY=1 WARMTH=1 CURRENTS=1 TIDES=1
  export MICROBES=1 COLONIES=1 ENGULF=1 PLANKTON=1 MINERALS=1
  export ROOTS=1 CLING=1 DISSOLVED=0
  export SEED=4101 MINUTES=40
  for arm in open cutoff
  do
    if [ "$arm" = cutoff ]
    then
      export CLOSE=20
    fi
    cargo test --locked --release --lib life_trial::life_trial -- \
      --exact --ignored --nocapture > "$out/$arm.log" 2>&1
    grep -q '^minute,4101,40,' "$out/$arm.log"
  done
  python scripts/family_luck.py "$out/open.log" "$out/cutoff.log" > "$out/families.csv"
  unset CLOSE
  export WARM=10 CROWD=0
  env SECONDS=30 cargo test --locked --release --lib crowd_trial::crowd_trial -- \
    --exact --ignored --nocapture > "$out/cost.log" 2>&1
  grep '^count,animals,' "$out/cost.log"
)
```

This is a smoke pair on an already explored seed. Inspect the header, actual flags, row count, final tick, ledger and failures. A filter matching zero Rust tests can return success. `CLOSE=20` is applied at the beginning of minute 21. It suppresses both colony-to-animal and colony-to-plant founding. It leaves microbial respawn, existing plants, spores, reproduction and external fluxes in play. Keep this historical combined control. Add independent switches for the next trial. The crowd test changes the cap. Never use its population to score ecology. [check_ocean.sh](../../scripts/check_ocean.sh) with `--overnight` exercises the separate model.

## RUN-1 · A bounded desktop runner

**Available for desktop experiments, 31 December.** Use [the foraging lab](../../experiments/forage/README.md) and [its original measurements](../../experiments/forage/results.md) for fixed-tick comparisons. It reuses the desktop schedule, checks the existing ledger every tick, keeps the living census, streams completed lives and tracks both parents. Compare open founding, closed animal founding and the combined cutoff separately. Reuse the runner for stage B. [The two-hour pilot](../../experiments/forage/founding.md) covers three of the proposed development seeds. Keep the confirmation seeds untouched.

**Still open.** The observer samples phase boundaries. It cannot yet recover individual cause codes, every rejected mutation, all body and brain sources, a complete world hash or a restorable checkpoint. Its active maps are bounded by current lives and the current window. The engine and offline reports have their own memory costs. Compare the interactive reference, measure memory and saves over time, and verify continuation before treating the overnight gates as passed.

Do not scale the current diagnostic to 8.64 million ticks unchanged. [life_trial](../../src/life_trial.rs) stores every life, clones genomes and marks **all historical entries** dead before marking living ones each tick. Its timer encloses `app.update()` and excludes much of that observer work. This can make the observer progressively slower while its printed time still looks healthy.

1. Use the real desktop fixed schedule, preset builder, startup settling and commands, retaining the same update order. Compare against an interactive reference before using a headless app. Bind each flag explicitly. The reference medium sea is 160 × 120. Store actual values after creation. Keep analysis code independent of the simulation random stream.
2. Maintain an active map keyed by stable individual ID. Record births, transfers and terminal events once at their authoritative sites. Finalize a life on death and stream its compact summary. No loop over past lives. Track all origins and paying-parent branches, archive sampled genomes and controllers at fixed milestones, and keep a deterministic bounded sample of ordinary lives, including failures.
3. Track the current clock in integer ticks. Flush window aggregates every simulated minute and at shutdown. Keep rolling counters and a short event ring. Store raw per-tick details only around sampled incidents or the first divergence. Record dropped records, sampling rate, telemetry bytes, queue high-water mark and elapsed time for the whole process.
4. Make physical state, scientific diagnostics and presentation three consumers of a common sequence of transactions. Record authoritative founder information at creation. [remember_founders](../../src/ui/ancestry.rs) currently observes additions during Update. A founder that appears and dies between render updates needs a regression case. The same observation should survive a headless run.
5. Reconcile the existing [fixed-step ledger](../../src/ledger.rs) at full cadence in correctness runs. Keep timing runs labeled if the ledger is off. A mismatch, nonfinite value, discontinuous tick, illegal mass, silent overwrite or missing terminal record fails that run. Preserve a small reproducer, prefix log, manifest and last known-good checkpoint.

### Minimum data contract

| Record | Required fields |
|---|---|
| Run | Build SHA and dirty flag, ruleset and save versions, seed, full preset including arrival flags, actual dimensions, cap, clock, settling, mode, CPU/GPU, OS, thread count, build flags, start and stop reason. |
| Checkpoint | World, branch, parent checkpoint, tick, cumulative active and suspended wall time, byte count, checksum, preset identity, last event sequence and verification status. |
| Origin and birth | Stable child and both body parents, paying root, cell root and division depth if known, brain source(s), imported or local origin, tick, tile, branch, genome and controller reference, tissue and reserve transfers, rejected mutation/cap counts. |
| Window | Tick range, region and branch, live animal-seconds, births, first reproductions, deaths by proximate cause, independent new origins by type, time empty, stocks and signed fluxes, energy by food source, actual work, cap time and refused attempts. |
| Incident | Stable event key, kind, tick, location, actor and target if any, before and after values with units, direct cause code if available, parent event, intervention flag, available evidence and checkpoint. |
| Runtime | Fixed ticks, displayed frames, wall interval, clipped time, per-system CPU, GPU frame, p50/p95/p99 stalls, peak and ending resident memory, entity counts including dead, history length, save latency and disk growth. |

Sort ties by stable ID, then event type and within-tick sequence. Include world and branch in every key. Preserve missing ancestry as unknown. A paying root, genetic contribution from a mate, species label and brain ancestry answer four different questions. Record direct parentage before attempting a probabilistic genetic ancestry statistic.

## SAVE-2 · The morning must survive a restart

The [v11 implementation](../../src/save.rs) already records RNG and much world state and uses temporary files. Its rotating names are shared. [Shipped defaults](../../assets/config/settings.ron) use three slots and 300 **simulation** seconds between saves. At sustained 5× that is about one write per wall minute and 480 attempts over eight hours. The slots alone cannot reconstruct the night.

- Add world-local rotation and a protected pre-night bookmark. Use a unique world ID even for identical seeds. Isolate copies, named saves, autosaves, recovery and experiments. Verify the new snapshot before publishing its index. On a partial write retain the previous verified file. Mark failed attempts in the next recap even if the live toast expired.
- Compare uninterrupted against both capture paths and both restore paths at identical ticks. Start at tick 3,000 plus 3,000 further ticks. Repeat just before a field cadence boundary, after founding, with fruit, spores, partial carcasses, juvenile tissue, an active recurrent brain, an opened passage and a pending player action. Exercise the real menu and the direct test restore.
- Canonicalize stable IDs, relationships, grid fields, physical poses, velocities, neural state and latches, memories remapped from transient handles, difficulty flags, species assignments, innovation history, timers and RNG state. Compare exact values on a pinned build and platform. Separately verify journal identity and presentation. Exclude wall time, camera and timings from the physical digest. On mismatch print first tick, subsystem, stable ID and field. Never equate a population match with a replay.
- Repeat with one, three and ten times speed, mixed frame groupings, pinned/unpinned, map layers on/off, no UI, Watch, background, save/resume and any new 5× mode. Confirm observation consumes no simulation RNG. Do not promise bitwise identity across different architectures without data.
- Inject full disk, interruption between write and rename, truncated latest snapshot, stale index, opening a second ocean and return from sleep. Restore exactly to the last verified tick. Explain the gap. A loaded historical checkpoint opens as a copy when trying an intervention. No user save is a test fixture.

## NIGHT-1 · Distinguish wall time from model time

At 60 Hz, eight simulated hours are **1,728,000 ticks** or 240 light cycles. Eight **wall** hours at sustained 5× are **8,640,000 ticks**, 40 simulated hours, 1,200 cycles. Tenfold would double those figures. Measure completed ticks. Never extrapolate generations from a fixed lifespan. A sleeping machine normally advances no ticks. Keep sleep visible in the report and avoid fabricated catch-up.

| Stage | Workload | Decision |
|---|---|---|
| A. Smoke | Seed 4101, plus a low-count and high-count historical seed (4102, 4103). Use 40 minutes, open and combined cutoff. Check short save parity first. | Require a reproducible starting point and an explanation of any change from old tables. These are debugging seeds. |
| B. Characterization | Proposed development seeds 61001–61008. Pair open, animal founding off after minute 20, and combined cutoff after minute 20. Run 2 simulated hours first. Add a separate cell-respawn-off control with the same cutoff if cell immigration dominates. | Establish cost, variance, time to first breeding and frequency of extinction. Separate interventions instead of conflating plant loss with animal loss. Freeze the confirmatory design. |
| C. Confirmation | Reserve fresh seeds 62001–62016, checking for previous use. Use the same preset, open versus animal-only cutoff, both 8 simulated hours. Pair by seed and initial state. No falls, wall opening or transfers. | Publish all 32 endpoints and windows including zeroes. Model-time requirement alone is 55,296,000 ticks. At an illustrative 2 ms/tick this is 30.72 serial compute hours before logging. Schedule in resumable batches. |
| D. Desktop | Separate 8-wall-hour sessions in normal Watch, unfocused and truly minimized modes on a named reference computer. Test 1× and the highest supported stable speed. Test quit/reload and induced interruption separately. | Report real active throughput by hour, stall distribution, recovery, memory, save time, disk use and any OS throttling. A headless pass cannot substitute. |
| E. Generalization | Freeze rules. Repeat on Terraces and Chimneys with new seeds. In matched copies separately open a passage, send animals, or add a paid food fall. | Label interventions, arrivals and replacement. Keep spontaneous evolution findings separate from assisted outcomes. |

Before C, mark holdouts used in a manifest. If a rule changes after looking at C, those seeds become development data. Use the seed as the experimental unit. Show all paired values, median and spread, effect size and paired uncertainty. For a binary pass show the numerator, denominator and Wilson interval. Do not treat a million related animals as a million independent trials. Prespecify one primary endpoint per mechanism, the analysis window and how many comparisons will be made. Rerun failures for diagnosis while keeping the original row.

## NIGHT-2 · Evidence for increasingly strong claims

### 1. Persistence

At minute 20 mark all living animals. For each birth record whether it descends from that cohort through the paying line and, separately, either parent. Track how many independent branches produce a reproducing descendant. An imported animal can later have resident children. Preserve that origin tag. An animal with no descendants at the cutoff can still found a successful branch afterward.

**Proposed product bar.** At least 12/16 animal-cutoff oceans finish with that cohort represented, no final-hour empty window, and a post-cutoff descendant reproducing in the final hour. Publish time to first extinction and longest gap for every arm. Open tanks that recover through fresh origins have a legitimate story called recovery. Do not score it as continuous descent. Also report plant and cell survival and effective population bottlenecks. Flag any run where technical limits refuse more than 1% of otherwise eligible births and repeat with headroom.

### 2. Ecological differentiation

Build realized income vectors from **retained** energy by source, separating producer types, cells, buds, carrion, kills and permitted dissolved food. Give intercepted prey credited to the strike and later bites from its remains separate events. Avoid counting overflow or waste as retained. Track exposure, available stocks, active work and habitat use alongside each vector.

For each preregistered 30-minute window report effective numbers $D_2=1/\sum_i p_i^2$ separately for paying roots, body bins and feeding strategies. State what $p_i$ counts each time. Empty is undefined, with an extinction flag. Compare branch diets with overlap $O_{ab}=\sum_s\min(p_{as},p_{bs})$. Zero is disjoint and one is identical. Compare within matching opportunity sets, including time of day and availability. One family with two branches can qualify. Ten families eating alike do not qualify.

**Proposed candidate bar.** During three consecutive windows in the final two hours, two branches each provide ≥10% of living animal-seconds, have a different largest energy source, overlap ≤0.60 and each produce a child that subsequently reproduces by the endpoint. Resolve branches by fixed ancestry at the start of the analysis, or define a reproducible earlier split in the protocol. Use a distinct “insufficient history” outcome for a late birth. Report counts across all 16 worlds. Use 8/16 as an initial design target, then seek independent confirmation. Check sensitivity at 5% and 15% exposure without changing the primary result.

This deliberately misses some real niches. A night feeder and a day feeder may eat the same food. Predefine a separate temporal or spatial hypothesis with matched access, reproduction and counterfactual tests before using that label.

### 3. Adaptive behavior

Archive founders, intermediate branches, endpoint winners and matched failures. In a copy give comparable bodies the same age, reserve fraction, orientation distribution, competitors, initial controller-state policy and access. Counterbalance starting side and flow. First test in the same environment, then transplant across two habitats. Compare inherited and shuffled/muted controls at matched cost. Preserve original histories.

| Claim | Required comparison | Misleading shortcut |
|---|---|---|
| Active food search | Measure displacement relative to water, encounter rate and net gain against passive tracers, matched random turns and shuffled scent. Invert the gradient. | A positive motor command or a bright patch nearby. |
| Night migration | Compare phase-specific movement after subtracting flow, then shift the light phase while holding tide phase. Look for a return advantage. | Depth changes in a rising tide. |
| Scavenging | Repeat approaches and credit from already-dead tissue versus identical hidden or inaccessible opportunities. Count arrivals before decay. | Being near a carcass, or a kill followed by a second bite. |
| Effective memory | Reset or scramble recurrent state at matched sensor history and energy charge. Test delayed reward on unfamiliar patches. | More neurons, a latch or a recurrent link. |
| Signalling | Shuffle signal location or sender while preserving density and emission cost. Measure change in receiver choice and both parties’ descendants. | Alignment caused by a common current or shared food. |
| Camouflage | Compare detection, attack, survival and descendants with identical behavior, alternative pigment, inverted illumination and a no-vision control. | A skin looks convincingly countershaded to the player. |

Use young that themselves reproduce as the primary fitness outcome over a fixed horizon. Report delays, censored births and zero returns. A trait that transfers with inherited state and improves performance in one habitat supports adaptation. A difference that vanishes in common conditions suggests environment or history. An isolated ablation can disrupt the entire controller. Match side effects and test reversibility.

### 4. Coexistence and new functions

For two candidate strategies, establish each as resident in a matching copy, introduce the other at low frequency by equal-biomass replacement and reverse the roles. Use matched resident-only disturbances and multiple entry times. Freeze new mutation for a short ecological assay, then repeat with evolution on. Track early per-capita growth while rare, extinction probability, recovery and multiple generations. Report extinct invaders explicitly. Do not hide zeros with a pseudocount. Both recovering when rare supports stabilization in that setting. It does not prove permanent coexistence in a larger changing web.

For a proposed arms race, compare past, contemporary and later opponents across generations with common conditions. For a novel function, replay the closest archived predecessor and descendant, remove or revert the candidate change, restore it and test on unseen maps. Count sustained functions acquired and lost per generation, dependence on other organisms and novelty above a matched neutral baseline. A plateau, simplification or loss can be the honest outcome. No finite soak certifies open-ended evolution.

**Reading behind the gates.** [Grainger, Levine and Gilbert](https://pubmed.ncbi.nlm.nih.gov/31300168/) motivate growth when rare. [Limits of coexistence tests](https://doi.org/10.1111/brv.70079) caution against generalizing it. [Jost](https://pubmed.ncbi.nlm.nih.gov/18027744/) motivates effective numbers. [Lenski and colleagues](https://www.nature.com/articles/nature01568) motivate historical reconstruction of complex functions. [Dolson and colleagues, MODES](https://pubmed.ncbi.nlm.nih.gov/30933626/) distinguish change, novelty, complexity and ecological potential. Use the published definitions when comparing results directly with those papers. The gates here adapt their ideas to the game.

## Required end-of-run report

Publish the manifest, checksums, event schema, script version, per-seed table, excluded-record reasons, first failure and a link to a reproducible checkpoint or compact trace. Give separate verdicts for uptime, continuity, selection, differentiated income, behavior and stability. For each include **supported**, **contradicted** or **unresolved** and the cheapest next discriminating test. The player-facing equivalent is the [morning report](play.md#the-morning-report).

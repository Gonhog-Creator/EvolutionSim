# Rules that leave room for different lives

[Roadmap](../../roadmap.md#resume-desktop-development) · [Evidence](evidence.md) · [How to test a claim](overnight.md) · [What a player sees](play.md)

**Design target.** A player can explain why two descendants of the same colony make a living in different places. An experiment can show whether their differences are inherited and useful. Every proposed equation below is a candidate for the **simulated world**. Retain the current build as a control. Introduce one mechanism per trial and keep an experiment off by default until it earns a place.

**FEED-2 update.** The [single-parameter trials](../../experiments/niches/results.md#change-one-setting-keep-the-same-animal) separate the cost of higher metabolism from the rest of an inherited body. Test [where food stops reaching the mouth](niches.md#next-ecology-experiment) before changing supply, adding chemistry or introducing new feeding traits.

## One clock and one explicit conversion table

**CLOCK-1.** At 60 Hz [the stroke](../../src/jointed.rs) uses two steps of [1/120 s](../../experiments/ocean/swimmer.rs). [Settings](../../src/ui/settings.rs) can set 10–120 fixed updates/s. In an uninterrupted second the nominal stroke integrates 0.5 s at 30 Hz and 2 s at 120 Hz, while other systems use elapsed time. Check age, work, buoyancy, pressure, injury, neural recurrence, mutation opportunities and the water schedules. First reproduce in a still tank with one fixed brain and the same input sequence. Preserve the failing save.

- Keep a versioned 60 Hz biological step for the reference ocean. Convert the user control to display rate or a throughput goal. Warn on old preferences and record the original setting. Run more complete ticks for acceleration. If variable physics frequency is later essential, show convergence before offering it.
- Drive time of day, tides, sampling and events from integer ticks. Preserve fractional phases and pending events across saves. Use a separate wall clock for the interface. A 120-second light cycle is a design scale. Report days, elapsed model time **and** generations independently.
- [Water](../../src/world.rs) declares `DX = 1.0` in metres. [Currents](../../src/currents.rs) and [rock heat](../../src/heat.rs) use `0.04 × 20 / 14.4 ≈ 0.0556 m` per tile. A mismatch of 18 in length becomes 324 in a diffusion coefficient expressed per cell squared. A coefficient fitted in tiles may already absorb this. Trace each use before replacing a number.
- Write one versioned table of units. Give each quantity a storage unit, world-to-physical conversion, time base, source, calibration target, uncertainty and valid range. Explicitly define a representative thickness or keep two-dimensional areal stocks. Without that convention a concentration cannot be charged as a mass per tile. Retain model units where no defensible conversion exists.

| Quantity | Starting convention | Minimum calibration check |
|---|---|---|
| Distance and speed | 20 world units per tile. Use the swimming reference for body lengths and label any different landscape scale. | Move a passive tracer one tile. Compare elapsed ticks, plotted distance and reported cm/s. |
| Light | Eight relative bands. Normalize against a declared reference irradiance for a percent display. | A covered tile is darker. At fixed noon, a deeper open tile receives less in each absorbing band. |
| Temperature and oxygen | °C and modeled mg/L. Saturation is a separate ratio to the implemented local equilibrium. | A colder and warmer surface patch approach their corresponding equilibria. Expose assumed salinity and pressure. |
| Minerals, live producers, loose matter | Separate model amounts per tile. The mineral store has a ceiling. Living biomass has no such percent denominator. | An isolated loose-only patch never registers as strainable plankton. Check release at the ceiling. |
| Animal energy | Stored model energy, tissue, work, losses and external inputs. | Parent debit equals newborn transfers plus cost. Death draws down reserve and tissue once. Keep mass and usable energy in separate books. |

Use **measured**, **derived**, **fitted**, **accelerated** and **assumed** in the field guide. For instance, `VIGOR = 30` is a calibration choice in [FOOD-11](../research/food-chain.md#as-fertile-as-a-coast), and the rock surface heat exchange includes day compression. Validate model ratios first, including travel time / food lifetime, encounter time / starvation time, turnover / daylight and oxygen demand / resupply. A centimeter-scale animal and a microbial patch do not automatically share resolved physics.

## WATER-2 · Give every change a source

Start with [WorldGrid::measured_step](../../src/world.rs), [plankton::live](../../src/plankton.rs), [currents](../../src/currents.rs), [heat](../../src/heat.rs), [cells](../../src/microbes.rs), [plant transfers](../../src/plants.rs), [carcasses](../../src/carcass.rs) and [Ledger](../../src/ledger.rs). Ten audited stores are useful. They do not close an elemental carbon, nitrogen or oxygen budget.

For a dissolved constituent, let $C_i$ be concentration, $V_i$ wet volume and $M_i=V_i C_i$. A finite-volume target for a face from $i$ to $j$ is

$$F_{ij}=A_{ij}\left[u_{ij}C_{\rm upwind}-K_{ij}\frac{C_j-C_i}{d_{ij}}\right],\qquad
\Delta M_i=\Delta t\left(S_i-L_i-\sum_j F_{ij}\right).$$

Here $F$ is amount per model second, $A$ is the wet face area, $u$ is signed normal velocity, $K$ is effective diffusivity and $S,L$ are local amount rates. In a planar model use unit thickness consistently. Apply one shared face transfer with opposite signs. Block material at rock. Permit heat through rock with a separate thermal capacity and conductivity law. Numerical mixing and molecular diffusion need separate labels.

1. **Observe the existing calculation.** For a pinned patch record initial and final stocks, net transport through its boundary, sources, uptake, decay, exchange with air, overflow, clamp corrections, rounding and unexplained residual. Do this on scheduled field updates, including multiple fixed ticks per frame. Record deferred release separately. Do not infer flux by differencing just two images.
2. **Verify the approximation.** A uniform closed tank stays uniform. A pulse advects in the signed direction with conserved mass. Pure isotropic diffusion in two dimensions gives radial variance growth $4Kt$ before the front encounters a wall. Check a half-step and a double-resolution reference at common physical time. Report the front width, phase error, nonnegativity and drift.
3. **Check stability at the largest actual stride**, including settling. For a square mesh, constant $K$ and first-order explicit upwind plus diffusion, a useful sufficient bound in uniform flow is $(|u_x|+|u_y|)\Delta t/h+4K\Delta t/h^2\leq1$. Derive the outgoing coefficient sum for the actual stencil and boundaries. Subcycle when necessary. Log any clipping. Do not use a clamp as the stability test.
4. **Audit in full, display selectively.** With a named reaction post every input and output together. Scale all requested products to the limiting supply when inputs run out. Test two consumers on the final unit in both query orders. If order changes outcomes, preregister an allocation rule and compare selection before changing it.

### What can feed what?

| Driver or stock | Current distinction to preserve | Player question and controlled test |
|---|---|---|
| Light and mineral supply | Energy and construction material are different. The current light curve saturates and is limited by available matter. | “Why did this bright bay stop growing?” Record potential light production, material-limited production, export and grazing. Vary supply alone in a copy. |
| Gas producers | The plankton code checks H₂S or H₂, oxygen and available matter. CH₄ is also tracked in the environment and has other pathways. | “What grows in darkness?” Show the gas actually drawn down and the receiving pool. Compare a dark patch with the donor absent at matched flow. |
| Loose organic matter | Waste and decomposition can return edible material to small cells. It can later return minerals. Direct dissolved feeding by animals is barred in the reference ocean. | “Who used the remains?” Follow a measured debit into a cell or decay term. Never attribute the same unit to both. |
| Oxygen and CO₂ | The surface exchanges gases. Growth, breathing, oxidation and decay need distinct accounts. | “Was dawn the dangerous hour?” Plot the minimum and duration, then show the uptake, vigor or damage recorded for the selected animal. |
| Heat and flow | Magma is a maintained boundary. Circulation transports both heat and resources. Plants can slow water. | “Did it swim here?” Compare the body with a passive tracer released at the same instant. Show through-water work and displacement separately. |

For comparison with established models, test $I(z)=I_0 e^{-kz}$ in a clear vertical column. A simple candidate for one limiting mineral is $f_M=M/(K_M+M)$ and for light $f_I=1-e^{-\alpha I/\mu_{\max}}$. A trial producer rate could use $P=\mu_{\max}B\min(f_I,f_M)$ with all rates on the same clock. Compare against the implemented supply-capped exponential first. Estimate parameters from a target curve, then hold out a different light schedule. Use internal quotas only if the simple model fails a pulse-and-recovery experiment. [Primary production and limitations](https://link.springer.com/chapter/10.1007/978-3-030-10822-9_2) and [Laurent and Fennel](https://memg.ocean.dal.ca/memg/pubs/Laurent%26Fennel2017_MCH_Chapter7.pdf) explain why the formulation changes the response.

**Important exception.** [young_ocean::burn](../../src/young_ocean.rs) in the oxygenated path uses oxygen to set a rate while returning only sulfide, methane and carbon. It does not debit that oxygen. The gas-fed producer code has a separate oxygen debit. Budget these separately and measure unmet demand before trying a coupled branch. A provisional signed balance is

$$\dot O=P_{\rm light}-R_{\rm organisms}-R_{\rm decay}-R_{\rm oxidation}+k_a(O^*-O)+T_O.$$

Use one unit throughout, restrict exchange to the surface and count transport $T_O$ once. Do not silently charge the same reaction twice. Report who ran out first if the coupled ocean collapses. A diel curve is a useful teaching comparison with [USGS observations](https://www.usgs.gov/centers/new-jersey-water-science-center/science/diurnal-variations-water-quality-surface-water), with no implication of identical marine rates. Defer named nitrate, phosphate, carbonate buffering and pH until each has a mass basis, boundary, process, consequence and observable experiment.

## FEED-1 · Find the first unpaid step

**First intervention results, 31 December.** [Matched native oceans](../../experiments/forage/measurements.md#swimming-in-native-water) give swimmers more ordinary food per living second on 8/8 development seeds. Extra muscle work consumes the advantage twice. The 6/8 positive margins fall below the 7/8 design threshold. Movement can pay. Attribution to active search remains open. The [observer and controls](../../experiments/forage/README.md) already separate reserve credit, muscle cost, velocity in filtration, actual mouth stock, body stock, attempts, family income and reproductive outcomes. See [the longer resource test](../../experiments/forage/results.md) before changing the feeding rule.

**Next measurement.** Resolve the actual food transaction for one chosen animal. Keep mouth and body tile separate. Trace sensed plankton, nearby cell contacts, eat effort, competing consumers, effective ceiling, source lost, reserve credited and overflow. Record the first reason an eligible encounter produced no reserve gain. Compare free swimming with a matched-cost, direction-scrambled controller and an unchanged pump. Preserve the existing drift comparison. Make the selected transaction available to PLAY-12, including cases with no eligible food or no decision to bite.

**Start with observation only.** The rough question “are guts full?” conflates four different states. There is a rate ceiling called `sip`, an energy reserve and a capacity clamp. There need not be a persistent stomach full of prey. Label each quantity by what it measures.

Capture counters at the existing decision sites in [forage_system](../../src/sim.rs), [sensors](../../src/creature_ai.rs), [hunting](../../src/hunting.rs), [carcass](../../src/carcass.rs) and [budget](../../src/budget.rs). Attach a read-only summary to the selected individual and aggregate other animals by time window, size, habitat and branch. Use actual IDs and ticks. No extra random draw, extra spatial sweep or per-tick event file.

**Extend the existing evidence.** `FamilyAuditRecord` already counts attempts, misses, idle access masks, gross tile and microbe gains, credited energy and overflow for registered roots. Its diagnostic hook is optional. Reuse those tests and handle each new origin explicitly. [Life trial](../../src/life_trial.rs) also reports `strain` at the body position and `meets` from a once-per-second pairwise opportunity scan. The actual jointed forager offsets position to its mouth. Record both samples on a boundary test. Keep the all-pairs scan out of the production night. A coarse opportunity sample can miss a brief bite.

**A hand-checkable transaction.** Use the 0.06 living tile from [the player fixture](play.md), a 60 Hz model tick, full effort and a filtered share of 2%. Assume permitted feeding with metabolism, gut share, haste, vigor and efficiency all set to one. Demand is 0.0012. The intake ceiling is 0.05 / 60, so about 0.00083333 is removed, split 2:1 across the two producer stocks. At 12 energy per unit, gross energy is 0.01000. The real-budget absorption fraction of 0.906 gives 0.00906 and waste equivalent to 0.00094 energy. With only 0.00100 room, credit 0.00100 and record 0.00806 overflow. Check actual rounded pool debits and credit. This example isolates one transfer before movement and upkeep. [The water sketch](water.html) lets the player vary the bounds using surveyed stocks.

| Stage | Record separately for live plankton, individual cells, buds, carrion and captured prey |
|---|---|
| Availability | Stock at the mouth, encounterable mass, distance to nearest eligible piece, lifetime before removal, flow, thermal performance and living exposure. Distinguish absence, inaccessible rock and an unsuitable diet. |
| Detection | Inputs delivered on this tick and whether a compatible object was in range and cone. Separate body-centered food input, paired samples near the mouth and eye-dependent direction. |
| Decision | Food-directed command versus actual angular change, eat effort, attack charge, chosen heading and work. Count suppressed, cooldown and dietary-lock attempts. |
| Contact | Mouth-to-edible-part distance at the feeding phase, hit, miss, blocked, another consumer first, prey escaped. Time to contact relative to decay. |
| Transfer | Potential catch before the throughput limit, requested amount, actual source debit, potential assimilation, retained reserve change, lost overflow, waste, tissue and failed transactions. |
| Fitness | Post-meal net energy after work and upkeep, time to next viable birth, offspring reaching reproduction and realized income by source. Include animals that never succeed. |

For each sample with a positive ceiling, compute demand / ceiling and actual debit / ceiling. Report the fraction constrained by supply, by throughput and by reserve space separately. Aggregate **sums over living animal-seconds**, plus the median per animal and per-seed paired differences. Include the first zero in each failed pathway. The older [steering trials](../research/going-to-food.md) cannot distinguish these failure modes.

### FEED-2 · Alter one physical trade-off

Current plankton collection is approximately $f=\min(1,2g\,s\,\Delta t/A_{\rm tile})$ followed by feeding effort and the `sip` ceiling. Here $g$ is gape radius and $s$ includes speed and a built-in feeding current. The actual function, including its order of caps, is the baseline.

- **If throughput dominates**, estimate how frequently extra travel delivers no additional retained food. First test equal storage and a different handling cost per particle size. Keep maximum available energy and all environmental sources fixed.
- **If resting collection dominates**, split passive encounter from active pumping. A trial area rate $Q=2g\,\eta(a,r)(|v_{\rm relative}|+u_{\rm pump})$ can use a retention fraction $\eta$ for aperture $a$ and particle size $r$. In 2D, $Q$ has area/time units. Compute relative velocity in one consistent frame. Drift may already have been applied separately. A co-drifting closed mouth collects nothing. An anchored open mouth can intercept current. Verify all three cases before adding genes.
- **Charge a mechanism.** Fit a nonnegative work curve to the pressure drop and flow or use an explicitly assumed monotone proxy $P_{\rm pump}=k Q_{\rm pump}^2$ in model units. Bill the pumped component only. Avoid double charging cilia. Measure drag and encounter opportunity lost to a fine filter. Preserve viable weak intermediates and the no-pump limit. Compare pump-off, equal-cost passive and current default. Never award a bonus for being a named feeder.
- **If there is no accessible second resource**, test a *redistribution* of existing material. Accumulate uneaten matter at suitable substrate and return it through measured loss and detachment. Remove the same amount from the water. Match inflow and initial stocks. Compare smooth and patchy deposition. More calories would confound the experiment.
- **If contact fails despite high potential gain**, use a reachable fixed target, then a moving target, then decaying carrion. Compare true direction, shuffled direction at matched cost and no added information. If even perfect direction fails, work on contact, movement or reward before adding a new smell channel.

[Kiørboe on feeding modes](https://doi.org/10.1111/j.1469-185X.2010.00148.x) and [foraging risk in copepods](https://pmc.ncbi.nlm.nih.gov/articles/PMC3565800/) motivate competing costs. Their species-specific rates are not constants for an arbitrary planar organism. [Stocker on gradients](https://pubmed.ncbi.nlm.nih.gov/23118182/) and [aquatic plume tracking](https://pubmed.ncbi.nlm.nih.gov/29884951/) motivate finite, intermittent cues. Test a decaying tracer carried by existing currents, independent of the mass and energy it indicates. No exact target bearing through rock.

## Development beyond one food source

Implement in the following order once the previous stage can be measured. Each proposal names a possible outcome and a way to disprove it. None is a required unlock for the creatures.

| Stage | New physical freedom or constraint | Result worth showing | Falsifier |
|---|---|---|---|
| 1. Bottom and open water | Limited adhesion area, finite surface food, shear and the cost of detaching. Reconcile with the existing ground experiment. | One branch holds a productive edge while a sibling moves through patches. | With equal material, changing the surface has no effect on return or descendants. |
| 2. Hunting and escape | Bite geometry, recovery time, cover, energy spent on misses, light-dependent contrast and a prey's turning radius. | A turn near cover avoids attacks more often than a matched passive path. | Replay with eyes disabled or shuffled. If capture stays unchanged, visual pursuit has no support. |
| 3. Development | A repeatable module with local attachment sites, growth conditions, joint control and separate construction and maintenance costs. Mutation can duplicate, specialize, suppress or remove a site. | A duplicated organ changes function in only one branch. | A neutral split changes total mass, work or thrust, or disabling the extra part has no cost. |
| 4. Division of labor | Resource transport along attached cells, local shading and finite exchange. Keep cell-level provenance on both sides of the transition. | Different parts acquire and consume different resources, with a benefit from connection. | Equal allocation or cutting exchange at matched cost performs as well. |
| 5. Social and interspecies effects | Short-lived local signals, limited memory, actual traded resources, entry, departure and competing use. | A signal changes a receiver's action, or a surface grazer benefits a host while feeding. | Shuffle emitters at matched density or remove each partner in turn. Shared preferences alone can cluster animals. |
| 6. Habitat construction | Biomass creates shade, drag, refuge or trap surfaces through existing equations. | A bed slows flow, deposits food, recruits grazers and later loses the very shelter it made. | Freeze only the feedback to flow or light and compare several founding histories. |

Allow simpler descendants to win. Record how often bodies hit the link limit or a development budget. Preserve rejected mutations and solver failures. Only consider a wider branchable skeleton once body construction, contact, controls, mutation, save/load and rendering all read the same attachment description. Keep microbial producers and the planar ocean viable throughout. A land expansion, agriculture or a feature for every chemical would make the current causal questions much harder to answer.

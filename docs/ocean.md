# EvolutionSim development plan

## The first evening

Start a world and watch a shallow patch bloom. Pin its first successful grazer. Leave the game overnight. On return, find the last survivor of a family, see where its cousins moved and investigate whether the change followed a food shortage, oxygen crash or a better stroke. Make a copy of the world before changing the light. Try to disprove your explanation.

The branch delivers the family counter, pin, living relative lookup and saved ancestry. The [mechanical experiment](experiment.md) tests a second part of this experience outside the desktop game. Rewind, environmental explanations and the new mechanical tank remain development targets.

The closest references include [The Bibites](https://thebibites.itch.io/the-bibites) for observing artificial life, [Gene Pool](https://swimbots.com/About.html) for physical swimmers and [Thrive](https://revolutionarygamesstudio.com/) for microbial gameplay. The opportunity is to make ecological history understandable at multiple scales. A claim of exclusivity would be hard to defend.

## Rebuild in slices

Keep the Rust desktop app, map, tools, existing brain implementations and regression scenarios. Give an experimental world its own ruleset ID and save version. Extract numerical code from the standalone experiment into a shared Rust module before adding it to a second caller. Keep the legacy world playable while comparing results. A world must use one movement model and one resource ledger for each participant.

| Step | Work for one pull request | Evidence for the owner |
|---|---|---|
| 1. Time | Audit every use of simulation speed, animation and frame time. Keep fixed physics steps. Change the number of steps taken at higher speed. Update edible bud positions on simulation ticks. | Run the same seed for equal tick counts at different render rates, speeds and minimized. Compare ordered state hashes. Show any dropped backlog. |
| 2. Continuity | Compare live and reloaded worlds including RNG streams, joints, juvenile state, recurrent activity and species. Ensure the menu and headless paths use the same restore logic. | Repeat from a save at tick 3,000 and compare 3,000 further ticks. Preserve a v9 fixture. |
| 3. One bay | Render a small opt-in tank from the same model as the experiment. Put a marker on the actual mouth. Add a joint effort overlay, passive drifter and freeze-motors button. | Show a stroke advancing in still water. Disabling motors must let motion decay. Never add a forward velocity bonus. |
| 4. Ecology | Couple producer pools, inorganic carbon, oxygen, phosphate, donor and detritus to spatial patches. Show daytime and nighttime fluxes. Transfer material only once on eating, birth and death. | Run a sealed patch and an exchanging patch. Show balances and the first violated invariant. Never use emergency replenishment without a visible source. |
| 5. Origins | Keep producer populations cheap. Render sample particles when zoomed in. Fund founders from patches. Show founder attempt, success and survival separately. | Reproduce the 15 trials. Expand to 30 held-out seeds, report median and spread, failures and consecutive hours without any swimmers. |
| 6. Control | Feed local observations into the existing neural controller. Map outputs to muscle activations. Provide a basic rhythmic circuit that mutations can modulate or remove. | Compare inherited rhythm, neural control, silent sensors and shuffled controllers under identical conditions. Record food gained per work and offspring reaching maturity. |
| 7. Development | Add a single repeatable segment instruction, then sensor and intake attachments. Keep stable attachment IDs during mutation. Charge for growth, tissue maintenance, transport and processing. | Demonstrate a functional duplicate and a costly redundant copy. Log rejected mutations, solver failures and resource ceilings separately from deaths. |
| 8. Investigation | Save a compact event stream and periodic checkpoints. Rank changes since a bookmark. Record resource flows, injury, mating, movement and location summaries for the pinned family. | Show observed facts and alternative explanations. Branch the same checkpoint, change one factor and compare multiple seeds. |
| 9. Scale | Profile clustered and dispersed worlds with evolved brains, births, collisions and plant growth. Include frame time, memory, save latency and worst stalls. | Pass 5,000 active animals before 10,000. Test 100,000 visible objects separately. Publish hardware and workload with every number. |

## Decisions about biology

**Origins.** A brainless producer pool with no hereditary variation cannot evolve a flagellum through selection. Treat a paid founder as the start of recorded inheritance. If the player should witness motility evolve before larger organisms appear, add a tiny inheritable controller and appendage specification to a subset of microbes. Keep the rest aggregated. Use microscope, colony and ocean views of one world. Earlier forms can remain successful indefinitely. [Motion and origins](origins.md)

**Body plans.** Permit many intakes connected to shared digestion. Surface area, capture geometry, throughput and maintenance determine the advantage. A repeated detector can widen visual coverage without adding a camera or independent brain. An explicit safety budget bounds each developing body. Record how often that budget binds. Avoid treating a computation limit as a law of biology. [Anatomy and sources](anatomy.md)

**Niches.** First create places and resources that reward different behavior. Make sinking detritus available at depth, attached growth on surfaces, mobile prey in open water and removable growth on hosts. Assign descriptive labels from observed diets and interactions. A cleaner should remove material from another creature and measurably benefit it. A predator should consume prey it captured. Test whether the behavior persists after moving the same genome to another environment.

**Sociality.** Start with local signals, limited memory and recurring encounters. Vary neural connectivity and memory independently and bill for active computation. Test whether receivers exploit signals by replaying a run with messages scrambled. Compare solitary and group feeding outcomes. Co-location at food is weak evidence for cooperation. Delay elaborate language and social categories until simpler tests show dependence on others.

**Chemistry.** Start in oxygenated water. Label dissolved inorganic carbon accurately. A genuinely early anoxic world needs separate chemistry and is a later scenario. [Resource model](cycles.md)

## An agent-sized first assignment

> Read this plan and the scheduling and plant systems. Implement step 1 only. Begin with a failing test that compares the same world after equal simulated ticks at two render rates. List the systems responsible for differences. Keep the simulation seed, rules and snapshot files unchanged. Make the smallest fix, then run the project checks. Report the first differing tick, a before and after measurement and any remaining divergence. Do not bundle a renderer rewrite or dependency upgrade.

For every subsequent task, give the agent the relevant row and its evidence requirement. Ask a second reviewer to try to break the result with a different seed. Keep implementation and changes to acceptance thresholds in separate reviews. Spend model time on debugging the earliest divergence and let deterministic programs run the trial matrix.

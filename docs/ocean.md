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

### Jointed swimmers in the main ocean

**Choose "Jointed swimmers (experimental)" when creating an ocean.** It is off by default, fixed for that world and stored in its save. Older saves load as ordinary worlds. This covers steps 3 and 6 in part. Code is in [jointed.rs](../src/jointed.rs), and the physics is the [same file](../experiments/ocean/swimmer.rs) that the lab and the standalone experiment use.

| Topic | Rule in a jointed world |
|---|---|
| Body | Three links and two hinges. Twelve previously unused genome bytes set link lengths, widths, hinge stiffness, muscle strengths, lag and rhythm frequency. They mutate and cross over at birth. |
| Muscles | An inherited rhythm alternates the left and right muscles. The two brain motor outputs set the tension on each side. An output of 0 gives half tension, and -1 relaxes that side completely. |
| Movement | [Real water](research/locomotion.md) at a 4 cm scale moves the body: crossflow and skin drag, and the water carried along. No brain output or remembered target sets speed or heading. Buoyancy uses the ordinary force. |
| Energy | Muscle work and tension are charged at a price converted from joules and measured fish metabolism. The ordinary drag charge does not apply. |
| Contact | No joint, mouth or tail tip may enter rock. Contact only removes motion, with sliding friction of 0.5. |
| Feeding and attacks | Reach is measured from the mouth instead of the body center. |
| Senses | [Two mirrored halves](#jointed-swimmers-in-the-main-ocean) of one inherited brain, paired eyes, and a sense for the slope of dissolved food. Facing follows the head. The clock input reports the stroke and the turn input reports head rotation. |

Friction is needed. Without it, a relaxed body pressed against the floor crept sideways for free, because angled links turn a downward push into travel. `walls_stop_every_body_point_and_add_no_motion` found this.

**First version: thirty ten-minute reefs.** These rows and the two results below used the lab's simple water and a muscle too weak for its rhythm. The new stroke comes after them. These are the six reference and 24 held-out seeds, with the same founders and habitat for both rules. No price or speed was tuned to these results. [Rows](../experiments/reef/jointed/results.csv).

| Total over 30 seeds | Ordinary | Jointed | Seeds up / down |
|---|---:|---:|---:|
| Living animals | 5,382 | 1,569 | 5 / 25 |
| Original roots left of 1,920 | 101 | 178 | 24 / 5 |
| Offspring | 13,290 | 4,619 | 4 / 26 |
| Deaths from starvation | 9,767 | 4,445 | 1 / 29 |
| Deaths from age | 453 | 652 | 26 / 4 |
| New founders from microbes | 424 | 154 | 7 / 17 |

Every seed still had at least 20 animals. Jointed populations were smaller, and more original families remained. Ten minutes covers little more than one lifespan. The rules change movement, steering help, feeding position and movement cost together, so this trial cannot say which one matters. It also does not show that swimming improved through selection. That needs a comparison of ancestors and descendants in still water, and a control without mutation.

To repeat one seed, run the ignored `reef_trial` test with `REEF_JOINTED=1`. Six seeds run twice matched in every column apart from timing.

**Swimming did not adapt.** Twenty-four closed reefs ran for 30 minutes, about ten generations, in three versions. Living animals' own genes were then tested alone in still water. In the main control, each animal swims with an unrelated random gait while its own gait genes mutate and pass on. The measure and test were fixed before the run. [Runner](../experiments/reef/jointed/adaptation.py), [rows](../experiments/reef/jointed/adaptation.csv).

| Forward speed in still water, links per second | Founders | After 30 minutes |
|---|---:|---:|
| Heritable | 0.002 | 0.022 |
| No gait mutation | 0.002 | -0.029 |
| Scrambled gait | 0.001 | -0.004 |

Heritable beat scrambled in 11 of 23 usable seeds, with a sign-test p of 1.0. Negative speed is tail first, and half of random gaits swim that way. One seed died out in the heritable runs, and one in the runs without mutation.

Two follow-ups asked whether [faster founders leave more descendants](../experiments/reef/jointed/founders.py). They did not, with food everywhere (p 0.17) or with food in patches that can be emptied (p 0.95). Smaller founders did better with food everywhere (p 0.002), whether or not they swam with their own gait.

**The first bodies were too slow for swimming to pay.** Of 1,536 random founders, a typical one covers 0.6 world units per second and needs about half a minute to cross a tile. The fastest covers about 3. A typical stroke moves the body about 3% of its length, while fish commonly manage half a body length or more. The energy audit points the same way: over 90% of the reef's nutrient inflow was lost because the water was already full.

**New water and muscle.** The stroke now follows [published measurements](research/locomotion.md). The best bodies swim like slow eels, about one body length per second for half of upkeep. A typical founder moves four times further per stroke. The same 30 seeds, ten minutes each, with old and [real energy budgets](research/energetics.md). [Rows](../experiments/reef/jointed/water_and_energy.csv).

| Total over 30 seeds | Ordinary, old energy | Ordinary, real energy | Jointed, old energy | Jointed, real energy |
|---|---:|---:|---:|---:|
| Living animals | 5,382 | 2,576 | 7,811 | 5,741 |
| Original roots left of 1,920 | 101 | 51 | 168 | 142 |
| Offspring | 13,290 | 8,297 | 16,222 | 12,437 |
| Deaths from starvation | 9,767 | 9,843 | 9,091 | 7,883 |
| Deaths from age | 453 | 229 | 1,160 | 807 |
| New founders from microbes | 424 | 2,433 | 20 | 92 |

Jointed animals went from 1,569 with the first stroke to 7,811, and now outnumber ordinary ones. Many reefs sit at the cap of 300, so these totals understate the difference. Real energy lowers living animals in both kinds of world (6 seeds up and 20 down for ordinary, 5 and 15 for jointed). In ordinary worlds it also brings six times as many new founders, which hides the loss of older families. Prefer it together with jointed swimmers.

**Swimming still did not adapt.** The JOINT-2 trial was repeated with the same seeds, arms, measure and test. [Rows](../experiments/reef/jointed/adaptation_water.csv).

| Forward speed in still water, links per second | Founders | After 30 minutes |
|---|---:|---:|
| Heritable | 0.016 | 0.007 |
| No gait mutation | 0.016 | -0.009 |
| Scrambled gait | 0.016 | 0.229 |

Heritable beat scrambled in 8 of 23 usable seeds, p 0.21. By then each reef descends from one to six founders, so a few families set each average. The scrambled gain is that kind of luck, because those animals never use their own gait. The cost of swimming fell in every arm, including the controls, so that is not adaptation of the stroke either. Runs passed about 13 generations and most sat at the population cap.

So slow bodies were not the whole reason. In this test reef 94 to 95% of the nutrient inflow is lost at the ceiling, so food is nearly everywhere and an animal gains little by travelling. **That is a property of the test reef, not of the game.** `reef_trial` refills tiles with a simple test function and never runs the game's water. In eight generated oceans of ten minutes, with jointed bodies and real energy, at most 5.7% was lost. There about 95% of deaths were starvation, births replaced only about one death in seven, and founders from microbes supplied the rest. Much of that starvation came from [faults in the energy rules](research/energetics.md#what-this-did-to-generated-oceans), now fixed. Results from the test reef about adaptation and population size should not be assumed to hold in generated oceans.

**In generated oceans, bodies adapt and strokes still do not.** With the energy faults fixed, the trial ran again with the game's own water and spawners: 24 seeds, 30 minutes, main test fixed beforehand. New founders kept arriving, so only animals born in the ocean count. [Rows](../experiments/reef/jointed/ocean_adaptation.csv), [script](../experiments/reef/jointed/ocean_adaptation.py).

| Living animals born in the ocean | Founders | Heritable | Scrambled gait |
|---|---:|---:|---:|
| Forward speed in still water | 0.00 | 0.016 | 0.020 |
| Cost of swimming | 0.58 to 0.60 | 0.077 | 0.085 |

Heritable beat scrambled in 12 of 24 seeds, p 1.0. The cost fell in every ocean in both arms, so the stroke is not the reason. Body size probably is. In six other oceans, founders that bred averaged size 0.78 to 0.95 and the rest 1.46 to 1.51, in all six. Living descendants averaged 0.82. So selection now acts within 30 minutes, on size and not on the stroke. Why travel does not pay is still open.

The founder follow-ups gave one weak hint. With food everywhere, founders with a faster forward stroke left living families slightly more often (p 0.018). The scrambled control, where such a link can only be chance, gave p 0.018 and 0.04 for two other traits, and patchy food did not repeat it (p 0.41). Treat it as unproven.

**A stroke is worthless without steering, and steering without a stroke.** Six generated oceans ran for 20 minutes. Every animal drew a movement rule and a stroke from its own ID, so all versions lived side by side. The good stroke is the fastest head-first one among 2,000 random genomes. [Rows](../experiments/reef/jointed/steering.csv), [script](../experiments/reef/jointed/steering.py).

| Young per life, 411 to 557 lives each | Own stroke | Good stroke |
|---|---:|---:|
| Muscles relaxed | 0.24 | 0.21 |
| Own brain | 0.36 | 0.34 |
| Steers up the slope of dissolved food | 0.42 | 1.30 |

Moving pays: animals with their own muscles eat twice as much as relaxed ones. But brains turned toward food 47% of the time, no better than chance. Two causes are in the rules, not in the animals. No sense told an animal which way dissolved food increases. And the brain wired the left and right muscles separately at random, so most animals circle.

**Two mirrored halves.** An animal with a left and a right side now has a nervous system with both. Each half grows from the same genes, senses the world from its own side and drives the muscles there. Equal senses then drive the body straight, and any response to one side is exactly mirrored on the other. In marine worm larvae each eyespot likewise [drives the cilia beside it](https://doi.org/10.1038/nature07590). Two eyes form a pair, and a single eye sits on the midline. The mouth also compares dissolved food one body width ahead, behind, left and right, as a ratio. How steeply that sense responds is an assumption. Whether an animal turns toward or away from anything is still random and inherited.

With mirrored halves, the good stroke pays without help: 0.57 young per life against 0.48, higher in five of six oceans and level in one. Before, it was higher in two of six.

**Checked again with a fair draw.** In the runs above the same IDs got the same rules in every ocean, so the six oceans were not independent. The same code with a new draw for each ocean agrees: with paired nerves, a good stroke gave 0.60 young per life against 0.38, and with steering toward scent 1.35 against 0.62, each in six of six oceans. The bodies of today do not repeat it, 0.61 against 0.88 with steering. The good stroke is the fastest of 2,000 random bodies, and since links vary that is a sprinter: in one ocean it burned 3.7 energy per second, against 0.06 for a typical animal. [Rows](../experiments/reef/jointed/steering_fair_draw.csv).

**Swimming still did not adapt within 30 minutes.** The 24-ocean trial above, repeated unchanged, gave 0.073 links per second for living descendants against 0.006 for founders. Heritable strokes beat scrambled ones in 12 of 24 oceans, p 1.0, the same count as before. Brains do not yet turn toward food more often than chance either. Runs reach about 13 generations. [Rows](../experiments/reef/jointed/ocean_adaptation_paired.csv).

Jointed worlds saved before this change load, but their animals now move with mirrored halves. Ordinary worlds are unchanged.

**An hour did not change that.** With the better food web, 24 new oceans ran for 60 minutes and reached 27 generations. Heritable strokes beat scrambled ones in only 8 of 24, p 0.15, so there is no sign that swimming improves. One secondary measure moved. Where brains drive their own bodies, they turn toward food they smell more than in the scrambled arm, in 19 of 24 oceans, p 0.007. That is one of seven comparisons, and it needs its own trial before it counts. [Rows](../experiments/reef/jointed/ocean_adaptation_hour.csv).

**Bodies of any length.** Since JOINT-7 the number of links is inherited, along with a fin on each. [Rules, physics and limits](research/body-plans.md). Weight follows the size gene and the shape of the links only spreads it. Poses in older jointed saves load, and those animals now swim by the new rules. Trials above this line used three links.

**Limits.** Animals do not collide with each other. Juveniles use adult mechanics and only look smaller. Contact checks cover the ends of the links, not the skin between them. The brain feels its stroke and head rotation, but not each hinge. Fin and tail genes from the ordinary body plan have no effect on swimming.

## Decisions about biology

**Origins.** A brainless producer pool with no hereditary variation cannot evolve a flagellum through selection. Treat a paid founder as the start of recorded inheritance. If the player should witness motility evolve before larger organisms appear, add a tiny inheritable controller and appendage specification to a subset of microbes. Keep the rest aggregated. Use microscope, colony and ocean views of one world. Earlier forms can remain successful indefinitely. [Motion and origins](origins.md)

**Body plans.** Permit many intakes connected to shared digestion. Surface area, capture geometry, throughput and maintenance determine the advantage. A repeated detector can widen visual coverage without adding a camera or independent brain. An explicit safety budget bounds each developing body. Record how often that budget binds. Avoid treating a computation limit as a law of biology. [Anatomy and sources](anatomy.md)

**Niches.** First create places and resources that reward different behavior. Make sinking detritus available at depth, attached growth on surfaces, mobile prey in open water and removable growth on hosts. Assign descriptive labels from observed diets and interactions. A cleaner should remove material from another creature and measurably benefit it. A predator should consume prey it captured. Test whether the behavior persists after moving the same genome to another environment.

**Sociality.** Start with local signals, limited memory and recurring encounters. Vary neural connectivity and memory independently and bill for active computation. Test whether receivers exploit signals by replaying a run with messages scrambled. Compare solitary and group feeding outcomes. Co-location at food is weak evidence for cooperation. Delay elaborate language and social categories until simpler tests show dependence on others.

**Chemistry.** Start in oxygenated water. Label dissolved inorganic carbon accurately. A genuinely early anoxic world needs separate chemistry and is a later scenario. [Resource model](cycles.md)

## An agent-sized first assignment

> Read this plan and the scheduling and plant systems. Implement step 1 only. Begin with a failing test that compares the same world after equal simulated ticks at two render rates. List the systems responsible for differences. Keep the simulation seed, rules and snapshot files unchanged. Make the smallest fix, then run the project checks. Report the first differing tick, a before and after measurement and any remaining divergence. Do not bundle a renderer rewrite or dependency upgrade.

For every subsequent task, give the agent the relevant row and its evidence requirement. Ask a second reviewer to try to break the result with a different seed. Keep implementation and changes to acceptance thresholds in separate reviews. Spend model time on debugging the earliest divergence and let deterministic programs run the trial matrix.

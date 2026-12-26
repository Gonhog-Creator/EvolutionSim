# EvolutionSim — Research Dossier 01
## From microbial ecology to evolving, physically embodied life
**Prepared for Jose Barbeito and the EvolutionSim development team | 25 December 2026**

**Status:** Initial multidisciplinary literature and implementation survey. This is a design/research document, not a declaration that features are already implemented, nor a claim that the proposed model is scientifically validated. Sources are linked in the bibliography and numbered throughout. Recommendations should be evaluated against the current Rust project before implementation.

---

## 1. Executive direction

EvolutionSim's scientific and entertainment value depends on one question: **can the same set of understandable physical and biological rules generate a living world whose organisms and ecological relationships become surprising without being scripted?**

The proposed focus is not realistic appearance alone, nor an exhaustive reproduction of terrestrial biochemistry. It is **causal realism**: body shape changes forces; forces change movement and energy consumption; movement and sensory access alter resource acquisition and predation; resources influence reproduction; inheritance changes the distribution of traits over generations; organisms in turn reshape the environment.

The strongest direction is a multiscale world:
- A persistent, spatial, nutrient- and energy-limited microbial foundation representing primary production, decomposition, and chemical metabolism.
- Individual organisms that reproduce asynchronously and inherit mutable developmental programs, rather than periodically advancing as a predefined species or level.
- Multicellular organisms built from a modular developmental representation, with physically functional bodies and sensor-actuator networks.
- Environmental gradients that select for different viable strategies.
- An observer's laboratory with population histories, ancestry, ecological accounting, reproducibility, and controlled interventions.
- A simulation engine capable of meaningful headless experiments and interactive observation, with measured performance across 5,000–10,000 full agents initially and carefully designed paths toward much larger populations.

### Most important findings

1. **Ecosystem already occupies much of the conceptual territory.** Its official description includes genetic anatomy, physical swimming, inherited brains, visual contrast and environmental ecology [1]. ALIEN is another very close research-oriented benchmark, with GPU particle physics, modular cells, energy accounting and evolving genomes [2]. These should be studied directly. EvolutionSim should not rely on a claim that physical evolution has never been attempted.
2. **Do not reproduce Earth's tree of life as a scripted progression.** Evolution is branching, frequently non-progressive, and constrained by historical contingencies. Use Earth as a source of testable mechanisms and constraints, not a target for identical species.
3. **The first indispensable system is a conserved resource/metabolism ledger.** Without real costs and limited substrates, neither morphology nor intelligence has a meaningful selection pressure.
4. **A heritable body plan is not the same as a procedural mesh.** The body must exist as a physically functional phenotype, from which rendering and collision geometry are derived.
5. **Use different physics across scales.** A bacterium in viscous flow and a swimming fish operate in different hydrodynamic regimes. A single drag model across scales creates misleading evolutionary outcomes.
6. **Avoid artificial fitness in the main ecosystem.** Controlled fitness objectives remain useful in test laboratories, but in the world selection should arise from survival, births and lineage persistence.
7. **Open-ended evolution is an open research problem.** Complexity may plateau or decrease. Continuous novelty requires evolvable variation, viable intermediate steps, accessible resources, changing niches, and novel interactions. None guarantee indefinite progress [3].
8. **Treat observability as scientific instrumentation.** Lineage records, energy budgets, cause-of-death, phenotype histories and replayable experiments are what let users determine why something evolved.
9. **Use physically tested approximations rather than pursuing maximal fidelity indiscriminately.** A reduced model can be more useful than a huge simulation that cannot be calibrated or run through meaningful evolutionary times.
10. **A persistent ecosystem and a separate morphology lab should converge through one shared phenotype, metabolism, sensor and actuation contract.** The lab should be a validation harness, not a disconnected alternate game.

### Unknowns to resolve with the current codebase

The previous project review identified a Rust/Bevy ecosystem and experimental articulated swimmers. Exact module boundaries, current population performance, save compatibility, physics engine, and neural-network implementation must be inspected before adopting this plan. There is no presumption that every recommendation requires rewriting existing code.

---

## 2. Research landscape: projects worth studying

The following are primary author/project pages or scientific publications where available. Their features are reported as documented; no independent runtime benchmarking or source audit was performed for this dossier.

| Project / precedent | Why it matters | Lesson for EvolutionSim |
|---|---|---|
| **Ecosystem** — Tom Johnson [1] | Direct competitive benchmark: evolving DNA, brains, skeletons, physical swimming, food webs, environmental factors and visual detection. | Inspect firsthand; distinguish EvolutionSim with microbial origins, transition mechanisms, deep genealogy, quantitative validation and experiment workflows. Avoid copying art, UI, creatures or proprietary implementation. |
| **ALIEN** [2] | Open-source GPU artificial life built around bonded particles with cell roles, signals, genomes, constructions and an energy economy. | Study GPU-resident local interaction design, incremental genome construction, energy conservation and experiment instrumentation. Particle counts are not directly comparable to complex 3-D organisms. |
| **Karl Sims' Evolving Virtual Creatures** (1994) [4] | Co-evolution of articulated 3-D bodies and controller graphs, with physical locomotion selected in defined tasks. | Start body grammar and controller experiments from this principle. Distinguish an external locomotion objective from ecological reproductive selection. |
| **Framsticks** [5] | Research platform combining mechanically embodied organisms, neural controllers, multiple encodings and evolutionary experiments. | Genotype-to-phenotype mappings should be pluggable and testable; compare directed optimization and autonomous worlds. |
| **Avida** [6] | Digital organisms self-replicating, mutating and competing for computational resources. Experiments demonstrated routes to complex functions. | Heritable intermediate stages, historical contingency and functional novelty are measurable; computational tasks are not physical organisms. |
| **Polyworld** [7] | Artificial-life environment for evolving neural agents and ecological behavior. | Connect perception to decisions in worlds where agents compete, rather than evolve isolated controllers only. |
| **The Bibites** [8] | Accessible sandbox documenting digital life, reproduction and emergent ecological interactions. | Strong reference for public-facing evolutionary observation, long runs, creature inspection and comprehensible emergent stories. |
| **Thrive** [9] | Open-source evolution game emphasizing microbes, metabolic organelles, environmental constraints and population modeling. | Investigate metabolic and compartment abstractions and coarse population models. EvolutionSim should not require a player to manufacture each innovation. |
| **Creatures** (1990s) [10] | Early consumer artificial-life implementation using genetically specified neural, chemical and physiological systems. | Internal physiological variables should modulate behavior, and brains should be interpretable through internal state. |
| **Lenia** [11] | Continuous cellular automata yielding complex localized structures and movement. | Useful for studying self-organization and a potential separate experimental mode; pattern persistence alone is not an ecosystem with heritable organisms and conserved resources. |
| **PhysiCell** [12] | Physics-based off-lattice multicellular modeling with chemical transport and different time scales. | Strong analogue for local cell interactions, field transport, mechanical state and scalable scheduling, not a whole-ocean food web. |
| **Evolution Gym** [13] | Benchmark for co-designing soft-bodied robots and their controllers. | Use standardized body-control tests to compare morphology encodings, actuation and feasibility; do not confuse task score with natural fitness. |
| **Eco** [14] | Game in which environmental systems, land use, farming and pollution are player-facing. | Surface feedbacks and causal impacts in maps and histories; agriculture can be a later terrestrial experiment rather than an early dependency. |
| **Rain World** [15] | Procedurally presented creatures whose motions adapt to terrain and internal state. | Procedural presentation can look alive without hand-keyframing each body plan. Actual EvolutionSim survival-relevant physics must remain authoritative. |
| **Factorio** [16] | Developer-documented structural simulation optimizations. | Optimize data layout, scheduling, and repeated workloads before a technology rewrite; measure costs per subsystem. |

**Benchmark exercise:** run or inspect Ecosystem, ALIEN, Framsticks, Thrive, and The Bibites. For each, record the actual genotype and phenotype representation, selection model, ecological resource model, population scale (including hardware and workload), inspectability, and persistence. Assess documented features separately from behavior demonstrated in controlled runs. Do not assume marketing claims constitute scientific evidence.

### Where EvolutionSim could be distinctive

A compelling differentiator is the combination of:
- **Foundational microbial life** and chemical environments (rather than beginning only with fish-like organisms).
- **Transitions in organization** such as colonies, differentiated tissues, locomotion and sensory modules, without hardcoded progression gates.
- **A single persistent eco-evolutionary world** with explicit energy and conserved material flows.
- **Evolutionary evidence:** actual ancestors, physiological comparisons, controlled habitat transplants, trait histories, and repeatable seeds.
- **Useful experiments** on selection, ecology, biomechanics and mechanisms rather than only attractive or entertaining creature variation.

None of these features is individually unique. Their integration, accessibility, and measured credibility are the proposed advantage.

---

## 3. The real tree of life: what it teaches us

The Earth tree is a branching history of common descent, not a ladder from bacteria to fish to humans. Bacteria and archaea comprise enormous microbial diversity. Eukaryotes originated within an ancient evolutionary history that involved endosymbiosis; a simple three-way root diagram is a useful teaching simplification but should not be treated as an uncontested topology. Horizontal gene transfer and symbiotic mergers mean some evolutionary histories are networks, not strictly bifurcating trees [17–19].

### Conceptual evolutionary opportunities (not mandatory stages)

| Natural transition or innovation | Pressure or prerequisite | Candidate simulation mechanism | How to detect it without scripting it |
|---|---|---|---|
| Resource capture and replication | Externally supplied usable energy and matter | Compartment, reaction pathways, transport rates, inherited parameters | Persistence and births under nutrient limitation |
| Chemotrophy and phototrophy | Chemical redox gradients or available photons | Alternative reaction modules, direct resource fluxes and costs | Spatial distribution and distinct sources of energetic intake |
| Environmental tolerance | Anoxia, temperature, salinity or pH stress | Enzyme optima, protective traits and maintenance penalties | Survival curves across conditions |
| Motility / taxis | Patchy resources, hazards | Inherited flagellar or other propulsion units and local sensors | Net directed movement in gradients; benefit after energy expenses |
| Cell adhesion / coloniality | Size benefits, settlement, shared access, predator escape or environmental filtering | Heritable adhesion, attachment after division, diffusion and collective resource trade-offs | Persistent multicellular clusters with clonal descent |
| Differentiation | Trade-offs in functions, geometry, transport and signaling | Cell fate rules regulated by neighbors, position and internal state | Distinct cooperating cell roles within related organisms |
| Specialized membranes / organelles | More effective resource acquisition or internal separation | Metabolic submodules, bounded membrane transport and compartment costs | Functional modules maintained by selection |
| Active ingestion | Access to concentrated living biomass | Contacts, engulfment or bounded mouth-like feeding | Stable reliance on prey rather than photons or dissolved substrate |
| Support structures | Need to transmit forces, maintain shape, or protect tissue | Structural tissue stiffness, skeleton-like elements, junctions and failure | Increased body sizes or new functional body plans |
| Muscles and coordination | Relative advantage of movement | Energetically costly actuators and signal networks | Repeatable locomotion, net intake benefit |
| Sensory specialization | Selection for usable information | Sensory surface, directionality, range and resolution-cost trade-offs | Better food acquisition or predator avoidance, with measurable perceptual limits |
| Transport systems | Diffusion limitations on larger bodies | Resource networks or abstract perfused compartments | Large organisms persist only when transport sustains inner tissue |
| Reproductive specialization | Multicellular coordination and group inheritance | Heritable developmental propagules and a resource-limited reproductive budget | Whole-organism lineages and increasingly distinct life histories |
| Ecosystem engineering / mutualism | Local ecological feedbacks and reciprocal benefits | Material exchange, habitat modification, inherited behaviors | Measurable dependence or altered habitat and resource flows |

These are candidate *mechanisms*. Do not assume any transition occurs on a universal schedule, or that multicellularity inevitably generates animals. Unicellular organisms are successful and may continue to dominate biomass or lineage diversity.

### Early world constraints

- If starting with no genetic or regulatory system at all, phototrophic and chemotrophic entities can be seeded as **non-evolving environmental founders**. They cannot undergo Darwinian evolution until some form of mutable, heritable reproduction exists.
- Recommendation: keep a scenario mode with reseeding, but provide a distinct closed-founder mode with a finite set of heritably variable microbes. These should be clearly labeled in the UI and recorded as experimental treatments.
- Abiogenesis is an explicit non-goal of the baseline. The game can assume the existence of energy-capturing, replicating compartments, while optionally pursuing prebiotic experiments later.
- Avoid historical Earth dates unless the scenario explicitly uses Earth reconstruction. Map simulation time to ticks, organism generations, and optionally calibrated ecological time; the system cannot imply 1 simulated hour faithfully reproduces millions of geological years.

### Multicellularity and major transitions

Major transitions involve organisms that were formerly independent becoming parts of a new reproducing collective [20]. Experimental yeast evolution demonstrates that simple changes affecting cell separation can generate multicellular clusters under a specific selection regime [21]. This does not prove complex animals will emerge in a game.

A tractable pathway:
1. A single cell divides into daughter cells.
2. An inherited adhesion or separation probability determines whether daughters remain attached, subject to material constraints.
3. Local mechanical links transfer loads and prevent excessive overlap.
4. Diffusion and consumption produce concentration gradients, making larger clusters costly.
5. Cell-state rules allow differentiation if there is a resource or mechanical advantage.
6. Clusters reproduce through well-defined propagules (one or more cells); common inherited developmental instructions preserve collective traits.
7. Enforce within-collective resource and reproductive accounting. If individual cells can reproduce freely while burdening the cluster, cheater lineages may emerge. This can be an interesting phenomenon rather than a bug, provided it obeys the same ledger.

**Research risk:** simulations may never cross from cell colonies into complex organisms in accessible run time. We should therefore have both a minimally seeded origin world and a separate macro-organism-start scenario. Neither is a forced evolutionary stage; the latter is an explicitly seeded experimental condition.

---

## 4. Genetics, development and evolutionary dynamics

### Genotype and phenotype should be different data structures

A genome stores inherited instructions, parameters, and relationships; a phenotype is the instantiated organism produced in its specific developmental and environmental context.

Early implementation can use a compact modular genome rather than simulate nucleotide strings, translation, or every chemical reaction. DNA-level realism is unnecessary unless molecular evolution itself is the experiment.

Candidate schema:
- **Metabolism genes:** supported reactions, transport affinities, rate maxima, energy efficiency, reserve capacity and temperature optima.
- **Development genes:** modules, attachment points, recursive expansion limits, shape dimensions, symmetry rules, cell-state thresholds, tissue types and growth rates.
- **Material genes:** tissue density, stiffness, elasticity, permeability, pigmentation, repair capacity.
- **Sensor genes:** modality, receptor count, position/orientation, field of view, response spectrum, temporal sampling and noise.
- **Actuator genes:** attachment sites, resting length or joint angle, force limits, activation dynamics and energetic efficiency.
- **Controller genes:** neural nodes, directed connections, weights, biases, delays and local sensor/actuator bindings.
- **Life history genes:** maturity thresholds, dispersal, offspring investment, division conditions, repair and reproductive allocation.

Use stable innovation IDs or another homologous representation for genes that need crossover. Position in an array alone is not a stable biological identity. Mutation changes must be local where possible so most offspring are not instantly malformed.

### Evolutionary developmental biology (evo-devo)

Gene regulatory networks are a biological reason why small inherited changes can alter development in structured ways [22]. A direct genotype specifying every vertex and joint is simple to implement but can be brittle and poorly scalable.

Three candidate encodings:

| Encoding | Strength | Weakness | Recommendation |
|---|---|---|---|
| Explicit body part list + parent attachment | Simple and easy to inspect; robust early implementation | Duplicated information, difficult coordinated variation | Start here with modular IDs and duplication operators |
| Graph grammar / recursive modules | Repeated segments, branching, bilateral copies, scalable phenotypes | Requires bounded expansion, validity checking and careful mutation | Primary target for evolved complex body plans |
| Distributed cell developmental rules / GRNs | True local development and differentiated tissues; plausible transitions | Expensive, noisy, harder to debug and to generate viable bodies | Separate experimental track sharing the underlying metabolism and ancestry contracts |

A practical grammar: components emit a finite set of attachment sockets; modules can duplicate, mirror, branch, scale, terminate, or specify tissue properties. Development has a bounded material budget and maximum expansion. No names such as “fish tail” or “leg” need be encoded; generic part classes with physical affordances suffice.

**Symmetry:** allow inherited symmetry or repeated transformations but do not enforce bilateral structure globally. Radial, asymmetric and bilateral designs may specialize under different lifestyles. Coordinate mutations across paired modules via the developmental program, not a post hoc mirroring rule applied to all organisms.

**Validity rules:** nonnegative mass and dimensions, finite expansion, viable attachment geometry, connectivity, an actuator cannot reference a missing joint, and a sensor cannot refer to a nonexistent structure. Repair invalid mutations in predictable minimal ways or mark nonviable offspring; report which mechanism was used. Avoid accidentally biasing every mutation toward a predefined animal.

### Mutation and selection

- Point mutations: bounded perturbation of trait values and connection weights.
- Structural changes: add/delete/duplicate/modify body modules, sensory receptors, reactions and neural connections.
- Duplication can retain an essential function while allowing the copy to diverge.
- Regulatory changes can alter when or where a component appears rather than deleting an entire capability.
- Recombination should depend on homologous modules and viable offspring construction.
- Include deletion and shrinkage; there is no evolutionary preference for increased complexity.
- Asexual reproduction first; sexual reproduction/recombination later as a separate configurable mechanism. Genetic mixing should have biologically meaningful constraints.
- A rare horizontal-transfer mode could be explored for microbes, but parentage must be represented as reticulate history rather than falsely assigning one complete genome to both ancestors.

No global “best creature” filter in the persistent world. Each organism uses the same local survival and reproduction processes. Fitness is retrospective (e.g., reproductive contribution and descendant persistence), not an injected reward. NEAT-style protection of architecture innovation can be useful in a controlled lab; explicit fitness sharing or quotas in the main ecology would be an intervention and must be labeled, not confused with natural selection.

### Genetic diversity, speciation and drift

- Selection is context-dependent, interacting with genetic drift, migration, geographic isolation, and frequency-dependent interactions.
- Maintain a posteriori genetic or phenotypic clusters for analysis; species classification is a user-facing hypothesis, not an input that decides survival.
- For asexual organisms, a genetic-distance cluster is an operational definition, not a biological reproductive species.
- With sexual populations, mating compatibility and gene flow may form clusters, but avoid a magic species-boundary threshold as the sole explanation.
- The universe needs finite population sizes, multiple habitats and local dispersal for realistic demographic stochasticity and isolation.
- In a neutral scenario, allele frequencies should drift across replicate seeds rather than exhibit a consistent direction.
- Use an honest “founder / clade / morphotype / species cluster” distinction in the UI.

### Open-ended evolution

Taylor and collaborators identify open-ended evolution as a continuing challenge in ALife [3]. A useful world must support new viable functions, combinations and interactions, not just improvement along a fixed trait axis. EvolutionSim should measure novelty rather than announce it.

Track:
- Functional trait-space occupancy and new persistent regions.
- Morphological diversity, module reuse and structural innovation.
- Controller complexity, active pathways and causal contribution.
- New resource-use pathways and trophic links.
- Lineage persistence across generations.
- Phenotypic novelty relative to genetic distance.
- Innovation that survives in descendant populations, not one-off malformed offspring.
- Complexity changes in both directions.

Long runs with multiple seeds and a no-mutation baseline are necessary. A plateau may be a scientifically interesting result, not necessarily a failure to fix by increasing mutation or artificially rewarding complexity.

---

## 5. Metabolism, physiology and biogeochemistry

### 5.1 Core rule: no free energy or material

The system should use material inventories and energy budgets as central contracts. Suggested minimal conserved inventories: carbon, nitrogen, phosphorus (later sulfur/iron when those pathways matter), and relevant oxygen/redox species. Each inventory must have explicit sources, sinks and transfers.

For each agent, distinguish:
- **Structural biomass:** material forming the organism.
- **Reserve:** usable stored energetic substrate and raw material.
- **Available energy / metabolic work:** derived from feasible reactions; consumption for maintenance, construction and movement.
- **Reproductive reserve:** optional explicit allocation, or a tracked commitment against general storage.
- **External environment:** nutrient pools, dissolved gases, organic detritus and other material.

Do not count calories or an abstract "energy currency" as additional biomass. Chemical free energy changes with reactions; thermal dissipation leaves the usable budget. Light or geochemical substrates supply external energy; sinks include heat and exported material. World total usable energy is not a conserved constant in an open irradiated environment.

### 5.2 Reaction modules

Use a small reaction catalog rather than simulate proteins or ATP production molecularly at the start. The examples below are conceptual stoichiometric motifs, not complete biochemical equations for every pathway.

| Module | Inputs | Outputs / effect | Trade-off |
|---|---|---|---|
| Oxygenic photosynthesis | Light, inorganic carbon, nutrients, water | Organic substrate, O₂ | Light-limited and investment in photosynthetic machinery |
| Aerobic respiration | Organic substrate, O₂ | Available metabolic work, CO₂, water, heat | High yield under suitable conditions; oxygen required |
| Fermentation / anaerobic heterotrophy | Organic substrate | Work and reduced products | Lower yield in simplified module; product accumulation |
| Chemolithotrophy | Reduced chemical substrate and appropriate electron acceptor, inorganic carbon for autotrophs | Work and carbon fixation; oxidized products | Spatial redox dependence |
| Nitrogen transformation | Specific N compounds + appropriate substrates/conditions | Other N compounds | Enables different niches under oxic/anoxic conditions |
| Decomposition / extracellular digestion | Dead organics / organic substrates | Available substrates, mineral nutrient return, metabolic by-products | Spatial access, enzyme cost |

Do not treat all chemotrophs as autotrophs or all autotrophs as oxygen-producing. Separate carbon source, energy source and electron donor/acceptor where that distinction affects ecology.

Flux balance analysis represents networks by stoichiometry and constrained reaction fluxes [23]. It is useful for checking whether a metabolic pathway is feasible, but solving a full linear program per microbe per physics tick would be excessive. Use offline compilation/lookup tables or a few bounded local reaction rates with reactant-availability checks.

A reaction transaction with stoichiometry vector ν and extent ξ updates inventory x as:

`x_next = x + ν * ξ`

Limit ξ by kinetics, the available amounts of all consumed substrates, storage bounds and capacity. Request rates first, resolve contested substrates in deterministic proportion or explicitly documented competition policy, then commit deltas. Do not subtract nutrients during unordered iteration and silently clamp negatives; that creates update-order selection artifacts.

### 5.3 Kinetics

Monod-style uptake [24]:

`uptake = Vmax * biomass * S/(Ks + S) * f_temperature * f_pH`

Use consistent units: S concentration; Ks in the same units; Vmax per biomass per time. If f_temperature or f_pH is absent in a baseline experiment, explicitly set it to 1. Bound uptake by actual substrate inventory.

Droop-like quota model [25] separates nutrient acquisition from growth:

`growth_rate = μmax * max(0, 1 - Qmin/Q)`

where Q = intracellular nutrient per biomass, Qmin the minimum quota. Separate quotas for N and P can allow organisms to accumulate nutrients and subsequently grow. A minimum across limiting factors is a useful first approximation, but interactive/co-limitation models can be explored later.

A tractable light response:

`f_light = I/(K_I + I)`

Optional photoinhibition should be an independently parameterized response, not a sudden threshold. Photosynthetic investment has a construction and maintenance cost, and self-shading reduces photon availability.

### 5.4 Reserve and allocation

Dynamic Energy Budget (DEB) models motivate separating assimilation, reserve, maintenance, growth and reproduction [26]. We recommend a simplified DEB-inspired budget rather than claim full DEB parameterization.

Per interval:
- Assimilation: chemically feasible uptake and reaction flux.
- Maintenance: baseline cost related to living tissue, temperature and ion regulation.
- Neural/sensory operation: cost proportional to active processing, sensing and wiring/mass.
- Actuation: charge for activation and mechanical work, including isometric cost if appropriate.
- Repair: convert reserve and substrate to restored tissue at bounded efficiency.
- Growth: consumes both material and energy; limited by transport and developmental state.
- Reproduction: requires sufficient investment, maturity and material for offspring.
- Starvation: mobilize reserves and, optionally, accessible structure; then tissue failure/death.

Example:
`reserve_next = reserve + assimilated_available_energy - maintenance - actuation - sensing - repair - growth_cost - reproduction_cost`

Do not allow negative reserve by simply resetting it to zero while allowing work. Scale feasible activity, mobilize structure, or apply a defined failure outcome. An isometric muscle may consume energy despite no external work; charging only positive mechanical work would create exploitable free static forces.

### 5.5 Body size and transport

Surface-to-volume limitations create selection pressure for geometry, circulation and respiration. For similar scales, area scales approximately L² while volume/mass scales as L³; diffusion travel times scale roughly L²/D. A large cluster cannot automatically sustain all internal tissue with identical per-cell exposure.

Candidate implementation:
- Effective exchange surface and membrane permeability.
- Environmental oxygen and nutrient concentrations at the boundary.
- Local transport limit per tissue region or a sparse resource-network graph.
- An optional evolved exchange/supply module that improves delivery but has costs.
- Hypoxic or starved internal tissue loses function, not merely a global arbitrary size penalty.

Later add digestive storage and absorption, waste clearance, tissue repair, immune/barrier trade-offs, parasite access, reproduction and developmental growth. Avoid simulating vertebrate organs before the general functional requirements are present.

### 5.6 Marine resource fields

Marine models often use nutrient-phytoplankton-zooplankton-detritus (NPZD) abstractions [27], while trait-based ocean simulations show how spatial communities can emerge from varying physiology and an environmental model [28].

Proposed hybrid:
- Environmental grid: light, temperature, current vectors, dissolved inorganic carbon, dissolved O₂, limited N (e.g. one pool initially), phosphate, suspended/dissolved organic matter and detritus.
- Microbial agents or genotype-aware cohorts: diverse resource consumers/primary producers with physiological traits.
- Individual larger organisms: feeding, excretion, mortality and local movement.
- Detritus: particles or a field, sinking/drifting, decomposition and nutrient recycling.
- Surface boundary: light and optional gas exchange; document fixed/open boundary conditions.
- Bottom boundary: sediment inventory and remineralization; vents only if required by scenarios.
- Water exchange/currents transport dissolved resources and organisms.
- Nitrogen cycle refinements later: ammonium, nitrite, nitrate, N₂ and redox-specific reactions, based on ecological need [29].

Do not model both a full NPZD population and individually simulated producers/grazers without partitioning them; doing so double-counts resource fluxes. An aggregate field can represent the background population precisely when its contribution is not simultaneously simulated as individual agents.

The canonical marine C:N:P ratio near 106:16:1 is an approximate empirical reference, not a universal requirement; real stoichiometry varies [30]. Use it only as a calibration check or configurable initial template.

### 5.7 Field transport

For concentration C(x,t):

`∂C/∂t + ∇·(u C) = ∇·(D ∇C) + reactions + sources - sinks`

where u is current velocity and D diffusivity. Finite-volume fluxes across grid faces give a clear material balance. For a uniform explicit diffusion scheme on a Cartesian d-dimensional grid, a conservative stability bound is roughly `dt <= dx²/(2*d*D)`; advection also imposes a Courant constraint. The actual bounds depend on chosen discretization.

Use a mass-conserving update and positivity-safe transfer. Semi-Lagrangian transport is stable under large steps, but naive interpolation is not necessarily conservative; do not assume visual fluid techniques automatically conserve dissolved nutrients. Validate grid convergence at two or more resolutions.

**Why it matters:** microbial blooms, oxygen depletion, detritus accumulation, nutrient-limited production and different habitats should follow from the same transactions. Algal blooms do not universally consume oxygen by photosynthesizing; hypoxia can arise through respiration and subsequent microbial decomposition, particularly under poor mixing and at night.

---

## 6. Aquatic locomotion, creature morphology and physics

### 6.1 Scale matters

Reynolds number is a dimensionless measure of inertia relative to viscosity:

`Re = ρ * U * L / μ`

where ρ is fluid density, U a characteristic relative speed, L characteristic body length and μ dynamic viscosity.

Illustrative values in freshwater-like conditions (ρ ≈ 1,000 kg/m³, μ ≈ 0.001 Pa·s):
- 10 μm microbe swimming at 50 μm/s → Re ≈ 0.0005.
- 1 cm organism moving at 1 cm/s → Re ≈ 100.
- 20 cm swimmer moving at 0.5 m/s → Re ≈ 100,000.

The low-Re microbe is dominated by viscous resistance. A reciprocal back-and-forth stroke cannot produce net swimming in ideal low-Re Stokes flow (Purcell's scallop theorem) [31]. Larger swimmers can exploit inertia, vortices and reactive forces.

**Recommendation:** different hydrodynamic approximations for microbial vs macroscopic regimes, interpolated or selected by dimensionless scale. A single universal directional drag coefficient is not appropriate.

### 6.2 Physics solver options

| Approach | Strength | Limitation | Use |
|---|---|---|---|
| Rigid-body dynamics + articulated joints | Mature, clear masses/inertia, contacts, motors | Many independent complex bodies and contacts cost time; hydrodynamics must be added | Initial macroscopic body core |
| Reduced-coordinate articulation | Efficient tree-structured joint representation | Loops and soft tissues harder; integration complexity | Investigate with profiling when articulated body count is high |
| PBD/XPBD | Stable compliant constraints and useful deformable behavior; XPBD improves timestep/iteration dependence [32] | Physical fidelity and momentum/energy accounting require careful implementation | Flexible tissues, muscle lengths, tendons and soft structures |
| Particle / soft-body engine | Natural local links, damage and tissue-like structure | Particle count multiplies for large organisms, GPU synchronization and scale challenges | Separate cell/tissue research or later GPU path |
| Full CFD (Navier–Stokes, SPH, etc.) | Detailed flow behavior if properly resolved | Prohibitive for every creature in large evolving worlds; numerical fidelity depends on resolution | Offline/local calibration; not baseline world solver |
| Prescribed vector field + per-segment hydrodynamic force | Cheap and causally connected to body and flow | Incomplete wake feedback and interaction with complex vortices | Recommended baseline hybrid |

Rapier, a Rust physics engine, is worth benchmarking if compatible with the existing architecture; its joint types and documented determinism characteristics should be examined rather than assumed [33]. MuJoCo documents muscle/tendon/actuator abstractions [34] and can inform an offline validation reference. Not a prescription to replace the existing engine.

### 6.3 Local hydrodynamic forces

For a segment with orientation e, compute velocity at its actual submerged center of pressure relative to ambient flow (including angular motion):

`v_rel = v_segment + ω × r - u_water`

Decompose into components parallel and perpendicular to the segment's main axis. Illustrative force laws:
- Low-Re: `F = -C_parallel v_parallel - C_perp v_perp` with shape-dependent drag.
- Higher-Re: `F_i = -(1/2) ρ Cd_i A_i |v_i| v_i` per axis, with appropriate projected area.
- Add buoyancy: `F_b = ρ_fluid g V_displaced` opposite gravity; body weight is independent.
- Include angular resistance and distributed moment from application point.
- Add simplified reactive/added-mass models as needed for undulatory swimmers, validated against reference trajectories [35].

These are reduced models; anisotropic drag does not reproduce all fish hydrodynamics and can misestimate thrust/efficiency. Test whether an isolated passive body slows relative to the water, whether a non-reciprocal stroke propels a low-Re swimmer, and whether identical kinematics at different Re produce plausible trends.

An organism should never receive translational force simply because a neural output says “swim forward.” It should activate a joint, contract tissue, rotate a cilium/flagellum, manipulate a jet-like actuator with paired momentum exchange, or otherwise physically interact with the environment.

### 6.4 Muscles and joints

Proposed minimum actuator:
- Activation a in [0,1] with response time constant τ (no instantaneous perfect force).
- Maximum force or torque determined by tissue quantity and geometry.
- Force-length and force-velocity envelopes as simple bounded curves.
- Joint limits derived from morphology, with compliance and safe constraints.
- Passive restoring stiffness and damping separate from active energy use.
- A bounded energy and material cost for actuator tissue.

Mechanical power for a rotational actuator is `P = torque * angular_velocity`; for a linear actuator it is `P = force · velocity`. Positive mechanical work consumes energy with efficiency < 1. Add activation/maintenance cost to avoid free force at zero motion; negative work needs a clear dissipative/limited recovery model.

Check whether constraint solver adds net energy. Never let creatures exploit overlapping bones, teleportation, uncontrolled wall impulses, or constraint correction as an uncharged propulsion mechanism. Test randomized malformed bodies and monitor physically impossible speeds/powers.

### 6.5 Morphology representation

Use a central skeleton/tissue graph with:
- Body modules (volume, mass, inertia, density, structural class).
- Attachment locations in local coordinate frames.
- Joint descriptors (type, axes, constraints, passive stiffness).
- Actuator descriptors (supply, muscle properties, insertion points).
- Sensors (actual positions and directions).
- Feeding/ingestion geometry and contact interface.
- Tissue and surface properties including pigments.
- Render and collider representations derived from the same geometry.

Generic modules can produce straight bodies, repeated segments, fins, limbs, graspers, shells, flexible tentacles, asymmetric morphologies or stationary forms. A mouth should have a physical access region and cost; any number of mouths or eyes may occur subject to space, total resource cost, connectivity and functional feasibility. Avoid requiring every descendant to have one mouth, two eyes or fish-specific fins.

### 6.6 Continuous rendering

To remove gaps in the present experimental swimmers, begin with a procedural skinned mesh linked to the actual physical pose:
1. Compute a variable-radius centerline for a chain of segments.
2. Connect adjacent cross-sections with a continuous ring mesh, interpolating radii and normals.
3. Assign skinning weights anchored to neighboring modules.
4. For branch joints, use junction meshes or implicit-field blending; test self-intersections.
5. Derive fins and protrusions from module geometry.
6. Generate pigmentation using local body coordinates and inherited parameters.
7. Make mass/collision model independent of unnecessary visual tessellation, but ensure the visible silhouette approximately matches the interaction geometry.

More advanced options: capsule unions, signed-distance-field smooth unions, metaballs or skeletal implicit surfaces for complex branches. Cache phenotype templates per genome/shape and instance where possible. Rebuild geometry only when topology changes, not every physics step. Rendering need not simulate soft tissue if the physics uses an efficient approximation; misleading mismatched mouths, fins or visual occluders must be prevented.

### 6.7 Other physical systems in games

Game engines often separate broad-phase collision search, narrow-phase contact resolution, constraint solving, and presentation. Factorio development reports demonstrate the value of improving repeated workloads rather than assuming a rewrite will solve scaling [16]. Real-time fluid algorithms such as Stam's Stable Fluids [36] are valuable for visual fields and exploratory currents, but not automatically suitable for conservative biogeochemical transport.

Build simple reference cases with analytic or experimentally measured expectations. Calibration priority: fall/buoyancy, drag decay, single-joint torque response, actuator power, passive bending, net stroke displacement and contact stability at different timestep/solver settings.

---

## 7. Senses, behavior, intelligence and camouflage

### 7.1 Vision should be a real information channel, not a detection radius

The eye-evolution model of Nilsson and Pelger demonstrates a possible gradual path from a light-sensitive patch to a focused imaging structure under selection for spatial information [37]. It is an idealized optical/evolutionary argument, not a prediction of when digital eyes will appear.

Use modular sensory capabilities:
- Scalar irradiance receptor: intensity and/or spectral channels.
- Directional receptor: finite angle and orientation, partial shielding.
- Multiple directional receptors: gradient and source localization.
- Sampled visual field: angular bins of contrast, apparent size, bearing and movement.
- Higher spatial/spectral resolution: more receptor resources, processing cost, and perhaps increased sensitivity or detection under certain conditions.

Each new structure must deliver useful information that a simpler structure cannot access under some circumstances. A fixed array of full positional data for all organisms undermines evolution of sensing.

### 7.2 Ambient illumination and underwater visibility

A first-order downwelling illumination model is:

`I(z, λ) = I0(λ) * exp(-Kd(λ) * z)`

where Kd is diffuse attenuation for downwelling irradiance; it is not the same as attenuation of target contrast along a viewing path. The latter may use a separate effective beam/contrast coefficient c:

`C_apparent ≈ C_intrinsic * exp(-c * distance)`

This is a deliberately reduced model: real underwater visibility depends on scattering, path radiance, angular distribution, wavelength and background. Aksnes & Giske provide a biologically motivated aquatic visual-feeding model [38]. NASA ocean-color products include an observed diffuse attenuation coefficient at 490 nm, useful for environmental calibration [39].

Implementation hierarchy:
1. Candidate search with a spatial index, capped by physically plausible view distance.
2. Eye origin/orientation and field of view.
3. Occlusion by terrain, objects and bodies using a conservative ray or simplified visibility query.
4. Background estimate for actual viewing direction and depth, plus target visible silhouette/apparent angular size.
5. Intrinsic target-to-background contrast using pigment and illumination state.
6. Contrast attenuation and noise as a function of distance/turbidity.
7. Bin or encode sensory signal at evolved spatial/spectral resolution.
8. Deliver only sensory output to the controller; do not simultaneously give hidden target ID, perfect target position, prey classification or exact velocity without a justified sensor channel.

For initial performance, evaluate a small configurable set of angular bins and coarse spectral channels instead of rendering a high-resolution image for every creature. Use projected area and range to estimate angular coverage, finite sampling, and occlusion. Selected specimen can display reconstructed sensory bins for inspection; do not grant selected or visible agents better simulation sensing.

### 7.3 Countershading

Jose's desired emergent adaptation is an especially good validation target. Cuthill et al. demonstrate how appropriate pigmentation depends on lighting and concealment conditions [40]. Countershading can serve multiple functions (self-shadow concealment, background matching and others), and its utility depends on geometry, lighting and viewpoint.

Suggested experiment:
- Inherit top/bottom pigment and optionally a body-local continuous pigmentation gradient.
- Determine which side an observer sees using target orientation and viewing direction.
- Combine pigment reflectance with a simple directional illumination model.
- From below, evaluate contrast against a generally brighter upper-water background; from above, evaluate against a darker deeper-water or benthic background where appropriate.
- If turned upside down or in a differently illuminated habitat, advantage can change.
- Predator recognition uses the actual signal, not a bonus based on dark dorsal/light ventral trait values.
- Add pigment material/maintenance cost only if justified and documented; compare multiple costs.
- Validate detection range with matched targets differing only in pigment before evolving any creatures.
- Evolve multiple replicate worlds with overhead versus uniform lighting and different predator viewing distributions.
- Report the inherited pigment differences and actual encounter/consumption/survival evidence. A neutral null treatment should allow drift with no systematic direction.

Do not require countershading to emerge in every run. A transparent, disruptive, reflective, cryptic, nocturnal or burrowing strategy may be viable instead if the simulation permits it. Do not assume pigmentation alone predicts detectability.

### 7.4 Other sensory modalities

- Chemoreception: local concentrations and optionally comparisons across spatially separated receptors or short-term memory. No direct nearest-food coordinate.
- Mechanoreception: contact, joint proprioception, strain and coarse water-disturbance channels. Local disturbance can initially be a decaying proxy, clearly documented.
- Thermoreception and oxygen/salinity sensing: local stress and concentration signals.
- Later: pressure, electroreception, polarized light or acoustic sensing if environment and cost models support them.

Every sensor should have finite response speed, range or noise where relevant, and costs that scale with actual structures. Establish unit tests around sensor placement, blindness, occlusion and stimulus access.

### 7.5 Neural control and behavior

NEAT introduced topology augmentation, homologous innovation handling, and speciation to protect novel structures in externally scored tasks [41]. It offers strong ideas for genotype-controller evolution. Do not automatically import its fitness objective or species-level breeding policies into a persistent ecosystem.

Recommendations:
- Start with small fixed or minimal topology controllers that can expand and shrink.
- Use a flexible sensor-to-controller and controller-to-actuator binding layer. Adding a physical actuator should expose a corresponding potential neural endpoint; deleting it should invalidate or disconnect references predictably.
- Preserve innovation history for structural crossover when active.
- Recurrent edges can provide internal state and rhythms; use a synchronous or explicitly ordered update policy.
- Keep a separate internal physiological input set (energy, stress, age, tissue state). Avoid feeding the creature environmental truth that it cannot perceive.
- Assess distributed local controllers as an alternative to one large brain. Segment-level rhythmic oscillators or local circuits can generate coordinated movement when physically coupled.
- Introduce learning/plasticity only with heritable rules and metabolic consequences. Learned state need not be heritable; developmental capacity can be.
- Measure active network edges and sensor dependence, not merely parameter count.

Behavioral sophistication must be advantageous in some contexts and costly in others. Neural and sensory expenditure can be related to active processing, receptor investment and wiring or tissue mass rather than a flat scalar penalty unrelated to action.

### 7.6 Group dynamics

Reynolds' boids demonstrates the emergence of flock-like group motion from decentralized local rules [42]. In EvolutionSim, hard-coded separation/alignment/cohesion rules are useful as control/reference organisms or a visualization experiment, but should not be assigned to all creatures as innate perfect behavior.

Provide local sensory cues and actuators from which attraction, spacing, schooling, territoriality and pursuit can evolve. If a behavioral primitive is supplied by the genome, document that it is part of the starting capability rather than an emergent discovery. Consider niche construction and eco-evolutionary feedbacks: organisms change their environment, which changes selection [43].

---

## 8. Ecosystem dynamics: beyond predator and prey

Lotka–Volterra is a useful educational control, but an individual-based persistent world requires local accessibility, finite handling rates, reproduction delays, movement and resource turnover.

### 8.1 Feeding transactions

1. An animal senses or physically encounters a potential food item.
2. The feeding geometry intersects or accesses the item within its local reach and under relevant contact/handling constraints.
3. A bounded bite or substrate uptake consumes transferable biomass and its associated materials.
4. Digestion and absorption separate assimilated material from egested/unusable detritus.
5. Prey damage, transport and mortality update from actual tissue loss.
6. Costs of search, capture, handling and digestion are charged.

Physical reach, body size, defensible tissues, attack geometry, speed, grasping, sensory detection and energy cost can select for predator and prey morphologies. Avoid hard-coded predator tags or guaranteed meals on proximity. Record prey->consumer fluxes to reconstruct the food web.

For aggregated reference models, a saturating feeding functional response can be written:

`intake_rate = a * prey_density / (1 + a * h * prey_density)`

where a is search/attack coefficient and h handling time. Use this for calibration or cohorts; fully simulated contacts should produce their own effective functional response. Avoid applying both a contact-level capture and an unrelated bulk consumption rate to the same prey.

### 8.2 Resource niches and competition

- Light gradients, chemical gradients, substrate patches, temperature and oxygen define opportunities.
- Internal quota, transport and metabolism create trait trade-offs between fast growth in nutrient-rich environments and efficient resource use in nutrient-poor ones.
- Locally limited food and territory can stabilize different strategies or cause exclusion.
- Size-dependent interactions differentiate grazing, suspension feeding, predation and scavenging without requiring every niche to exist.
- Spatial refugia and seasonal forcing can support coexistence. Stable diversity must not require hand-maintaining a minimum count per species.
- Resource competition can result in a single dominating organism: record it as a result, then investigate alternative environments, not silently impose a diversity quota.

### 8.3 Symbiosis, parasites and mutualism

Begin with physical and biochemical mechanisms:
- A metabolic waste product for one organism can be a substrate to another.
- One agent can modify local resources and create a habitat for another.
- Co-location may reduce transport loss or improve defense.
- Parasites gain resources from hosts through a sustained physical or metabolic interface.
- Shared or transferred resources should have measured costs and benefits for both parties.

Do not script “mutualist species.” Measure whether a partnership increases participant persistence compared with controlled removal. Long-term vertical transmission, host-associated reproduction or endosymbiotic integration can be separate experiments after basic associations are reliable. Competition among symbionts and host defense may matter.

### 8.4 Disturbances and environmental change

Configurable day/night, seasons, mixing, current changes, nutrient inputs and oxygen loss can change selection pressures. Disturbances should have physical causes and recoverable resource states. Static geography first, consistent with the project's current intended scope; optional environmental forcing is not the same as adding full tectonic and climate models.

Distinguish world-driven and user-triggered events. A meteor-style world reset is unnecessary to create selection. Track what happened and its causal timing. Tests should be run across steady, periodic and stochastic conditions, with sensitivity to amplitude and frequency.

### 8.5 Food-web analysis

Ecopath with Ecosim is an established food-web modeling framework [44]. EvolutionSim can borrow the analytical concept rather than its exact model:
- Build an observed diet/transfer matrix from actual biomass and energy transactions over a reporting window.
- Summarize producer, consumer, detrital and exported flows.
- Show trophic position as an estimate from feeding rather than immutable species class.
- Report biomass stocks and net production separately.
- Track predator/prey network stability and extinctions.
- Compare material and energetic balances before and after interventions.

A functioning ecosystem must have sufficient continuous energy input, bounded nutrient losses and meaningful recycling. A stable-looking population maintained by hidden free-food spawning is not self-sustaining under the stated rules.

---

## 9. Plants, agriculture and soil: useful later extensions

Although EvolutionSim's current focus is aquatic evolution, agricultural and terrestrial models provide strong ideas about mechanistic growth and resource trade-offs. This does not require building a farming game or terrestrial animals now.

APSIM is a modular agroecosystem modeling framework coupling biophysical agricultural processes [45]. FAO AquaCrop is a crop growth model focused on crop responses to water availability [46]. Their utility is in the decomposition into conservation, environmental forcing, plant physiology and allocation. They are not game engines or general evolutionary models.

### 9.1 Plant/producer mechanisms

For aquatic producers first (algae, phytoplankton, plant-like anchored organisms), then land plants:
- Photosynthesis limited by absorbed light, internal carbon or nutrient state, and temperature.
- Respiration and maintenance.
- Competition for photons through canopy or tissue shading.
- Nutrient uptake and internal storage.
- Resource allocation to light-capturing tissue, support, uptake surfaces, reproduction and protective structures.
- Dormancy or dispersal mechanisms with investment costs.
- Predation/grazing, tissue damage and repair.
- Detrital decomposition and nutrient return.

A producer can grow as an agent with a branching morphological grammar. L-systems are a well-established procedural representation for plant development [47], but branching appearance alone does not simulate physiology. Environmental light, resource allocation and mechanical constraints should affect growth, and the resulting geometry should affect shading and exchange area.

### 9.2 Light and canopy competition

A simple canopy light model uses a Beer-type attenuation with leaf area index LAI:

`I_below = I_above * exp(-k * LAI)`

For spatially explicit vegetation, estimate leaf projected area under actual light direction or use coarse light-field accumulation. Refine only if enough agents compete meaningfully for uneven light. Light absorbed by one layer must be removed from the flux available below.

Track four optional plant functional components: uptake tissue, photosynthetic tissue, support/transport tissue and reproductive tissue. Allocation evolves under different light, nutrient and water constraints rather than assigning fixed visual plant types.

### 9.3 Soil water and nutrients (future land environments)

Use layered or voxel-based soil states, not every soil particle:
- Volumetric water content and water-holding capacity.
- Infiltration, drainage, root uptake, evaporation and transpiration.
- Organic matter / detritus pools and microbial decomposition.
- Mineral N and P pools, nutrient replenishment, runoff and leaching.
- Local pH/salinity or compaction only when it affects an experiment.
- Root geometry determining access, plus construction and maintenance costs.

A water balance for a soil patch:

`Δwater = precipitation + inflow - drainage - runoff - evaporation - plant_uptake`

All terms must share units and bounds. Model coupled nutrient transport and root absorption. Plants obtain energy from photons, not from water itself; water constrains physiology, transport and growth. Introduce weather forcing, dormancy, seed dispersal and drought tolerance only after the base balances work.

### 9.4 Agricultural experiments (optional observer interventions)

- Compare monoculture with mixed functional traits under the same finite resources.
- Nutrient addition can increase production but cause runoff, downstream blooms and oxygen depletion.
- Introduce drought/water availability scenarios and measure root/shoot allocation and reproduction.
- Select or transplant a lineage into another soil or light condition and compare with its ancestors.
- Monitor biomass yield, nutrient use efficiency, water use, soil organic matter and ecological recovery.
- Keep agriculture and artificial selection as named interventions, never confuse them with autonomous natural selection.

FAO's soil organic matter and nutrient-cycle guidance is useful for future model structure [48]. Crop-specific agronomy is not needed for the first aquatic world.

---

## 10. Performance and simulation-engine architecture

### 10.1 Multiscale representations

A macro-organism with 20 colliders, 12 joints, multiple sensors, an evolving controller and local feeding is not comparable to one simulated cell or GPU particle. Report relevant quantities separately: biological agents, active body modules, joints, contact pairs, sensor rays/bins, neural edges, field voxels, tick rates and hardware.

Recommended representation:
- **Background dissolved fields:** tiled finite-volume concentration grids.
- **Tiny organisms:** individually simulated or cohort-based depending on scenario and desired genealogy.
- **Macro-organisms:** fully individual reduced bodies, controllers and feeding.
- **Microscopy/development experiments:** local detailed cell mechanics linked to the same units and conservation rules.
- **Display:** visual representation independently sampled/interpolated from authoritative simulation state.

The super-individual concept is a published method for representing large ecological populations [49]. A cohort can represent multiple similar organisms, carrying abundance and per-individual traits/biomass. It is useful for vast microbial numbers but **does not preserve exact individual genealogies**. Maintain genotype bins and birth/death counts, split on meaningful mutation or dispersion, and compare with fully individual baseline runs. Label cohorts explicitly.

A key choice: do not reduce physical accuracy merely because an organism is offscreen. Such a camera-dependent world corrupts selection. Simulation fidelity may depend on intrinsic biological scale or an explicitly chosen experiment mode, not observation position. Rendering LOD, shadows and mesh detail can freely depend on camera distance.

### 10.2 Data flow

Proposed deterministic tick pipeline; this is a design candidate, not a statement about current code.

```
World clock + scheduled environment inputs
          |
Field transport / boundary fluxes (on scheduled intervals)
          |
Local sensory sampling (read snapshot + spatial index)
          |
Controller update -> activation requests
          |
Feasible actuation + physics/contact solve
          |
Interaction requests (feeding, uptake, adhesion, damage)
          |
Resource allocation + conservative transaction commit
          |
Maintenance / metabolism / growth / repair
          |
Deaths + reproductive eligibility -> offspring reservations
          |
Genotype mutation + phenotype construction / spawn
          |
History / accounting / snapshots / render extraction
```

Use explicit stage ordering and clarify when each state becomes visible. Newly spawned agents should not receive extra updates by virtue of insertion order. Death should settle inventory before removal. Concurrent requests for the same food or nutrient need deterministic/equitable arbitration. Use separate read/write buffers for grids and parallel state changes.

### 10.3 Different time scales

Illustrative scheduling ranges (measure against current game units):
- Physics: fixed substeps, potentially tens to hundreds per simulated second for active rigid bodies, chosen by stability.
- Controllers: low tens of updates per simulated second or task-dependent rate, with sample-and-hold actuators.
- Vision: staggered groups at lower frequency if detection and behavior remain plausible.
- Metabolism/energy: accumulate actual work/feeding fluxes and process them in physically consistent intervals.
- Nutrient diffusion/advection: timestep determined by stability, resolution and physical conditions, slower than physics where feasible.
- Development/reproduction: events or coarse scheduled checks, with birth costs explicitly reserved.
- Genealogy/history: event-driven; aggregate statistics on fixed reporting intervals.
- Rendering: frame-based interpolation, decoupled from simulation speed.

These are engineering starting points, not biological constants. A fast visualization should never silently skip expensive ecological processes. Compare outcome distributions at different frequencies.

### 10.4 Efficient simulation

- Packed hot state arrays / structure-of-arrays for position, velocity, mass, energy and flags; cold data/genomes in separate storage.
- Reuse shared immutable genome and body-template data with copy-on-write descendants and cached phenotype construction.
- Spatial hashing or uniform cell lists for local interactions in approximately uniform worlds; chunking or hierarchical structures for strong clustering.
- CSR-like sparse neural edges or batched fixed-capacity kernels; group networks by shape where useful.
- SIMD local kernels where profiling shows benefit.
- Parallel work by region, agent groups or independent requests; deterministic merges and careful handling of cross-region pairs.
- Incremental render extraction, instancing and GPU mesh data.
- Sparse/active regions for fields if boundary exchange remains correct.
- GPU compute only for sufficiently parallel workloads that avoid per-tick CPU↔GPU readback; e.g., environmental grids, particle/cell worlds, batched sensory computation. Test numerical consistency.
- Run headless with no render extraction for large experimental batches.
- Check pathological dense clusters; uniform spatial hashing can degrade toward all-pairs within a crowded cell.
- Preserve enough history to investigate novelty; don't store each full genome and body state every frame forever.

A CPU Rust baseline is a credible path. ALIEN's GPU implementation [2] is evidence that a radically different particle workload can scale on a GPU, not proof that rewriting an articulated ecosystem to CUDA will be faster. A portable compute route (for example wgpu) could be investigated if performance is genuinely GPU-suitable and Windows/macOS support is desired. Do not commit before profiling.

### 10.5 Determinism and replay

- Seed random streams per subsystem or stable organism/entity identifier, not unordered worker completion.
- Use stable conflict-resolution order or deterministic reductions.
- Record build version, configuration, random seed(s), field resolution, physics timestep and model/schema versions.
- Same-machine same-version exact replay is a reasonable first target; cross-architecture bitwise equality can require sacrificing SIMD/parallel speed. Rapier's docs distinguish determinism modes [33].
- If exact cross-platform replay is impractical, validate distributional consistency across seeds and platforms.
- Provide headless experiments with run configuration as text and machine-readable metrics.
- A checkpoint should include all physical and biological state needed to continue without reseeding or resetting ancestry.

### 10.6 Realistic benchmark suite

Publish results in agents/second or ticks/second, wall time per simulated ecological interval, median and p95 tick duration, peak RAM, save size, energy/mass residual, and hardware. Separate headless and rendered measurements.

| Scenario | Workload | Purpose |
|---|---|---|
| B0 — field only | Multiple chemical channels, advection/diffusion/reactions | Grid throughput and conservation |
| B1 — microbes | 5k, 10k, 50k, 100k simple individual agents or labeled cohorts | Local uptake/reproduction and density stress |
| B2 — articulated swim | Increasing body modules, sensor and actuator counts | Physics/control bottlenecks |
| B3 — mixed ecosystem | Producers, microbial populations, predators, prey, detritus | Real integrated performance target |
| B4 — dense contact / bloom | High local density and competing substrate requests | Worst-case spatial buckets and contention |
| B5 — overnight | Multiple seeds, headless, checkpoints, births/deaths | Stability, memory growth and novelty logging |
| B6 — interactive observer | Same B3 world with lineage UI and creature inspection | Rendering/UI overhead without altered selection |

Use varied actual population composition and genotype diversity; a fixed swarm of featureless bodies is not a credible maximum capacity result. Measure speedups on identical workloads and compare biological outputs. Initial 5–10k integrated agents is a project goal, not a verified benchmark.

---

## 11. Genealogy and the evolutionary laboratory

### 11.1 Actual history vs inferred classification

The simulator has access to true parentage; that is more valuable than inferring relationships only from the shapes of currently living animals.

Store:
- Stable organism ID, genome ID, parent ID(s), founder scenario ID.
- Birth/death time, location, generation definition and reason for death.
- Inherited mutation events, genetic material/ancestry links when relevant.
- Phenotype summary: size, body topology, metabolism, sensory investment, controller complexity and reproduction statistics.
- Aggregate population/clade statistics over time.
- Environmental context and resource/feeding interactions.
- Saved exemplar snapshots and genotype/phenotype reconstruction versions for important lineages.

An asexual history is naturally a branching parentage tree; sexual reproduction yields a pedigree DAG, and transferred genetic material can have separate ancestry. Avoid displaying a single tree as complete genetic ancestry where it is not. Tree-sequence/pedigree methods used in population genetics [50] suggest efficient approaches to retaining ancestry, particularly for sexual recombination; start with simple event records and selective archival summaries.

### 11.2 Observer UX

The desired experience is: “I left the world running overnight. What changed, and why?”

Recommended screens:
- World view: spatial distribution, depths, habitat overlays and organisms.
- Creature inspector: body/physics, available energy, diet, sensor view, neural activity, reproduction and lineage.
- Lineage browser: clade growth/extinction, trait change, extant and extinct representative snapshots; zoomable hierarchy akin to navigating a large tree, without copying OneZoom's interface [51].
- Ecosystem dashboard: biomass by resource pathway, O₂/carbon/N/P balance, niche occupancy, food-web flows and local maps.
- Experiment manager: scenario configs, pause/speed, interventions, seeds, headless runs, comparison of replicates.
- Journal: major innovations, lineage divergence, shifts in metabolism, ecological transitions, mass mortality or recovery; link to evidence and label inferred causes as hypotheses.

Detect events by thresholds and effect sizes over windows; allow severity controls. Example: report “This clade's recorded offspring and biomass increased after the oxygen drop; a higher measured anaerobic contribution coincided with it,” not “They evolved anaerobic respiration to survive” unless controlled evidence supports a causal interpretation.

### 11.3 Ancestor-descendant controlled experiments

Allow the user to retrieve an ancestor genome and descendant genome, instantiate both in an identical scenario, and compare:
- Growth/maintenance and substrate use.
- Energetic cost of transport.
- Speed, turning, net distance and actuator work.
- Detection against controlled backgrounds.
- Survival and reproductive output.
- Interaction with different competitors or prey.

Test multiple seeds, equal initial conditions and randomization. If developmental plasticity matters, specify whether the ancestral phenotype or reconstructed genome is compared. A transplant is an experiment, not a modification to the historical record.

### 11.4 Scientific validation

Pattern-oriented modeling uses multiple observed patterns to constrain and assess agent-based models [52]; the ODD protocol is a useful structured model-description standard [53]. A game claiming realism should state what it models and where approximations apply.

Record for each subsystem: purpose, entity/state variables, scales/units, update process, initialization, inputs, assumptions, design concepts, validation metrics, known failure modes, and links to sources. Apply light-weight ODD-style documentation. Do not present the simulator as a quantitative ecological predictor without calibration and empirical validation.

---

## 12. Practical experiments and acceptance tests

These experimental tests are not an exhaustive unit-test mandate. They are a small set of high-leverage checks that make the evolutionary results trustworthy.

| ID | Mechanism / experiment | Acceptance evidence |
|---|---|---|
| E01 | Single sealed nutrient patch, no external material exchange | C/N/P inventories close within predeclared numerical tolerance for all transfers and deaths; no negative concentrations |
| E02 | Microbial chemostat or finite substrate | Growth slows as limiting external substrate/quota falls; balance includes inflow/outflow |
| E03 | Light-depth gradient | Photosynthetic output decreases in insufficient light; phototroph distributions respond across replicates |
| E04 | Oxygen-limited aerobic consumer | Anaerobic/low-O₂ strategies behave according to module constraints; no aerobic free work without O₂ |
| E05 | Closed recycling loop with external energy | Material recirculates through producers, consumers and detrital pools; usable energy dissipates |
| E06 | Neutral inheritance | No-mutation runs show stable genotype; neutral replicate runs show drift rather than systematic trait increase |
| E07 | One beneficial resource-affinity mutation | Advantage under corresponding limiting environment, not universally superior; demonstrate measured births and fluxes |
| E08 | Isolated body in stationary water | Passive body decelerates, buoyancy trends are correct, and no solver-generated sustained propulsion |
| E09 | Micro-scale reciprocal versus non-reciprocal stroke | Reduced-model validation against appropriate low-Re expectations |
| E10 | Single joint under known load | Activation, torque, motion and energy ledger agree within test tolerance |
| E11 | Body/controller co-design lab | Randomized body grammars yield viable variation and measured locomotion under transparent test conditions |
| E12 | Blind predator with no alternative prey cues | Cannot obtain precise visual target data; compare matched sensor-bearing predator |
| E13 | Countershading direction and angle | Detection differences predicted by background geometry, turbidity and illumination; no direct camouflage reward |
| E14 | Feeding and death | Transfer removes prey material and distributes it among consumer, waste and detritus appropriately |
| E15 | Adhesion after division | Heritable conditions produce stable colonies; large clusters exhibit diffusion/size constraints |
| E16 | Speciation/geographic isolation | Reduced gene flow and divergent environments may lead to divergence; compare connected scenario |
| E17 | Ancestor transplant | Same archived genome can be reconstructed according to recorded schema, tested under equal conditions |
| E18 | Save/replay | Checkpoint resumes without double-spawn, lost reserves, discontinuity in ancestry or missing RNG state |
| E19 | Time-step / resolution sensitivity | Compare conservation and ecological outcome distributions; document approximation sensitivity |
| E20 | Integrated unattended world | Repeat long runs across seeds; inspect population, biomass, novelty and crashes; no hidden reseeding unless scenario explicitly enabled |

Predeclare tolerances based on units and precision; do not pass tests by arbitrary broad clamps. Track actual causes of failures and verify no visual/UI-dependent evolution.

---

## 13. Prioritized development backlog

Each work package has a narrow deliverable and a scientific acceptance condition. Claude should inspect the repository and map these into existing modules before writing code. If a system already exists, verify it rather than replace it automatically.

| Priority | Work package | Deliverable | Dependencies / evidence |
|---|---|---|---|
| P0.1 | Model inventory | Map present runtime, genotypes, physics, ecology, saves, tests and performance; identify disconnected lab systems | Repository audit; baseline benchmark |
| P0.2 | Shared units and ledger | Units registry, material/energy transactions, deterministic contention and per-agent/environment audit | E01, E04, E14 |
| P0.3 | Persistent evolutionary identity | Stable IDs, parent(s), genotype versions, mutation and birth/death record | E06, E17, E18 |
| P0.4 | Common phenotype contract | One morphology/sensor/actuator/metabolism interface used in lab and world | E08, E10, E11 |
| P0.5 | Reproduction in main world | Physically embodied organisms acquire resources and reproduce with heritable changes | E07, E14, E20 |
| P1.1 | Field transport | Conserved spatial O₂, carbon, N, P, detritus + light and currents | E01–E05, E19 |
| P1.2 | Reduced hydrodynamics | Per-segment force calculation, scale-dependent drag, buoyancy, charged actuation | E08–E10 |
| P1.3 | Modular morphology | Variable bodies, attachment grammar and structural mutation/cost; continuous mesh | E11 |
| P1.4 | Actual perception | Orientation, contrast, visibility, occlusion, reduced angular sensing; no privileged coordinates | E12–E13 |
| P1.5 | Ecological instrumentation | Food-web ledger, local environmental summaries, daily lineage journal | E05, E14, E20 |
| P2.1 | Microbial founders and colonies | Heritable simple uptake and reproduction; adhesion, collective resources and diffusion constraints | E02–E04, E15 |
| P2.2 | Evo-devo experiments | Module duplication, symmetry and local developmental rules; compare viable variation | E11, E15 |
| P2.3 | Scalable simulation | Profile real workloads and improve bottlenecks; explicit cohort mode for huge microbial populations | B0–B6, E19 |
| P2.4 | Laboratory tools | Scenario configs, headless runs, comparison across seeds, ancestor transplant | E17–E20 |
| P3 | Major transitions and extensions | Differentiation, transport, symbiosis, land plant/soil experiments as research modules | Earlier contracts and reliable base ecosystem |

**Do not wait for the entire microbial-to-animal transition before making the game interesting.** Deliver an integrated macro-organism ecosystem with a validated microbial foundation and an origin-world experiment. Let the latter test whether increasingly complex forms arise, with no guarantee. Both share mechanisms and ancestry concepts rather than being unrelated demos.

### Suggested next development sprint

1. Obtain current Rust repository architecture and run a baseline integrated world and lab benchmark unchanged.
2. Audit all sources of agent energy, biomass and reproduction; list every hidden subsidy and nondeterministic resource mutation.
3. Implement or consolidate a single ledger transaction interface and energy/biomass debug overlay.
4. Move one genuinely articulated lab phenotype into the normal persistent ecosystem, with a limited controller, charged actuator, physically bounded feeding and normal birth/death.
5. Add mutation of one functional body trait and one sensor/controller trait, preserving ancestry.
6. Create four reproducible scenarios: neutral inheritance, resource competition, single-body hydrodynamics, predator detection.
7. Profile the integrated workload, not just the physics or microbe benchmark.
8. Archive a run, inspect lineage history and identify the strongest real bottleneck before expanding.

**Definition of milestone:** an independently reproducible world in which a physical, heritable organism can obtain resources through its body and senses, spend them to move and survive, produce modified offspring, and leave an inspectable lineage history. An increase in performance or visual quality without this loop is not the same milestone.

---

## 14. Research data and calibration sources

These are candidate sources for ranges, empirical comparison and educational context; their use will require checking units, metadata, provenance and license terms. Do not import named Earth species as predefined creatures in the autonomous evolution mode.

| Dataset | Potential use |
|---|---|
| Open Tree of Life [18] | Reference phylogenetic relationships, nomenclature and educational context; not required for simulated lineage generation |
| WoRMS [54] | Authoritative marine taxonomic names and synonyms for comparison |
| Ocean Biodiversity Information System (OBIS) [55] | Observed marine occurrence and habitat context; presence/no presence and sampling bias are not direct abundance |
| FishBase [56] | Real fish diversity, lengths, habitat and ecological trait ranges; use distributions and relationships, not copied species designs |
| NASA ocean-color / Kd490 [39] | Example optical attenuation and chlorophyll-related environmental context |
| TRY plant trait database [57] | Future plant functional trait distributions; check access conditions and coverage |
| Experimental and published hydrodynamics literature [31, 35] | Drag, stroke efficiency and scale-regime test cases |
| APSIM / AquaCrop [45, 46] | Terrestrial reference scenarios and plant/soil response models |
| PhysiCell [12] | Published multicellular simulation examples and architectural patterns (different application domain) |

Calibration should use multiple patterns, not one attractive trajectory: population time series, trait distributions, biomass, encounter rates, spatial distributions and conservation. Maintain a parameter provenance table (symbol, units, source, range, chosen value, confidence, sensitivity).

---

## 15. Questions and hypotheses for further research

- What minimum mutable developmental language preserves viability while enabling new functional topologies?
- When do spatial heterogeneity and temporal variation maintain multiple niches rather than select the strongest generalist?
- Under what modeled resource constraints is multicellularity favored, and when are smaller organisms optimal?
- Can decentralized local controllers produce robust articulated locomotion more cheaply than global neural networks?
- How does accessible sensory resolution alter predator–prey dynamics under varying turbidity?
- Does pigmentation adapt to background and viewpoint, rather than to an artificial detection metric?
- Are observed “complexity increases” functional and persistent, or merely genome bloat?
- What changes when microbial resource cycling is represented by individual agents instead of cohorts?
- Which components dominate runtime as anatomy, population and neuroevolution scale? Which admit GPU batching without breaking reproducibility?
- Can the emergence of new resource niches be detected from the food-web ledger before visible new morphologies appear?
- How important are reproductive bottlenecks and within-organism resource conflict to stable multicellular lineages?
- What metrics best predict whether a world will continue generating novel functional adaptations after many generations?

These are research questions, not assumed results. The long-term promise of EvolutionSim should be discoveries made in its worlds, with enough evidence to tell the difference between a real result and a numerical artifact.

---

## 16. Annotated source index

The numbered items below were identified through public research searches; selected central sources were opened for more context. This is a starting bibliography, not a systematic-review protocol or independent replication. The linked project pages state their own developer-reported scope. All synthesis, proposed schemas, model integrations and acceptance tests above are recommendations for EvolutionSim.

1. **Ecosystem — official overview.** Physics-driven bodies, evolving brains, ecology and perception, the closest directly relevant commercial comparison. https://www.ecosystem-game.com/home/
2. **ALIEN — Artificial Life Environment.** Open-source repository describing GPU-based particle/cell simulation, local neural systems, energy and evolving construction. https://github.com/chrxh/alien
3. Taylor et al. (2016), **Open-Ended Evolution: Perspectives from the OEE Workshop in York.** Research challenges and differing concepts of open-endedness. https://pubmed.ncbi.nlm.nih.gov/27472417/
4. Sims, K. (1994), **Evolving Virtual Creatures.** SIGGRAPH; graph-encoded bodies and controllers. DOI: 10.1145/192161.192167. https://www.karlsims.com/evolved-virtual-creatures.html
5. Komosinski & Ulatowski, **Framsticks: three-dimensional simulation and evolution; model assumptions.** https://www.framsticks.com/ ; https://www.framsticks.com/a/al_model.html
6. Lenski et al. (2003), **The evolutionary origin of complex features.** Nature 423, 139–144. Digital evolutionary experiments. https://www.nature.com/articles/nature01568
7. **Polyworld** project repository. https://github.com/polyworld/polyworld
8. **The Bibites** official project overview. https://www.thebibites.com/about/
9. **Thrive** open-source game and developer wiki. https://revolutionarygames.itch.io/thrive ; https://wiki.revolutionarygamesstudio.com/wiki/CPA_System
10. Grand, Cliff and Malhotra, **Creatures: Artificial Life Autonomous Software Agents for Home Entertainment.** Technical precedent. https://www.sussex.ac.uk/informatics/cogslib/reports/csrp/csrp434.pdf
11. Chan, B. (2019), **Lenia: Biology of Artificial Life.** Complex Systems. https://www.complex-systems.com/abstracts/v28_i03_a01/
12. Ghaffarizadeh et al. (2018), **PhysiCell: An open source physics-based cell simulator for 3-D multicellular systems.** PLOS Computational Biology. https://doi.org/10.1371/journal.pcbi.1005991
13. Bhatia et al. (2021), **Evolution Gym: A Large-Scale Benchmark for Evolving Soft Robots.** NeurIPS. https://papers.nips.cc/paper_files/paper/2021/hash/118921efba23fc329e6560b27861f0c2-Abstract.html
14. **Eco** official project / wiki. https://play.eco/ ; https://wiki.play.eco/en/index.php?stable=1&title=Pollution
15. **Anim­ating Rain World and its many squishy, stretchy creatures.** GDC presentation coverage. https://www.gamedeveloper.com/art/video-animating-i-rain-world-i-and-its-many-squishy-stretchy-creatures
16. **Factorio Friday Facts #421 — Optimizations 2.0.** Official engineering blog. https://factorio.com/blog/post/fff-421
17. Hug et al. (2016), **A new view of the tree of life.** Nature Microbiology 1, 16048. https://www.nature.com/articles/nmicrobiol201648
18. **Open Tree of Life.** Published phylogenies and taxonomic synthesis. https://opentreeoflife.github.io/
19. Alberts et al., **The Genetic Systems of Mitochondria and Plastids.** Molecular Biology of the Cell, NCBI Bookshelf. https://www.ncbi.nlm.nih.gov/sites/books/NBK26924/
20. West et al. (2015), **Major evolutionary transitions in individuality.** PNAS. https://pmc.ncbi.nlm.nih.gov/articles/PMC4547252/
21. Ratcliff et al. (2012), **Experimental evolution of multicellularity.** PNAS. https://pmc.ncbi.nlm.nih.gov/articles/PMC3277146/
22. Davidson (2011), **Evolution of gene regulatory networks controlling body plan development.** Cell. https://pmc.ncbi.nlm.nih.gov/articles/PMC3076009/
23. Orth, Thiele & Palsson (2010), **What is flux balance analysis?** Nature Biotechnology. https://www.nature.com/articles/nbt.1614
24. Monod (1949), **The growth of bacterial cultures.** Annual Review of Microbiology. https://www.annualreviews.org/content/journals/10.1146/annurev.mi.03.100149.002103
25. **A model of phytoplankton growth on multiple nutrients based on Michaelis-Menten-Monod uptake, Droop's growth and Liebig's law.** Ecological Modelling. https://www.sciencedirect.com/science/article/pii/S0304380096019199
26. **An introduction to Dynamic Energy Budget models with special emphasis on parameter estimation.** Journal of Sea Research. https://www.sciencedirect.com/science/article/pii/S1385110106000311 ; also see NicheMapR DEB implementation, https://onlinelibrary.wiley.com/doi/full/10.1111/ecog.04680
27. **LibBi: NPZD reference model.** Example of a nutrient-phytoplankton-zooplankton-detritus formulation. https://libbi.indii.org/packages/NPZD.html
28. Follows et al. (2007), **Emergent biogeography of microbial communities in a model ocean.** Science. https://pubmed.ncbi.nlm.nih.gov/17395828/
29. **The marine nitrogen cycle: recent discoveries, uncertainties and the potential relevance of climate change.** https://pmc.ncbi.nlm.nih.gov/articles/PMC3682741/
30. **Global patterns in marine organic matter stoichiometry driven by phytoplankton ecophysiology.** Nature Geoscience (2022). https://www.nature.com/articles/s41561-022-01066-2
31. Purcell (1977), **Life at low Reynolds number.** American Journal of Physics. https://materias.df.uba.ar/edlm1a2022c2/files/2022/10/Purcell_1977.pdf
32. Macklin, Müller & Chentanez (2016), **XPBD: Position-Based Simulation of Compliant Constrained Dynamics.** https://mmacklin.com/xpbd.pdf
33. **Rapier physics engine documentation** (Rust): https://rapier.rs/docs/ ; joint constraints https://rapier.rs/docs/user_guides/rust/joint_constraints/ ; determinism https://rapier.rs/docs/user_guides/bevy_plugin/determinism/
34. **MuJoCo computation documentation.** Actuation, dynamics and muscle model references. https://mujoco.readthedocs.io/en/latest/computation/
35. Lighthill, **Large-Amplitude Elongated-Body Theory of Fish Locomotion.** https://epubs.siam.org/doi/10.1137/1.9781611970517.ch5 ; related body–fluid coupling work https://pmc.ncbi.nlm.nih.gov/articles/PMC3027469/
36. Stam (1999), **Stable Fluids.** SIGGRAPH. https://users.cs.northwestern.edu/~jet/Teach/2004_1winAdvGraphics/Papers/SIGG99stamFluids.pdf
37. Nilsson & Pelger (1994), **A pessimistic estimate of the time required for an eye to evolve.** Proceedings B. https://pubmed.ncbi.nlm.nih.gov/8008757/
38. Aksnes & Giske (1993), **A theoretical model of aquatic visual feeding.** Ecological Modelling. https://www.sciencedirect.com/science/article/pii/030438009390007F
39. **NASA MODIS diffuse attenuation coefficient product (Kd490).** https://modis.gsfc.nasa.gov/data/dataprod/kd_490.php
40. Cuthill et al. (2016), **Optimizing countershading camouflage.** PNAS. https://pubmed.ncbi.nlm.nih.gov/27807134/
41. Stanley & Miikkulainen (2002), **Evolving neural networks through augmenting topologies.** Evolutionary Computation. https://pubmed.ncbi.nlm.nih.gov/12180173/
42. Reynolds (1987), **Flocks, Herds, and Schools: A Distributed Behavioral Model.** https://red3d.com/cwr/papers/1987/boids.html
43. **Eco-evolutionary feedbacks in community and ecosystem ecology: interactions between the ecological theatre and the evolutionary play.** https://pmc.ncbi.nlm.nih.gov/articles/PMC2690506/
44. **Ecopath with Ecosim — overview.** Food-web analysis and ecosystem modeling. https://ecopath.org/about/
45. **APSIM Agricultural Production Systems sIMulator.** https://www.apsim.info/apsim-model/
46. **FAO AquaCrop.** Crop water productivity model. https://www.fao.org/aquacrop/overview/en
47. Prusinkiewicz & Lindenmayer (1990), **The Algorithmic Beauty of Plants.** https://algorithmicbotany.org/papers/
48. **FAO, The importance of soil organic matter.** https://www.fao.org/4/a0100e/a0100e02.htm
49. Scheffer et al. (1995), **Super-individuals: a simple solution for modelling large populations on an individual basis.** Ecological Modelling. https://dare.uva.nl/id/f9112ea8-31b6-447b-b442-3d7ad05af8ae
50. Kelleher et al. (2018), **Efficient pedigree recording for fast population genetics simulation.** https://pmc.ncbi.nlm.nih.gov/articles/PMC6233923/ ; tree sequence simplification tutorial https://tskit-dev.github.io/tutorials/simplification.html
51. **OneZoom tree of life explorer.** https://www.onezoom.org/
52. Grimm et al. (2005), **Pattern-oriented modeling of agent-based complex systems: lessons from ecology.** Science. https://pubmed.ncbi.nlm.nih.gov/16284171/
53. Grimm et al. (2020), **The ODD protocol for describing agent-based and other simulation models: a second update.** https://pubs.usgs.gov/publication/70209554
54. **World Register of Marine Species (WoRMS).** https://www.marinespecies.org/about.php
55. **Ocean Biodiversity Information System (OBIS).** IOC-UNESCO. https://www.ioc.unesco.org/en/obis
56. **FishBase.** https://www.fishbase.org/
57. **TRY Plant Trait Database.** https://www.try-db.org/

---

## 17. Handoff to Claude: instructions for using this document

Read the report, then inspect the live project and its existing design history. Do not assume the backlog is already implemented, do not rewrite the Rust/Bevy architecture by default, and do not copy code/art/creature designs from commercial games. Log architectural alternatives and benchmark relevant options.

Prioritize a conserved, causal integrated loop and instrument it. Build the smallest useful mechanism, run the relevant validation experiment, measure its computational cost, and only then expand complexity. Separate established scientific modeling concepts, proposed game approximations, and hypotheses about emergent outcomes. Preserve original scenarios and checkpoints; make potentially disruptive experiments in isolated branches/worktrees.

The desired success is a world where Jose can follow real lineages, observe surprising adaptations and determine what mechanisms allowed them to survive. A more complicated game is not necessarily a more realistic or useful one.

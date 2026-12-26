# Research notes for EvolutionSim

Collected 2026-12-21 on `codex/living-ocean-foundations` after ECO-8/ECO-9 landed. Each entry records the citation, a verifiable identifier, the finding that matters here, how it maps onto the desktop simulation, and its limits. Add new entries the same way; do not cite from memory without an identifier.

## Foraging and reserve decisions

### Charnov 1976 — the marginal value theorem

- **Citation:** Charnov, E. L. (1976). Optimal foraging, the marginal value theorem. *Theoretical Population Biology* 9(2), 129–136. DOI: [10.1016/0040-5809(76)90040-X](https://doi.org/10.1016/0040-5809(76)90040-X)
- **Finding:** A predator maximizing net energy intake should leave a patch when the instantaneous intake rate there drops to the environment-wide average rate. Diet breadth and patch departure follow from comparing marginal gains, not total gains.
- **Applicability:** The ECO-8 counters (attempts, encounters, ingestions, missed attempts by reserve level and source) are exactly the measurements an MVT-style analysis needs. Once neural `eat` effort evolves, test whether families approach the marginal rule: animals should persist on rich tiles and abandon depleted ones, and low-reserve animals should accept lower-efficiency sources (the 0.1 efficiency outside-mask bites already implement "starving animals accept anything").
- **Limits:** The theorem assumes an optimizer; our animals are evolved neural controllers that may never reach the optimum. Use it to generate hypotheses about what selection should favor, not as a pass/fail test of the sim.

### Mangel & Clark 1989; Houston, Clark, McNamara & Mangel 1988 — state-dependent behavior

- **Citation:** Mangel, M. & Clark, C. W. (1989). *Dynamic Modeling in Behavioral Ecology*. Princeton University Press. Monographs in Behavior and Ecology. Review: Houston, A., Clark, C., McNamara, J. & Mangel, M. (1988). Dynamic models in behavioural and evolutionary ecology. *Nature* 332, 29–34. DOI: [10.1038/332029a0](https://doi.org/10.1038/332029a0)
- **Finding:** The adaptive value of an action depends on the actor's state (energy reserves, condition), because state changes the value of the future. Stochastic dynamic programming over a state variable like stored energy predicts state-dependent foraging risk acceptance, reproduction thresholds and migration.
- **Applicability:** This is the theory behind our reserve thresholds. The starving threshold (0.3 × max) and critical hunger (0.1 × max) in `forage_system` are hand-placed versions of the state-dependent switch. The ECO-8 finding that 67–93% of missed attempts happen below the starving threshold is a state-conditional measurement; the next question is whether evolved `eat` effort tracks reserve level the way the theory predicts (high effort when reserves are low, willingness to accept poor sources).
- **Limits:** Dynamic programming solves for the optimal policy; evolution approximates it. Also our energy is a single scalar — the theory's richer state spaces (condition, information) are future work.

### Brown, Gillooly, Allen, Savage & West 2004 — metabolic theory of ecology

- **Citation:** Brown, J. H., Gillooly, J. F., Allen, A. P., Savage, V. M. & West, G. B. (2004). Toward a metabolic theory of ecology. *Ecology* 85(7), 1771–1789. DOI: [10.1890/03-9000](https://doi.org/10.1890/03-9000)
- **Finding:** Metabolic rate scales with body mass (≈ M^3/4) and temperature (Boltzmann–Arrhenius), and this single rate controls resource uptake, mortality, development and population growth across levels of organization.
- **Applicability:** Our metabolism already scales with size and tile temperature (`metabolism_system` applies thermal and oxygen multipliers to a size-based rate). Use the paper's exponents as a sanity check when tuning: development time, mortality and carrying capacity should co-vary with the metabolic rate the way the theory predicts. It also justifies making maintenance the dominant energy sink rather than an afterthought.
- **Limits:** The 3/4 exponent is debated and fitted to real organisms spanning many orders of magnitude; our size range is narrow. Treat it as a qualitative anchor.

## Reproduction and investment

### Smith & Fretwell 1974 — offspring size versus number

- **Citation:** Smith, C. C. & Fretwell, S. D. (1974). The optimal balance between size and number of offspring. *The American Naturalist* 108(962), 499–506. DOI: [10.1086/282929](https://doi.org/10.1086/282929)
- **Finding:** With a fixed reproductive budget and diminishing returns of offspring fitness versus investment per offspring, parental fitness is maximized by giving each offspring the investment where the fitness curve's tangent passes through the origin — more investment than that is wasted, less produces nonviable young.
- **Applicability:** The maternal funding rule (`maternal_investment` × max energy as endowment, plus the 50% REPRO_OVERHEAD) is a Smith–Fretwell investment with a hard gate. The ECO-10 family persistence data (births, mean birth energy, family survival) can test whether evolved `maternal_investment` converges toward the level that maximizes surviving offspring rather than the maximum affordable endowment.
- **Limits:** The model assumes offspring fitness depends only on investment; in our sim it also depends on where and when the offspring lands, which the theory ignores.

## Competition and plant economics

### Tilman 1982 — resource competition (R*)

- **Citation:** Tilman, D. (1982). *Resource Competition and Community Structure*. Princeton University Press. Monographs in Population Biology, 296 pp.
- **Finding:** The species that can hold a resource at the lowest equilibrium level (R*) excludes the others on that resource; coexistence requires trade-offs across multiple limiting resources and heterogeneous supply. Essential versus substitutable resources have distinct zero-net-growth geometries.
- **Applicability:** Our tiles are exactly Tilman-style resource patches (nutrients, CO2, H2S, CH4, light) and `assimilate` implements Liebig-style limitation (growth capped by the scarcest input). The funded-bud rule from ECO-9 makes plant food a real draw on tiles, so R* logic now applies: a plant species that depletes a tile below its own bud-growth requirement will stop feeding grazers. Use R* reasoning when interpreting ECO-10 family persistence — a plant family that "wins" may be the one that starves its own food supply.
- **Limits:** The theory assumes equilibrium and fixed consumption vectors; our plants move, sway and reproduce, and grazers couple the resource loops back.

## Digital evolution methodology

### Yaeger 1994 — PolyWorld

- **Citation:** Yaeger, L. (1994). Computational Genetics, Physiology, Metabolism, Neural Systems, Learning, Vision, and Behavior or PolyWorld: Life in a New Context. *Proc. Artificial Life III*, pp. 263–298. PDF: [shinyverse.org/al4ai/papers/Yaeger.Polyworld.pdf](https://shinyverse.org/al4ai/papers/Yaeger.Polyworld.pdf)
- **Finding:** A closed ecology where every behavior (including neural activity) is billed in energy, corpses become food, and size/strength trade storage capacity against maintenance produces emergent niches and population dynamics without explicit fitness functions.
- **Applicability:** PolyWorld's ledger structure is the closest published analogue to our design — two energy stores (health vs food value), behavior-to-energy conversion factors, size-scaled capacity. Their finding that energy accounting alone generates niche structure supports our choice to make maintenance and intake the primary selective pressures. Their separation of health-energy from food-value-energy is a design option for our corpse/meat path.
- **Limits:** PolyWorld's agents see a rendered retina; our sensors are vector summaries, so conclusions about vision-driven evolution do not transfer directly.

### Lenski, Ofria, Collier & Adami 1999 — digital organisms

- **Citation:** Lenski, R. E., Ofria, C., Collier, T. C. & Adami, C. (1999). Genome complexity, robustness and genetic interactions in digital organisms. *Nature* 400(6745), 661–664. DOI: [10.1038/23245](https://doi.org/10.1038/23245)
- **Finding:** Complex digital organisms (evolved under metabolic rewards) are more robust to single mutations than simple ones, and epistatic interactions between mutations are common — mutation effects are not additive.
- **Applicability:** Directly relevant to how we interpret mutation experiments (ECO-11): a single-gene transplant or knockout will have context-dependent effects, so paired controls and within-family comparisons are mandatory, not optional. Also supports reporting rejected mutations and artificial caps separately from deaths, as AGENTS.md requires.
- **Limits:** Avida genomes are instruction sequences with CPU-time as the sole currency; our genomes are 40-byte trait vectors plus neural brains, so robustness findings are qualitative guidance only.

### Geritz, Kisdi, Meszéna & Metz 1998 — adaptive dynamics

- **Citation:** Geritz, S. A. H., Kisdi, E., Meszéna, G. & Metz, J. A. J. (1998). Evolutionarily singular strategies and the adaptive growth and branching of the evolutionary tree. *Evolutionary Ecology* 12(1), 35–57. DOI: [10.1023/A:1006554906681](https://doi.org/10.1023/A:1006554906681)
- **Finding:** Trait evolution can converge to a point that is stable against invasion yet disruptive — the population then branches into diverging subpopulations. This is a mechanism for sympatric diversification driven by resource competition.
- **Applicability:** Our family audit tracks lineage roots and dietary locks; evolutionary branching would appear as one root's descendants splitting into distinct dietary-lock clusters. The ECO-11 transplant protocol (move clones to the opposite environment, compare with controls) is the paper's invasion analysis in simulation form. Watch for branching around the diet-mask and lock thresholds.
- **Limits:** Adaptive dynamics assumes rare mutations and separated timescales; our mutations are frequent and ecology is fast, so treat branching predictions as hypotheses to check against the family audit rather than expectations.

### Stanley & Miikkulainen 2002 — NEAT

- **Citation:** Stanley, K. O. & Miikkulainen, R. (2002). Evolving neural networks through augmenting topologies. *Evolutionary Computation* 10(2), 99–127. DOI: [10.1162/106365602320169811](https://doi.org/10.1162/106365602320169811)
- **Finding:** Evolving topology alongside weights works when crossover aligns genes by historical markings, innovation is protected by speciation, and growth starts minimal. Each component is necessary (ablation-tested).
- **Applicability:** Our `CreatureBrain::Neat` path already implements historical markings, innovation tracking and speciation clustering. The paper's ablation methodology is the template for testing our graduation rule (fixed brains graduating to NEAT via latch investment): remove one component at a time and measure whether family persistence degrades.
- **Limits:** NEAT was validated on benchmark control tasks with explicit fitness, not on open-ended ecology where the fitness landscape shifts with the population.

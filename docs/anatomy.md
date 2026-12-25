# How many mouths should an animal have?

**Design proposal for EvolutionSim.** The first interesting result would be two relatives that feed differently because a small inherited change had different effects in different parts of the tank. A swimmer with a large opening might pursue whole prey. Its cousin might graze small particles with several openings along its underside. Whether either strategy works is an experiment.

The source observations below refer to the [September desktop baseline](https://github.com/Gonhog-Creator/EvolutionSim/tree/f465a04b997467718c91a3c7d860ec59ed1de2bf). The proposed rules, budgets and trials are hypotheses for development. They have no claim to be calibrated biological constants.

## Current gap to distinct, evolving animals

The [desktop ocean](../src/genome.rs) can vary segment offsets, scale, silhouettes, fins and organs. Its [motor system](../src/creature_ai.rs) still converts two drive outputs to speed and turn. It also adds a steering bias from remembered targets. An [opt-in jointed world](ocean.md#jointed-swimmers-in-the-main-ocean) replaces both with muscles and water resistance. Neither visual complexity nor a successful chase proves the animal discovered an effective swimming stroke.

The [lab](../src/lab.rs) uses a connected three-link spine. Inherited lengths change the physical lever arms. Relative width and the size of each of up to three paired fins change drag. Hinge stiffness changes passive recovery. An eye count from one to four selects a set of directions for local food sampling. Each additional eye, larger body and more neural connections carry maintenance costs. Pattern is cosmetic. A [continuous mesh](../src/skin.rs) wraps the spine and tapers at the feeding tip. The skeleton overlay shows the underlying joints.

[Lab controls](../src/lab/control.rs) route the same 34-input brain interface to body and habitat signals. Inputs 0–13 include reserve, phase, bend, bend rate, local velocity, rotation, food, oxygen, daylight and fin size. Inputs 14–25 store four near readings, four far readings and presence bits. The last eight encode lengths, drag widths and stiffness. Each simulated eye is a directional food detector sampling from the head. The five outputs modulate bias and amplitude at each hinge and the shared oscillator frequency. They never assign velocity. This models neural modulation of an inherited rhythm. It does not demonstrate spontaneous discovery of swimming from rest without an oscillator.

### Remaining limits

All swimmers still have two powered joints and one feeding tip. The membrane pairs are passive drag surfaces. There is no self-contact, collision avoidance between bodies or true optical vision. Each link retains unit mass, even when its length changes. A successful organism can pass through a competitor. Joint counts, attachment locations and the input/output layout are fixed engineering bounds. Variable branching, distributed control and physical contact remain open.

### Brain integration constraint

The [brain component](../src/components.rs) dispatches to a [fixed network](../src/neural.rs) or [NEAT graph](../src/neat.rs). Both use 34 inputs and five outputs. The [birth logic](../src/sim.rs) allows a fixed parent's child to acquire a pruned graph once the parent has at least four memory neurons. The probability is 0.05 times the fraction of hidden neurons with that activation. This threshold is a design choice. The ocean inspector now reports recurrent edges, plastic synapses and hidden-unit activity. In contrast to the main ocean, lab families retain their founder’s controller type and reproduce asexually. Fixed networks can mutate size and weights. NEAT founders start with direct connections and can add structure in descendants.

### Proposed creature system inside Bevy

1. Generate a connected skeleton with inherited link lengths, widths, branching attachments, joint limits and muscle strengths. Validate attachments and mass before spawning.
2. Bind local sensors and muscles to stable part identities. A duplicated appendage should inherit useful wiring. Start by letting the brain modulate local rhythm and torque with joint feedback. Remove direct velocity control and steering assists for this experiment.
3. At close range, generate a continuous tapered skin around the skeleton with shared seams and rounded joins. Draw joints only in a diagnostic overlay. Cache the mesh layout per anatomy, then deform it with the pose. At a distance simplify the drawing while preserving simulated mechanics.
4. Compare two related body plans in the same habitat. Record movement per unit of energy, food captured and surviving descendants. Disable muscle drive in still water to check for hidden propulsion. A meaningful milestone is a heritable shape change that alters a feeding strategy and its energetic cost.

## Evidence and its limits

| Observation | Design implication |
|---|---|
| [Mouth development](https://pmc.ncbi.nlm.nih.gov/articles/PMC5574021/) reviews the usual anterior position in bilateral animals, exceptions and conserved developmental mechanisms that connect an opening to a digestive tract. | Inherit the developmental relationships. A new aperture needs exposed surface and a working connection to a gut. A common arrangement can persist through ancestry. Its frequency alone cannot prove that it is universally optimal. |
| [Observations of feeding in a cannonball jellyfish](https://www.mdpi.com/1424-2818/14/2/103) document multiple mouths on oral arms and additional routes for food to reach the gastric chamber. | Allow distributed intakes sharing a digestive budget. Distinguish an intake from a grasping or cutting structure. An animal with several feeding openings need not have several heads. |
| [Scallop optics](https://pubmed.ncbi.nlm.nih.gov/29191905/) document up to 200 eyes. [Bay scallop experiments](https://pubmed.ncbi.nlm.nih.gov/34753355/) investigate how animals respond to stimuli across a distributed visual field. | Let receptor location and orientation determine coverage. A field of simple detectors is affordable if neighboring detectors share observations. Preserve the distinction between coverage, resolution and sensitivity. |
| [Arthropod limb development](https://pubmed.ncbi.nlm.nih.gov/11598913/) shows shared patterning and dependencies between neighboring structures. [Sims's virtual creatures](https://karlsims.com/papers/siggraph94.pdf) demonstrate a computational precedent for inherited graphs that generate repeated structures and controls. | Mutate a reusable developmental instruction or one of its local variants. Repeated parts can change together, then specialize. An engineering grammar deliberately leaves out most of embryology. |
| [Chittka and Niven](https://pubmed.ncbi.nlm.nih.gov/19922859/) review the limits of brain size as a predictor of cognition. [Bumblebee experiments](https://www.nature.com/articles/s41586-024-07126-4) found social acquisition of a two-step task. | Test sensor quality, memory and opportunities to learn before increasing network size. Biological neurons and artificial units have no simple exchange rate. |
| [Experiments with evolving robots](https://pubmed.ncbi.nlm.nih.gov/17320390/) found signaling strategies, including deceptive ones under a particular combination of individual selection and unrelated colony members. | Give agents local signals and measure their consequences under different incentives. There is no guarantee that a given tank will produce communication or deception. |

## A tractable model of development

Start with a rooted tree of physical links. A soft-bodied prototype can use these links as a mechanical scaffold without implying that the creature has vertebrate bones. An attached structure specifies an anchor along a link, a side, a local orientation, an area and a function. Turn the same geometry into contact tests, sensor directions, mass distribution, an animated skin and an inspector diagram. A stationary filter feeder can survive if it can eat without locomotion.

| Inherited information | Compiled once at birth | Mutable during life |
|---|---|---|
| Templates, repeat count, scale, branching angles, optional mirror operation | Link table, parent order, local anchors, rest lengths, stiffness, mass and inertia | Pose, joint motion, wear, growth fraction |
| Exposed patches, openings, digestive allocation, detector type | Surface intervals, aperture widths, routing to shared storage, view sectors | Tissue condition, gut contents, local sensory history |
| Baseline weights, repeated local motor rules, signal receptors | Validated input and output mapping, active connection list | Neural state, plastic offsets, fatigue |

**Keep the original decoder.** [The current genome](../src/genome.rs) has 128 bytes, two eye angles and scalar mouth and jaw sizes. [Sensing](../src/creature_ai.rs) clamps vision to two cones, and [the renderer](../src/sim.rs) places head parts independently. Add an explicitly versioned body description beside that genome in the experimental scenario. Preserve legacy behavior for existing worlds. Never decode old random unused bytes as new limbs.

**First implementation.** Fix the three-link test body and mutate placement and size of organs before allowing new links. Next add duplication, loss, mirroring, rotation and repeat-count mutations. A local override lets one member of a repeated series differentiate. During sexual reproduction align homologous instructions with stable inherited IDs. Copy complete subtrees with their controller bindings, then validate referenced parents. A species label is a separate classification from an individual's actual descent.

**Keep development bounded.** An initial test profile might allow eight moving links, 32 functional surface patches and 16 visual sectors per animal. A patch may represent many similar receptors. Limit the number of instructions visited as well as the final body size. Validate finite dimensions, positive mass, exposed area, connectivity, joint limits, overlap and available tissue. A malformed record should produce a diagnostic. A biologically unviable offspring can fail at a recorded developmental cost. Record separately when a computational ceiling blocks variation. Avoid repeatedly redrawing a mutation until a successful child appears. Profile a second, larger budget with identical seeds to check for artificial plateaus. Describe radial forms as planar projections while the world remains 2D.

## The feeding experiment

1. **Contact.** Test a swept mouth opening against nearby food at the actual pose. Start with whole particles small enough to pass through the aperture. Add cutting later as a separate action with its own time and work cost. A stationary filter samples particles carried by relative flow. Never collect the same particle twice.
2. **Routing.** Let each opening request the mass it contacted, bounded by its transport rate times the timestep. Resolve shared claims deterministically by contact time, then stable IDs for ties. Track tie frequency. Limit the combined accepted mass by remaining gut capacity and the capacity of any shared downstream channel. Leave rejected material in the environment.
3. **Assimilation.** Per step, process at most the stored mass and the digestive rate times the timestep. Bound growth by available nutrients and usable energy. Return undigested material and waste to the appropriate pools. An organism cannot turn energy intake into missing nitrogen or phosphorus.
4. **Costs.** Charge for tissue construction, maintenance, transport distance and pumping work. Account for each item once. A second opening competes for surface, tissue and plumbing. Its advantage can be greater coverage of scattered food. No special penalty is attached to the number two.

**Paired test.** Compare one large opening against four small ones with equal total aperture area, gut capacity, body mass, controller and starting reserves. Run separate conditions with large prey, small suspended particles and bottom deposits. Hold total available food mass constant. Also vary whether food is concentrated in front or distributed around the body. Log encounters, intake, handling work, rejected mass, assimilation and mature offspring. If more mouths multiply intake in a saturated gut, audit the transfer code. If placements never affect outcomes, check for a remaining center-based collection radius. If one design always wins, repeat with pump and routing costs varied before attributing the result to evolution.

## Brains that survive body changes

The baseline [network](../src/neural.rs) has 34 inputs, five outputs and fixed hidden layers ranging from 7/5 to 20/16 units. [The simulation](../src/sim.rs) gates transition to evolving network topology on at least four latch neurons and a probability capped at 5% per eligible birth. These are design choices. Record the fraction of births that ever reach each gate. Testing cognition exclusively on a hand-built advanced brain would miss a transition that rarely occurs in an ordinary tank.

- **Preserve meaningful senses.** The present visual movement channel is hardcoded to zero. The density channels count nearby animals, and another channel supplies direct genome similarity. For a naturalistic scenario, compare those inputs against physically observable motion, odor and appearance. A blind creature should still perceive water vibration if it has a working vibration sensor. The current nearest-creature lookup falls after visual filtering. Test those pathways independently.
- **Keep the central interface stable.** Give every joint the same small local controller with inherited weights and its own state. Inputs can include angle, angular velocity, local stretch, neighboring activity, local receptor activity, position along the body and a small broadcast from the central network. Output bounded signed torque. Duplicate the controller with a new joint. Let local weights diverge later. Compare this against direct two-joint torque on the fixed body under a common energy budget.
- **Control for hidden assistance.** Memory currently biases steering, including a predator escape speed floor. Automatic and neural attack paths coexist. Log the trigger behind each action. In the experimental scenario, expose recalled cues to the controller and use one physical action resolver. A control with zero motor commands should never propel itself through still water.
- **Distinguish inherited skill and learning.** Test four versions of the same individual in a separate evaluation copy. Use intact state, cleared recurrent state, cleared learned weights and both cleared. Preserve inherited weights and anatomy. Measure next-meal success and work under unfamiliar conditions. An immediate drop after clearing memory suggests dependence on context. Compare learning curves across repeated exposures before calling the improvement lifetime learning.

A practical first factorial trial varies controller capacity, recurrence and plasticity. Hold the habitat, sensor access, initial body, evaluation duration and founder supply constant. Run a second comparison at equal neural upkeep to distinguish capacity from affordability. Report wall time and the number of offspring reaching maturity. Let successful reproduction in the live world determine selection.

## Recognizing an overnight discovery

Record evidence first. Classification should read the record without changing the animal's actions.

| Possible observation | Evidence to collect | Alternative explanation to test |
|---|---|---|
| Predator or scavenger | Link a meal to its source individual, injury sequence and time of death. Record live capture separately from carcass consumption. | Did another animal do the work? |
| Bottom feeder | Track fraction of assimilated energy from deposited material, residence near the floor and access to alternatives. | Could the body simply be sinking? |
| Cleaner | Introduce a removable surface resource that costs its host energy or increases drag. Record intake by the visitor and host benefit. | Would the host perform just as well without the visit? Is the visitor biting healthy tissue? |
| Cooperation or signaling | Compare repeated paired encounters with normal, silenced and shuffled signals. Preserve broadcast energy costs in controls. Measure the consequences to sender and receiver separately. | Both animals may be approaching the same gradient. |
| Parental care | Record costly transfers, guarding or defense and the subsequent survival of young. Compare proximity-matched unrelated juveniles and control for birthplace. | A safe site might explain both the parent's presence and juvenile survival. |

Offer the player a short recording from a pinned lineage, a direct ancestor comparison, observation counts and a button to repeat the comparison in a copy. Report uncertainty when evidence is sparse. Preserve failed origins and extinct branches so a lucky survivor can be viewed in context.

## Cost at 5,000–10,000 active animals

At 10,000 animals, six links each and 120 physics substeps per simulated second, there are 7.2 million link updates per simulated second before collision handling. At 16 visual sectors and 15 sensory samples per second there are 2.4 million sector samples. These are work counts. Measure throughput with realistic crowding and plants before selecting defaults.

Compile geometry into contiguous arrays. Keep immutable templates shared where possible. Use one broad-phase neighborhood query per animal, bin bearings once, and let receptor patches read from nearby bins. This approximation loses parallax on long bodies. Compare against an exact per-anchor implementation in small fixtures. Stagger costly sensing by stable individual ID and hold inputs between samples. Test for missed prey at the highest relative velocity. Keep neural, physical and rendering rates explicit in the saved rules. Lower rendering detail for distant animals while preserving their simulation. Verify that camera movement and an unattended run produce the same biological history.

The first benchmark should report living animals, simulated links, active synapses, local candidate counts, contact tests, plant nodes and visible instances separately. Rendering 100,000 parts is a different workload from integrating 100,000 independent controllers. Include dense feeding swarms and a long-lived, structurally complex population alongside the sparse startup benchmark.

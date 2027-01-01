# A player can follow a meal

[Roadmap](../../roadmap.md#resume-desktop-development) · [Art and camera](art.md) · [What the ocean computes](science.md) · [Evidence for claims](overnight.md)

**Start with a puzzle the water already contains.** Two patches of ocean look rich. The animal at one is gaining energy. The other is swimming hard and losing it. With two clicks the player can see what fits through its mouth. With one more they can find the last meal, the energy it kept, and what it spent getting there. Sometimes the answer will be that no meal occurred. Leave the ocean running, follow a family, come back and see whether its descendants found a different solution.

**Try the measured example.** In [A mouthful of water](../../experiments/niches/README.md), compare two four-second meals, switch from diet share to actual intake and follow the only two-way comeback past minute eight. The [shot list and cost breakdown](niches.md) are the implementation brief for a native inspector.

## A playable first slice

Open [water.html](water.html) from a local checkout in a browser. It is an offline interaction sketch using **eight archived water-only runs**. It has no network dependencies and never reads a save. Switch between Kelp forest and Vent field, pick living or loose matter, then select an individual seed. In the second panel, adjust how much water a hypothetical mouth filters and how much room remains in its reserve. The first control finds the intake plateau. The second reveals when extra food earns nothing. Both use an illustrative single tick with explicit assumptions. The game should offer that comparison in place. GitHub displays the HTML source. This chart and [the data table](results.md#what-the-water-display-would-count) are the static equivalent.

![Comparison of living plankton and loose organic matter across four habitats](water.svg)

**Try to predict the answer before changing habitats.** Is the vent a bigger source of new food than the kelp forest? In this sample, gas accounts for 83.2% of plankton production within the vent habitat. The vent habitat supplies 7.7% of production across the ocean, versus 25.8% in kelp. One percentage describes a local energy source, the other the size of its contribution. Neither tells us how much any animal actually ate. This is a good discovery even if a vent animal never evolves.

### First session

| Player does | Ocean answers | Where to build |
|---|---|---|
| Starts a new sea and watches without input | One stable scene with a scale, day/night, actual speed and a small optional “Find life” hint. Follow a cell group or root if animals have yet to arrive. | Extend [Find life](../../src/ui/find_life.rs) on H and [Watch](../../src/ui/tank.rs) on F2. Avoid opening a dashboard on launch. |
| Selects a creature or active cell | Show its name or origin, a silhouette, current action, last transfer and recent net energy. Offer **Follow**, **Family**, **Water here**. | Give the right rail a single selected subject. A pinned tile can remain when a creature moves. Never silently change subject on death. |
| Opens Water here | A thin line points to the sampled tile. Name the pool, show the amount and say who can use it. A second line explains the last change if recorded. | Reuse [Layers](../../src/ui/layers.rs) and one overlay. Put **Compare** and **Why?** beside the legend. |
| Pins a second place | Show A and B in two aligned columns with common scale, same window and local sunrise marker. A single key swap keeps spatial context. | Limit detailed sampling to two regions and one subject. Keep older summaries with their resolution. |
| Chooses a question | “Will these animals still feed after dark?” Store the prediction and a baseline. Locating the evidence later is the reward. | A small entry in the journal, optional deadline at dawn. Silence when the player wants a living desktop. |
| Returns | The answer links to the best evidence and the first contradiction. If all animals died, locate the last birth, last meal and last death, then show what still lives. | [The morning report](#the-morning-report) should work on quiet, extinct and interrupted worlds. |

The first successful experience can be one cell dividing. Never guarantee an animal, accelerate founding to meet a tutorial timer or award survival points for clicking on a layer. The player can turn off all prompts and keep the simulation identical.

## WATER-1 · Get the numbers right before polishing the legend

Keep the current one-layer rule, digits and toggle behavior. Today the texture refreshes at 0.25 wall seconds. Stamp a sampled frame with its completed model tick and derive the texture, key, pointer, compare panel and exported readout from that frame. If the selected creature has moved, distinguish “water now” from “water sampled at the last decision”. A stale or unavailable value needs a label.

| Key | Name and quantity | What to offer one click deeper |
|---|---|---|
| 1 | Heat, °C | Habitat range, animal's current performance factor, and warming or cooling. Identify maintained heat boundaries. |
| 2 | Oxygen, mg/L | Local saturation ratio, last minimum, time below the selected body's requirement where modeled, surface exchange, consumption. Avoid a universal danger color at one concentration. |
| 3 | Minerals in split mode. In combined mode name the shared pool and state direct feeding permissions. | Who draws from it, remaining amount, recent uptake and return. Show percent only if the storage ceiling is actually the denominator. |
| 4 | Living plankton, model units per tile, from [amount](../../src/plankton.rs) | Light-grown and gas-grown stocks separately. Offer **Loose matter** as an exclusive subview, with consumer and decay paths. Give explicit swimming cells their own count. |
| 5 | Vent chemistry, select H₂S, CH₄ or H₂ from available fields | Label the current H₂S + CH₄ sum explicitly if kept for compatibility. Show which donor an actual reaction consumed. Give H₂ a unit only after checking the stored conversion. |
| 6 | Light, average relative intensity of the eight bands | Surface reference, band spectrum and day/night. Separate incident illumination from production achieved. |
| 7 | Currents, speed in cm/s at the adopted tile scale | Direction, held passive tracer, time to cross the selected patch and velocity through water for the selected body. Mark the conversion as provisional pending CLOCK-1. |

**Implementation boundary.** Introduce a pure sampling function with pool ID, location, tick, raw value, display conversion, availability, valid reference and access flags. Pass the active rule configuration into it. Use [WorldGrid::edible](../../src/world.rs), [Budget::dissolved](../../src/budget.rs) and the actual plankton accessors. Keep the localizable label separate from a stable preview selector. Do not move any matter, run a second feeding attempt or query a fresh full world for each pixel. Give “no system”, rock, unsurveyed water and a measured zero distinct states. Preserve discovery fog in tooltips, comparison and chart links.

**First acceptance fixtures.** These numbers are synthetic, chosen to catch the bug.

- Split tile with 0.80 mineral, 0.04 light-grown, 0.02 gas-grown, 0.10 loose. The living layer, hover and exported readout agree on **0.06**. The old sum would be **0.16**. The 0.80 pool is building material. A compatible filter feeder in the reference ocean can strain the 0.06 pool before effort and throughput limits. No actual meal is implied.
- Loose-only tile with 1.20 loose. Living stock reads zero. The loose subview reads 1.20, with a saturated-color marker if needed. Never display a made-up fraction of the total ocean. Try missing plankton, both mineral settings, a combined pool with allowed and barred uptake, empty air, hot rock and unvisited water.
- H₂-only, CH₄-only and H₂S-only water. Verify the label, legend and readout for each. Change nothing in the reaction kernels. A rise in sulfide with zero gas growth is a valid result.
- Animate tide and clock at 1× and 10×, pause, step, load another preset and unpause. Verify no stale values, correct units and no leaked field from the previous world. Press the active key again to clear. Keep selection, survey status and world coordinates on panel resize. Compare the fixed-tick trace with the tool never opened.
- Add Rust unit tests inside the layers module for numeric sampling and an integration fixture comparing hover, chart and legend. Add a 720p keyboard-only and 1080p mouse capture. Report p95 time for the layer on and off, and texture bytes per second. Ship just the stock readout if fluxes are pending.

### Make the explanation fit the zoom level

At map scale show a single field and a labeled range. Use a sequential, perceptually ordered ramp for amounts and a diverging ramp centered at zero for changes. Put a tick at every real color stop. Existing nonuniform stops make color spacing nonlinear. Display a fixed scale across A/B and across time, with explicit underflow and overflow. A player may request a local scale. Mark it visibly until reset.

At habitat scale indicate where a measured change occurred. Clicking the value opens a short ledger for that patch over one tide or day. Show stock at start, made here, carried in, removed by consumers, lost to other processes, carried out and stock at end. Include residuals and the window. Let a moving water parcel and a fixed location answer different questions. Name a limiting factor only when a constraint actually bound the computed rate.

At animal scale draw the feeding point and show the last completed event. Example copy for a **synthetic** observation follows.

> **The patch is rich, but this animal missed.**  
> Living plankton here · 0.06 units per tile  
> Last attempt · mouth over rock  
> Energy kept · 0  
> **Show the contact** · **Follow for one tide**

Only write “mouth over rock” when a recorded rejection says so. Otherwise use “No catch recorded” or “Contact was outside the recording window”. If the selected animal strains plankton, offer a short trace from source debit to captured amount, waste, reserve gain and costs over the chosen window. Explain any difference between energy retained from a meal and total reserve change. The [transaction plan](science.md#feed-1--find-the-first-unpaid-step) supplies the data.

## PLAY-12 · Show what the animal actually experienced

- The [brain panel](../../src/ui/brain.rs) should open on an action, with the full network available. Start with the last sensor sample, output, realized motion, contact and outcome on the same timeline. Mark controller values from a different tick. In an inspected replay use the stored state. A UI redraw cannot advance a recurrent controller.
- Replace the generic “Nutrients” text for slot 16. At body position [the sensor](../../src/creature_ai.rs) combines allowed dissolved food and living plankton. Show the two terms before clipping, and the normalized number the brain received. Mineral abundance and this number can disagree.
- For a jointed animal show the paired samples around the mouth for slots 19 and 24. The microbe field and plankton can contribute to these comparisons. A pair with one blocked sample produces zero. Mark it **blocked**, distinct from equal concentrations. In the other controller path the corresponding slots can be reserved. Do not invent noses for that path.
- Explain channels 12 and 13 separately as model directions to qualifying nearby items with a meat weighting. Report candidate eligibility, range and actual signal. Do not draw a continuous physical odor plume where the input is calculated directly from a target.
- Switching to **Family** retains the actor and event. Show founder, selected descendant, living distribution and sample count. Separate paying root, both body parents, controller source, species label and diet. Use [then and now](../../src/ui/ancestry.rs) as the visual anchor. A different-looking descendant can lose its apparent advantage in a shared environment.
- Use readable verbs on the timeline. “Turned toward food”, “swam against flow”, “touched”, “took flesh” and “kept energy” need different predicates. “Hunts by smell” requires a controlled comparison. Keep a missing cause unknown. Give the expert a button to open the underlying time series.

## Four questions a real ocean can answer

| Field note | Trigger and player action | Evidence, including a possible surprise |
|---|---|---|
| **Why did the bright patch go hungry?** | Large stock beside falling reserves. Pin the mouth and compare the neighboring tile. | Check loose matter, active diet, a miss, a full intake allowance or high costs. If grazing is high while stock is low, fast replenishment may be sustaining more food than a full but idle patch. |
| **What feeds life below the sun?** | Measured production in darkness. Follow the gas debit, local growth and the next consumer. | Imported plankton can arrive in a current. Compare local production with transport. An animal that strains both kinds may be using the same food strategy in two places. |
| **Did the current take them there?** | A marked family crosses a narrow passage. Release a passive tracer in a replay, then compare upstream displacement when the tide reverses. | A cluster may be concentrated by flow. Compare relatives with matched strangers before suggesting migration or cooperation. |
| **How long does a body feed the bay?** | Follow a natural death or choose a paid food fall. Keep the two histories separate. | Track bites, loose material, oxygen demand, recovery and the next cell division. A later bloom can be imported. Without a tracer show the measured sequence and leave the carbon's ultimate destination open. |

The last story takes inspiration from [NOAA's whale falls](https://oceanservice.noaa.gov/facts/whale-fall.html). It does not assume real deep-sea species, succession stages or a whale's timescale. An optional future tracer would label a fraction of existing matter, move the label in the same proportion as its carrier, and satisfy its own balance without creating food.

## The morning report

**Try the recorded version first.** Open [the field notes](../../experiments/forage/watch.html) locally. At minute 20, pick the largest family and predict whether it will still lead at minute 120. Move the slider. Check how much of its income came from cells and how much came from living plankton. Switch the founding policy while holding the seed fixed. The graph separates animals in the original paying lines from later lines. All values come from the [desktop experiment](../../experiments/forage/results.md). This is a design reference for the game. A live player sees one realized world. Only offer the controls that change history when actual comparison branches exist.

For the in-game view, let the player pin the starting family and keep following that same ID through turnover, including extinction. An outline around the mouth and a mark on the tile sampled by the body can explain a missed meal. The two were in different tiles for a median 36.4% of animal time across eight short native swims. Different tiles alone cannot establish why a bite failed. The readout needs the transaction, or it should say that the cause was unobserved.

[Recap](../../src/ui/recap.rs) already marks a quiet session after 10 seconds, considers a return after 120 seconds of inactivity and asks for at least one model day to have passed. Keep this useful short path. Add an explicit **Leave running** action with a verified checkpoint, chosen question and family, free space estimate, achieved speed and current save status. Explain that sleeping the computer can stop progress. A separate **Close and save** action never promises offline simulation.

**On return, answer three questions on one screen.**

1. **How much actually happened?** Show active wall time, elapsed model days, slowdowns, paused or unobserved gaps, last verified save and any incomplete recording. Distinguish running slowly from a world with no activity.
2. **Who is still here?** Show starting residents with reproducing descendants, fresh animal origins, longest period without animals and the fate of the pinned family. If every resident died and new animals appeared, say “The bay was repopulated”. Give plants and cells a line even when animals vanish.
3. **What is worth seeing?** Offer up to three different moments, linked to evidence. A last descendant, changed feeding source or failed crossing can outrank an ordinary record population. Give a still, time, exact claim, confidence and **Find here now**. Offer **Replay** only when state and inputs are recoverable. Offer **View trace** when only aggregates survive.

Rank eligible incidents by relevance to a pin or question, consequence, novelty within this ocean, available evidence and coverage. Prefer a consequential failure over the tenth record. Deduplicate repeated events by family, place and time. Record the selection rule. Never draw randomness from the simulation. Keep an unranked accessible log. Permit an uneventful report. Hook into the [bounded event stream](overnight.md#minimum-data-contract) and keep the last verified report across a normal restart.

### A safe place to try something

Continue using discovery points for the existing [walls](../../src/ui/walls.rs), food falls and journeys. Explain the cost, destination, imported mass and any chance of disruption before confirming. Keep measurements and following a family free. Restrict water inspection to a deliberate tool state so a click cannot move an animal, spend points or open a wall. Escape cancels the current tool first. Test [hands](../../src/ui/hands.rs), B, F2, H, text focus and pointer capture.

After verified saves, offer **Try in a copy**. Fork a named checkpoint with an unchanged copy for comparison, record intervention tick and transfer costs, and leave the original untouched. Show outcomes over the same time span. A single pair answers what happened here. Replication belongs to the experiment runner. One valuable choice is whether to break through a wall when an isolated population might lose its only advantage.

## What to learn from other games

| Reference | Adaptation and test |
|---|---|
| [Oxygen Not Included](https://store.steampowered.com/app/457140/Oxygen_Not_Included/) | One physical field at a time with a dependable key. Ask a new player to locate a low-oxygen pocket and distinguish it from a closed region. |
| [In Other Waters](https://store.steampowered.com/app/890720/In_Other_Waters/) | Make instrument reading a form of exploration. See whether a player can infer where light stops feeding life before opening the detailed equation. |
| [Thrive](https://store.steampowered.com/app/1779200/Thrive/) | Make chemical resources legible through the organism that can use them. Follow a cell through a patch and ask the player which material entered it and what that allowed it to do. |
| [The Bibites](https://store.steampowered.com/app/2736860/The_Bibites_Digital_Life/) | Let people become attached to a line and inspect its changing controls. Ask them to distinguish an immigrant from a descendant after a crash. |
| [Return of the Obra Dinn](https://store.steampowered.com/app/653530/Return_of_the_Obra_Dinn/) | Link a claim to a time, place and inspectable event. Ask what evidence would disprove it. Keep contradictory and incomplete histories available. |
| [Terra Nil](https://store.steampowered.com/app/1593030/Terra_Nil/) | Reveal consequences at landscape scale. After opening a passage, let the player compare two places and decide whether the change was worth it. The game need not grade the result. |

## Review and playtest

Use these as proposed usability targets. Start with five newcomers and three returning players on a real save. Record the task, time, help requested, errors and the explanation in their words. This first round identifies confusion. Repeat with fresh players before treating rates as stable.

- At least four of five newcomers find a living thing in 30 seconds, distinguish mineral, live and loose pools in 90 seconds, and correctly explain one failed feeding attempt in three minutes when evidence is present. A guess about an unrecorded cause counts as a failure.
- At least four can return to clear Watch without moving the camera and identify a gas-fed patch without confusing the local and ocean percentages. Each returning tester should find their family, tell whether arrivals masked extinction, and recover a moment or recognize a gap within one minute.
- Try 1280 × 720, 1600 × 900, 1920 × 1080, 150% and 200% UI scaling. Check long names, a pinned dead animal, no oxygen data, no animals, low disk, a truncated session, an unavailable checkpoint and a loading error. The field key must never cover the selected mouth. Keep the water visible on small screens with a collapsible single rail.
- Borrow [WCAG 2.2](https://www.w3.org/TR/WCAG22/) contrast targets of 4.5:1 for normal text and 3:1 for large text and meaningful graphical controls. Use shapes, labels and textures in addition to hue. Test grayscale, reduced motion, keyboard focus, remappable input and a pointer-free path. Check the native game's actual accessibility support before claiming conformance.
- For every patch compare fixed-tick traces with all panels closed, then repeat with inspection, follow, recap and camera changes. Measure frame percentiles, telemetry size and memory. Preserve both negative reports and quiet sessions.

**First assignment to Opus 5.6**

> Reserve the layer files. Open the water sketch and reproduce the 0.06 fixture in a failing test against the current code. Correct the living stock and split-mineral labels using shared read-only sampling. Preserve the keyboard and preview interface. Add the loose-only case and the blocked or absent cases. Submit before/after live captures and timings. Stop before flux attribution, controller edits or balancing. Those need committed transactions from the next slice.

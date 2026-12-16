# Ocean journal

## Before you leave

1. Start the ocean. Let the first families appear.
2. Select a creature and click **Pin family**.
3. Open **Journal** from the dock. Click **Bookmark now**. This replaces the comparison point and keeps the event history.
4. Make a named save. Resume the simulation and press **F2** for Watch mode. Leave the computer awake. An operating system suspension stops the simulation.
5. Return with **F2**. Open **Journal** and save the result under another name to keep both observations.

The bookmark lives inside the save. Opening the earlier file returns to that earlier state. A bookmark alone does not create a save or let you rewind. Autosave slots are still shared by all worlds.

## Read the recap

Start with **families surviving from the bookmark**. The population can remain exactly level while every old family disappears. The journal counts how many earlier families still have members and how many living creatures belong to those families. This includes newborn descendants. A family follows the parent that funded the birth. Genetic contributions from mates may survive a family extinction.

Compare offspring against the number of new founders. A founder comes directly from a microbial source. Offspring inherit from existing creatures. A population supported by frequent new founders can hide a failure to reproduce.

A crash is a transition from a positive creature population to zero at the end of a simulation step. A recovery is the first positive population after that transition. A new world's initially empty tank has no crashes. Microbes and plants can persist throughout. Death counts come from the game's existing classification. They do not establish which environmental change drove a decline.

## Field guide

The guide preserves the first observed founder from each microbial strategy, the first recorded offspring in each biome type, the first local offspring of a family founded in a different biome type, selected generation records and the first collapse and return. A birth in another biome establishes where a descendant was born. It cannot prove that an animal actively migrated or that the population can persist there.

Click a living family's number in an entry to pin it, then open **Families** to follow a living relative. Extinct family IDs remain visible. The timeline keeps the newest 256 entries and reports how many older entries rolled off. The field guide and the bookmark totals survive that rollover.

## Implementation and limits

The journal is part of the saved analytics for one ocean. Its default state is empty for older files. Historical events cannot be reconstructed from old aggregate counts. The first completed tick establishes the automatic baseline. Choose a new bookmark for a specific observation period.

The desktop reads population after deferred creature spawns and removals. Each birth checks two small lists of biome types and the deepest observed generation. Only milestone messages are retained. A bookmark stores the greatest active family ID. Because IDs increase and extinct families never regain members, this separates later founders from earlier families without storing every individual. The journal scans the relevant family records only while its panel is visible.

A future specimen release must issue a new family ID, even when it copies a genome. Keep the source world and source family as separate provenance. This avoids counting an introduced organism as an unbroken survivor.

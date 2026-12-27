# A first sea, and waters to open

**MAP-1, map built. MAP-2, points and passages, is a proposal.** The owner's idea: begin in one large open sea, and unlock new areas with points gathered over time. A young ocean needs such a map too, because [vents and sunlight never meet](oxygen.md#what-our-oceans-do-today) on the others.

## The map

One large open sea takes up most of the water. Hot vents climb from the dark into the light, and seven other waters lie sealed in rock around it: kelp and coral lagoons under the sky, and frozen, salt, fossil, abyssal and slime caverns below. The map is a third wider than high. Built in `src/first_sea.rs`, chosen under **Map** in the New Ocean screen. Three shapes to compare:

| Shape | Idea | Hot vents | With bright light at noon | Nearly dark |
|---|---|---:|---:|---:|
| **Volcano**, recommended | One peak from the deep plain to just under the surface, with its magma pipe in view | 28 to 41 | 6 to 12 | 9 to 17 |
| Terraces | A beach steps down to a deep vent field | 20 to 27 | 0 | 13 to 23 |
| Chimneys | Four thin towers of different heights | 75 to 101 | 3 to 9 | 46 to 73 |

Counts from seeds 42, 7, 314, 5, 99, 777, 1001 and 2026 at 160 by 120 tiles (`first_sea::tests::sea_report`). Bright means over 1 of at most 8, nearly dark under 0.2.

**Why a volcano.** A flat world has no sideways, so distance has to be told by height. A single flank then shows the whole story at a glance: gas at the foot, light at the top, and every step between them on the way. Light with hydrogen sulfide can evolve only where the two overlap, and here they do.

A test checks 72 maps, every shape at every size and eight seeds: all vents open into the one sea, some deep and, on the volcano, some lit, and all seven other waters are sealed, whole and apart.

## Opening the other waters

**Points buy places, never genes, oxygen or animals.** What lives and what it becomes stays with the ecosystem. A new place is a new pressure, and the player decides when it arrives.

Opening a water breaks a passage through its wall, and from then on nature decides. Water, heat and chemicals flow both ways. The slime cavern brings food and foul water, the frozen one cools the sea around its mouth. So each opening is a choice with a price beyond the points, and a mistake is possible.

### What earns points

Counting everything rewards the wrong thing. Births and mutations are cheapest in a swarm of short lives. Time alone pays for leaving the game running. New families start by themselves, because founders keep arriving. The better question is what each of them is a sign of.

| Owner's idea | Proposal | Why |
|---|---|---|
| Mutations | **Firsts.** First birth in a habitat, first family to settle in another one, first cell to eat a cell, to use light, to split water | Rewards what mutations led to. Each pays once |
| Creatures born | **Generations.** A family reaches 8, 16, 32 and so on, while many of its members live | Births that lead somewhere. Each doubling is harder |
| Time | **Lasting variety.** A small, steady income from families that have lasted many generations. A second of the same size adds less than the first | Time counts only while something thrives |

The journal already saves firsts and generation records, and families keep their depth and living members. Cells keep no family table yet, and a young ocean begins with cells only, so that comes first.

### What to be careful about

- **An empty start.** The first sea has to be a good game before anything opens. It should take a first point within minutes.
- **Paying for luck.** A first kill happens in every trial ocean. A family that lives mostly on flesh over several generations is a sign of a real hunter.
- **Rich get richer.** Each opened water brings new firsts. Prices have to rise faster than they do.
- **Free digging.** The tile editor can already paint any rock away. With points it belongs to a sandbox mode, and an ocean says which of the two it is.

### What the owner decides

1. Which shape to keep, or all three.
2. The name: genetic points, discovery points, or another.
3. Whether the locked waters are visible from the start or hidden until opened. Proposed: a dark outline, so there is something to wonder about.
4. Whether the player picks the wall to break or only the water to open. Proposed: the wall, because where it opens changes what flows in.

## Order of work

1. The map (done), then a young ocean on it, once cells can live on vent gas.
2. A record of cell families, by the food web agent.
3. Points shown in the journal, earned but not yet spendable, to see how fast they come over many seeds.
4. Passages and prices, set from those measurements.

# A first sea, and waters to open

**MAP-1, map built and the default. MAP-2, points are counted and shown, passages are a proposal.** The owner's idea: begin in one large open sea, and unlock new areas with points gathered over time. A young ocean needs such a map too, because [vents and sunlight never meet](oxygen.md#what-our-oceans-do-today) on the others.

## The map

One large open sea takes up most of the water. Hot vents climb from the dark into the light, and beside them a kelp forest grows on a sunlit shelf. Six other waters lie sealed in rock around it: a coral lagoon under the sky, and frozen, salt, fossil, abyssal and slime caverns below. The map is a third wider than high. Built in `src/first_sea.rs`, chosen under **Map** in the New Ocean screen. Three shapes to compare:

| Shape | Idea | Hot vents | With bright light at noon | Nearly dark |
|---|---|---:|---:|---:|
| **Volcano**, the default | One peak from the deep plain to just under the surface, with its magma pipe in view | 28 to 36 | 6 to 11 | 10 to 16 |
| Terraces | A beach steps down to a deep vent field | 17 to 25 | 0 | 10 to 22 |
| Chimneys | Four thin towers of different heights | 79 to 102 | 5 to 7 | 46 to 72 |

Counts from seeds 42, 7, 314, 5, 99, 777, 1001 and 2026 at 160 by 120 tiles (`first_sea::tests::sea_report`). Bright means over 1 of at most 8, nearly dark under 0.2.

**Why a volcano.** A flat world has no sideways, so distance has to be told by height. A single flank then shows the whole story at a glance: gas at the foot, light at the top, and every step between them on the way. Light with hydrogen sulfide can evolve only where the two overlap, and here they do.

A test checks 72 maps, every shape at every size and eight seeds: all vents open into the one sea, some deep and, on the volcano, some lit, over three quarters of the forest floor in sunlight, and all six other waters are sealed, whole and apart.

### Forty minutes with every rule on

Jointed swimmers, real energy, currents, tides, heritable microbes, colonies and cells eating cells, all together on the volcano. Ledgers balance on every tick.

| Seed | Animals at 40 minutes | Highest | Kelp, start to end | Tubeworms |
|---|---:|---:|---:|---:|
| 42 | 342 | 344 | 35 to 31 | 9 to 34 |
| 7 | 212 | 245 | 34 to 31 | 12 to 26 |
| 314 | 259 | 268 | 38 to 24 | 16 to 48 |

None comes near the cap of 500 animals. With the older microbes on an earlier map without the open forest, all three reached 500, one stayed there, and kelp fell to 2 and 3 plants in two of them. Map and microbes changed together, so this does not say which one helped.

**Heritable microbes feed fewer animals.** In four paired oceans of 12 minutes animals took 18,000 to 29,000 units of energy from microbes, against 39,000 to 57,000. The older microbes grow without paying for it. Stalactites die out as before.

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

### What an ocean earns today

`src/discoveries.rs` counts, the journal shows it, and nothing can be bought.

| Points | For |
|---|---|
| 1 | Young born in a habitat for the first time |
| 2 | A family from elsewhere has young in a habitat, first time |
| 3 | A cell swallows another |
| 10, 20, 40 | Cells divide on vent gas, on light with gas, on light and water. Only a young ocean can |
| 5, 10, 20, ... | A family with ten living members is 8, 16, 32, ... generations deep |
| 25 | Such a family, eight deep or more, got a quarter of its food by hunting |
| 1 a day | The first lasting family (ten alive, eight deep). The second adds 1/2, the third 1/3 |

The first try paid 5 for every habitat and 10 for the swallowed cell. In four oceans, seeds 42, 7, 314 and 1001, that gave 50 to 65 points in five minutes and 109 to 125 in forty: about half of it for single births, partly in sealed waters. With the values above the same seeds have 5 to 9 points after one minute, 14 to 18 after five and 15 to 24 after ten or twelve. Applied to the lists of the 40-minute runs they give 62 to 66, almost half of it steady income from lasting families. By then every ocean had a family 16 deep and none 32, three to five lasted, and the best hunters got 1 to 12% of their food alive.

- **Four oceans, and before animals grew from colonies (ORIGIN-1).** That change delays the first animals, so measure again before setting prices.
- **Sealed waters still pay their first birth.** Once passages exist, they should pay only when open.
- **Pace after forty minutes** is about 1.8 to 2.3 points a day (two minutes), plus a doubling now and then.

### What to be careful about

- **An empty start.** The first sea has to be a good game before anything opens. It should take a first point within minutes.
- **Paying for luck.** A first kill happens in every trial ocean. A family several generations deep that gets a quarter of its food by hunting would be a real first: the food web agent saw 17% at most in five oceans. The quarter is a suggestion.
- **Rich get richer.** Each opened water brings new firsts. Prices have to rise faster than they do.
- **Free digging.** The tile editor can already paint any rock away. With points it belongs to a sandbox mode, and an ocean says which of the two it is.

### What the owner decides

1. Whether the terraces and chimneys stay as extras. The volcano is the first map.
2. The name: genetic points, discovery points, or another.
3. Whether the locked waters are visible from the start or hidden until opened. Proposed: a dark outline, so there is something to wonder about.
4. Whether the player picks the wall to break or only the water to open. Proposed: the wall, because where it opens changes what flows in.

## Order of work

1. The map (done), then a young ocean on it, once cells can live on vent gas.
2. A record of cell families, by the food web agent.
3. Points shown in the journal, earned but not yet spendable (done). Measure them over many seeds once animals grow from colonies.
4. Passages and prices, set from those measurements.

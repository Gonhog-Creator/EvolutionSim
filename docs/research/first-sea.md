# A first sea, and waters to open

**MAP-1, map built and the default. MAP-2, points open the other waters.** The owner's idea: begin in one large open sea, and unlock new areas with points gathered over time. A young ocean needs such a map too, because [vents and sunlight never meet](oxygen.md#what-our-oceans-do-today) on the others.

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

### How a wall breaks

**Break a wall** in the journal turns the pointer into a pick. It outlines the hole through the rock under it, with its price, and a click breaks it. `src/passages.rs` finds the shortest way to the open sea and to the nearest shut water, and clears five tiles across.

- **No list of what is locked.** A water is shut while rock parts it from the largest water. So nothing extra has to be saved, and a hole made in any other way counts too.
- **Shut waters are dark.** Their rock lining shows, so there is something to wonder about. Layers has a switch to look inside. The chambers have no single sea and stay as they were.
- **Magma holds.** A way that would meet it, or a third water, is refused.
- **Two rings.** From the open sea of the volcano four waters are within reach (24 tiles). The salt flats and the abyss lie behind others. A test opens all six in turn on twelve maps, three shapes and four seeds.
- **What stood there falls.** Plants without rock beside their foot die in the usual way, bodies sink on, and the ledger closes on every tick.

| Thinnest wall, seeds 42, 7, 314, 1001 | Tiles |
|---|---|
| Coral lagoon | 3 to 5 |
| Slime cavern | 4 to 5 |
| Fossil cave | 5 to 11 |
| Frozen sea | 18 to 22 from the sea, 13 to 15 once others are open |
| Abyss, once others are open | 4 to 18 |
| Salt flats, once others are open | 8 to 13 |

### What a wall costs

8 points and 2 for every tile of rock, and half of that again for each wall broken before. A wall of 4 tiles costs 16 as the first, 24 as the second and 32 as the third. Paid when the wall breaks, and only if the points reach.

With animals growing from colonies, seeds 42, 7, 314 and 1001 have 16 points after 8 to 14 minutes and the 40 for two such walls after 25 to 30. After forty minutes they earned 47 to 62, with three or four lasting families, and nothing was opened in these runs. The best hunters got 0 to 23% of their food alive. The prices are a first guess from four oceans.

**Measured again on settled water.** New oceans now start with [settled water and more life](food-chain.md). Seeds 5201 to 5206 (`discoveries::tests::points_report`) have 16 points after 3 to 19 minutes and 31 to 55 after forty, with one or two lasting families at the end. Four of six passed 40 by then, after 25 to 37 minutes. The best hunters got 0 to 10% of their food alive, so the 25 points for hunters were never paid. That is a little slower than before, and the prices stay.

### Carrying a group

For 10 points, then 15, 20 and so on, the player carries the watched animal and up to five relatives within ten tiles to open water. Genes, energy and age stay as they are. Shut waters stay shut, so walls keep their worth, and a habitat that is settled this way pays its points like any other.

Seeds 5301 to 5304 (`carry::tests::carry_trial`), one group each, moved 1,000 to 2,000 units at the same depth after minute 5. The energy ledger closed on every tick. Four minutes later 0 of 4, 1 of 6, 3 of 5 and 5 of 6 of them lived, and each group had living young a minute after the journey, some perhaps born before it. Without the same oceans left alone this does not say whether the journey harms them.

**What flows through.** Seed 42, five minutes after the slime cavern was opened: its water cooled from 21.0 to 19.8 °C and its oxygen rose from 2.7 to 4.2 mg/L. The same ocean left alone stayed at 21.0 and 2.7. The frozen sea behind its long tunnel changed by 0.2 °C.

Four pairs of 30 minutes, slime cavern opened after ten or never (`passages::tests::opening_trial`). Each pair is the same until the wall breaks.

| Seed | Oxygen in the cavern, shut and open | Animals in the cavern | Animals in the whole ocean |
|---|---|---|---|
| 42 | 2.7 and 5.9 mg/L | 44 and 44 | 291 and 297 |
| 7 | 2.7 and 6.1 | 9 and 46 | 438 and 189 |
| 314 | 2.7 and 7.6 | 10 and 39 | 247 and 478 |
| 1001 | 2.7 and 7.2 | 78 and 55 | 258 and 195 |

The water changes every time: more oxygen, 2 °C cooler, and vent gas from the sea. Life changes too, but not in one direction, so four pairs cannot say whether opening helps.

**Vent gas has no way out.** With every wall shut, sulfide in the open sea rose in a straight line, from 0.2 mg/L after five minutes to 0.8 to 1.1 after thirty, and the frozen sea with its cold vents did the same. Only plants took any. [It now breaks down](#vent-gas-that-breaks-down).

From then on nature decides. Water, heat and chemicals flow both ways. The slime cavern brings food and foul water, the frozen one cools the sea around its mouth. So each opening is a choice with a price beyond the points, and a mistake is possible.

### Vent gas that breaks down

In every ocean with a real energy budget, oxygen breaks sulfide and methane down in the water (`young_ocean::burn`).

**Pace.** Half of it in 50 hours of a real day at about 7 mg/L of oxygen, or 250 seconds here, and in proportion to oxygen.

- Sulfide in air-saturated seawater halves in 50 ± 16 hours at 25 °C, and takes about 99 at 4 °C (Millero, Hubinger, Fernandez and Garnett 1987, *Environmental Science & Technology* 21:439-443, quoted by later papers, original not read). The game uses the warm value everywhere.
- In plumes with iron it goes faster, 0.1 to 0.7 of it per hour (quoted from [a study of an Atlantic plume](https://archimer.ifremer.fr/doc/00000/688/354.pdf), search extract only). A young ocean, full of iron, uses a pace 25 times that of an ordinary one.
- Methane is eaten by microbes in 0.3 to 3.7 days above seeps and in about 100 days elsewhere (search extracts only). Using one pace for both puts it at about three days.

**The oxygen is not charged.** Charging it was the first version. Without life, oxygen in the open sea fell from 10.9 to between 2 and 3 mg/L in four hours of play and was still falling.

| Air exchange | Vents | Oxygen in the open sea after four hours, from 7.6 mg/L |
|---|---|---|
| 10 times as fast | as they are | 2.0 mg/L |
| 60 times as fast, near the real pace for a day this short | as they are | 2.0 |
| 60 times | half | 3.8 |
| 60 times | a fifth | 6.2 |

So the surface is not the limit. Water does not carry oxygen down fast enough for this many vents. The map is a small slice of a sea with far more vents for its water than a real one, so charging them for oxygen would be wrong by orders of magnitude.

**With the rule.** Sulfide in the open sea settles at 0.12 to 0.15 mg/L within 20 minutes and stays there for four hours, and oxygen stays above 10 (seeds 42, 7 and 1001, `passages::tests::old_gas`). Before, it rose without end.

A pace 25 times faster, that of the young ocean, killed every vent plant in three of four oceans.

Eight pairs of 30 minutes with every rule on, without and with the rule (`opening_trial`, seeds 42, 7, 314, 1001, 3, 11, 23 and 77):

| | Without | With | Pairs in which it fell |
|---|---|---|---|
| Kelp in the open sea | 169 | 151 | 5 of 8 |
| Kelp in shut waters | 48 | 13 | 3 of 3 that had any |
| Tubeworms | 213 | 120 | 8 of 8 |
| Animals | 1922 | 1886 | 4 of 8 |

Vent plants thin out, as they should. Kelp in the open sea and animals show no clear change. Kelp died out in seed 1001, where it was scarce without the rule too, with 7 plants.

### What earns points

Counting everything rewards the wrong thing. Births and mutations are cheapest in a swarm of short lives. Time alone pays for leaving the game running. New families start by themselves, because founders keep arriving. The better question is what each of them is a sign of.

| Owner's idea | Proposal | Why |
|---|---|---|
| Mutations | **Firsts.** First birth in a habitat, first family to settle in another one, first cell to eat a cell, to use light, to split water | Rewards what mutations led to. Each pays once |
| Creatures born | **Generations.** A family reaches 8, 16, 32 and so on, while many of its members live | Births that lead somewhere. Each doubling is harder |
| Time | **Lasting variety.** A small, steady income from families that have lasted many generations. A second of the same size adds less than the first | Time counts only while something thrives |

The journal already saves firsts and generation records, and families keep their depth and living members. Cells keep no family table yet, and a young ocean begins with cells only, so that comes first.

### What an ocean earns today

`src/discoveries.rs` counts and the journal shows it.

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

- **Those runs were made before animals grew from colonies (ORIGIN-1).** [Prices](#what-a-wall-costs) follow from newer ones.
- **Sealed waters still pay their first birth**, one point each. It hints that something lives in the dark.
- **Pace after forty minutes** is about 1.8 to 2.3 points a day (two minutes), plus a doubling now and then.

### What to be careful about

- **An empty start.** The first sea has to be a good game before anything opens. It should take a first point within minutes.
- **Paying for luck.** A first kill happens in every trial ocean. A family several generations deep that gets a quarter of its food by hunting would be a real first: the food web agent saw 17% at most in five oceans. The quarter is a suggestion.
- **Rich get richer.** Each opened water brings new firsts. Prices have to rise faster than they do.
- **Free digging.** The tile editor could paint any rock away, but it only works in developer sessions.

### What the owner decides

1. Whether the terraces and chimneys stay as extras. The volcano is the first map.
2. The name: genetic points, discovery points, or another.
3. Whether the locked waters are visible from the start or hidden until opened. Built as proposed: dark, with their rock lining in view.
4. Whether the player picks the wall to break or only the water to open. Built as proposed: the wall, because where it opens changes what flows in.

## Order of work

1. The map (done), then a young ocean on it, once cells can live on vent gas.
2. A record of cell families, by the food web agent.
3. Points shown in the journal (done).
4. Passages and prices (done, first values). Next: longer oceans in which walls are broken, to see what moves in.

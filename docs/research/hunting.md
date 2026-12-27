# Hunting by physics

How one animal eats another in worlds with the [real energy budget](energetics.md). Code: `src/hunting.rs`. Older worlds keep hit points. [Why this was needed](history-of-life.md#why-hunting-fails).

## The rules

| Part | Rule | Basis |
|---|---|---|
| **Health** | The flesh an animal still has. Losing half of it kills. | The half is an assumption |
| **Healing** | Wounds close at the rate the genes set, slower on an empty reserve. The new flesh costs what growth costs. | Conservation |
| **Mouth** | As wide as the mouth gene says, up to the width of the head. | Two reef fish swallowed prey [20 and 27% of their own length deep](https://pmc.ncbi.nlm.nih.gov/articles/PMC5590994). Ours reach about 12% with an average head |
| **Swallowing** | Prey goes down whole if its thickest part fits the mouth and there is room for it. The hunter gets its flesh and its reserve. | In that study the width of the stretched mouth was the main limit on prey size |
| **Biting** | Otherwise a bite takes up to half a ball as wide as the mouth. The jaw gene sets how deep. | Geometry. Bite force and the area to tear both grow with the square of size, so muscle cancels out |
| **Reach** | 0.7 body lengths from mouth to skin. | Pike of 0.38 m [strike from 0.087 to 0.439 m](https://cob.silverchair.com/jeb/article-pdf/155/1/175/2578620/jexbio_155_1_175.pdf). This is the middle |
| **Price of a lunge** | Five millionths of the energy in the hunter's own body. | 18.6 J/kg for a pike against about 4 kJ/g in the smallest [anchovies measured](https://archimer.ifremer.fr/doc/00000/6143/5359.pdf) |
| **Who strikes** | Only an animal whose brain asks for it. A full one cannot take in more. | Meat eaters used to strike by rule |
| **What is absorbed** | 90.6% of flesh, less for animals used to other food. The rest feeds the water. | As for any other meal |

A dead animal that was not swallowed sinks as a [carcass](carcasses.md) with the flesh and reserve it had left.

**Shape matters without any rule about shape.** Head width limits the mouth and also drags through the water. A long thin body slips through a mouth that a short thick one of the same weight does not. A young animal is small in every direction.

**Why the lunge became cheap.** It used to cost 32 seconds of upkeep, which is right for a real pike. But a body here holds 73 seconds of upkeep, and a real one holds months. Lives are compressed and the lunge was not. Priced against flesh, it costs almost nothing, as in nature. Time, a full stomach and the swim to the prey limit hunting instead.

## Can a hunt pay now?

`hunting::tests::hunt_survey`, random adult pairs, prey that holds still.

| Hunter's size against prey | Pairs | Swallowed whole | Kill pays | Nibbling pays |
|---|---:|---:|---:|---:|
| Under half | 5,621 | 0% | 0% | 0% |
| Half to equal | 9,348 | 0.2% | 0.4% | 0.5% |
| Up to twice | 9,295 | 20% | 21% | 6% |
| Up to 4 times | 4,288 | 58% | 58% | 26% |
| Over 4 times | 1,295 | 71% | 71% | 41% |

Before, not one pair paid. Nibbling means bites that feed the hunter while the prey heals and lives, as scale-eating fish do.

## What it did to the ocean

24 oceans of one hour, seeds 901 to 924, every realistic rule on, each run twice: as it is, and with the wish to strike silenced. The main measure was fixed before the run: still-water speed of the animals bred in the later half. [Script](../../experiments/reef/ocean_life/hunting.py), [rows](../../experiments/reef/ocean_life/hunting.csv).

| Median | No hunting | Hunting | Oceans up with hunting | p |
|---|---:|---:|---:|---:|
| **Speed** | 0.56 | 0.52 | 10 of 24 | 0.54 |
| Animals killed by animals | 0 | 80 | 24 of 24 | |
| Killed in the last 20 minutes | 0 | 30 | 23 of 24 | |
| Share of food that is flesh | 6.7% | 10.5% | 19 of 24 | 0.007 |
| Animals at the end | 211 | 193 | 12 of 24 | 1.0 |
| Size gene | 0.72 | 0.57 | 10 of 24 | 0.54 |
| Greatest width for its weight | 0.222 | 0.223 | 14 of 23 | 0.41 |
| Eyes | 0.66 | 0.67 | 12 of 24 | 1.0 |

- **Hunters last.** They kill in every ocean, from 14 to 896 animals in an hour, and no ocean emptied.
- **They do not shape their prey yet.** Speed, size, shape and eyes are where chance would put them.
- **Likely reason: too few are killed.** Kills are a median of 6% of all deaths. An animal that escapes better gains little when hunger and age take nearly everyone. This is a guess, not a test.
- Only the speed row was a test planned beforehand. The p for flesh is one of many looked at.

## Does a family live by hunting?

Each family now records how much energy it got from food, from flesh found dead and from flesh torn from the living. In five half-hour oceans, seeds 901 to 905, no living family got a quarter of its food by hunting. The most was 17%, in a family of three. Kills are common and hunters are not: strikes are chance meals of animals that live on something else. What a hunter comes back to after a kill counts as found dead, so its share is a little low.

## Limits

- **Losing half the flesh is a guess.** No source was found for how much an animal can lose.
- **A lunge always hits** what is in reach. The way to escape is to stay out of reach. Real pike miss some.
- **Time between strikes** is a gene without a price, so it should fall to its minimum of half a second.
- **Own kind.** Animals leave their own species alone unless they starve. This is an older rule, and real fish eat their own young.
- **The genes for greatest health and attack power** do nothing in these worlds.
- **Limbs and fins** do not make an animal harder to swallow.
- **Sources.** The gape paper was read in part, the anchovy paper in part, the pike papers as search excerpts. The site of the pike paper refused the download.

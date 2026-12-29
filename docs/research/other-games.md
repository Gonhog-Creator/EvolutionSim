# How other evolution games do it

Looked up on 29 December 2026, to decide how an ocean should begin. The question was whether to start among cells at a vent and widen the view as life grows. Prices and scores are from that day. Pages were read through a tool that summarises them. Review quotes are single opinions.

| Game | Built on | First creatures | What players complain about |
|---|---|---|---|
| [Thrive](https://store.steampowered.com/app/1779200/Thrive/), 92% of 1,789 | [Godot and C#](https://www.gamingonlinux.com/2026/12/open-source-evolution-sim-thrive-2-0-brings-the-completed-multicellular-stage/) | A microbe that the player edits | [Repetition, and the jump to many cells](https://steamcommunity.com/app/1779200/negativereviews/?browsefilter=toprated&filterLanguage=english) |
| [The Bibites](https://store.steampowered.com/app/2736860/The_Bibites_Digital_Life), 95% of 232 | [Unity](https://thebibites.itch.io/the-bibites/devlog/495186/the-bibites-051-performance-usability-and-performances), on the processor | Templates | [All act the same, long waits](https://steamcommunity.com/app/2736860/negativereviews/?browsefilter=toprated&filterLanguage=english) |
| [ALIEN](https://github.com/chrxh/alien), free | The graphics card, with CUDA | Networks of cells grown from genes | None found |
| [Ecosystem](https://store.steampowered.com/app/1133120/Ecosystem/), 76% of 615 | Not found | Random bodies and brains | [A boring start, creatures that act the same, low frame rates](https://steamcommunity.com/app/1133120/negativereviews/?browsefilter=toprated&filterLanguage=english) |
| [Species: ALRE](https://store.steampowered.com/app/774541?l=english), 73% of 978 | Not found | One species | [Sameness, 1 frame a second near 1,500 animals](https://steamcommunity.com/app/774541/reviews/?browsefilter=toprated&filterLanguage=english) |
| [The Sapling](https://store.steampowered.com/app/997380/The_Sapling), 88% of 1,775 | Not found | Designed by the player | [Hours without news, parts that pop into being](https://steamcommunity.com/app/997380/negativereviews/?browsefilter=toprated&filterLanguage=english) |
| [EvoLife](https://store.steampowered.com/app/3291610), 83% of 30 | The graphics card | Random genes, 99% of them not viable | Evolution takes weeks, so players share saves |

## What we take from it

These are our conclusions.

1. **Let growth be the zoom.** Reviewers remember Spore's cells growing past what once dwarfed them, and dislike [its jumps between stages](https://www.pcgamer.com/i-still-wish-spore-was-good-but-a-decade-later-its-a-slog).
2. **Random bodies do not save the opening.** Ecosystem starts with them and is still called boring early on. Simple cells that work are the better start.
3. **Shapes are not enough.** Ecosystem is praised for its shapes and criticised for sameness of behaviour. We should measure variety of behaviour too.
4. **Waiting needs care.** ALIEN has flashbacks and shared worlds. We have the recap and the watch mode, and no quick time-lapse yet.
5. **Say what changed.** Unclear screens come up again and again. Show a descendant beside its ancestor.

**What we found nobody doing:** one unbroken family line from cell to large animal, without scripts or edits by the player. Thrive comes closest. This was a sample and no full survey.

## Many more creatures

The large numbers count particles or simple cells. They do not compare with an animal that has a body and a brain.

| Approach | Figure |
|---|---|
| Animals on the processor | Trouble from [about 200](https://itch.io/post/7267952) to 1,500, in old reports by single players |
| [Simple animals on the graphics card](https://github.com/brac/petriarch) | Room for 20,000, settles near 8,000 |
| [Threads in a fluid](https://arxiv.org/html/2607.02954) | 500,000 particles on a data centre card |

**What fits us:** animals stay on the processor, where a seed always gives the same ocean. Drifting cells could move to the graphics card later, if energy and ancestry survive the handover. That is untested.

Not found: how Spore's camera works, and creature limits of Thrive and today's Bibites.

# How far one stroke can move the jointed swimmer

Written 25 December 2026 for JOINT-3. [Script](experiments/stroke_limits.py), [output](experiments/stroke_limits.csv).

**The current water model already allows strokes about twelve times longer than a typical founder's.** The [three-link solver](../../experiments/ocean/swimmer.rs) is not what stops animals from moving further per stroke. Most random gaits use it badly.

## Result

Distance is in body lengths per stroke, measured over ten seconds after five seconds of settling. Founders are 1,536 uniform random gaits within the inheritable range. The best gait comes from three separate searches for distance.

| Water | Sideways to lengthways drag | Median founder | Best founder | Best found |
|---|---:|---:|---:|---:|
| Linear, as shipped | 6 | 0.023 | 0.208 | 0.284 |
| Linear | 2 | 0.008 | 0.062 | 0.091 |
| Linear | 12 | 0.027 | 0.337 | 0.419 |
| Quadratic | 6 | 0.033 | 0.232 | 0.283 |
| Quadratic | 24 | 0.061 | 0.372 | 0.458 |

- Drag that grows with the square of speed does not raise the limit by itself. The ratio between sideways and lengthways drag does.
- The best shipped-water gaits all run at about 0.5 strokes per second, the slowest the genes allow, with nearly full muscle strength and the front hinge about 1.1 radians ahead. They reach about 0.4 links per second. A likely reason is that the hinges cannot follow a faster torque. That has not been tested.

## What to compare it with

| Swimmer | Body lengths per stroke | Source |
|---|---:|---|
| *C. elegans*, measured | about 0.17 | Berman et al. 2013, full text read |
| Best sine wave for a thin filament | about 0.12 | Same paper, particle simulation |
| Swimming fish | 0.6 to 0.8 | Bainbridge, as quoted by Wardle 1975. Search excerpt only |

Linear drag describes slow, small or viscous swimming, so the worm is the fair comparison for the shipped water. Its thin body has a drag ratio near 1.5. The game uses 6, which already favours the swimmer. Fish push water backwards, and this model has no such force. Reaching fish-like strokes would need a different fluid model, not stronger muscles.

## Sources

- **Berman, Kenneth, Sznitman and Leshansky 2013.** Undulatory locomotion of finite filaments: lessons from *Caenorhabditis elegans*. *New Journal of Physics* 15, 075022. [arXiv:1307.0368](https://arxiv.org/abs/1307.0368). Read: full text. A 1.2 mm worm advanced 0.2 mm per undulation. The paper also notes that at low Reynolds number, distance per stroke does not depend on how fast the stroke is.
- **Sznitman, Shen, Purohit and Arratia.** The effects of fluid viscosity on the kinematics and material properties of *C. elegans* swimming at low Reynolds number. [arXiv:0912.3402](https://arxiv.org/abs/0912.3402). Read: selected passages. Speed stays near 0.35 mm/s while frequency falls from 2.02 to 1.66 Hz as viscosity rises.
- **Wardle 1975.** *Nature* 255, 725. [doi:10.1038/255725a0](https://www.nature.com/articles/255725a0). Read: search excerpt. The page would not load, so check it before using the fish figure to set a rule.

## Limits

- Founder rows count tail-first swimming as distance. The game does not.
- "Best found" is the best of a search, not a proven maximum.
- The search ignores energy cost and speed, so these are not recommended gaits.
- No walls, buoyancy or brain. The Python port matches the three reference trials in `swimmer.rs` to five decimals of distance.

# Colour in the early ocean

## What the evidence supports

The Cambrian record supports a world in which seeing prey could matter. Paterson and colleagues described sophisticated compound eyes attributed to Anomalocaris and argued that visual hunters could accelerate predator–prey competition. Eye structure provides evidence for spatial vision. It does not establish which wavelengths the animal could distinguish. [Nature, 2011](https://www.nature.com/articles/nature10689)

Colour markings have been reported on shells dating back to the Middle Cambrian. Preservation is selective, and recrystallization can obscure pigment bands. A stripe preserved on a shell does not give us an RGB value for living soft tissue. [Journal of Paleontology, review of preservation in the introduction](https://www.cambridge.org/core/journals/journal-of-paleontology/article/abs/preserved-color-pattern-of-a-phylloceratid-ammonoid-from-the-jurassic-chari-formation-kutch-india-and-its-functional-significance/EAE62D8C53319E7A6727E20ABC5C0C72)

Modern fishes give us one useful analogy. Melanophores absorb light, yellow and orange chromatophores contribute warm pigment, and reflective structures in iridophores produce structural colour. Pigment cell distribution and interactions during development contribute to stripes and spots. Modern fish are a source of mechanisms, not a reconstruction of Cambrian body plans. [Evolution of pigment cells and pattern in teleost fishes](https://pmc.ncbi.nlm.nih.gov/articles/PMC8364858/)

## What this build does

Desktop animals inherit the same three channels as before. The renderer treats them as dark coverage, warm pigment strength and a cool reflective contribution over pale tissue. The inspector uses the same mapping. The display is a low-cost approximation. It has no angle-dependent reflection, diet-limited pigment chemistry or wavelength-resolved absorption. The neural channels and stored genome bytes are unchanged. Swimmer Lab retains family colours for tracking.

The palette is a design choice. Finding muted founders in this build is not evidence that muted colours evolved. Similarly, the selection overlay must never affect detection.

## How to test selection for colour

1. Compare identical founder genomes on light sand, dark basalt and open water. Bind detection to local background radiance, distance and observer direction. Keep the display and sensor model consistent before measuring fitness.
2. Start with brightness-only observers. Compare them with a two-band treatment, a treatment without predation and one with shuffled prey reflectance. Keep the light budget fixed.
3. Track encounter rate, detection conditional on encounter, bites, survival to maturity and offspring per birth cohort. Keep extinct lineages in the denominator. Preserve the same founder schedules across paired seeds.
4. Reverse illumination and transplant descendants. A pattern that follows lighting direction or substrate across independent families is better evidence for camouflage than a single attractive tank.
5. Add pigment costs, dietary constraints and signalling separately. Never reward a chosen body colour directly.


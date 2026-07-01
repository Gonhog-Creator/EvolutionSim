use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Feedforward MLP: inputs → hidden1 (per-neuron activation) → hidden2 (per-neuron activation) → outputs (tanh)
/// 39 sensor inputs → 40 hidden → 24 hidden → 10 behavior outputs.
pub const N_INPUTS: usize = 39;
pub const N_H1: usize = 40;
pub const N_H2: usize = 24;
pub const N_OUTPUTS: usize = 10;

/// Per-neuron activation function. Hidden layers pick one of these per neuron
/// based on the genome's `neural_seed`; outputs always use Tanh for stability.
/// Inspired by The Bibites' 12-activation palette (Sigmoid/Linear/TanH/Sine/
/// ReLU/Gaussian/...). Every variant except `Latch` is stateless so the
/// forward pass stays pure and deterministic; `Latch` is a leaky integrator
/// that gives a neuron short-term memory (Tier 1 of the neural complexity
/// roadmap — memory emerging from a dedicated recurrent primitive rather than
/// from network size alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Activation {
    Tanh = 0,
    Sigmoid = 1,
    Linear = 2,
    ReLU = 3,
    Sine = 4,
    Gaussian = 5,
    Absolute = 6,
    SoftSign = 7,
    Latch = 8,
}

/// Retention factor for `Activation::Latch`'s leaky integration:
/// `new = RETENTION * old + (1 - RETENTION) * tanh(x)`. Higher = slower to
/// forget, closer to a true latch; lower = closer to a plain Tanh neuron.
const LATCH_RETENTION: f32 = 0.9;

impl Activation {
    pub const ALL: [Activation; 9] = [
        Activation::Tanh,
        Activation::Sigmoid,
        Activation::Linear,
        Activation::ReLU,
        Activation::Sine,
        Activation::Gaussian,
        Activation::Absolute,
        Activation::SoftSign,
        Activation::Latch,
    ];

    /// Apply the activation to a weighted input sum. `state` is this neuron's
    /// persisted value from the previous tick; only `Latch` reads and updates
    /// it, every other variant ignores it and stays a pure function of `x`.
    #[inline]
    pub fn apply(self, x: f32, state: &mut f32) -> f32 {
        match self {
            Activation::Tanh => x.tanh(),
            Activation::Sigmoid => 1.0 / (1.0 + (-x).exp()),
            Activation::Linear => x.clamp(-3.0, 3.0),
            Activation::ReLU => x.clamp(0.0, 3.0),
            Activation::Sine => x.sin(),
            // Bell curve centered at 0 with sigma~1.
            Activation::Gaussian => (-x * x * 0.5).exp(),
            Activation::Absolute => x.abs().min(3.0),
            Activation::SoftSign => x / (1.0 + x.abs()),
            Activation::Latch => {
                let new_state = LATCH_RETENTION * *state + (1.0 - LATCH_RETENTION) * x.tanh();
                *state = new_state;
                new_state
            }
        }
    }

    #[allow(dead_code)]
    pub fn from_byte(b: u8) -> Self {
        Self::ALL[(b as usize) % Self::ALL.len()]
    }
}

#[derive(Clone, Debug)]
pub struct Brain {
    // Weights stored flat row-major: w[out * N_IN + in]
    w1: [f32; N_H1 * N_INPUTS],
    b1: [f32; N_H1],
    w2: [f32; N_H2 * N_H1],
    b2: [f32; N_H2],
    w3: [f32; N_OUTPUTS * N_H2],
    b3: [f32; N_OUTPUTS],
    /// Per-neuron activation function for each hidden layer. Output layer is
    /// always Tanh so action logits stay bounded in [-1, 1].
    pub act_h1: [Activation; N_H1],
    pub act_h2: [Activation; N_H2],
    /// Persisted state for any neuron using `Activation::Latch`. Ignored (but
    /// still stored) for neurons using a stateless activation. Reset to zero
    /// at birth — this is transient runtime memory, not a heritable trait.
    latch_h1: [f32; N_H1],
    latch_h2: [f32; N_H2],
}

/// Snapshot of all layer activations for a single forward pass.
#[derive(Clone, Debug)]
pub struct BrainActivations {
    pub inputs: [f32; N_INPUTS],
    pub hidden1: [f32; N_H1],
    pub hidden2: [f32; N_H2],
    pub outputs: [f32; N_OUTPUTS],
}

impl Default for BrainActivations {
    fn default() -> Self {
        Self {
            inputs: [0.0; N_INPUTS],
            hidden1: [0.0; N_H1],
            hidden2: [0.0; N_H2],
            outputs: [0.0; N_OUTPUTS],
        }
    }
}

impl Brain {
    /// Build weights from a genome neural_seed (deterministic). Also picks
    /// per-neuron activation functions for hidden layers from the same seed.
    #[allow(dead_code)]
    pub fn from_seed(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(seed as u64);
        let w1 = random_weights(&mut rng);
        let b1 = random_weights(&mut rng);
        let w2 = random_weights(&mut rng);
        let b2 = random_weights(&mut rng);
        let w3 = random_weights(&mut rng);
        let b3 = random_weights(&mut rng);
        let act_h1 = random_activations::<N_H1>(&mut rng);
        let act_h2 = random_activations::<N_H2>(&mut rng);
        Brain {
            w1,
            b1,
            w2,
            b2,
            w3,
            b3,
            act_h1,
            act_h2,
            latch_h1: [0.0; N_H1],
            latch_h2: [0.0; N_H2],
        }
    }

    /// Forward pass. Returns action logits (tanh-activated outputs).
    /// Takes `&mut self` because `Activation::Latch` neurons persist state
    /// across ticks — this is the simulation's authoritative forward pass.
    pub fn forward(&mut self, inputs: &[f32; N_INPUTS]) -> [f32; N_OUTPUTS] {
        let h1 = layer_forward_per_neuron::<N_INPUTS, N_H1>(
            &self.w1,
            &self.b1,
            inputs,
            &self.act_h1,
            &mut self.latch_h1,
        );
        let h2 = layer_forward_per_neuron::<N_H1, N_H2>(
            &self.w2,
            &self.b2,
            &h1,
            &self.act_h2,
            &mut self.latch_h2,
        );
        layer_forward::<N_H2, N_OUTPUTS>(&self.w3, &self.b3, &h2, tanh)
    }

    /// Forward pass that also returns intermediate activations for
    /// visualization. Takes `&self` and previews `Latch` neurons against a
    /// scratch copy of their state so inspecting a creature never advances
    /// its real memory (observing it would otherwise change its behavior).
    pub fn forward_with_activations(&self, inputs: &[f32; N_INPUTS]) -> BrainActivations {
        let mut latch1_scratch = self.latch_h1;
        let mut latch2_scratch = self.latch_h2;
        let h1 = layer_forward_per_neuron::<N_INPUTS, N_H1>(
            &self.w1,
            &self.b1,
            inputs,
            &self.act_h1,
            &mut latch1_scratch,
        );
        let h2 = layer_forward_per_neuron::<N_H1, N_H2>(
            &self.w2,
            &self.b2,
            &h1,
            &self.act_h2,
            &mut latch2_scratch,
        );
        let out = layer_forward::<N_H2, N_OUTPUTS>(&self.w3, &self.b3, &h2, tanh);
        BrainActivations {
            inputs: *inputs,
            hidden1: h1,
            hidden2: h2,
            outputs: out,
        }
    }

    /// Clear all `Latch` neuron memory. Called at birth so a child starts
    /// with a blank slate rather than inheriting a parent's transient state.
    pub fn reset_latch_state(&mut self) {
        self.latch_h1 = [0.0; N_H1];
        self.latch_h2 = [0.0; N_H2];
    }

    /// Raw weight matrices, exposed read-only for UI/inspection (e.g. drawing
    /// connection strength in the neural network visualizer). Row-major:
    /// `w[out * n_in + in]`.
    pub fn w1(&self) -> &[f32] {
        &self.w1
    }
    pub fn w2(&self) -> &[f32] {
        &self.w2
    }
    pub fn w3(&self) -> &[f32] {
        &self.w3
    }
    pub fn b1(&self) -> &[f32] {
        &self.b1
    }
    pub fn b2(&self) -> &[f32] {
        &self.b2
    }
    pub fn b3(&self) -> &[f32] {
        &self.b3
    }

    /// Number of hidden neurons using `Activation::Latch`. Used as the
    /// complexity signal that unlocks graduating a child to a full NEAT
    /// genome (see `neat::NeatUnlockAchievement`).
    pub fn latch_neuron_count(&self) -> usize {
        self.act_h1
            .iter()
            .filter(|a| **a == Activation::Latch)
            .count()
            + self
                .act_h2
                .iter()
                .filter(|a| **a == Activation::Latch)
                .count()
    }

    /// Build a brain with minimal survival wiring. Creatures can seek food,
    /// follow nutrient gradients, avoid walls, and wander. All other behaviors
    /// start inactive (zero weights) so evolution can wire them up.
    /// Sensor layout: 4=food_dir_x, 5=food_dir_y, 0-3=walls, 19=nut_grad_x,
    /// 20=nut_grad_y, 24=noise. Behavior outputs: 0=SEEK_FOOD, 2=WANDER,
    /// 3=AVOID_WALLS, 4=SEEK_NUTRIENTS.
    pub fn seed_survival() -> Self {
        let mut brain = Brain {
            w1: [0.0; N_H1 * N_INPUTS],
            b1: [0.0; N_H1],
            w2: [0.0; N_H2 * N_H1],
            b2: [0.0; N_H2],
            w3: [0.0; N_OUTPUTS * N_H2],
            b3: [0.0; N_OUTPUTS],
            // Default to Tanh everywhere so the survival relay is well-behaved.
            // Mutation introduces activation diversity over generations.
            act_h1: [Activation::Tanh; N_H1],
            act_h2: [Activation::Tanh; N_H2],
            latch_h1: [0.0; N_H1],
            latch_h2: [0.0; N_H2],
        };

        // H1[0] = food_dir_x, H1[1] = food_dir_y
        brain.w1[4] = 2.5;
        brain.w1[N_INPUTS + 5] = 2.5;
        // H1[2] = nutrient_grad_x, H1[3] = nutrient_grad_y
        brain.w1[2 * N_INPUTS + 19] = 3.0;
        brain.w1[3 * N_INPUTS + 20] = 3.0;
        // H1[4] = wall proximity (inputs 0-3)
        brain.w1[4 * N_INPUTS] = 2.0;
        brain.w1[4 * N_INPUTS + 1] = 2.0;
        brain.w1[4 * N_INPUTS + 2] = 2.0;
        brain.w1[4 * N_INPUTS + 3] = 2.0;
        // H1[5] = noise (input 24)
        brain.w1[5 * N_INPUTS + 24] = 5.0;

        // H2[0] = food direction relay, H2[1] = nutrient relay,
        // H2[2] = wall relay, H2[3] = noise relay
        brain.w2[0] = 2.5;
        brain.w2[1] = 2.5;
        brain.w2[N_H1 + 2] = 2.5;
        brain.w2[N_H1 + 3] = 2.5;
        brain.w2[2 * N_H1 + 4] = 2.5;
        brain.w2[3 * N_H1 + 5] = 2.5;

        // OUT[0] SEEK_FOOD: from H2[0], baseline bias so creatures always seek food
        brain.w3[0] = 2.5;
        brain.b3[0] = 0.5;
        // OUT[2] WANDER: from H2[3], baseline bias for constant wandering
        brain.w3[2 * N_H2 + 3] = 2.0;
        brain.b3[2] = 0.3;
        // OUT[3] AVOID_WALLS: from H2[2], baseline bias
        brain.w3[3 * N_H2 + 2] = 2.5;
        brain.b3[3] = 0.3;
        // OUT[4] SEEK_NUTRIENTS: from H2[1], baseline bias
        brain.w3[4 * N_H2 + 1] = 2.5;
        brain.b3[4] = 0.5;

        brain
    }

    /// Perturb weights with Gaussian noise. `rate` is the probability each weight
    /// is mutated; `sigma` is the standard deviation of the perturbation.
    pub fn mutate(&mut self, rng: &mut impl RngExt, rate: f32, sigma: f32) {
        for w in self.w1.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.b1.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.w2.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.b2.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.w3.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.b3.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        // Per-neuron activation mutation: at a lower rate, swap a hidden
        // neuron's activation function for another (uniform over the palette).
        let act_rate = rate * 0.5;
        for a in self.act_h1.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < act_rate {
                *a = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
            }
        }
        for a in self.act_h2.iter_mut() {
            if rng.random_range(0.0..1.0_f32) < act_rate {
                *a = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
            }
        }
    }

    /// Create a child brain by randomly inheriting each weight from one of two
    /// parents, then mutating the result.
    pub fn crossover_and_mutate(
        a: &Brain,
        b: &Brain,
        rng: &mut impl RngExt,
        rate: f32,
        sigma: f32,
    ) -> Brain {
        let mut child = a.clone();
        for (cw, bw) in child.w1.iter_mut().zip(b.w1.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        for (cw, bw) in child.b1.iter_mut().zip(b.b1.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        for (cw, bw) in child.w2.iter_mut().zip(b.w2.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        for (cw, bw) in child.b2.iter_mut().zip(b.b2.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        for (cw, bw) in child.w3.iter_mut().zip(b.w3.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        for (cw, bw) in child.b3.iter_mut().zip(b.b3.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *cw = *bw;
            }
        }
        // Activations inherit per-neuron from either parent.
        for (ca, ba) in child.act_h1.iter_mut().zip(b.act_h1.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *ca = *ba;
            }
        }
        for (ca, ba) in child.act_h2.iter_mut().zip(b.act_h2.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                *ca = *ba;
            }
        }
        child.mutate(rng, rate, sigma);
        child.reset_latch_state();
        child
    }
}

fn layer_forward<const N_IN: usize, const N_OUT: usize>(
    w: &[f32],
    b: &[f32],
    x: &[f32; N_IN],
    act: fn(f32) -> f32,
) -> [f32; N_OUT] {
    let mut out = [0.0f32; N_OUT];
    for i in 0..N_OUT {
        let mut sum = b[i];
        for j in 0..N_IN {
            sum += w[i * N_IN + j] * x[j];
        }
        out[i] = act(sum);
    }
    out
}

/// Layer with per-output-neuron activation functions. `latch_state` holds
/// each neuron's persisted value across ticks (only read/written by neurons
/// using `Activation::Latch`; harmless no-op for every other activation).
fn layer_forward_per_neuron<const N_IN: usize, const N_OUT: usize>(
    w: &[f32],
    b: &[f32],
    x: &[f32; N_IN],
    acts: &[Activation; N_OUT],
    latch_state: &mut [f32; N_OUT],
) -> [f32; N_OUT] {
    let mut out = [0.0f32; N_OUT];
    for i in 0..N_OUT {
        let mut sum = b[i];
        for j in 0..N_IN {
            sum += w[i * N_IN + j] * x[j];
        }
        out[i] = acts[i].apply(sum, &mut latch_state[i]);
    }
    out
}

fn tanh(x: f32) -> f32 {
    x.tanh()
}

#[allow(dead_code)]
fn random_weights<const N: usize>(rng: &mut impl RngExt) -> [f32; N] {
    let mut arr = [0.0f32; N];
    for v in arr.iter_mut() {
        *v = rng.random_range(-1.0..1.0_f32);
    }
    arr
}

fn random_activations<const N: usize>(rng: &mut impl RngExt) -> [Activation; N] {
    let mut arr = [Activation::Tanh; N];
    for v in arr.iter_mut() {
        *v = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
    }
    arr
}

pub(crate) fn gaussian_f32(rng: &mut impl RngExt, sigma: f32) -> f32 {
    let u1 = rng.random_range(0.0001..1.0_f32);
    let u2 = rng.random_range(0.0001..1.0_f32);
    let z = (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
    z * sigma
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_activations_are_finite_for_typical_inputs() {
        for act in Activation::ALL.iter() {
            for &x in &[-10.0_f32, -1.0, -0.1, 0.0, 0.1, 1.0, 10.0] {
                let mut state = 0.0_f32;
                let y = act.apply(x, &mut state);
                assert!(
                    y.is_finite(),
                    "activation {:?} produced non-finite for x={}",
                    act,
                    x
                );
                assert!(state.is_finite());
            }
        }
    }

    #[test]
    fn latch_activation_persists_state_across_calls() {
        // A fixed positive input should pull the latch state up gradually
        // rather than snapping straight to tanh(x) like a stateless neuron.
        let mut state = 0.0_f32;
        let first = Activation::Latch.apply(5.0, &mut state);
        let second = Activation::Latch.apply(5.0, &mut state);
        assert!(
            first > 0.0 && first < 1.0,
            "expected partial move toward tanh(5), got {}",
            first
        );
        assert!(
            second > first,
            "latch should keep integrating toward tanh(x) over repeated calls"
        );
        assert!(second < 1.0);
    }

    #[test]
    fn latch_activation_holds_value_when_input_returns_to_zero() {
        // Push the latch up, then feed zero input — it should decay slowly,
        // not reset immediately, which is what makes it useful as memory.
        let mut state = 0.0_f32;
        for _ in 0..20 {
            Activation::Latch.apply(5.0, &mut state);
        }
        let charged = state;
        assert!(
            charged > 0.5,
            "latch should have charged up, got {}",
            charged
        );
        let after_one_zero_input = Activation::Latch.apply(0.0, &mut state);
        assert!(
            after_one_zero_input > charged * 0.5,
            "latch should decay slowly, not collapse in one tick: {} -> {}",
            charged,
            after_one_zero_input
        );
    }

    #[test]
    fn forward_with_activations_does_not_mutate_latch_state() {
        // The inspector's preview call must be side-effect free so watching a
        // creature never changes its actual behavior.
        let mut brain = Brain::from_seed(7);
        for a in brain.act_h1.iter_mut() {
            *a = Activation::Latch;
        }
        let inputs = [0.7_f32; N_INPUTS];
        let before = brain.latch_h1;
        let _ = brain.forward_with_activations(&inputs);
        assert_eq!(
            brain.latch_h1, before,
            "preview forward pass must not persist latch state"
        );
        let _ = brain.forward(&inputs);
        assert_ne!(
            brain.latch_h1, before,
            "the real forward pass must advance latch state"
        );
    }

    #[test]
    fn reset_latch_state_clears_memory() {
        let mut brain = Brain::from_seed(7);
        for a in brain.act_h1.iter_mut() {
            *a = Activation::Latch;
        }
        let inputs = [0.7_f32; N_INPUTS];
        let _ = brain.forward(&inputs);
        assert_ne!(brain.latch_h1, [0.0; N_H1]);
        brain.reset_latch_state();
        assert_eq!(brain.latch_h1, [0.0; N_H1]);
        assert_eq!(brain.latch_h2, [0.0; N_H2]);
    }

    #[test]
    fn from_seed_assigns_diverse_activations() {
        // A reasonably random neural seed should pick more than one activation
        // type across the 64 hidden neurons.
        let brain = Brain::from_seed(0xC0FFEE);
        let mut seen: std::collections::HashSet<Activation> = std::collections::HashSet::new();
        for a in brain.act_h1.iter().chain(brain.act_h2.iter()) {
            seen.insert(*a);
        }
        assert!(
            seen.len() >= 4,
            "expected multiple activations, got {:?}",
            seen
        );
    }

    #[test]
    fn forward_pass_outputs_stay_bounded() {
        // Output layer is always Tanh so outputs must remain within [-1, 1].
        let mut brain = Brain::from_seed(123);
        let inputs = [0.5_f32; N_INPUTS];
        let out = brain.forward(&inputs);
        for &v in out.iter() {
            assert!((-1.0..=1.0).contains(&v), "tanh output out of range: {}", v);
            assert!(v.is_finite());
        }
    }

    #[test]
    fn seed_survival_uses_tanh_baseline() {
        // The seeded survival brain must keep all hidden neurons on Tanh so
        // its hand-tuned weights produce predictable steering.
        let brain = Brain::seed_survival();
        assert!(brain.act_h1.iter().all(|a| *a == Activation::Tanh));
        assert!(brain.act_h2.iter().all(|a| *a == Activation::Tanh));
    }
}

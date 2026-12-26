use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use serde::{Deserialize, Serialize};

/// Feedforward MLP: inputs → hidden1 (per-neuron activation) → hidden2 (per-neuron activation) → outputs (tanh).
/// Sensor/input and output counts are fixed; hidden layer sizes are selected from a Level 2 size class.
/// Inputs are grouped by modality (proprioception, tactile, chemoreception, vision,
/// vibration, social, world). Unused eye slots are zeroed for creatures with fewer
/// than two eyes.
pub const N_INPUTS: usize = 34;
/// Outputs: left/right motor drive movement; eat/attack/emit are action outputs
/// scaled by the corresponding body organ.
pub const N_OUTPUTS: usize = 5;

/// Level 1 (Simple Fixed) default hidden layer sizes. New creatures start here.
pub const DEFAULT_H1: usize = 10;
pub const DEFAULT_H2: usize = 8;

/// Maximum hidden layer sizes across all Level 2 fixed size classes. The `Brain`
/// struct is allocated to these dimensions so size classes can be encoded without
/// per-creature heap allocation.
pub const MAX_H1: usize = 20;
pub const MAX_H2: usize = 16;

/// Flattened weight array sizes for the max-size fixed brain.
pub const W1_LEN: usize = MAX_H1 * N_INPUTS;
pub const W2_LEN: usize = MAX_H2 * MAX_H1;
pub const W3_LEN: usize = N_OUTPUTS * MAX_H2;

/// Evolutionary levels for neural complexity.
///
/// - Level 0: Microbe — no neural network.
/// - Level 1: Simple Fixed MLP — fixed 10/8 feedforward brain.
/// - Level 2: Variable Fixed MLP — genome-chosen size class from a fixed menu.
/// - Level 3: Simple NEAT — structural mutation, no speciation/crossover.
/// - Level 4: Topology NEAT — speciation, historical markings, crossover.
/// - Level 5: Recurrent NEAT — recurrence, lifetime learning, HyperNEAT.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrainLevel {
    Microbe = 0,
    SimpleFixed = 1,
    VariableFixed = 2,
    SimpleNeat = 3,
    TopologyNeat = 4,
    RecurrentNeat = 5,
}

impl BrainLevel {
    pub const fn name(&self) -> &'static str {
        match self {
            BrainLevel::Microbe => "Microbe (Level 0)",
            BrainLevel::SimpleFixed => "Simple Fixed MLP (Level 1)",
            BrainLevel::VariableFixed => "Variable Fixed MLP (Level 2)",
            BrainLevel::SimpleNeat => "Simple NEAT (Level 3)",
            BrainLevel::TopologyNeat => "Topology NEAT (Level 4)",
            BrainLevel::RecurrentNeat => "Recurrent NEAT (Level 5)",
        }
    }

    #[allow(dead_code)] // public API for future use
    pub const fn description(&self) -> &'static str {
        match self {
            BrainLevel::Microbe => "Single-celled organism with no neural network.",
            BrainLevel::SimpleFixed => "Fixed 10/8 feedforward MLP — the baseline creature brain.",
            BrainLevel::VariableFixed => {
                "Genome-chosen size class from a fixed menu — pre-evolvable topology."
            }
            BrainLevel::SimpleNeat => {
                "NEAT genome with structural mutation but no speciation or crossover."
            }
            BrainLevel::TopologyNeat => {
                "NEAT with speciation, historical markings, and crossover (Level 4)."
            }
            BrainLevel::RecurrentNeat => {
                "NEAT with recurrence, lifetime learning, and HyperNEAT (Level 5)."
            }
        }
    }

    #[allow(dead_code)] // public API for future use
    pub const fn from_usize(v: usize) -> Option<Self> {
        match v {
            0 => Some(BrainLevel::Microbe),
            1 => Some(BrainLevel::SimpleFixed),
            2 => Some(BrainLevel::VariableFixed),
            3 => Some(BrainLevel::SimpleNeat),
            4 => Some(BrainLevel::TopologyNeat),
            5 => Some(BrainLevel::RecurrentNeat),
            _ => None,
        }
    }
}

/// Fixed-brain size classes for Level 2. Level 1 creatures always use `Medium`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum BrainSize {
    /// Small: 7/5 — cheaper to run, less capacity.
    Small = 0,
    /// Medium: 10/8 — the Level 1 default, baseline capacity and cost.
    #[default]
    Medium = 1,
    /// Large: 15/12 — ~20% higher metabolic cost than Medium.
    Large = 2,
    /// ExtraLarge: 20/16 — ~50% higher metabolic cost than Medium.
    ExtraLarge = 3,
}

impl BrainSize {
    pub const fn h1_count(&self) -> usize {
        match self {
            BrainSize::Small => 7,
            BrainSize::Medium => 10,
            BrainSize::Large => 15,
            BrainSize::ExtraLarge => 20,
        }
    }

    pub const fn h2_count(&self) -> usize {
        match self {
            BrainSize::Small => 5,
            BrainSize::Medium => 8,
            BrainSize::Large => 12,
            BrainSize::ExtraLarge => 16,
        }
    }

    pub const fn name(&self) -> &'static str {
        match self {
            BrainSize::Small => "Small",
            BrainSize::Medium => "Medium",
            BrainSize::Large => "Large",
            BrainSize::ExtraLarge => "Extra Large",
        }
    }

    /// Metabolic cost multiplier relative to the Level 1 (`Medium`) baseline.
    /// Larger brains cost more to run; smaller brains cost less.
    pub const fn metabolic_multiplier(&self) -> f32 {
        match self {
            BrainSize::Small => 0.8,
            BrainSize::Medium => 1.0,
            BrainSize::Large => 1.2,
            BrainSize::ExtraLarge => 1.5,
        }
    }

    pub const fn all() -> &'static [BrainSize] {
        &[
            BrainSize::Small,
            BrainSize::Medium,
            BrainSize::Large,
            BrainSize::ExtraLarge,
        ]
    }

    /// Inherit a size class from one or two parents. With two parents, pick one
    /// uniformly. If Level 2 is unlocked, the size can mutate up or down.
    pub fn inherit(
        parent: BrainSize,
        mate: Option<BrainSize>,
        variable_unlocked: bool,
        rng: &mut impl RngExt,
    ) -> BrainSize {
        let mut size = if let Some(m) = mate {
            if rng.random_range(0.0..1.0_f32) < 0.5 {
                m
            } else {
                parent
            }
        } else {
            parent
        };

        if variable_unlocked {
            size = size.mutate(rng);
        }

        size
    }

    /// Small per-birth probability of changing size class up or down. Keeps size
    /// evolution gradual so creatures only pay for capacity they actually need.
    pub fn mutate(&self, rng: &mut impl RngExt) -> BrainSize {
        if rng.random_range(0.0..1.0_f32) < 0.04 {
            let all = Self::all();
            let idx = *self as usize;
            let dir = rng.random_range(0..2);
            if dir == 0 && idx > 0 {
                all[idx - 1]
            } else if dir == 1 && idx + 1 < all.len() {
                all[idx + 1]
            } else {
                *self
            }
        } else {
            *self
        }
    }
}

/// Per-neuron activation function. Hidden layers pick one of these per neuron
/// based on the genome's `neural_seed`; outputs always use Tanh for stability.
/// Inspired by The Bibites' 12-activation palette (Sigmoid/Linear/TanH/Sine/
/// ReLU/Gaussian/...). Every variant except `Latch` is stateless so the
/// forward pass stays pure and deterministic; `Latch` is a leaky integrator
/// that gives a neuron short-term memory (Level 1 of the neural complexity
/// roadmap — memory emerging from a dedicated recurrent primitive rather than
/// from network size alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    Differential = 9,
    Multiply = 10,
    Inhibitory = 11,
}

/// Retention factor for `Activation::Latch`'s leaky integration:
/// `new = RETENTION * old + (1 - RETENTION) * tanh(x)`. Higher = slower to
/// forget, closer to a true latch; lower = closer to a plain Tanh neuron.
const LATCH_RETENTION: f32 = 0.9;

impl Activation {
    pub const ALL: [Activation; 12] = [
        Activation::Tanh,
        Activation::Sigmoid,
        Activation::Linear,
        Activation::ReLU,
        Activation::Sine,
        Activation::Gaussian,
        Activation::Absolute,
        Activation::SoftSign,
        Activation::Latch,
        Activation::Differential,
        Activation::Multiply,
        Activation::Inhibitory,
    ];

    /// Apply the activation to a weighted input sum. `state` is this neuron's
    /// persisted value from the previous tick; `Latch` uses it as a leaky
    /// integrator and `Differential` uses it to store the previous raw input.
    /// Every other variant ignores it and stays a pure function of `x`.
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
            // First difference of the input signal — responds to change, not
            // level. `state` stores the previous raw input.
            Activation::Differential => {
                let out = (x - *state).clamp(-1.0, 1.0);
                *state = x;
                out
            }
            // Signed square: multiplicative nonlinearity that preserves the
            // sign of the weighted sum. Normalized so |x|<=3 maps to |out|<=3.
            Activation::Multiply => (x * x.abs() / 3.0).clamp(-3.0, 3.0),
            // Suppressor: flips the sign of the incoming signal so positive
            // excitation becomes inhibition (and vice versa).
            Activation::Inhibitory => -x.tanh(),
        }
    }

    #[allow(dead_code)]
    pub fn from_byte(b: u8) -> Self {
        Self::ALL[(b as usize) % Self::ALL.len()]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Brain {
    /// Selected Level 2 size class. Determines how many of the allocated
    /// max-size neurons are active in the forward pass.
    pub size: BrainSize,
    // Weights stored flat row-major with max-size dimensions so the struct size
    // is fixed and no per-creature heap allocation is needed for weights.
    // Logical shape is `active_h1 × N_INPUTS` for w1, `active_h2 × MAX_H1` for
    // w2, and `N_OUTPUTS × MAX_H2` for w3. Unused rows/columns are ignored.
    #[serde(with = "serde_arrays")]
    w1: [f32; MAX_H1 * N_INPUTS],
    b1: [f32; MAX_H1],
    #[serde(with = "serde_arrays")]
    w2: [f32; MAX_H2 * MAX_H1],
    b2: [f32; MAX_H2],
    #[serde(with = "serde_arrays")]
    w3: [f32; N_OUTPUTS * MAX_H2],
    b3: [f32; N_OUTPUTS],
    /// Per-neuron activation function for each hidden layer. Output layer is
    /// always Tanh so action logits stay bounded in [-1, 1].
    pub act_h1: [Activation; MAX_H1],
    pub act_h2: [Activation; MAX_H2],
    /// Persisted state for any neuron using `Activation::Latch`. Ignored (but
    /// still stored) for neurons using a stateless activation. Reset to zero
    /// at birth — this is transient runtime memory, not a heritable trait.
    latch_h1: [f32; MAX_H1],
    latch_h2: [f32; MAX_H2],
    /// The same memory in the other half of a paired nervous system. Empty in
    /// an animal without one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    other_half: Vec<f32>,
}

/// Snapshot of all layer activations for a single forward pass. Uses the
/// max-size arrays so the visualizer can display any size class.
#[derive(Clone, Debug)]
pub struct BrainActivations {
    pub inputs: [f32; N_INPUTS],
    pub hidden1: [f32; MAX_H1],
    pub hidden2: [f32; MAX_H2],
    pub outputs: [f32; N_OUTPUTS],
}

impl Default for BrainActivations {
    fn default() -> Self {
        Self {
            inputs: [0.0; N_INPUTS],
            hidden1: [0.0; MAX_H1],
            hidden2: [0.0; MAX_H2],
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
        let w1 = random_weights::<W1_LEN>(&mut rng);
        let b1 = random_weights::<MAX_H1>(&mut rng);
        let w2 = random_weights::<W2_LEN>(&mut rng);
        let b2 = random_weights::<MAX_H2>(&mut rng);
        let w3 = random_weights::<W3_LEN>(&mut rng);
        let b3 = random_weights::<N_OUTPUTS>(&mut rng);
        let act_h1 = random_activations::<MAX_H1>(&mut rng);
        let act_h2 = random_activations::<MAX_H2>(&mut rng);
        Brain {
            size: BrainSize::Medium,
            w1,
            b1,
            w2,
            b2,
            w3,
            b3,
            act_h1,
            act_h2,
            latch_h1: [0.0; MAX_H1],
            latch_h2: [0.0; MAX_H2],
            other_half: Vec::new(),
        }
    }

    /// Forward pass. Returns action logits (tanh-activated outputs).
    /// Takes `&mut self` because `Activation::Latch` neurons persist state
    /// across ticks — this is the simulation's authoritative forward pass.
    pub fn forward(&mut self, inputs: &[f32; N_INPUTS]) -> [f32; N_OUTPUTS] {
        let mut latches = [(self.latch_h1, self.latch_h2)];
        let (_, _, out) = self.lanes(&inputs.map(|v| [v]), &mut latches);
        [(self.latch_h1, self.latch_h2)] = latches;
        out.map(|[v]| v)
    }

    /// The network for `L` sets of inputs, each with its own memory.
    #[allow(clippy::type_complexity)]
    fn lanes<const L: usize>(
        &self,
        inputs: &[[f32; L]; N_INPUTS],
        latches: &mut [([f32; MAX_H1], [f32; MAX_H2]); L],
    ) -> (
        [[f32; L]; MAX_H1],
        [[f32; L]; MAX_H2],
        [[f32; L]; N_OUTPUTS],
    ) {
        let (n1, n2) = (self.size.h1_count(), self.size.h2_count());
        let h1 = layer::<L, MAX_H1>(&self.w1, &self.b1, inputs, N_INPUTS, n1, |i, lane, x| {
            self.act_h1[i].apply(x, &mut latches[lane].0[i])
        });
        let h2 = layer::<L, MAX_H2>(&self.w2, &self.b2, &h1[..n1], MAX_H1, n2, |i, lane, x| {
            self.act_h2[i].apply(x, &mut latches[lane].1[i])
        });
        let out = layer::<L, N_OUTPUTS>(
            &self.w3,
            &self.b3,
            &h2[..n2],
            MAX_H2,
            N_OUTPUTS,
            |_, _, x| tanh(x),
        );
        (h1, h2, out)
    }

    /// Forward pass of a nervous system with two mirrored halves, as in every
    /// animal with a left and a right side. Both halves grow from the same
    /// genes. Each sees the world from its own side and drives the muscles
    /// there, so a mirrored world gives exactly the mirrored movement and equal
    /// senses drive the body straight. The other outputs are shared.
    pub fn forward_paired(
        &mut self,
        left: &[f32; N_INPUTS],
        right: &[f32; N_INPUTS],
    ) -> [f32; N_OUTPUTS] {
        use crate::creature_ai::motor::{LEFT, RIGHT};
        self.other_half.resize(MAX_H1 + MAX_H2, 0.0);
        let mut other = ([0.0; MAX_H1], [0.0; MAX_H2]);
        other.0.copy_from_slice(&self.other_half[..MAX_H1]);
        other.1.copy_from_slice(&self.other_half[MAX_H1..]);
        let mut latches = [(self.latch_h1, self.latch_h2), other];
        let inputs = std::array::from_fn(|i| [left[i], right[i]]);
        let (_, _, out) = self.lanes(&inputs, &mut latches);
        let [here, other] = latches;
        (self.latch_h1, self.latch_h2) = here;
        self.other_half[..MAX_H1].copy_from_slice(&other.0);
        self.other_half[MAX_H1..].copy_from_slice(&other.1);
        std::array::from_fn(|i| match i {
            LEFT => out[LEFT][0],
            RIGHT => out[LEFT][1],
            _ => (out[i][0] + out[i][1]) * 0.5,
        })
    }

    /// Forward pass that also returns intermediate activations for
    /// visualization. Takes `&self` and previews `Latch` neurons against a
    /// scratch copy of their state so inspecting a creature never advances
    /// its real memory (observing it would otherwise change its behavior).
    pub fn forward_with_activations(&self, inputs: &[f32; N_INPUTS]) -> BrainActivations {
        let mut scratch = [(self.latch_h1, self.latch_h2)];
        let (h1, h2, out) = self.lanes(&inputs.map(|v| [v]), &mut scratch);
        BrainActivations {
            inputs: *inputs,
            hidden1: h1.map(|[v]| v),
            hidden2: h2.map(|[v]| v),
            outputs: out.map(|[v]| v),
        }
    }

    /// Clear all `Latch` neuron memory. Called at birth so a child starts
    /// with a blank slate rather than inheriting a parent's transient state.
    pub fn reset_latch_state(&mut self) {
        self.latch_h1 = [0.0; MAX_H1];
        self.latch_h2 = [0.0; MAX_H2];
        self.other_half.clear();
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

    /// Number of active hidden neurons using `Activation::Latch`. Used as the
    /// complexity signal that unlocks graduating a child to a full NEAT
    /// genome (Level 3).
    pub fn latch_neuron_count(&self) -> usize {
        let h1 = self.size.h1_count();
        let h2 = self.size.h2_count();
        self.act_h1[..h1]
            .iter()
            .filter(|a| **a == Activation::Latch)
            .count()
            + self.act_h2[..h2]
                .iter()
                .filter(|a| **a == Activation::Latch)
                .count()
    }

    /// Level of this fixed brain: Level 1 for `Medium`, Level 2 for any other
    /// size class (since Level 2 is the "variable fixed" stage).
    pub fn level(&self) -> BrainLevel {
        if self.size == BrainSize::Medium {
            BrainLevel::SimpleFixed
        } else {
            BrainLevel::VariableFixed
        }
    }

    /// Build a baseline Level 1 brain with random weights. No hand-tuned
    /// survival wiring: every behavior must evolve from this random starting
    /// policy, matching the new organ-driven sensorimotor design.
    #[cfg(test)]
    pub fn seed_survival() -> Self {
        Self::from_seed(0)
    }

    /// Perturb weights with Gaussian noise. `rate` is the probability each weight
    /// is mutated; `sigma` is the standard deviation of the perturbation. Only
    /// active weights (for the current `size`) are mutated so unused capacity
    /// stays at its baseline value.
    pub fn mutate(&mut self, rng: &mut impl RngExt, rate: f32, sigma: f32) {
        let h1 = self.size.h1_count();
        let h2 = self.size.h2_count();

        for w in self.w1[..h1 * N_INPUTS].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.b1[..h1].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.w2[..h2 * MAX_H1].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        for w in self.b2[..h2].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < rate {
                *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
            }
        }
        // Output weights: every row is active, but only the first `h2` columns
        // feed into an active hidden neuron.
        for i in 0..N_OUTPUTS {
            for w in self.w3[i * MAX_H2..i * MAX_H2 + h2].iter_mut() {
                if rng.random_range(0.0..1.0_f32) < rate {
                    *w = (*w + gaussian_f32(rng, sigma)).clamp(-3.0, 3.0);
                }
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
        for a in self.act_h1[..h1].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < act_rate {
                *a = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
            }
        }
        for a in self.act_h2[..h2].iter_mut() {
            if rng.random_range(0.0..1.0_f32) < act_rate {
                *a = Activation::ALL[rng.random_range(0..Activation::ALL.len())];
            }
        }
    }

    /// Create a child brain by randomly inheriting each active weight from one of
    /// two parents, choosing the child's size class, then mutating the result.
    /// If Level 2 is unlocked, the child can change size class; otherwise it
    /// stays at the inherited `Medium` size.
    pub fn crossover_and_mutate(
        a: &Brain,
        b: &Brain,
        variable_unlocked: bool,
        rng: &mut impl RngExt,
        rate: f32,
        sigma: f32,
    ) -> Brain {
        let size = BrainSize::inherit(a.size, Some(b.size), variable_unlocked, rng);
        let (primary, secondary) = if size == a.size { (a, b) } else { (b, a) };
        let mut child = primary.clone();
        child.size = size;

        let h1 = size.h1_count();
        let h2 = size.h2_count();
        let sec_h1 = secondary.size.h1_count().min(h1);
        let sec_h2 = secondary.size.h2_count().min(h2);

        // Crossover only within the active region (or the overlap with the mate
        // if the mate is smaller). Regions unique to the primary parent are kept.
        crossover_slice(
            &mut child.w1[..h1 * N_INPUTS],
            &secondary.w1[..sec_h1 * N_INPUTS],
            rng,
        );
        crossover_slice(&mut child.b1[..h1], &secondary.b1[..sec_h1], rng);
        crossover_slice(
            &mut child.w2[..h2 * MAX_H1],
            &secondary.w2[..sec_h2 * MAX_H1],
            rng,
        );
        crossover_slice(&mut child.b2[..h2], &secondary.b2[..sec_h2], rng);
        for i in 0..N_OUTPUTS {
            let start = i * MAX_H2;
            crossover_slice(
                &mut child.w3[start..start + h2],
                &secondary.w3[start..start + sec_h2],
                rng,
            );
        }
        crossover_slice(&mut child.b3, &secondary.b3, rng);
        crossover_slice(&mut child.act_h1[..h1], &secondary.act_h1[..sec_h1], rng);
        crossover_slice(&mut child.act_h2[..h2], &secondary.act_h2[..sec_h2], rng);

        child.mutate(rng, rate, sigma);
        child.reset_latch_state();
        child
    }
}

/// Randomly replace elements of `child` with the corresponding elements of
/// `secondary` (50% chance each). Used for brain crossover; `child` is already
/// a clone of the primary parent so un-replaced elements stay primary.
fn crossover_slice<T: Copy>(child: &mut [T], secondary: &[T], rng: &mut impl RngExt) {
    let len = child.len().min(secondary.len());
    for i in 0..len {
        if rng.random_range(0.0..1.0_f32) < 0.5 {
            child[i] = secondary[i];
        }
    }
}

/// One layer for `L` independent sets of inputs that share the weights. Each
/// lane adds in the same order, so it gets the same bits as it would alone.
/// `x` holds active neurons only, out of `stride` in the stored matrix.
fn layer<const L: usize, const MAX_OUT: usize>(
    w: &[f32],
    b: &[f32],
    x: &[[f32; L]],
    stride: usize,
    active_out: usize,
    mut fire: impl FnMut(usize, usize, f32) -> f32,
) -> [[f32; L]; MAX_OUT] {
    let mut out = [[0.0f32; L]; MAX_OUT];
    for (i, out) in out[..active_out].iter_mut().enumerate() {
        let mut sum = [b[i]; L];
        for (weight, x) in w[i * stride..][..x.len()].iter().zip(x) {
            for (sum, x) in sum.iter_mut().zip(x) {
                *sum += weight * x;
            }
        }
        for (lane, (out, sum)) in out.iter_mut().zip(sum).enumerate() {
            *out = fire(i, lane, sum);
        }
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
    fn differential_activation_responds_to_change_not_level() {
        // Constant input should decay toward zero output after the first step;
        // a jump should produce a spike proportional to the jump size.
        let mut state = 0.0_f32;
        let first = Activation::Differential.apply(1.0, &mut state);
        assert!((first - 1.0).abs() < 1e-6, "first call sees the full step");
        let settled = Activation::Differential.apply(1.0, &mut state);
        assert!(
            settled.abs() < 1e-6,
            "constant input differentiates to zero"
        );
        let drop = Activation::Differential.apply(0.5, &mut state);
        assert!(
            (drop - (-0.5)).abs() < 1e-6,
            "a 0.5 drop should produce -0.5, got {drop}"
        );
    }

    #[test]
    fn multiply_activation_preserves_sign_and_bounds() {
        let mut state = 0.0_f32;
        // x*|x|/3 keeps sign and bounds |out| <= |x| for |x| <= 3.
        assert!(Activation::Multiply.apply(2.0, &mut state) > 0.0);
        assert!(Activation::Multiply.apply(-2.0, &mut state) < 0.0);
        assert!(Activation::Multiply.apply(3.0, &mut state).abs() <= 3.0);
        assert!(Activation::Multiply.apply(100.0, &mut state).abs() <= 3.0);
    }

    #[test]
    fn inhibitory_activation_inverts_signal() {
        let mut state = 0.0_f32;
        assert!(Activation::Inhibitory.apply(2.0, &mut state) < 0.0);
        assert!(Activation::Inhibitory.apply(-2.0, &mut state) > 0.0);
        assert!(Activation::Inhibitory.apply(0.0, &mut state).abs() < 1e-6);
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

    /// Two halves together must equal two whole brains run apart, bit for bit,
    /// including after a save in the middle.
    #[test]
    fn paired_halves_match_two_separate_brains() {
        for seed in 0..60 {
            let mut both = Brain::from_seed(seed);
            both.size = BrainSize::all()[seed as usize % 4];
            let mut apart = [both.clone(), both.clone()];
            for tick in 0..30 {
                let seen = [0.0, 5.0].map(|shift: f32| {
                    std::array::from_fn(|i| ((i * 7 + tick * 3) as f32 * 0.37 + shift).sin())
                });
                let out = both.forward_paired(&seen[0], &seen[1]);
                let [a, b] = [0, 1].map(|side| apart[side].forward(&seen[side]));
                assert_eq!([out[0], out[1]], [a[0], b[0]]);
                assert_eq!(out[2], (a[2] + b[2]) * 0.5);
                if tick == 15 {
                    both = ron::from_str(&ron::to_string(&both).unwrap()).unwrap();
                }
            }
            both.reset_latch_state();
            assert!(both.other_half.is_empty());
        }
    }

    #[test]
    fn reset_latch_state_clears_memory() {
        let mut brain = Brain::from_seed(7);
        for a in brain.act_h1[..brain.size.h1_count()].iter_mut() {
            *a = Activation::Latch;
        }
        let inputs = [0.7_f32; N_INPUTS];
        let _ = brain.forward(&inputs);
        assert_ne!(brain.latch_h1, [0.0; MAX_H1]);
        brain.reset_latch_state();
        assert_eq!(brain.latch_h1, [0.0; MAX_H1]);
        assert_eq!(brain.latch_h2, [0.0; MAX_H2]);
    }

    #[test]
    fn from_seed_assigns_diverse_activations() {
        // A reasonably random neural seed should pick more than one activation
        // type across the max-size hidden layers.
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
    fn brain_size_class_counts_match() {
        assert_eq!(BrainSize::Small.h1_count(), 7);
        assert_eq!(BrainSize::Small.h2_count(), 5);
        assert_eq!(BrainSize::Medium.h1_count(), DEFAULT_H1);
        assert_eq!(BrainSize::Medium.h2_count(), DEFAULT_H2);
        assert_eq!(BrainSize::Large.h1_count(), 15);
        assert_eq!(BrainSize::Large.h2_count(), 12);
        assert_eq!(BrainSize::ExtraLarge.h1_count(), MAX_H1);
        assert_eq!(BrainSize::ExtraLarge.h2_count(), MAX_H2);
    }

    #[test]
    fn small_brain_has_fewer_active_neurons() {
        let mut small = Brain::seed_survival();
        small.size = BrainSize::Small;
        let mut large = Brain::seed_survival();
        large.size = BrainSize::Large;
        // Hidden activation counts are random, but latch neurons may never exceed
        // the active hidden-neuron count for each size class.
        assert!(small.latch_neuron_count() <= small.size.h1_count() + small.size.h2_count());
        assert!(large.latch_neuron_count() <= large.size.h1_count() + large.size.h2_count());
        // The same input should still produce bounded outputs for any size.
        let inputs = [0.2_f32; N_INPUTS];
        let out_small = small.forward(&inputs);
        let out_large = large.forward(&inputs);
        for v in out_small.iter().chain(out_large.iter()) {
            assert!(v.is_finite() && (-1.0..=1.0).contains(v));
        }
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
    fn seed_survival_is_random_bounded_brain() {
        // The new seed_survival returns a random brain with mixed hidden
        // activations; it still produces bounded, finite outputs.
        let mut brain = Brain::seed_survival();
        let inputs = [0.5_f32; N_INPUTS];
        let out = brain.forward(&inputs);
        for &v in out.iter() {
            assert!(v.is_finite() && (-1.0..=1.0).contains(&v));
        }
    }
}

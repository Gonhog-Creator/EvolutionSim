use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Feedforward MLP: inputs → hidden1 (tanh) → hidden2 (tanh) → outputs (tanh)
/// 39 sensor inputs → 40 hidden → 24 hidden → 10 behavior outputs.
pub const N_INPUTS: usize = 39;
pub const N_H1: usize = 40;
pub const N_H2: usize = 24;
pub const N_OUTPUTS: usize = 10;

#[derive(Clone, Debug)]
pub struct Brain {
    // Weights stored flat row-major: w[out * N_IN + in]
    w1: [f32; N_H1 * N_INPUTS],
    b1: [f32; N_H1],
    w2: [f32; N_H2 * N_H1],
    b2: [f32; N_H2],
    w3: [f32; N_OUTPUTS * N_H2],
    b3: [f32; N_OUTPUTS],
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
    /// Build weights from a genome neural_seed (deterministic).
    #[allow(dead_code)]
    pub fn from_seed(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(seed as u64);
        Brain {
            w1: random_weights(&mut rng),
            b1: random_weights(&mut rng),
            w2: random_weights(&mut rng),
            b2: random_weights(&mut rng),
            w3: random_weights(&mut rng),
            b3: random_weights(&mut rng),
        }
    }

    /// Forward pass. Returns action logits (tanh-activated).
    pub fn forward(&self, inputs: &[f32; N_INPUTS]) -> [f32; N_OUTPUTS] {
        let h1 = layer_forward::<N_INPUTS, N_H1>(&self.w1, &self.b1, inputs, tanh);
        let h2 = layer_forward::<N_H1, N_H2>(&self.w2, &self.b2, &h1, tanh);
        layer_forward::<N_H2, N_OUTPUTS>(&self.w3, &self.b3, &h2, tanh)
    }

    /// Forward pass that also returns intermediate activations for visualization.
    pub fn forward_with_activations(&self, inputs: &[f32; N_INPUTS]) -> BrainActivations {
        let h1 = layer_forward::<N_INPUTS, N_H1>(&self.w1, &self.b1, inputs, tanh);
        let h2 = layer_forward::<N_H1, N_H2>(&self.w2, &self.b2, &h1, tanh);
        let out = layer_forward::<N_H2, N_OUTPUTS>(&self.w3, &self.b3, &h2, tanh);
        BrainActivations {
            inputs: *inputs,
            hidden1: h1,
            hidden2: h2,
            outputs: out,
        }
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
        };

        // H1[0] = food_dir_x, H1[1] = food_dir_y
        brain.w1[0 * N_INPUTS + 4] = 2.5;
        brain.w1[1 * N_INPUTS + 5] = 2.5;
        // H1[2] = nutrient_grad_x, H1[3] = nutrient_grad_y
        brain.w1[2 * N_INPUTS + 19] = 3.0;
        brain.w1[3 * N_INPUTS + 20] = 3.0;
        // H1[4] = wall proximity (inputs 0-3)
        brain.w1[4 * N_INPUTS + 0] = 2.0;
        brain.w1[4 * N_INPUTS + 1] = 2.0;
        brain.w1[4 * N_INPUTS + 2] = 2.0;
        brain.w1[4 * N_INPUTS + 3] = 2.0;
        // H1[5] = noise (input 24)
        brain.w1[5 * N_INPUTS + 24] = 5.0;

        // H2[0] = food direction relay, H2[1] = nutrient relay,
        // H2[2] = wall relay, H2[3] = noise relay
        brain.w2[0 * N_H1 + 0] = 2.5;
        brain.w2[0 * N_H1 + 1] = 2.5;
        brain.w2[1 * N_H1 + 2] = 2.5;
        brain.w2[1 * N_H1 + 3] = 2.5;
        brain.w2[2 * N_H1 + 4] = 2.5;
        brain.w2[3 * N_H1 + 5] = 2.5;

        // OUT[0] SEEK_FOOD: from H2[0], baseline bias so creatures always seek food
        brain.w3[0 * N_H2 + 0] = 2.5;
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
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        for (cw, bw) in child.b1.iter_mut().zip(b.b1.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        for (cw, bw) in child.w2.iter_mut().zip(b.w2.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        for (cw, bw) in child.b2.iter_mut().zip(b.b2.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        for (cw, bw) in child.w3.iter_mut().zip(b.w3.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        for (cw, bw) in child.b3.iter_mut().zip(b.b3.iter()) {
            if rng.random_range(0.0..1.0_f32) < 0.5 { *cw = *bw; }
        }
        child.mutate(rng, rate, sigma);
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

fn gaussian_f32(rng: &mut impl RngExt, sigma: f32) -> f32 {
    let u1 = rng.random_range(0.0001..1.0_f32);
    let u2 = rng.random_range(0.0001..1.0_f32);
    let z = (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos();
    z * sigma
}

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

fn random_weights<const N: usize>(rng: &mut StdRng) -> [f32; N] {
    let mut arr = [0.0f32; N];
    for v in arr.iter_mut() {
        *v = rng.random_range(-1.0..1.0_f32);
    }
    arr
}

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

/// Feedforward MLP: inputs → hidden1 (tanh) → hidden2 (tanh) → outputs (tanh)
/// Default sizes: 8 inputs, 16 hidden, 8 hidden, 4 outputs.
pub const N_INPUTS: usize = 8;
pub const N_H1: usize = 16;
pub const N_H2: usize = 8;
pub const N_OUTPUTS: usize = 4;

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

    /// Perturb weights by Gaussian noise (neuro mutation).
    pub fn mutate(&mut self, rng: &mut StdRng, sigma: f32) {
        for w in self.w1.iter_mut().chain(self.b1.iter_mut())
            .chain(self.w2.iter_mut()).chain(self.b2.iter_mut())
            .chain(self.w3.iter_mut()).chain(self.b3.iter_mut())
        {
            if rng.random_range(0.0..1.0_f32) < 0.1 {
                *w += gaussian(rng, sigma);
            }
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

fn gaussian(rng: &mut StdRng, sigma: f32) -> f32 {
    let u1 = rng.random_range(0.0001..1.0_f32);
    let u2 = rng.random_range(0.0001..1.0_f32);
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos() * sigma
}

/// Neural network inputs built from creature state + local tile.
pub struct NeuralInputs {
    pub temperature_norm: f32,  // [0,1]
    pub oxygen_norm: f32,       // [0,1]
    pub pressure_norm: f32,     // [0,1]
    pub food_density: f32,      // [0,1]
    pub energy_norm: f32,       // [0,1]
    pub thermal_pref_delta: f32,// (T_local - T_pref) normalized
    pub noise: f32,             // small random noise
    pub age_norm: f32,          // [0,1]
}

impl NeuralInputs {
    pub fn to_array(&self) -> [f32; N_INPUTS] {
        [
            self.temperature_norm,
            self.oxygen_norm,
            self.pressure_norm,
            self.food_density,
            self.energy_norm,
            self.thermal_pref_delta,
            self.noise,
            self.age_norm,
        ]
    }
}

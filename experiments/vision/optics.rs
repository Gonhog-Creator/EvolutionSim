//! Relative radiance model for testing countershading. All quantities are
//! dimensionless game parameters. No surface receives a preset survival bonus.
pub const N: usize = 512;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub back: f32,
    pub belly: f32,
}
#[derive(Clone, Copy)]
pub struct Scene {
    pub sky: f32,
    pub bed: f32,
    pub haze: f32,
    pub pressure: f32,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            sky: 0.9,
            bed: 0.12,
            haze: 0.24,
            pressure: 1.0,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Sight {
    pub body: f32,
    pub background: f32,
    pub detection: f32,
}
impl Scene {
    /// elevation is the sine of the angle to the viewer, positive above.
    pub fn observe(&self, skin: Skin, elevation: f32, range: f32) -> Sight {
        let above = 0.5 + 0.5 * elevation.clamp(-1., 1.);
        let mix = |up: f32, down: f32| down + (up - down) * above;
        // Diffuse surrounding light reaches both surfaces. The background is
        // on the opposite side of the target from the viewer.
        let ambient = 0.18 * (self.sky + self.bed);
        let reflected = mix(
            skin.back * (ambient + 0.82 * self.sky),
            skin.belly * (ambient + 0.82 * self.bed),
        );
        let background = mix(self.bed, self.sky);
        let transmission = (-self.haze * range).exp();
        let body = background + (reflected - background) * transmission;
        let contrast = (body - background).abs() / (body + background + 0.05);
        let visibility = contrast * 6. / (1. + range * range * 0.10);
        let detection = visibility / (1. + visibility);
        Sight {
            body,
            background,
            detection,
        }
    }
}
pub struct Study {
    pub population: [Skin; N],
    pub generation: u32,
    state: u64,
}
impl Study {
    pub fn new(seed: u32) -> Self {
        let mut s = Self {
            population: [Skin {
                back: 0.5,
                belly: 0.5,
            }; N],
            generation: 0,
            state: seed as u64,
        };
        for i in 0..N {
            // Begin without a gradient. Mutation at either surface is equally likely.
            let grey = s.random();
            s.population[i] = Skin {
                back: grey,
                belly: grey,
            };
        }
        s
    }
    fn random(&mut self) -> f32 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 40) as f32 / 16777216.
    }
    pub fn mean(&self) -> Skin {
        let mut a = Skin {
            back: 0.,
            belly: 0.,
        };
        for f in &self.population {
            a.back += f.back / N as f32;
            a.belly += f.belly / N as f32;
        }
        a
    }
    pub fn step(&mut self, scene: Scene) {
        let old = self.population;
        for i in 0..N {
            // Rejection sampling. Visible candidates sometimes fail to breed.
            // Only the observed radiance, viewing angle and range matter.
            let parent = loop {
                let f = old[(self.random() * N as f32) as usize];
                let side = if self.random() < 0.5 { 1. } else { -1. };
                let eye = side * (0.65 + 0.35 * self.random());
                let distance = 0.6 + 2.4 * self.random();
                if self.random()
                    >= scene.pressure.clamp(0., 1.) * scene.observe(f, eye, distance).detection
                {
                    break f;
                }
            };
            let mut mutate = |x: f32| (x + 0.085 * (self.random() - self.random())).clamp(0., 1.);
            self.population[i] = Skin {
                back: mutate(parent.back),
                belly: mutate(parent.belly),
            };
        }
        self.generation += 1;
    }
}

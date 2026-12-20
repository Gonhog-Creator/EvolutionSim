//! Planar, three-link swimmer in stationary water. Unit mass per
//! link. We evolve the center of mass and three absolute angles, so hinges
//! cannot separate. Directional linear resistance is a toy fluid model.
//! No contact, buoyancy, wake coupling or controller is implicit here.

pub const DT: f64 = 1.0 / 120.0;
const NORMAL_DRAG: f64 = 6.0;
const INERTIA: f64 = 1.0 / 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swimmer {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// Absolute, unwrapped radians from tail link to head link.
    pub angles: [f64; 3],
    pub omega: [f64; 3],
    /// Tail to head, in reference rod lengths (0.72 to 1.35).
    pub lengths: [f64; 3],
    /// Relative drag per unit length (0.65 to 1.45).
    pub widths: [f64; 3],
    /// Passive hinge spring multipliers (0.75 to 1.30).
    pub stiffness: [f64; 2],
    /// Integrated absolute motor work, in model units.
    pub work: f64,
}

impl Default for Swimmer {
    fn default() -> Self {
        Self {
            x: 0.,
            y: 0.,
            vx: 0.,
            vy: 0.,
            angles: [0.; 3],
            omega: [0.; 3],
            lengths: [1.; 3],
            widths: [1.; 3],
            stiffness: [1.; 2],
            work: 0.,
        }
    }
}

// Map the three rod vectors to their midpoint offsets about the center
// of mass. This same map applies to velocities by differentiation.
fn offsets([a, b, c]: [f64; 3]) -> [f64; 3] {
    let mid = (a - c) / 6.0;
    [mid - (a + b) / 2.0, mid, mid + (b + c) / 2.0]
}

// Transpose of offsets, used to project midpoint forces onto each angle.
fn project([a, b, c]: [f64; 3]) -> [f64; 3] {
    let third = (a + b + c) / 6.0;
    [third - a / 2.0, (c - a) / 2.0, c / 2.0 - third]
}

// Solve the symmetric angular mass matrix by LDLᵀ. Positive rod inertia
// guarantees positive pivots even with three parallel rods. Its diagonal
// is constant for equal unit rods. Only three off-diagonal terms vary.
fn solve([m01, m02, m12]: [f64; 3], [b0, b1, b2]: [f64; 3]) -> [f64; 3] {
    let l10 = m01 * 4.0;
    let l20 = m02 * 4.0;
    let d1 = 7.0 / 12.0 - l10 * m01;
    let residual = m12 - l20 * m01;
    let l21 = residual / d1;
    let d2 = 0.25 - l20 * m02 - l21 * residual;
    let y1 = b1 - l10 * b0;
    let a2 = (b2 - l20 * b0 - l21 * y1) / d2;
    let a1 = y1 / d1 - l21 * a2;
    [4.0 * b0 - l10 * a1 - l20 * a2, a1, a2]
}

impl Swimmer {
    /// Endpoint, two hinges and endpoint in world coordinates, tail first.
    pub fn joints(&self) -> [[f64; 2]; 4] {
        let sc = self.angles.map(f64::sin_cos);
        let c = std::array::from_fn(|i| sc[i].1 * self.lengths[i]);
        let s = std::array::from_fn(|i| sc[i].0 * self.lengths[i]);
        let mut points = [[0.0; 2]; 4];
        points[0] = [
            self.x + offsets(c)[0] - c[0] / 2.0,
            self.y + offsets(s)[0] - s[0] / 2.0,
        ];
        for i in 0..3 {
            points[i + 1] = [points[i][0] + c[i], points[i][1] + s[i]];
        }
        points
    }

    /// Apply two signed torques (model range −8 to 8) for one fixed substep.
    /// Returns this substep's absolute work. Add any basal or isometric costs
    /// in the caller's metabolism. Two substeps make one 60 Hz simulation tick.
    pub fn step(&mut self, torque: [f64; 2]) -> f64 {
        self.integrate(torque, DT, NORMAL_DRAG)
    }

    fn integrate(&mut self, torque: [f64; 2], dt: f64, drag: f64) -> f64 {
        let sc = self.angles.map(f64::sin_cos);
        let s = sc.map(|(sin, _)| sin);
        let c = sc.map(|(_, cos)| cos);
        let w = self.omega;
        let len = self.lengths;
        let inv = len.map(f64::recip);
        let area: [f64; 3] = std::array::from_fn(|i| len[i] * self.widths[i]);
        let dx = offsets(std::array::from_fn(|i| -s[i] * len[i] * w[i]));
        let dy = offsets(std::array::from_fn(|i| c[i] * len[i] * w[i]));
        let mut fx = [0.0; 3];
        let mut fy = [0.0; 3];
        for i in 0..3 {
            let vx = self.vx + dx[i];
            let vy = self.vy + dy[i];
            let normal = -vx * s[i] + vy * c[i];
            fx[i] = area[i] * (-vx + (drag - 1.0) * s[i] * normal);
            fy[i] = area[i] * (-vy - (drag - 1.0) * c[i] * normal);
        }

        let bx = project(fx);
        let by = project(fy);
        // M = D M_unit D, where D = diag(lengths). Divide each torque
        // equation by its own length, solve for D * angular acceleration,
        // then undo D. This keeps the small fixed-diagonal solve intact.
        // Rotational drag on a uniform rod scales with area * length².
        let mut rhs: [f64; 3] = std::array::from_fn(|i| {
            by[i] * c[i] - bx[i] * s[i] - drag * INERTIA * w[i] * area[i] * len[i]
        });
        // G = transpose(offsets) * offsets. Each pair contributes one
        // mass coefficient and two velocity-dependent inertial terms.
        let mut mass = [0.0; 3];
        for (k, i, j, g) in [(0, 0, 1, 0.25), (1, 0, 2, INERTIA), (2, 1, 2, 0.25)] {
            mass[k] = g * (c[i] * c[j] + s[i] * s[j]);
            let coupling = g * (c[i] * s[j] - s[i] * c[j]);
            rhs[i] += coupling * w[j] * w[j] * len[j];
            rhs[j] -= coupling * w[i] * w[i] * len[i];
        }

        let mut work = 0.0;
        for (i, command) in torque.into_iter().enumerate() {
            let bend = self.angles[i + 1] - self.angles[i];
            let rate = w[i + 1] - w[i];
            let motor = command.clamp(-8.0, 8.0);
            let stop = 35.0 * (bend - bend.clamp(-1.0, 1.0));
            let moment = motor - 5.0 * self.stiffness[i] * bend - 0.45 * rate - stop;
            rhs[i] -= moment * inv[i];
            rhs[i + 1] += moment * inv[i + 1];
            work += (motor * rate).abs() * dt;
        }

        for (i, acc) in solve(mass, rhs).into_iter().enumerate() {
            self.omega[i] += acc * inv[i] * dt;
            self.angles[i] += self.omega[i] * dt;
        }
        self.vx += dt * fx.iter().sum::<f64>() / 3.0;
        self.vy += dt * fy.iter().sum::<f64>() / 3.0;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.work += work;
        work
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, TAU};

    fn swim(phase: f64, hz: u32, drag: f64) -> Swimmer {
        let mut body = Swimmer::default();
        let dt = 1.0 / f64::from(hz);
        let mut bill = 0.0;
        for k in 0..8 * hz {
            let t = TAU * f64::from(k) * dt;
            let torque = [7.0 * t.sin(), 7.0 * (t + phase).sin()];
            let cost = body.integrate(torque, dt, drag);
            assert!(cost.is_finite() && cost >= 0.0);
            bill += cost;
            for pair in body.joints().windows(2) {
                let dx = pair[0][0] - pair[1][0];
                let dy = pair[0][1] - pair[1][1];
                assert!((dx * dx + dy * dy - 1.0).abs() < 1e-10);
            }
        }
        assert_eq!(bill, body.work);
        body
    }

    #[test]
    fn unequal_rods_keep_their_lengths_and_center_of_mass() {
        for lengths in [[0.72, 1.35, 0.89], [0.72; 3], [1.35; 3]] {
            let mut body = Swimmer {
                lengths,
                widths: [0.65, 1.45, 0.65],
                stiffness: [1.30, 0.75],
                angles: [0., TAU, 0.],
                ..Swimmer::default()
            };
            for i in 0..3600 {
                let phase = i as f64 * DT * TAU * 1.5;
                body.step([8. * phase.sin(), 8. * phase.cos()]);
                let mut center = [0.; 2];
                for (pair, len) in body.joints().windows(2).zip(lengths) {
                    let dx = pair[1][0] - pair[0][0];
                    let dy = pair[1][1] - pair[0][1];
                    assert!((dx.hypot(dy) - len).abs() < 1e-10);
                    for (axis, value) in center.iter_mut().enumerate() {
                        *value += (pair[0][axis] + pair[1][axis]) / 6.;
                    }
                }
                assert!((center[0] - body.x).hypot(center[1] - body.y) < 1e-10);
            }
            assert!(body.work.is_finite());
        }
    }

    #[test]
    fn matches_eight_second_reference_trials() {
        // Independent JavaScript model with dense matrix elimination.
        for (phase, lengths, work) in [
            (0.0, 0.0, 233.696852),
            (FRAC_PI_2, 0.740681, 273.795362),
            (-FRAC_PI_2, -0.746620, 277.817073),
        ] {
            let body = swim(phase, 120, NORMAL_DRAG);
            assert!((body.x / 3.0 - lengths).abs() < 1e-5);
            assert!((body.work - work).abs() < 1e-4);
            let fine = swim(phase, 240, NORMAL_DRAG);
            assert!((body.x - fine.x).abs() / 3.0 < 0.015);
            let isotropic = swim(phase, 120, 1.0);
            assert!(isotropic.x.hypot(isotropic.y) < 1e-9);
        }
    }

    #[test]
    fn passive_body_stays_still_and_motor_effort_is_bounded() {
        let mut body = Swimmer::default();
        for _ in 0..960 {
            assert_eq!(body.step([0.0; 2]), 0.0);
        }
        assert_eq!(body, Swimmer::default());
        let mut capped = body;
        for _ in 0..1200 {
            body.step([80.0, -80.0]);
            capped.step([8.0, -8.0]);
            assert_eq!(body, capped);
        }
        assert!(body.work > 0.0 && body.work.is_finite());
        let spent = body.work;
        for _ in 0..1200 {
            body.step([0.0; 2]);
        }
        assert_eq!(spent, body.work);
        assert!(body.vx.hypot(body.vy) < 1e-4);
        assert!(body.omega.iter().all(|w| w.abs() < 1e-4));
    }
}

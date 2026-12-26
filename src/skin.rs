//! A continuous ribbon follows the three articulated links. Both flanks share
//! vertices at every cross-section, including the two moving joints.
use bevy_egui::egui::{Color32 as C, Mesh, Painter, Pos2, Shape, Stroke, Vec2};

const INK: C = C::from_rgb(5, 27, 43);
const PEARL: C = C::from_rgb(244, 255, 251);

pub(crate) struct Spine {
    joints: [Pos2; 4],
    tangent: [Vec2; 4],
    radii: [f32; 4],
}

impl Spine {
    pub(crate) fn new(points: [Pos2; 4], scale: f32, widths: [f64; 3], fins: [f64; 3]) -> Self {
        let [tail, hip, neck, mouth] = points;
        let [a, b, c] = widths.map(|v| v as f32 * scale);
        let fins = fins.map(|x| x as f32);
        Self {
            joints: points,
            tangent: [
                hip - tail,
                (neck - tail) * 0.5,
                (mouth - hip) * 0.5,
                mouth - neck,
            ],
            radii: [
                a * 0.066,
                a * 0.125 + b * (0.02 + 0.11 * fins[1]),
                b * (0.20 + 0.105 * fins[2]) + c * 0.06,
                c * 0.284,
            ],
        }
    }

    /// Root, sweep towards the tail and outward reach of one paired membrane.
    pub(crate) fn fin(
        &self,
        i: usize,
        sign: f32,
        size: f32,
        scale: f32,
        pattern: f32,
    ) -> (Pos2, Vec2, Vec2) {
        let t = [0.12, 1.53, 2.28][i];
        let (_, normal) = self.section(t);
        let outward = normal.normalized() * scale;
        let (sweep, spread) = match i {
            0 => (0.24 + 0.65 * size, 0.12 + 0.38 * size),
            1 => (0.30 + 0.48 * size, 0.20 + 0.67 * size),
            _ => (0.18 + 0.43 * size, 0.22 + 0.60 * size),
        };
        (
            self.at(t, sign * 0.48),
            outward.rot90() * (sweep * (0.68 + 0.54 * pattern)),
            outward * (sign * spread * (1.17 - 0.34 * pattern)),
        )
    }

    // Cubic Hermite interpolation in link coordinates. All markings sample
    // the same curve, so they remain attached as a joint bends.
    pub(crate) fn section(&self, t: f32) -> (Pos2, Vec2) {
        let i = (t as usize).min(2);
        let u = t - i as f32;
        let v = 1. - u;
        let h = u * u * (3. - 2. * u);
        let link = self.joints[i + 1] - self.joints[i];
        let a = self.tangent[i];
        let b = self.tangent[i + 1];
        let center = self.joints[i] + link * h + (a * v - b * u) * (u * v);
        let tangent = link * (6. * u * v) + a * (v * (1. - 3. * u)) + b * (u * (3. * u - 2.));
        let radius = self.radii[i] * (1. - h) + self.radii[i + 1] * h;
        // Round the snout into the exact feeding point.
        let x = ((t - 2.46) / 0.54).max(0.);
        let taper = (1. - x * x).max(0.).sqrt();
        (center, tangent.normalized().rot90() * (radius * taper))
    }

    pub(crate) fn at(&self, t: f32, side: f32) -> Pos2 {
        let (center, normal) = self.section(t);
        center + normal * side
    }
}

fn join_rows(mesh: &mut Mesh, columns: u32) {
    let first = mesh.vertices.len() as u32 - 2 * columns;
    for a in first..first + columns - 1 {
        let b = a + columns;
        mesh.indices
            .extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
    }
}

// A swept membrane with a bright leading ray, soft trailing edge and
// pearlescent tip. The root extends beneath the skin.
fn fin(mesh: &mut Mesh, root: Pos2, back: Vec2, out: Vec2, color: C, steps: usize) {
    let light = color.lerp_to_gamma(PEARL, 0.52);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let arch = 4. * t * (1. - t);
        let center = root + back * (t - arch * 0.095) + out * (t + arch * 0.13);
        let ray = (out * 0.52 - back * 0.48) * (arch + 0.16 * (1. - t));
        let tip = (4. * t - 3.).max(0.);
        for (x, tint, alpha) in [
            (-0.61, color, 0.25),
            (-0.21, color, 0.57),
            (0.23, light, 0.67),
            (0.35, light, 0.94),
        ] {
            mesh.colored_vertex(
                center + ray * x,
                tint.lerp_to_gamma(PEARL, tip)
                    .gamma_multiply(alpha + tip * (1. - alpha)),
            );
        }
        if i > 0 {
            join_rows(mesh, 4);
        }
    }
}

pub(crate) fn eye_sites(eyes: usize) -> &'static [(f32, f32)] {
    match eyes {
        0 => &[],
        1 => &[(2.69, 0.)],
        3 => &[(2.58, -0.59), (2.58, 0.59), (2.79, 0.)],
        4 => &[(2.48, -0.58), (2.48, 0.58), (2.74, -0.52), (2.74, 0.52)],
        _ => &[(2.68, -0.56), (2.68, 0.56)],
    }
}

pub(crate) fn eye_radius(eyes: usize, scale: f32, head: f32) -> f32 {
    ((if eyes >= 3 { 0.086 } else { 0.105 }) * scale)
        .min(head * 0.115)
        .max(0.8)
}

fn body(
    points: [Pos2; 4],
    scale: f32,
    color: C,
    widths: [f64; 3],
    fins: [f64; 3],
    pattern: f64,
) -> (Spine, Mesh) {
    let pattern = pattern as f32;
    let spine = Spine::new(points, scale, widths, fins);
    let fins = fins.map(|x| x as f32);

    let steps = if scale < 7. {
        2
    } else if scale < 16. {
        4
    } else if scale < 40. {
        7
    } else {
        12
    };
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(steps * 44 + 12);
    mesh.reserve_triangles(steps * 74);
    // Paired membranes attach independently along the spine. The positions
    // correspond to the same three drag surfaces as the physical model.
    for (i, size) in fins.into_iter().enumerate() {
        if size == 0. {
            continue;
        }
        for sign in [-1., 1.] {
            let (root, back, out) = spine.fin(i, sign, size, scale, pattern);
            fin(&mut mesh, root, back, out, color, steps);
            // Lobes share one insertion. Their tips sweep along the link tangent.
            if scale >= 16. && size > 0.4 {
                for k in 1..=2 {
                    let u = k as f32 * 0.25;
                    let reach = if i == 0 {
                        1. - u * pattern
                    } else {
                        1. - 0.46 * u
                    };
                    fin(
                        &mut mesh,
                        root,
                        back * reach,
                        out * (1. - u),
                        color.lerp_to_gamma(INK, 0.17 * k as f32),
                        steps / 2,
                    );
                }
            }
        }
    }

    let shade = color.lerp_to_gamma(INK, 0.53);
    let glint = color.lerp_to_gamma(PEARL, 0.59);
    let edge = color.lerp_to_gamma(INK, 0.27);
    let stripes = [
        (-1., shade),
        (-0.68, edge),
        (-0.14, color),
        (0.32, glint),
        (0.76, color),
        (1., edge),
    ];
    for i in 0..=steps * 3 {
        let t = i as f32 / steps as f32;
        let (center, normal) = spine.section(t);
        let fringe = normal.normalized() * 0.78;
        mesh.colored_vertex(center - normal - fringe, C::TRANSPARENT);
        let band = if scale >= 13. && t < 2.2 {
            let phase = t * (10. + pattern * 16.);
            phase.cos().max(0.).powi(3)
        } else {
            0.
        };
        for (offset, tint) in stripes {
            let tint = if band > 0. {
                tint.lerp_to_gamma(INK, band * (0.12 + 0.43 * pattern) * f32::abs(offset))
            } else {
                tint
            };
            mesh.colored_vertex(center + normal * offset, tint);
        }
        mesh.colored_vertex(center + normal + fringe, C::TRANSPARENT);
        if i > 0 {
            join_rows(&mut mesh, 8);
        }
    }
    (spine, mesh)
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    p: &Painter,
    points: [Pos2; 4],
    scale: f32,
    color: C,
    widths: [f64; 3],
    fins: [f64; 3],
    pattern: f64,
    eyes: usize,
    skeleton: bool,
) {
    let (spine, mesh) = body(points, scale, color, widths, fins, pattern);
    p.add(mesh);
    let [_, hip, neck, _] = points;
    let c = widths[2] as f32 * scale;
    let pattern = pattern as f32;
    let shade = color.lerp_to_gamma(INK, 0.53);

    if scale >= 13. && pattern < 0.68 {
        let count = 3 + (pattern * 6.) as usize;
        for i in 0..count {
            let t = 0.63 + 1.38 * (i as f32 + 0.5) / count as f32;
            let (base, normal) = spine.section(t);
            let r = normal.length();
            for s in [-1., 1.] {
                let spot = base + normal * (s * (0.49 + 0.14 * (i % 2) as f32));
                p.circle_filled(
                    spot,
                    r * (0.21 - 0.08 * pattern),
                    shade.gamma_multiply(0.65),
                );
                if scale >= 23. {
                    p.circle_filled(spot, r * 0.08, PEARL.gamma_multiply(0.88));
                }
            }
        }
    }
    if scale >= 22. {
        for s in [-1., 1.] {
            for i in 0..2 {
                let t = 2.21 + 0.105 * i as f32;
                let curve = (0..=6)
                    .map(|k| {
                        let u = k as f32 / 6.;
                        spine.at(t + 0.074 * (2. * u - 1.).powi(2), s * (0.32 + u * 0.57))
                    })
                    .collect();
                p.add(Shape::line(
                    curve,
                    Stroke::new((scale * 0.023).max(0.7), shade.gamma_multiply(0.84)),
                ));
            }
        }
    }
    if skeleton {
        for link in points.windows(2) {
            let line = [link[0], link[1]];
            p.line_segment(line, Stroke::new((0.079 * scale).max(1.8), INK));
            p.line_segment(line, Stroke::new((0.035 * scale).max(0.85), PEARL));
        }
        for joint in [hip, neck] {
            p.circle_filled(joint, (0.11 * scale).max(1.6), INK);
            p.circle_filled(joint, (0.064 * scale).max(0.85), PEARL);
        }
    }
    if scale >= 7. {
        let radius = eye_radius(eyes, scale, c);
        for &(t, side) in eye_sites(eyes) {
            let eye = spine.at(t, side);
            p.circle_filled(eye, radius * 1.18, PEARL);
            p.circle_filled(eye, radius, INK);
            if scale >= 16. {
                p.circle_filled(eye - Vec2::splat(radius * 0.27), radius * 0.34, C::WHITE);
            }
        }
    }
    if scale >= 13. {
        p.line_segment(
            [spine.at(2.94, -0.59), spine.at(2.94, 0.59)],
            Stroke::new(scale * 0.035, INK),
        );
    }
}

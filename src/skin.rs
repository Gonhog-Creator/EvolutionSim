//! A continuous ribbon follows the articulated links. Both flanks share
//! vertices at every cross-section, including the moving joints.
use crate::genome::Link;
use bevy_egui::egui::{Color32 as C, Mesh, Painter, Pos2, Shape, Stroke, Vec2};

const INK: C = C::from_rgb(5, 27, 43);
const PEARL: C = C::from_rgb(244, 255, 251);

/// One limb as drawn: where it leaves the skin, which way it points with its
/// full length, and half its width at root and blade.
#[derive(Clone, Copy)]
pub(crate) struct Blade {
    pub root: Pos2,
    pub out: Vec2,
    pub widths: [f32; 2],
}

impl Blade {
    /// Cross-section at `t` from root to tip: its middle and half its width.
    pub(crate) fn section(&self, t: f32) -> (Pos2, Vec2) {
        let [arm, blade] = self.widths;
        // A rod that thins towards the tip, with the blade on its outer part.
        let x = ((t - 0.35) / 0.65).max(0.);
        let width = arm * (1. - 0.6 * t) + blade * (4. * x * (1. - x)).sqrt();
        let width = if t >= 1. { 0. } else { width };
        (
            self.root + self.out * t,
            self.out.normalized().rot90() * width,
        )
    }
}

pub(crate) struct Spine {
    joints: Vec<Pos2>,
    tangent: Vec<Vec2>,
    radii: Vec<f32>,
    /// Drawn size of the fin on each link.
    fins: Vec<f32>,
    pub(crate) limbs: Vec<Blade>,
    /// Width of the head link on screen.
    head: f32,
}

impl Spine {
    /// The lab's animal: three links, painted with the outline of a fish.
    pub(crate) fn new(points: [Pos2; 4], scale: f32, widths: [f64; 3], fins: [f64; 3]) -> Self {
        let [a, b, c] = widths.map(|v| v as f32 * scale);
        let fins = fins.map(|x| x as f32);
        let radii = [
            a * 0.066,
            a * 0.125 + b * (0.02 + 0.11 * fins[1]),
            b * (0.20 + 0.105 * fins[2]) + c * 0.06,
            c * 0.284,
        ];
        Self::along(&points, radii.to_vec(), fins.to_vec(), c)
    }

    /// An ocean animal, as wide as its genes make each link and no wider. `left`
    /// is the sign of its left flank: 1 where `y` grows downwards, else -1.
    pub(crate) fn of(
        points: &[Pos2],
        scale: f32,
        links: &[Link],
        poses: &[[f64; 2]],
        left: f32,
    ) -> Self {
        let width = |i: usize| links[i].width as f32 * scale;
        let last = links.len() - 1;
        let radii = (0..=links.len())
            .map(|i| match i {
                0 => width(0) * 0.07,
                i if i > last => width(last) * 0.19,
                i => (width(i - 1) + width(i)) * 0.095,
            })
            .collect();
        let fins = links.iter().map(|l| (l.fin / 1.5) as f32).collect();
        let mut spine = Self::along(points, radii, fins, width(last) * 0.7);
        for (i, (link, pose)) in links.iter().zip(poses).enumerate() {
            let Some(limb) = &link.limb else { continue };
            for (angle, side) in pose.iter().zip([left, -left]) {
                let t = i as f32 + 0.5;
                let (_, across) = spine.section(t);
                let outward = across.normalized() * side;
                let ahead = (points[i + 1] - points[i]).normalized();
                let (sin, cos) = (*angle as f32).sin_cos();
                spine.limbs.push(Blade {
                    root: spine.at(t, 0.7 * side),
                    out: (outward * cos + ahead * sin) * (limb.length as f32 * scale),
                    widths: [limb.width, limb.blade].map(|w| w as f32 * 0.11 * scale),
                });
            }
        }
        spine
    }

    fn along(points: &[Pos2], radii: Vec<f32>, fins: Vec<f32>, head: f32) -> Self {
        let last = points.len() - 1;
        let tangent = (0..=last)
            .map(|i| match i {
                0 => points[1] - points[0],
                i if i == last => points[last] - points[last - 1],
                i => (points[i + 1] - points[i - 1]) * 0.5,
            })
            .collect();
        Self {
            joints: points.to_vec(),
            tangent,
            radii,
            fins,
            limbs: Vec::new(),
            head,
        }
    }

    pub(crate) fn links(&self) -> usize {
        self.fins.len()
    }

    /// Where a mark on the lab's head link, from 2 to 3, lies on this body.
    pub(crate) fn on_head(&self, t: f32) -> f32 {
        t + self.links() as f32 - 3.
    }

    /// Root, sweep towards the tail and outward reach of one paired membrane.
    pub(crate) fn fin(&self, i: usize, sign: f32, scale: f32, pattern: f32) -> (Pos2, Vec2, Vec2) {
        let size = self.fins[i];
        let place = match i {
            0 => 0.12,
            i if i + 1 == self.links() => 0.28,
            _ => 0.53,
        };
        let t = i as f32 + place;
        let (_, normal) = self.section(t);
        let outward = normal.normalized() * scale;
        let (sweep, spread) = match i {
            0 => (0.24 + 0.65 * size, 0.12 + 0.38 * size),
            i if i + 1 < self.links() => (0.30 + 0.48 * size, 0.20 + 0.67 * size),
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
        let i = (t as usize).min(self.links() - 1);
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
        let x = ((t + 0.54 - self.links() as f32) / 0.54).max(0.);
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

pub(crate) fn eye_radius(eyes: usize, scale: f32, spine: &Spine) -> f32 {
    ((if eyes >= 3 { 0.086 } else { 0.105 }) * scale)
        .min(spine.head * 0.115)
        .max(0.8)
}

fn body(spine: &Spine, scale: f32, color: C, pattern: f64) -> Mesh {
    let pattern = pattern as f32;
    let count = spine.links();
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
    mesh.reserve_vertices(steps * 15 * count + 12);
    mesh.reserve_triangles(steps * 25 * count);
    for limb in &spine.limbs {
        for i in 0..=steps * 2 {
            let t = i as f32 / (steps * 2) as f32;
            let (center, half) = limb.section(t);
            let tint = color.lerp_to_gamma(PEARL, 0.35 * t);
            for (x, tint) in [
                (-1., tint.lerp_to_gamma(INK, 0.45)),
                (0., tint),
                (1., tint.lerp_to_gamma(INK, 0.3)),
            ] {
                mesh.colored_vertex(center + half * x, tint);
            }
            if i > 0 {
                join_rows(&mut mesh, 3);
            }
        }
    }
    // Paired membranes attach independently along the spine. The positions
    // correspond to the same drag surfaces as the physical model.
    for (i, &size) in spine.fins.iter().enumerate() {
        if size == 0. {
            continue;
        }
        for sign in [-1., 1.] {
            let (root, back, out) = spine.fin(i, sign, scale, pattern);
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
    for i in 0..=steps * count {
        let t = i as f32 / steps as f32;
        let (center, normal) = spine.section(t);
        let fringe = normal.normalized() * 0.78;
        mesh.colored_vertex(center - normal - fringe, C::TRANSPARENT);
        let band = if scale >= 13. && t < spine.on_head(2.2) {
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
    mesh
}

/// Half the width of a soft body, in units of the drawing scale.
pub(crate) fn soft_width(links: &[Link]) -> f32 {
    links.iter().map(|l| l.width as f32).sum::<f32>() / links.len() as f32 * 0.19
}

/// A body without muscle in an interface panel, as `creature.wgsl` paints it in
/// the water: clear flesh with cells and a gut, and a fringe of cilia.
pub(crate) fn draw_soft(p: &Painter, spine: &Spine, half: f32, color: C, pattern: f32) {
    const AROUND: usize = 72;
    let count = spine.links() as f32;
    let place = |along: f32, across: f32| {
        let t = (along + 1.) * 0.5 * count;
        let (center, normal) = spine.section(t.clamp(0.02, count - 0.05));
        center + normal.normalized() * (half * across)
    };
    // An outline of its own, as uneven as its pattern.
    let ring = |angle: f32, r: f32| {
        let lumps = (angle * 2. + pattern * 21.).sin() + 0.6 * (angle * 3. + pattern * 47.).sin();
        let r = r * (0.94 + 0.06 * lumps);
        place(r * angle.cos(), r * angle.sin())
    };
    let turn = |i: usize| i as f32 / AROUND as f32 * std::f32::consts::TAU;
    let hair = Stroke::new(
        (half * 0.025).max(0.8),
        color.lerp_to_gamma(PEARL, 0.7).gamma_multiply(0.55),
    );
    for i in 0..AROUND {
        let root = ring(turn(i), 0.98);
        let out = root - ring(turn(i), 0.6);
        p.line_segment([root, root + out.normalized() * (half * 0.2)], hair);
    }
    let mut flesh = Mesh::default();
    flesh.colored_vertex(place(0., 0.), color.lerp_to_gamma(INK, 0.45));
    for (r, tint) in [
        (0.75, color.lerp_to_gamma(INK, 0.35)),
        (1., color.lerp_to_gamma(PEARL, 0.45)),
    ] {
        for i in 0..AROUND {
            flesh.colored_vertex(ring(turn(i), r), tint);
        }
    }
    let n = AROUND as u32;
    for i in 0..n {
        let (a, b) = (1 + i, 1 + (i + 1) % n);
        flesh.add_triangle(0, a, b);
        flesh.add_triangle(a, b, a + n);
        flesh.add_triangle(b, b + n, a + n);
    }
    p.add(flesh);
    p.circle_filled(
        place(0.18, 0.),
        half * 0.34,
        C::from_rgb(158, 107, 51).gamma_multiply(0.5),
    );
    // Cells lie in rings, each with a nucleus.
    for (r, many) in [(0.28, 5), (0.56, 10), (0.80, 15)] {
        for i in 0..many {
            let at = ring((i as f32 + r * 3.) / many as f32 * std::f32::consts::TAU, r);
            let wall = color.lerp_to_gamma(PEARL, 0.4).gamma_multiply(0.45);
            p.circle_stroke(at, half * 0.145, Stroke::new(0.8_f32, wall));
            p.circle_filled(at, half * 0.045, INK.gamma_multiply(0.7));
        }
    }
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
    let spine = Spine::new(points, scale, widths, fins);
    draw_spine(p, spine, scale, color, pattern, eyes, skeleton);
}

pub(crate) fn draw_spine(
    p: &Painter,
    spine: Spine,
    scale: f32,
    color: C,
    pattern: f64,
    eyes: usize,
    skeleton: bool,
) {
    p.add(body(&spine, scale, color, pattern));
    let pattern = pattern as f32;
    let shade = color.lerp_to_gamma(INK, 0.53);

    if scale >= 13. && pattern < 0.68 {
        let trunk = spine.on_head(2.01) - 0.63;
        let count = ((3 + (pattern * 6.) as usize) as f32 * trunk / 1.38) as usize;
        for i in 0..count {
            let t = 0.63 + trunk * (i as f32 + 0.5) / count as f32;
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
                let t = spine.on_head(2.21) + 0.105 * i as f32;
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
        for link in spine.joints.windows(2) {
            let line = [link[0], link[1]];
            p.line_segment(line, Stroke::new((0.079 * scale).max(1.8), INK));
            p.line_segment(line, Stroke::new((0.035 * scale).max(0.85), PEARL));
        }
        for &joint in &spine.joints[1..spine.links()] {
            p.circle_filled(joint, (0.11 * scale).max(1.6), INK);
            p.circle_filled(joint, (0.064 * scale).max(0.85), PEARL);
        }
    }
    if scale >= 7. {
        let radius = eye_radius(eyes, scale, &spine);
        for &(t, side) in eye_sites(eyes) {
            let eye = spine.at(spine.on_head(t), side);
            p.circle_filled(eye, radius * 1.18, PEARL);
            p.circle_filled(eye, radius, INK);
            if scale >= 16. {
                p.circle_filled(eye - Vec2::splat(radius * 0.27), radius * 0.34, C::WHITE);
            }
        }
    }
    if scale >= 13. {
        p.line_segment(
            [-0.59, 0.59].map(|side| spine.at(spine.on_head(2.94), side)),
            Stroke::new(scale * 0.035, INK),
        );
    }
}

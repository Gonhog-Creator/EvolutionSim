//! Drawing mesh of a jointed animal in the ocean.
//!
//! It samples the same spine as the painted lab skin in `skin.rs`, but leaves
//! the surface to `creature.wgsl`. Presentation only.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy_egui::egui::{Pos2, Vec2 as Offset, pos2};

use crate::genome::Link;
use crate::skin::{Spine, eye_radius, eye_sites};

/// Surface ids understood by `creature.wgsl`, encoded as `u = 8 * id + along`.
#[derive(Clone, Copy)]
enum Surface {
    /// `along` runs from 0 at the tail to 3 at the mouth, `v` across the back.
    /// The head link always covers 2 to 3, however many links lie behind it.
    Body = 1,
    /// `along` runs from root to tip, `v` from trailing to leading edge.
    Fin = 2,
    /// `along` and `v` are disc coordinates. `along` is shifted by one.
    Eye = 3,
    /// A body without muscle, as a clump of cells. `along` and `v` measure from
    /// its middle to its skin at 1, along it and across. `along` is shifted by two.
    Soft = 4,
}

/// Cross-sections drawn per link.
const ROWS: usize = 8;
const FIN_ROWS: usize = 7;
/// Drawing units per link. The spine's eye sizes have a floor in these units.
const DETAIL: f32 = 15.0;
/// The body strip extends past the skin, which leaves room for a soft edge.
const FRINGE: f32 = 1.12;
/// The same for a soft body, which wears a fringe of cilia.
const CILIA: f32 = 1.45;
/// Muscle strength from which a body looks firm.
const FIRM: f64 = 8.0;

/// Whether an animal looks like the clump of cells it grew from. Muscle, fins
/// and limbs give a body its firm skin.
fn is_soft(links: &[Link]) -> bool {
    links
        .iter()
        .all(|l| l.strength < FIRM && l.fin <= 0.0 && l.limb.is_none())
}

pub(crate) struct Look<'a> {
    /// Inherited dark, warm and mirror pigment, each from 0 to 1.
    pub pigments: [f32; 3],
    pub links: &'a [Link],
    /// Angles of the left and right limb of each link.
    pub limbs: &'a [[f64; 2]],
    pub pattern: f32,
    pub eyes: usize,
}

#[derive(Default)]
struct Pelt {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    to_world: f32,
    pattern: f32,
}

impl Pelt {
    /// `side` is the direction across the body in the plane of the screen. The
    /// shader rounds the surface with it, and reads the pattern from z / |xy|.
    fn vertex(&mut self, p: Pos2, side: Offset, surface: Surface, along: f32, across: f32) {
        self.positions
            .push([p.x * self.to_world, p.y * self.to_world, 0.0]);
        let side = side.normalized();
        self.normals.push([side.x, side.y, self.pattern]);
        self.uvs.push([8.0 * surface as u8 as f32 + along, across]);
    }

    /// Join the last two rows of `columns` vertices.
    fn join(&mut self, columns: u32) {
        let first = self.positions.len() as u32 - 2 * columns;
        for a in first..first + columns - 1 {
            let b = a + columns;
            self.indices
                .extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }

    fn fin(&mut self, (root, back, out): (Pos2, Offset, Offset)) {
        for i in 0..=FIN_ROWS {
            let t = i as f32 / FIN_ROWS as f32;
            let arch = 4.0 * t * (1.0 - t);
            let center = root + back * (t - arch * 0.095) + out * (t + arch * 0.13);
            let ray = (out * 0.52 - back * 0.48) * (arch + 0.16 * (1.0 - t));
            for v in [-1.0, 0.0, 1.0] {
                // The trailing half is wider than the leading half.
                let x = if v < 0.0 { v * 0.70 } else { v * 0.38 };
                self.vertex(center + ray * x, out - back * 0.6, Surface::Fin, t, v);
            }
            if i > 0 {
                self.join(3);
            }
        }
    }
}

impl Pelt {
    /// A patch that covers the body and its cilia, bent along the links. The
    /// shader finds the outline in it.
    fn soft(&mut self, spine: &Spine, links: &[Link]) {
        let count = links.len() as f32;
        // As wide as `Spine::of` makes a link, but the same from end to end.
        let half = links.iter().map(|l| l.width as f32).sum::<f32>() / count * 0.19 * DETAIL;
        let rows = 4 * links.len() + 4;
        for i in 0..=rows {
            let along = CILIA * (2.0 * i as f32 / rows as f32 - 1.0);
            let t = (along + 1.0) * 0.5 * count;
            let inside = t.clamp(0.0, count - 0.05);
            let (_, normal) = spine.section(inside.max(0.05));
            let across = normal.normalized();
            // Beyond its ends the patch goes on straight.
            let link = links[inside as usize].length as f32 * DETAIL;
            let center = spine.at(inside, 0.0) - across.rot90() * ((t - inside) * link);
            for v in [-CILIA, 0.0, CILIA] {
                self.vertex(
                    center + across * (half * v),
                    across,
                    Surface::Soft,
                    along + 2.0,
                    v,
                );
            }
            if i > 0 {
                self.join(3);
            }
        }
    }

    fn finish(self, [dark, warm, mirror]: [f32; 3]) -> Mesh {
        let colors = vec![[dark, warm, mirror, 1.0]; self.positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// `points` are tail tip, hinges and mouth in world units.
pub(crate) fn mesh(points: &[Vec2], unit: f32, look: &Look) -> Mesh {
    let scale = DETAIL / unit;
    let points: Vec<_> = points
        .iter()
        .map(|p| pos2(p.x * scale, p.y * scale))
        .collect();
    let spine = Spine::of(&points, DETAIL, look.links, look.limbs, -1.0);
    let count = look.links.len();
    let mut pelt = Pelt {
        to_world: 1.0 / scale,
        pattern: look.pattern.clamp(0.0, 1.0),
        ..default()
    };
    for limb in &spine.limbs {
        for i in 0..=2 * FIN_ROWS {
            let t = i as f32 / (2 * FIN_ROWS) as f32;
            let (center, half) = limb.section(t);
            for v in [-1.0, 0.0, 1.0] {
                pelt.vertex(center + half * v, limb.out, Surface::Fin, t, v);
            }
            if i > 0 {
                pelt.join(3);
            }
        }
    }
    for (i, link) in look.links.iter().enumerate() {
        if link.fin > 0.0 {
            for sign in [-1.0, 1.0] {
                pelt.fin(spine.fin(i, sign, DETAIL, pelt.pattern));
            }
        }
    }
    if is_soft(look.links) {
        pelt.soft(&spine, look.links);
        return pelt.finish(look.pigments);
    }
    // Many short links need fewer rows each.
    let rows = (3 * ROWS).div_ceil(count).clamp(4, ROWS);
    let end = count as f32;
    let neck = end - 1.0;
    for i in 0..=rows * count {
        let mut t = i as f32 / rows as f32;
        if t > neck {
            // The snout rounds off quickly, so rows crowd towards the mouth.
            t = end - (end - t) * (end - t);
        }
        let (center, normal) = spine.section(t);
        // The snout closes to a point, so take the direction just behind it.
        let side = spine.section(t.min(end - 0.05)).1;
        let along = if count == 1 {
            t * 3.0
        } else if t > neck {
            2.0 + t - neck
        } else {
            2.0 * t / neck
        };
        for v in [-FRINGE, -0.5, 0.5, FRINGE] {
            pelt.vertex(center + normal * v, side, Surface::Body, along, v);
        }
        if i > 0 {
            pelt.join(4);
        }
    }
    let radius = eye_radius(look.eyes, DETAIL, &spine) * 1.75;
    for &(t, side) in eye_sites(look.eyes) {
        let t = spine.on_head(t).max(0.0);
        let eye = spine.at(t, side);
        let across = spine.section(t).1.normalized();
        let ahead = -across.rot90();
        let first = pelt.positions.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = eye + (ahead * x + across * y) * radius;
            pelt.vertex(corner, across, Surface::Eye, x + 1.0, y);
        }
        pelt.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    pelt.finish(look.pigments)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3};

    #[test]
    fn a_body_without_muscle_is_a_soft_patch_around_its_links() {
        for (count, bend) in [(1, 0.0), (2, 0.8), (5, -0.5)] {
            let mut link = Link {
                length: 1.0,
                width: 1.6,
                fin: 0.0,
                stiffness: 1.0,
                strength: 0.0,
                lag: 0.0,
                limb: None,
            };
            let mut points = vec![Vec2::ZERO; count + 1];
            for i in 0..count {
                points[i + 1] = points[i] + Vec2::from_angle(bend * i as f32) * 6.0;
            }
            let surfaces = |link: Link| {
                let look = Look {
                    pigments: [0.5; 3],
                    links: &vec![link; count],
                    limbs: &vec![[0.0; 2]; count],
                    pattern: 0.4,
                    eyes: 0,
                };
                let mesh = mesh(&points, 6.0, &look);
                let Some(Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                    panic!("no positions");
                };
                assert!(at.iter().flatten().all(|v| v.is_finite()));
                let Some(Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
                    panic!("no uvs");
                };
                // Coordinates must not spill into the next surface.
                uvs.iter()
                    .map(|uv| (uv[0] / 8.0) as u32)
                    .collect::<Vec<_>>()
            };
            assert!(surfaces(link).iter().all(|id| *id == 4));
            link.strength = 50.0;
            assert!(surfaces(link).iter().all(|id| *id == 1));
        }
    }

    #[test]
    fn every_pose_gives_finite_vertices_and_one_surface_per_triangle() {
        for (count, bend, eyes) in [
            (3, 0.0, 0),
            (3, 0.9, 1),
            (1, 0.0, 2),
            (2, -1.0, 2),
            (24, 0.4, 2),
            (3, 3.1, 2),
        ] {
            let mut points = vec![Vec2::ZERO; count + 1];
            let mut links = Vec::new();
            for i in 0..count {
                links.push(Link {
                    length: 1.0,
                    width: 0.3 + 0.5 * (i % 3) as f64,
                    fin: 0.6 * (i % 2) as f64,
                    stiffness: 1.0,
                    strength: 60.0,
                    lag: 0.0,
                    limb: (i % 2 == 0).then_some(crate::genome::Limb {
                        length: 0.8,
                        width: 0.3,
                        blade: 0.9,
                        stiffness: 1.0,
                        strength: 1.0,
                        lag: [0.0; 2],
                        rest: 0.0,
                        give: 0.0,
                    }),
                });
                points[i + 1] = points[i] + Vec2::from_angle(bend * i as f32) * 6.0;
            }
            let look = Look {
                pigments: [0.5; 3],
                links: &links,
                limbs: &vec![[0.4, -1.2]; count],
                pattern: 0.4,
                eyes,
            };
            let mesh = mesh(&points, 6.0, &look);
            let Some(Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("no positions");
            };
            let Some(Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
                panic!("no normals");
            };
            let Some(Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
                panic!("no uvs");
            };
            assert!(positions.iter().flatten().all(|v| v.is_finite()));
            for n in normals {
                assert!((n[0].hypot(n[1]) - 1.0).abs() < 1e-3, "{n:?}");
            }
            let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
            for triangle in indices.chunks(3) {
                let id = |i: usize| (uvs[i][0] / 8.0) as u32;
                assert!((1..=4).contains(&id(triangle[0])));
                assert!(triangle.iter().all(|&i| id(i) == id(triangle[0])));
            }
            // The snout still ends at the simulated mouth.
            let mouth = positions
                .iter()
                .zip(uvs)
                .filter(|(_, uv)| (uv[0] - 11.0).abs() < 1e-4);
            for (p, _) in mouth {
                assert!(Vec2::new(p[0], p[1]).distance(points[count]) < 0.05);
            }
        }
    }
}

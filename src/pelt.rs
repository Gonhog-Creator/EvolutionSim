//! Drawing mesh of a jointed animal in the ocean.
//!
//! It samples the same spine as the painted lab skin in `skin.rs`, but leaves
//! the surface to `creature.wgsl`. Presentation only.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy_egui::egui::{Pos2, Vec2 as Offset, pos2};

use crate::skin::{Spine, eye_radius, eye_sites};

/// Surface ids understood by `creature.wgsl`, encoded as `u = 8 * id + along`.
#[derive(Clone, Copy)]
enum Surface {
    /// `along` runs from 0 at the tail to 3 at the mouth, `v` across the back.
    Body = 1,
    /// `along` runs from root to tip, `v` from trailing to leading edge.
    Fin = 2,
    /// `along` and `v` are disc coordinates. `along` is shifted by one.
    Eye = 3,
}

/// Cross-sections drawn per link.
const ROWS: usize = 8;
const FIN_ROWS: usize = 7;
/// Drawing units per link. The spine's eye sizes have a floor in these units.
const DETAIL: f32 = 15.0;
/// The body strip extends past the skin, which leaves room for a soft edge.
const FRINGE: f32 = 1.12;

pub(crate) struct Look {
    /// Inherited dark, warm and mirror pigment, each from 0 to 1.
    pub pigments: [f32; 3],
    pub widths: [f64; 3],
    pub fins: [f64; 3],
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

/// `points` are tail tip, two hinges and mouth in world units.
pub(crate) fn mesh(points: [Vec2; 4], unit: f32, look: &Look) -> Mesh {
    let scale = DETAIL / unit;
    let spine = Spine::new(
        points.map(|p| pos2(p.x * scale, p.y * scale)),
        DETAIL,
        look.widths,
        look.fins,
    );
    let mut pelt = Pelt {
        to_world: 1.0 / scale,
        pattern: look.pattern.clamp(0.0, 1.0),
        ..default()
    };
    for (i, size) in look.fins.into_iter().enumerate() {
        if size > 0.0 {
            for sign in [-1.0, 1.0] {
                pelt.fin(spine.fin(i, sign, size as f32, DETAIL, pelt.pattern));
            }
        }
    }
    for i in 0..=ROWS * 3 {
        let mut t = i as f32 / ROWS as f32;
        if t > 2.0 {
            // The snout rounds off quickly, so rows crowd towards the mouth.
            t = 3.0 - (3.0 - t) * (3.0 - t);
        }
        let (center, normal) = spine.section(t);
        // The snout closes to a point, so take the direction just behind it.
        let side = spine.section(t.min(2.95)).1;
        for v in [-FRINGE, -0.5, 0.5, FRINGE] {
            pelt.vertex(center + normal * v, side, Surface::Body, t, v);
        }
        if i > 0 {
            pelt.join(4);
        }
    }
    let radius = eye_radius(look.eyes, DETAIL, look.widths[2] as f32 * DETAIL) * 1.75;
    for &(t, side) in eye_sites(look.eyes) {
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
    let [dark, warm, mirror] = look.pigments;
    let colors = vec![[dark, warm, mirror, 1.0]; pelt.positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pelt.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pelt.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pelt.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(pelt.indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3};

    #[test]
    fn every_pose_gives_finite_vertices_and_one_surface_per_triangle() {
        for (bend, eyes) in [(0.0, 0), (0.9, 1), (-1.0, 2), (3.1, 2)] {
            let mut points = [Vec2::ZERO; 4];
            for i in 0..3 {
                points[i + 1] = points[i] + Vec2::from_angle(bend * i as f32) * 6.0;
            }
            let look = Look {
                pigments: [0.5; 3],
                widths: [0.65, 1.0, 1.45],
                fins: [0.0, 0.2, 1.0],
                pattern: 0.4,
                eyes,
            };
            let mesh = mesh(points, 6.0, &look);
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
                assert!((1..=3).contains(&id(triangle[0])));
                assert!(triangle.iter().all(|&i| id(i) == id(triangle[0])));
            }
            // The snout still ends at the simulated mouth.
            let mouth = positions
                .iter()
                .zip(uvs)
                .filter(|(_, uv)| (uv[0] - 11.0).abs() < 1e-4);
            for (p, _) in mouth {
                assert!(Vec2::new(p[0], p[1]).distance(points[3]) < 0.05);
            }
        }
    }
}

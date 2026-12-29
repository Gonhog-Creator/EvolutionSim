//! Drawing of living cells, whose parts follow their genes.
//!
//! All cells on screen share one mesh and one material, so they cost a single
//! draw. Presentation only: the simulation keeps its sprites, which are left out
//! when the picture is drawn.
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{
    AlphaMode2d, ExtractedSprites, Material2d, Material2dPlugin, SpriteSystems,
};

use crate::components::CreatureTextures;
use crate::config::Settings;
use crate::microbes::Cell;
use crate::world_mesh::TerrainMaps;

/// Share of the sprite's half width that the body fills.
const BODY: f32 = 0.78;
/// What the patch around a cell covers, in body radii: behind it for the whips,
/// then ahead and to the sides.
const REACH: [f32; 3] = [-3.0, 1.7, 1.7];
/// Cells are 3 world units wide in the simulation, as wide as a whole small
/// animal. Up close they are drawn at this share of that, and from afar not
/// smaller on screen than `LEAST` pixels in radius, up to their full width.
const CLOSE: f32 = 0.3;
const LEAST: f32 = 6.0;
/// Layer of cells, as of their sprites.
const LAYER: f32 = 0.5;

pub(crate) struct CellSkinPlugin;

impl Plugin for CellSkinPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<CellMaterial>::default())
            .add_systems(PostUpdate, draw_cells);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(
                ExtractSchedule,
                drop_cell_sprites.after(SpriteSystems::ExtractSprites),
            );
        }
    }
}

#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
struct CellMaterial {
    /// World width, world height, unused, unused.
    #[uniform(0)]
    info: Vec4,
    #[texture(1)]
    #[sampler(2)]
    light: Handle<Image>,
}

impl Material2d for CellMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/cell.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The one mesh that holds every cell on screen.
#[derive(Component)]
struct CellSkins {
    light: (AssetId<Image>, u32),
}

/// Corners of all cells, in the layout that `cell.wgsl` reads.
#[derive(Default)]
struct Patches {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
}

impl Patches {
    fn add(&mut self, cell: &Cell, at: Vec2, ahead: Vec2, radius: f32, color: Color) {
        let build = cell.genes.build();
        let [behind, front, side] = REACH;
        let c = color.to_linear();
        // Gives each cell its own arrangement and rhythm.
        let seed = (cell.id % 997) as f32 / 997.0;
        for (x, y) in [
            (behind, -side),
            (front, -side),
            (front, side),
            (behind, side),
        ] {
            let p = at + (ahead * x + ahead.perp() * y) * radius;
            self.positions.push([p.x, p.y, 0.0]);
            self.normals.push([build.motor, build.sense, build.mouth]);
            self.tangents
                .push([build.light, build.vent, build.uptake, build.stick]);
            self.uvs.push([x, y]);
            self.colors.push([c.red, c.green, c.blue, seed]);
        }
    }

    fn mesh(self) -> Mesh {
        let count = self.positions.len() as u32 / 4;
        let indices = (0..count)
            .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| 4 * i + k))
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(indices))
    }
}

type Skins<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut CellSkins,
        &'static Mesh2d,
        &'static MeshMaterial2d<CellMaterial>,
        &'static mut Visibility,
    ),
>;

/// Share of its full width that a cell is drawn at.
fn shrink(radius: f32, pixel: f32) -> f32 {
    (LEAST * pixel / radius.max(1e-3)).clamp(CLOSE, 1.0)
}

/// Rebuild the mesh from the cells that the camera sees.
fn draw_cells(
    mut commands: Commands,
    lit: (Option<Res<TerrainMaps>>, Option<Res<Settings>>),
    mut assets: (ResMut<Assets<Mesh>>, ResMut<Assets<CellMaterial>>),
    mut skins: Skins,
    cells: Query<(&Cell, &Transform, &Sprite)>,
    camera: Query<(&Camera, &GlobalTransform)>,
) {
    let (Some(maps), Some(settings)) = lit else {
        return;
    };
    let light = (maps.light.id(), maps.uploads);
    let material = || CellMaterial {
        info: Vec4::new(
            settings.simulation.world_width,
            settings.simulation.world_height,
            0.0,
            0.0,
        ),
        light: maps.light.clone(),
    };
    let Ok((mut skin, mesh, shared, mut shown)) = skins.single_mut() else {
        commands.spawn((
            CellSkins { light },
            Mesh2d(assets.0.add(Patches::default().mesh())),
            MeshMaterial2d(assets.1.add(material())),
            Transform::from_xyz(0.0, 0.0, LAYER),
            Visibility::Hidden,
            NoFrustumCulling,
        ));
        return;
    };
    if skin.light != light {
        // Replacing the value also refreshes its texture binding.
        if let Some(old) = assets.1.get_mut(&shared.0) {
            *old = material();
        }
        skin.light = light;
    }
    let view = camera
        .iter()
        .find(|(c, _)| c.is_active)
        .and_then(|(camera, at)| {
            let size = camera.logical_viewport_size()?;
            // World units to a pixel come from the same corners.
            let a = camera.viewport_to_world_2d(at, Vec2::ZERO).ok()?;
            let b = camera.viewport_to_world_2d(at, size).ok()?;
            Some(Rect::from_corners(a, b)).map(|seen| (seen, seen.width() / size.x))
        });
    let pixel = view.map_or(1.0, |(_, pixel)| pixel);
    // Cells of a colony draw together, or they would seem to come apart.
    let mut middles = HashMap::<u64, (Vec2, f32)>::default();
    for (cell, at, _) in cells.iter().filter(|(c, ..)| c.colony != 0) {
        let sum = middles.entry(cell.colony).or_default();
        *sum = (sum.0 + at.translation.truncate(), sum.1 + 1.0);
    }
    let mut patches = Patches::default();
    for (cell, at, sprite) in &cells {
        let radius = sprite.custom_size.map_or(1.0, |s| s.x) * 0.5 * BODY;
        let shrink = shrink(radius, pixel);
        let mut place = at.translation.truncate();
        if let Some((sum, count)) = middles.get(&cell.colony) {
            place = (sum / *count).lerp(place, shrink);
        }
        let radius = radius * shrink;
        if view.is_none_or(|(v, _)| v.inflate(radius * 3.5).contains(place)) {
            let ahead = (at.rotation * Vec3::X).truncate();
            patches.add(cell, place, ahead, radius, sprite.color);
        }
    }
    let wanted = if patches.positions.is_empty() {
        Visibility::Hidden
    } else {
        // Replaces the mesh, which keeps no copy in the main world.
        let _ = assets.0.insert(mesh.id(), patches.mesh());
        Visibility::Inherited
    };
    shown.set_if_neq(wanted);
}

/// Cells wear a skin, so their sprites are not drawn as well.
fn drop_cell_sprites(
    mut extracted: ResMut<ExtractedSprites>,
    skins: Extract<Query<(), With<CellSkins>>>,
    textures: Extract<Option<Res<CreatureTextures>>>,
) {
    if skins.is_empty() {
        return;
    }
    if let Some(textures) = &*textures {
        let stamps = [
            textures.microbe_chemotroph.id(),
            textures.microbe_phototroph.id(),
        ];
        extracted
            .sprites
            .retain(|s| !stamps.contains(&s.image_handle_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microbes::Genes;
    use bevy::mesh::VertexAttributeValues::{Float32x2, Float32x3, Float32x4};

    fn swimmer() -> Genes {
        Genes {
            light: 0,
            uptake: 40,
            motor: 250,
            sense: 0,
            divide: 128,
            stick: 0,
            mouth: 0,
            vent: 90,
            split: 0,
            second: [0; 6],
            jobs: 0,
        }
    }

    #[test]
    fn a_patch_points_where_the_cell_swims_and_carries_its_genes() {
        let cell = Cell::sample(7, swimmer());
        let build = cell.genes.build();
        let mut patches = Patches::default();
        let at = Vec2::new(10.0, 20.0);
        patches.add(&cell, at, Vec2::Y, 2.0, Color::WHITE);
        let mesh = patches.mesh();
        assert_eq!(mesh.indices().unwrap().len(), 6);
        let Some(Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("no positions");
        };
        let Some(Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("no uvs");
        };
        for (place, uv) in places.iter().zip(uvs) {
            // Front is up here, so the whips hang below.
            assert!((place[1] - (20.0 + 2.0 * uv[0])).abs() < 1e-4);
            assert!((place[0] - (10.0 - 2.0 * uv[1])).abs() < 1e-4);
        }
        let Some(Float32x3(moves)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
            panic!("no normals");
        };
        let Some(Float32x4(feeds)) = mesh.attribute(Mesh::ATTRIBUTE_TANGENT) else {
            panic!("no tangents");
        };
        assert!(moves.iter().all(|m| *m == [build.motor, 0.0, 0.0]));
        assert!(
            feeds
                .iter()
                .all(|f| *f == [0.0, build.vent, build.uptake, 0.0])
        );
    }

    #[test]
    fn cells_are_small_up_close_and_never_lost_from_afar() {
        assert_eq!(shrink(1.2, 0.01), CLOSE);
        let far = shrink(1.2, 0.1);
        assert!((1.2 * far / 0.1 - LEAST).abs() < 1e-4);
        assert_eq!(shrink(1.2, 1.0), 1.0);
    }

    #[test]
    #[ignore = "measures time"]
    fn patches_for_a_full_ocean_are_quick() {
        let cell = Cell::sample(7, swimmer());
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            let mut patches = Patches::default();
            for _ in 0..500 {
                patches.add(&cell, Vec2::ZERO, Vec2::X, 1.0, cell.genes.color());
            }
            std::hint::black_box(patches.mesh());
        }
        println!("500 cells: {:?} a frame", start.elapsed() / 1000);
    }
}

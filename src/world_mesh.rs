#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::sprite_render::{AlphaMode2d, Material2d};
use rand::{RngExt, SeedableRng};

use crate::biomes::Biome;
use crate::config::Settings;
use crate::state::AppState;
use crate::world::{LightGrid, TileKind, WorldGrid};

/// Terrain material. Every kind shares the same three world maps, so contours,
/// water colour and light stay continuous across meshes.
#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
pub struct TerrainMaterial {
    #[uniform(0)]
    pub color: LinearRgba,
    /// Kind id (0 = water), relief style, self-illumination, unused.
    #[uniform(0)]
    pub info: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub texture: Handle<Image>,
    /// One visual kind id per tile. The shader derives smooth contours from it.
    #[texture(3, sample_type = "u_int")]
    pub tiles: Handle<Image>,
    /// Water colour per tile, extended under solids. Alpha is the distance to
    /// open water or air in sixteenths of a tile.
    #[texture(4)]
    #[sampler(5)]
    pub tint: Handle<Image>,
    /// Square-root encoded light (rgb, range 0..2) and direct sunlight (a).
    #[texture(6)]
    pub light: Handle<Image>,
}

/// Depth of the open water, and of the first solid layer above it.
const WATER_Z: f32 = 0.005;
const ROCK_Z: f32 = 0.01;
/// Depth for things adrift. Rock is drawn over them, so its smooth outline
/// hides whatever passes behind an edge.
pub(crate) const ADRIFT_Z: f32 = 0.0075;
const _: () = assert!(WATER_Z < ADRIFT_Z && ADRIFT_Z < ROCK_Z);

impl Material2d for TerrainMaterial {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/terrain.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

pub const TEXTURED_TILE_KINDS: [TileKind; 16] = [
    TileKind::Stone,
    TileKind::Dirt,
    TileKind::Sand,
    TileKind::Coral,
    TileKind::Ice,
    TileKind::Basalt,
    TileKind::Slime,
    TileKind::Salt,
    TileKind::Glowstone,
    TileKind::Magma,
    TileKind::Water,
    TileKind::PollutedWater,
    TileKind::BrineWater,
    TileKind::Insulation,
    TileKind::HeatSource,
    TileKind::HeatSink,
];

pub fn tile_texture_paths(kind: TileKind) -> &'static [&'static str] {
    match kind {
        TileKind::Stone | TileKind::Insulation => &[
            "tiles/stone_v0.png",
            "tiles/stone_v1.png",
            "tiles/stone_v2.png",
        ],
        TileKind::Dirt => &[
            "tiles/dirt_v0.png",
            "tiles/dirt_v1.png",
            "tiles/dirt_v2.png",
        ],
        TileKind::Sand => &[
            "tiles/sand_v0.png",
            "tiles/sand_v1.png",
            "tiles/sand_v2.png",
        ],
        TileKind::Coral => &[
            "tiles/coral_v0.png",
            "tiles/coral_v1.png",
            "tiles/coral_v2.png",
        ],
        TileKind::Ice | TileKind::HeatSink => {
            &["tiles/ice_v0.png", "tiles/ice_v1.png", "tiles/ice_v2.png"]
        }
        TileKind::Basalt => &[
            "tiles/basalt_v0.png",
            "tiles/basalt_v1.png",
            "tiles/basalt_v2.png",
        ],
        TileKind::Slime => &[
            "tiles/slime_v0.png",
            "tiles/slime_v1.png",
            "tiles/slime_v2.png",
        ],
        TileKind::Salt => &[
            "tiles/salt_v0.png",
            "tiles/salt_v1.png",
            "tiles/salt_v2.png",
        ],
        TileKind::Glowstone => &[
            "tiles/glowstone_v0.png",
            "tiles/glowstone_v1.png",
            "tiles/glowstone_v2.png",
        ],
        TileKind::Magma | TileKind::HeatSource => &[
            "tiles/magma_v0.png",
            "tiles/magma_v1.png",
            "tiles/magma_v2.png",
        ],
        TileKind::Water => &[
            "tiles/water_v0.png",
            "tiles/water_v1.png",
            "tiles/water_v2.png",
        ],
        TileKind::PollutedWater => &[
            "tiles/polluted_v0.png",
            "tiles/polluted_v1.png",
            "tiles/polluted_v2.png",
        ],
        TileKind::BrineWater => &[
            "tiles/brine_v0.png",
            "tiles/brine_v1.png",
            "tiles/brine_v2.png",
        ],
        _ => &[],
    }
}

pub fn tile_edge_texture_path(kind: TileKind) -> &'static str {
    match kind {
        TileKind::Stone | TileKind::Insulation => "tiles/stone_edge.png",
        TileKind::Dirt => "tiles/dirt_edge.png",
        TileKind::Sand => "tiles/sand_edge.png",
        TileKind::Coral => "tiles/coral_edge.png",
        TileKind::Ice | TileKind::HeatSink => "tiles/ice_edge.png",
        TileKind::Basalt => "tiles/basalt_edge.png",
        TileKind::Slime => "tiles/slime_edge.png",
        TileKind::Salt => "tiles/salt_edge.png",
        TileKind::Glowstone => "tiles/glowstone_edge.png",
        TileKind::Magma | TileKind::HeatSource => "tiles/magma_edge.png",
        TileKind::Water => "tiles/water_edge.png",
        TileKind::PollutedWater => "tiles/polluted_edge.png",
        TileKind::BrineWater => "tiles/brine_edge.png",
        _ => "tiles/edge_transition.png",
    }
}

pub fn tile_corner_texture_path(kind: TileKind) -> &'static str {
    match kind {
        TileKind::Stone | TileKind::Insulation => "tiles/stone_corner.png",
        TileKind::Dirt => "tiles/dirt_corner.png",
        TileKind::Sand => "tiles/sand_corner.png",
        TileKind::Coral => "tiles/coral_corner.png",
        TileKind::Ice | TileKind::HeatSink => "tiles/ice_corner.png",
        TileKind::Basalt => "tiles/basalt_corner.png",
        TileKind::Slime => "tiles/slime_corner.png",
        TileKind::Salt => "tiles/salt_corner.png",
        TileKind::Glowstone => "tiles/glowstone_corner.png",
        TileKind::Magma | TileKind::HeatSource => "tiles/magma_corner.png",
        TileKind::Water => "tiles/water_corner.png",
        TileKind::PollutedWater => "tiles/polluted_corner.png",
        TileKind::BrineWater => "tiles/brine_corner.png",
        _ => "tiles/corner_transition.png",
    }
}

/// Marker for terrain mesh entities.
#[derive(Component)]
pub struct TerrainMesh;

/// Visual kind ids stored in the tile map. Water kinds share one id because
/// their colour comes from the tint map.
const WATER_ID: u8 = 0;
const AIR_ID: u8 = 255;

fn visual_id(kind: TileKind) -> u8 {
    match kind {
        TileKind::Air => AIR_ID,
        k if k.is_water() => WATER_ID,
        k => k as u8,
    }
}

/// World-sized maps shared by all terrain materials, plus the CPU side of the
/// light map. Presentation only: nothing here is read by the simulation.
#[derive(Resource, Default)]
pub struct TerrainMaps {
    pub(crate) light: Handle<Image>,
    materials: Vec<Handle<TerrainMaterial>>,
    /// Colour of the water, as drawn and as it is without plankton.
    tint: Handle<Image>,
    clear: Vec<u8>,
    next_bloom: f32,
    /// Static light from magma, heat sources and glowstone.
    glow: Vec<Vec3>,
    /// Currently displayed light, eased towards the simulated value.
    pub(crate) shown: Vec<Vec4>,
    next_update: f32,
    /// Bumped on every upload so that dependants can refresh.
    pub(crate) uploads: u32,
}

impl TerrainMaps {
    /// Uniform neutral light, for previews without a world.
    pub fn even(images: &mut Assets<Image>) -> Self {
        // Square-root encoding of 1.0 on a 0..2 range.
        let image = Image::new_fill(
            Extent3d::default(),
            TextureDimension::D2,
            &[180, 180, 180, 255],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        );
        Self {
            light: images.add(image),
            ..default()
        }
    }
}

/// Seconds of real time between two looks at the plankton.
const BLOOM_INTERVAL: f32 = 0.5;
/// Plankton in a tile, in units of nutrients, that colours its water halfway. The
/// kind that lives on light, then the kind that lives on vent gas. Seas hold up to
/// about 0.13 of the first near the surface and 0.6 of the second at vents.
pub(crate) const BLOOM: [f32; 2] = [0.08, 0.25];
/// Seconds of real time between light map uploads.
const LIGHT_INTERVAL: f32 = 0.066;

/// Build one mesh per tile kind. The meshes cover their tiles plus a one-tile
/// margin; the shader trims them to a smooth shared contour.
pub fn spawn_terrain_meshes(
    commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<TerrainMaterial>>,
    images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
) {
    spawn_terrain_meshes_impl(
        commands,
        meshes,
        materials,
        images,
        asset_server,
        settings,
        grid,
    );
}

/// Despawn existing terrain meshes, then rebuild them from the current grid.
/// Called after the debug tile creator modifies tiles.
pub(crate) fn rebuild_terrain_meshes(
    mut commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<TerrainMaterial>>,
    images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    existing: Query<Entity, With<TerrainMesh>>,
    mut dirty: ResMut<crate::state::TerrainMeshDirty>,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;

    for entity in existing.iter() {
        commands.entity(entity).despawn();
    }
    spawn_terrain_meshes_impl(
        commands,
        meshes,
        materials,
        images,
        asset_server,
        settings,
        grid,
    );
}

fn map_image(grid: &WorldGrid, data: Vec<u8>, format: TextureFormat) -> Image {
    Image::new(
        Extent3d {
            width: grid.width as u32,
            height: grid.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::default(),
    )
}

fn spawn_terrain_meshes_impl(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
) {
    let world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let cells = grid.width * grid.height;
    let ids: Vec<u8> = (0..cells)
        .map(|i| visual_id(grid.tile(i % grid.width, i / grid.width).kind))
        .collect();
    let tiles = images.add(map_image(&grid, ids.clone(), TextureFormat::R8Uint));
    let clear = water_tint(&grid);
    let tint = images.add(map_image(
        &grid,
        clear.clone(),
        TextureFormat::Rgba8UnormSrgb,
    ));
    let light = images.add(map_image(
        &grid,
        vec![0; cells * 4],
        TextureFormat::Rgba8Unorm,
    ));

    let mut handles = Vec::new();
    for (layer, kind) in TEXTURED_TILE_KINDS.into_iter().enumerate() {
        let id = visual_id(kind);
        // The Water entry draws every water kind.
        if id == WATER_ID && kind != TileKind::Water {
            continue;
        }
        let Some(mesh) = build_kind_mesh(&ids, grid.width, grid.height, id, world) else {
            continue;
        };
        let paths = tile_texture_paths(kind);
        let variant = (settings.simulation.seed as usize).wrapping_add(id as usize) % paths.len();
        let texture = asset_server.load_with_settings::<Image, ImageLoaderSettings>(
            paths[variant],
            |settings| {
                settings
                    .sampler
                    .get_or_init_descriptor()
                    .set_address_mode(ImageAddressMode::Repeat);
            },
        );
        let color = match kind {
            TileKind::Insulation => Color::srgb(0.45, 0.42, 0.38), // darker stone tint
            TileKind::HeatSource => Color::srgb(1.0, 0.55, 0.15),  // bright orange tint
            TileKind::HeatSink => Color::srgb(0.35, 0.75, 1.0),    // icy blue tint
            _ => Color::WHITE,
        };
        let style = match kind {
            TileKind::Coral => 1.0,
            TileKind::Sand | TileKind::Dirt => 2.0,
            TileKind::Magma | TileKind::HeatSource => 3.0,
            TileKind::Glowstone => 4.0,
            TileKind::Ice | TileKind::Salt | TileKind::HeatSink => 5.0,
            TileKind::Slime => 6.0,
            _ => 0.0,
        };
        let emission = match kind {
            TileKind::Magma | TileKind::HeatSource => 1.0,
            TileKind::Glowstone => 0.55,
            _ => 0.0,
        };
        let material = materials.add(TerrainMaterial {
            color: color.to_linear(),
            info: Vec4::new(id as f32, style, emission, 0.0),
            texture,
            tiles: tiles.clone(),
            tint: tint.clone(),
            light: light.clone(),
        });
        handles.push(material.clone());
        // Water lies under everything else, so solid edges blend onto it.
        let z = if id == WATER_ID {
            WATER_Z
        } else {
            ROCK_Z + layer as f32 * 0.0001
        };
        commands.spawn((
            TerrainMesh,
            Mesh2d(meshes.add(mesh)),
            MeshMaterial2d(material),
            Transform::from_xyz(0.0, 0.0, z),
            DespawnOnExit(AppState::InGame),
        ));
    }
    commands.insert_resource(TerrainMaps {
        light,
        materials: handles,
        tint,
        clear,
        next_bloom: 0.0,
        glow: glow_field(&grid),
        shown: Vec::new(),
        next_update: 0.0,
        uploads: 0,
    });
}

/// Quads for every tile whose 3x3 neighbourhood contains `id`, the full reach
/// of the shader's contour kernel. UVs are tile coordinates.
fn build_kind_mesh(ids: &[u8], w: usize, h: usize, id: u8, world: Vec2) -> Option<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let near = (y.saturating_sub(1)..(y + 2).min(h))
                .any(|ny| (x.saturating_sub(1)..(x + 2).min(w)).any(|nx| ids[ny * w + nx] == id));
            if !near {
                continue;
            }
            let first = positions.len() as u32;
            for (cx, cy) in [(x, y + 1), (x + 1, y + 1), (x + 1, y), (x, y)] {
                let uv = Vec2::new(cx as f32, cy as f32);
                let pos = uv / Vec2::new(w as f32, h as f32) * world - world * 0.5;
                positions.push([pos.x, -pos.y, 0.0]);
                uvs.push([uv.x, uv.y]);
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    if positions.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 0.0, 1.0]; positions.len()],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(bevy::mesh::Indices::U32(indices));
    Some(mesh)
}

/// Combine every cell with its already-visited neighbours in two raster
/// sweeps. One pair of sweeps carries a value across the whole open map.
fn sweep<T: Copy>(w: usize, h: usize, field: &mut [T], join: impl Fn(usize, T, T) -> T) {
    for i in 0..w * h {
        if i % w > 0 {
            field[i] = join(i, field[i], field[i - 1]);
        }
        if i >= w {
            field[i] = join(i, field[i], field[i - w]);
        }
    }
    for i in (0..w * h).rev() {
        if i % w + 1 < w {
            field[i] = join(i, field[i], field[i + 1]);
        }
        if i + w < w * h {
            field[i] = join(i, field[i], field[i + w]);
        }
    }
}

/// 3x3 tent blur with clamped edges.
fn blur<T>(w: usize, h: usize, field: &[T]) -> Vec<T>
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Mul<f32, Output = T>,
{
    let pass =
        |src: &[T], step: usize, first: &dyn Fn(usize) -> bool, last: &dyn Fn(usize) -> bool| {
            (0..w * h)
                .map(|i| {
                    let a = if first(i) { src[i] } else { src[i - step] };
                    let b = if last(i) { src[i] } else { src[i + step] };
                    src[i] * 0.5 + (a + b) * 0.25
                })
                .collect::<Vec<T>>()
        };
    let rows = pass(field, 1, &|i| i % w == 0, &|i| i % w + 1 == w);
    pass(&rows, w, &|i| i < w, &|i| i + w >= w * h)
}

/// Water colour for every tile. Solids inherit the nearest water colour so
/// filtering never pulls a foreign colour into the shoreline.
fn water_tint(grid: &WorldGrid) -> Vec<u8> {
    let (w, h) = (grid.width, grid.height);
    let mut field: Vec<(f32, Vec3)> = (0..w * h)
        .map(|i| {
            let tile = grid.tile(i % w, i / w);
            if !tile.kind.is_water() {
                return (f32::MAX, Vec3::new(0.06, 0.30, 0.44));
            }
            let (r, g, b) = match tile.biome {
                Biome::SunlitShallows => (0.07, 0.49, 0.56),
                Biome::OpenOcean => (0.06, 0.30, 0.44),
                Biome::CoralReef => (0.04, 0.42, 0.47),
                Biome::KelpForest => (0.08, 0.34, 0.30),
                Biome::HydrothermalVent => (0.19, 0.16, 0.22),
                Biome::AbyssalPlain => (0.06, 0.12, 0.24),
                Biome::FrozenSea => (0.21, 0.42, 0.57),
                Biome::SlimeBiome => (0.20, 0.32, 0.17),
                Biome::SaltFlats => (0.19, 0.26, 0.43),
                Biome::FossilCave => (0.15, 0.18, 0.25),
            };
            let base = Vec3::new(r, g, b);
            let color = match tile.kind {
                TileKind::PollutedWater => base.lerp(Vec3::new(0.24, 0.33, 0.12), 0.6),
                TileKind::BrineWater => base.lerp(Vec3::new(0.30, 0.50, 0.56), 0.45),
                _ => base,
            };
            (0.0, color)
        })
        .collect();
    sweep(w, h, &mut field, |_, own, other| {
        if other.0 + 1.0 < own.0 {
            (other.0 + 1.0, other.1)
        } else {
            own
        }
    });
    let mut inside: Vec<f32> = (0..w * h)
        .map(|i| {
            if is_opaque(grid.tile(i % w, i / w).kind) {
                f32::MAX
            } else {
                0.0
            }
        })
        .collect();
    sweep(w, h, &mut inside, |_, own, other| own.min(other + 1.0));
    let inside = blur(
        w,
        h,
        &inside.iter().map(|d| d.min(15.0)).collect::<Vec<_>>(),
    );
    let mut colors: Vec<Vec3> = field.into_iter().map(|(_, c)| c).collect();
    for _ in 0..4 {
        colors = blur(w, h, &colors);
    }
    colors
        .iter()
        .zip(&inside)
        .flat_map(|(c, depth)| {
            let [r, g, b] = (*c * 255.0).to_array().map(|v| v.round() as u8);
            [r, g, b, (depth * 16.0).round() as u8]
        })
        .collect()
}

/// Water coloured by the life in it: green where it lives on light, milky where
/// it lives on vent gas.
fn bloom_tint(grid: &WorldGrid, clear: &[u8], plankton: &crate::plankton::Plankton) -> Vec<u8> {
    let (w, h) = (grid.width, grid.height);
    let mut rich: Vec<Vec2> = plankton
        .living
        .iter()
        .map(|v| Vec2::from_array(*v) / Vec2::from_array(BLOOM))
        .collect();
    // Solids take the richness beside them, so that no clear line follows the shore.
    sweep(w, h, &mut rich, |i, own, other| {
        if is_opaque(grid.tile(i % w, i / w).kind) {
            own.max(other * 0.8)
        } else {
            own
        }
    });
    clear
        .as_chunks::<4>()
        .0
        .iter()
        .zip(blur(w, h, &rich))
        .flat_map(|(old, rich)| {
            let all = rich.x + rich.y;
            if all < 1e-4 {
                return [old[0], old[1], old[2], old[3]];
            }
            let life =
                (Vec3::new(0.15, 0.46, 0.13) * rich.x + Vec3::new(0.52, 0.55, 0.50) * rich.y) / all;
            let water = Vec3::new(old[0].into(), old[1].into(), old[2].into()) / 255.0;
            let [r, g, b] = (water.lerp(life, 0.85 * all / (all + 1.0)) * 255.0)
                .to_array()
                .map(|v| v.round() as u8);
            [r, g, b, old[3]]
        })
        .collect()
}

/// Static coloured light spreading from luminous tiles.
fn glow_field(grid: &WorldGrid) -> Vec<Vec3> {
    let (w, h) = (grid.width, grid.height);
    let mut field: Vec<Vec3> = (0..w * h)
        .map(|i| match grid.tile(i % w, i / w).kind {
            TileKind::Magma | TileKind::HeatSource => Vec3::new(1.35, 0.42, 0.10),
            TileKind::Glowstone => Vec3::new(0.10, 0.46, 0.52),
            _ => Vec3::ZERO,
        })
        .collect();
    sweep(w, h, &mut field, |i, own, other| {
        let clear = !is_opaque(grid.tile(i % w, i / w).kind);
        own.max(other * if clear { 0.84 } else { 0.62 })
    });
    blur(w, h, &blur(w, h, &field))
}

fn is_opaque(kind: TileKind) -> bool {
    kind.is_solid()
}

/// Turn the simulated light grid into display light: exposure for deep water,
/// a readable ambient floor, soft penetration into rock and static glow.
fn display_light(grid: &WorldGrid, light: &LightGrid, glow: &[Vec3], elapsed: f32) -> Vec<Vec4> {
    let (w, h) = (grid.width, grid.height);
    let phase = (elapsed / crate::world::DAY_LENGTH + 1.0 / 12.0) * std::f32::consts::TAU;
    let day = (phase.sin() * 2.0).clamp(0.0, 1.0);
    let mut direct: Vec<f32> = light
        .levels
        .iter()
        .map(|level| {
            // Visible bands only. The square root lifts deep water into range.
            let visible = level.spectrum.bands[1..5].iter().sum::<f32>() * 0.25;
            visible.max(0.0).sqrt()
        })
        .collect();
    // At night the grid also assigns starlight inside rock. Start solids dark
    // so that they always receive light through their surface.
    for (i, value) in direct.iter_mut().enumerate() {
        if is_opaque(grid.tile(i % w, i / w).kind) {
            *value = 0.0;
        }
    }
    sweep(w, h, &mut direct, |i, own, other| {
        let clear = !is_opaque(grid.tile(i % w, i / w).kind);
        own.max(other * if clear { 0.90 } else { 0.74 })
    });
    let direct = blur(w, h, &blur(w, h, &direct));
    (0..w * h)
        .map(|i| {
            let depth = (i / w) as f32 / h as f32;
            let ambient = Vec3::new(0.34, 0.40, 0.48) * (0.55 + 0.45 * day) * (1.0 - 0.45 * depth);
            let absorbed = Vec3::ONE.lerp(Vec3::new(0.55, 0.85, 1.0), depth);
            let sun = Vec3::new(0.86, 0.83, 0.74) * absorbed * direct[i];
            (ambient + sun + glow[i]).extend(direct[i] * day)
        })
        .collect()
}

/// Refresh the light map from the simulation's light grid. Runs on real time
/// and only reads simulation state.
pub fn update_terrain_light(
    time: Res<Time<Real>>,
    maps: Option<ResMut<TerrainMaps>>,
    grid: Option<Res<WorldGrid>>,
    light_grid: Option<Res<LightGrid>>,
    stats: Option<Res<crate::state::SimStats>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    let (Some(mut maps), Some(grid)) = (maps, grid) else {
        return;
    };
    let now = time.elapsed_secs();
    let first = maps.shown.is_empty();
    if maps.glow.len() != grid.width * grid.height || (!first && now < maps.next_update) {
        return;
    }
    if let Some(plankton) = &grid.plankton
        && now >= maps.next_bloom
    {
        maps.next_bloom = now + BLOOM_INTERVAL;
        if let Some(image) = images.get_mut(&maps.tint) {
            image.data = Some(bloom_tint(&grid, &maps.clear, plankton));
        }
        for handle in &maps.materials {
            materials.get_mut(handle);
        }
    }
    maps.next_update = now + LIGHT_INTERVAL;
    let elapsed = stats.map_or(0.0, |s| s.elapsed);
    // Worlds open paused, before the simulation has filled its grid.
    let ready = light_grid.filter(|light| {
        light.levels.len() == maps.glow.len()
            && light.levels.iter().any(|l| l.spectrum.bands[1] > 0.0)
    });
    let target = match ready {
        Some(light) => display_light(&grid, &light, &maps.glow, elapsed),
        None => {
            let mut light = LightGrid::new(grid.width, grid.height);
            crate::world::march_light(&mut light, &grid, elapsed);
            display_light(&grid, &light, &maps.glow, elapsed)
        }
    };
    if first {
        maps.shown = target;
    } else {
        let mut change = 0.0f32;
        for (shown, target) in maps.shown.iter_mut().zip(target) {
            let step = (target - *shown) * 0.12;
            change = change.max(step.abs().max_element());
            *shown += step;
        }
        // Skip the upload while paused or steady.
        if change < 0.0004 {
            return;
        }
    }
    let bytes: Vec<u8> = maps
        .shown
        .iter()
        .flat_map(|v| {
            let c = (v.truncate() * 0.5).clamp(Vec3::ZERO, Vec3::ONE);
            [c.x.sqrt(), c.y.sqrt(), c.z.sqrt(), v.w.clamp(0.0, 1.0)]
                .map(|v| (v * 255.0).round() as u8)
        })
        .collect();
    maps.uploads = maps.uploads.wrapping_add(1);
    if let Some(image) = images.get_mut(&maps.light) {
        image.data = Some(bytes);
    }
    // Bind groups keep the previous texture until their material changes.
    for handle in &maps.materials {
        materials.get_mut(handle);
    }
}

/// Marker for a drifting particle (bubble, plankton, sediment).
#[derive(Component, Debug, Clone, Copy)]
pub struct DriftParticle {
    /// Drift velocity in world units per second.
    pub velocity: Vec2,
    /// Particle type: 0=bubble, 1=plankton, 2=sediment.
    #[allow(dead_code)]
    pub kind: u8,
}

/// Spawn pooled drift particles across the world (P3-4).
/// Bubbles rise, sediment falls, plankton drifts slowly.
pub(crate) fn spawn_drift_particles(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
) {
    let bubble_tex: Handle<Image> = asset_server.load("particles/bubble.png");
    let plankton_tex: Handle<Image> = asset_server.load("particles/plankton.png");
    let sediment_tex: Handle<Image> = asset_server.load("particles/sediment.png");

    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    let half_w = world_w * 0.5;
    let half_h = world_h * 0.5;

    let mut rng = rand::rngs::StdRng::seed_from_u64(settings.simulation.seed ^ 0xD12F_7174);
    const PARTICLE_COUNT: usize = 200;

    for _ in 0..PARTICLE_COUNT {
        // Find a water tile for the particle.
        let tx = rng.random_range(0..grid.width);
        let ty = rng.random_range(0..grid.height);
        let tile = grid.tile(tx, ty);
        if !tile.kind.is_water() {
            continue;
        }
        let pos = Vec2::new(
            (tx as f32 + 0.5) * (world_w / grid.width as f32) - half_w,
            half_h - (ty as f32 + 0.5) * (world_h / grid.height as f32),
        );
        let kind = rng.random_range(0u8..3);
        let (tex, vel, size) = match kind {
            0 => (
                bubble_tex.clone(),
                Vec2::new(
                    (rng.random::<f32>() - 0.5) * 5.0,
                    15.0 + rng.random::<f32>() * 10.0,
                ),
                2.0 + rng.random::<f32>() * 2.0,
            ),
            1 => (
                plankton_tex.clone(),
                Vec2::new(
                    (rng.random::<f32>() - 0.5) * 3.0,
                    (rng.random::<f32>() - 0.5) * 3.0,
                ),
                1.5 + rng.random::<f32>() * 1.5,
            ),
            _ => (
                sediment_tex.clone(),
                Vec2::new(
                    (rng.random::<f32>() - 0.5) * 2.0,
                    -3.0 - rng.random::<f32>() * 2.0,
                ),
                1.0 + rng.random::<f32>() * 1.0,
            ),
        };
        let color = match kind {
            0 => Color::srgba(0.8, 0.9, 1.0, 0.3),
            1 => Color::srgba(0.6, 0.8, 0.5, 0.4),
            _ => Color::srgba(0.5, 0.4, 0.3, 0.3),
        };
        commands.spawn((
            DriftParticle {
                velocity: vel,
                kind,
            },
            Sprite {
                image: tex,
                color,
                custom_size: Some(Vec2::splat(size)),
                ..default()
            },
            Transform::from_translation(pos.extend(ADRIFT_Z)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Update drift particle positions and wrap them within the world bounds.
pub(crate) fn drift_particle_system(
    time: Res<Time>,
    settings: Res<Settings>,
    currents: Option<Res<crate::currents::Currents>>,
    mut query: Query<(&DriftParticle, &mut Transform)>,
) {
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    let half_w = world_w * 0.5;
    let half_h = world_h * 0.5;
    let dt = time.delta_secs();

    for (particle, mut transform) in query.iter_mut() {
        let water = currents.as_ref().map_or(Vec2::ZERO, |c| {
            c.at(
                transform.translation.truncate(),
                Vec2::new(world_w, world_h),
            )
        });
        transform.translation += ((particle.velocity + water) * dt).extend(0.0);

        // Wrap around world bounds.
        if transform.translation.x > half_w {
            transform.translation.x = -half_w;
        } else if transform.translation.x < -half_w {
            transform.translation.x = half_w;
        }
        if transform.translation.y > half_h {
            transform.translation.y = -half_h;
        } else if transform.translation.y < -half_h {
            transform.translation.y = half_h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn every_textured_tile_kind_has_complete_runtime_assets() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for kind in TEXTURED_TILE_KINDS {
            let variants = tile_texture_paths(kind);
            assert_eq!(variants.len(), 3, "{kind:?}");
            for path in variants {
                assert!(root.join(path).exists(), "{kind:?}: {path}");
            }
            assert!(root.join(tile_edge_texture_path(kind)).exists(), "{kind:?}");
            assert!(
                root.join(tile_corner_texture_path(kind)).exists(),
                "{kind:?}"
            );
        }
    }

    fn positions(mesh: &Mesh) -> &[[f32; 3]] {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v,
            _ => panic!("expected positions"),
        }
    }

    #[test]
    fn kind_mesh_covers_the_contour_margin_and_stays_inside_the_world() {
        let mut ids = vec![WATER_ID; 25];
        ids[12] = 2;
        let world = Vec2::splat(100.0);
        let mesh = build_kind_mesh(&ids, 5, 5, 2, world).unwrap();
        assert_eq!(positions(&mesh).len(), 9 * 4);
        ids[12] = WATER_ID;
        ids[0] = 2;
        let corner = build_kind_mesh(&ids, 5, 5, 2, world).unwrap();
        assert_eq!(positions(&corner).len(), 4 * 4);
        assert!(
            positions(&corner)
                .iter()
                .all(|p| p[0] >= -50.0 && p[1] <= 50.0)
        );
        assert!(build_kind_mesh(&ids, 5, 5, 9, world).is_none());
    }

    #[test]
    fn plankton_colours_only_the_water_it_lives_in() {
        use crate::{first_sea::Shape, plankton::Plankton, world_gen::Map};
        let map = Map::FirstSea(Shape::Volcano);
        let grid = map.generate(42, map.width(120), 120);
        let (w, h, tiles) = grid.export_tiles();
        let clear = water_tint(&grid);
        let mut plankton = Plankton::barren(w * h);
        assert!(bloom_tint(&grid, &clear, &plankton) == clear);
        let wet = |i: usize| tiles[i].kind.is_water();
        let at = (0..w * h)
            .find(|i| i / w > 30 && [i - 2, i - 1, *i, i + 1, i + 2].into_iter().all(wet))
            .unwrap();
        let green = |tint: &[u8]| i32::from(tint[at * 4 + 1]) - i32::from(tint[at * 4 + 2]);
        plankton.living[at] = [2.0, 0.0];
        let rich = bloom_tint(&grid, &clear, &plankton);
        assert!(green(&rich) > green(&clear) + 20);
        // Depth is kept, and water farther away stays clear.
        let depth = |tint: &[u8]| tint.iter().skip(3).step_by(4).copied().collect::<Vec<_>>();
        assert!(depth(&rich) == depth(&clear));
        assert!(rich[..(at - 4 * w) * 4] == clear[..(at - 4 * w) * 4]);
    }

    #[test]
    fn display_light_fades_into_rock_and_keeps_caves_readable() {
        let mut grid = WorldGrid::new(24, 40);
        for y in 0..40 {
            for x in 0..24 {
                grid.tile_mut(x, y).kind = if y < 20 {
                    TileKind::Water
                } else {
                    TileKind::Stone
                };
            }
        }
        let mut light = LightGrid::new(24, 40);
        let noon = crate::world::DAY_LENGTH / 6.0;
        crate::world::march_light(&mut light, &grid, noon);
        let glow = glow_field(&grid);
        let shown = display_light(&grid, &light, &glow, noon);
        let at = |y: usize| shown[y * 24 + 12];
        assert!(at(2).x > at(18).x, "water darkens with depth");
        assert!(at(20).x > at(30).x, "rock darkens away from its surface");
        assert!(at(39).x > 0.1, "deep rock keeps an ambient floor");
        let night = display_light(&grid, &light, &glow, crate::world::DAY_LENGTH * 0.66);
        assert_eq!(night[2 * 24 + 12].w, 0.0, "no sun shafts at night");
    }

    #[test]
    fn luminous_tiles_light_their_surroundings() {
        let mut grid = WorldGrid::new(21, 21);
        for y in 0..21 {
            for x in 0..21 {
                grid.tile_mut(x, y).kind = TileKind::Water;
            }
        }
        grid.tile_mut(10, 10).kind = TileKind::Magma;
        let glow = glow_field(&grid);
        let near = glow[10 * 21 + 12];
        assert!(near.x > glow[10 * 21 + 18].x && near.x > near.z);
    }
}

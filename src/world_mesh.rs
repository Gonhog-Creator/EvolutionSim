#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::image::{ImageAddressMode, ImageLoaderSettings};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::sprite_render::{AlphaMode2d, Material2d};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::collections::VecDeque;

use crate::biomes::Biome;
use crate::config::Settings;
use crate::state::AppState;
use crate::world::{TileKind, WorldGrid};

/// Custom terrain material that multiplies the texture by vertex color
/// (which carries AO / depth shading) and a uniform tint.
#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
pub struct TerrainMaterial {
    #[uniform(0)]
    pub color: LinearRgba,
    #[texture(1)]
    #[sampler(2)]
    pub texture: Handle<Image>,
}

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

/// Build and spawn all terrain meshes for every non-Air tile kind.
/// Each tile is a perfect square quad; the visual edge detail comes from
/// the seamless texture, not from vertex deformation.
pub fn spawn_terrain_meshes(
    commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<TerrainMaterial>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
) {
    spawn_terrain_meshes_impl(commands, meshes, materials, asset_server, settings, grid);
}

/// Despawn existing terrain meshes and edge overlays, then rebuild them from
/// the current grid. Called after the debug tile creator modifies tiles.
pub(crate) fn rebuild_terrain_meshes(
    mut commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<TerrainMaterial>>,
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
    spawn_terrain_meshes_impl(commands, meshes, materials, asset_server, settings, grid);
}

fn spawn_terrain_meshes_impl(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
) {
    let w = grid.width;
    let h = grid.height;
    let world_width = settings.simulation.world_width;
    let world_height = settings.simulation.world_height;
    let tile_w = world_width / w as f32;
    let tile_h = world_height / h as f32;
    let half_w = world_width / 2.0;
    let half_h = world_height / 2.0;

    let mut rng = StdRng::seed_from_u64(settings.simulation.seed ^ 0x7E55_E1FE);

    for kind in TEXTURED_TILE_KINDS {
        let texture_paths = tile_texture_paths(kind);

        let regions = extract_regions(&grid, kind);
        if regions.is_empty() {
            continue;
        }

        let texture_handles: Vec<Handle<Image>> = texture_paths
            .iter()
            .map(|path| {
                asset_server.load_with_settings::<Image, ImageLoaderSettings>(*path, |settings| {
                    settings
                        .sampler
                        .get_or_init_descriptor()
                        .set_address_mode(ImageAddressMode::Repeat);
                })
            })
            .collect();
        // Fluid tiles sit behind solids.
        let z = if kind.is_fluid() { 0.005 } else { 0.01 };

        for region in regions {
            let mesh = build_region_mesh(&region, &grid, tile_w, tile_h, half_w, half_h, &mut rng);
            let mesh_handle = meshes.add(mesh);

            // Pick a random variant texture for this region.
            let variant_idx = rng.random_range(0..texture_handles.len());
            let texture_handle = &texture_handles[variant_idx];

            let mat_color = if kind == TileKind::Insulation {
                Color::srgba(0.45, 0.42, 0.38, 1.0) // darker stone tint
            } else if kind == TileKind::HeatSource {
                Color::srgba(1.0, 0.55, 0.15, 1.0) // bright orange tint
            } else if kind == TileKind::HeatSink {
                Color::srgba(0.35, 0.75, 1.0, 1.0) // icy blue tint
            } else if kind.is_water() {
                let (r, g, b) = match region.biome {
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
                Color::srgba(r, g, b, 0.85)
            } else {
                Color::WHITE
            };
            let material = materials.add(TerrainMaterial {
                color: mat_color.to_linear(),
                texture: texture_handle.clone(),
            });

            commands.spawn((
                TerrainMesh,
                Mesh2d(mesh_handle),
                MeshMaterial2d(material),
                Transform::from_xyz(0.0, 0.0, z),
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
}

/// A connected region of tiles of the same kind.
struct Region {
    tiles: Vec<(usize, usize)>,
    #[allow(dead_code)]
    biome: Biome,
}

/// Extract connected regions of a given tile kind using 4-way flood fill.
fn extract_regions(grid: &WorldGrid, kind: TileKind) -> Vec<Region> {
    let w = grid.width;
    let h = grid.height;
    let mut visited = vec![false; w * h];
    let mut regions = Vec::new();

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if visited[idx] || grid.tile(x, y).kind != kind {
                continue;
            }

            let mut tiles = Vec::new();
            let biome = grid.tile(x, y).biome;
            let mut queue = VecDeque::new();
            queue.push_back((x, y));
            visited[idx] = true;

            while let Some((cx, cy)) = queue.pop_front() {
                tiles.push((cx, cy));
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = (cx as i32 + dx) as usize;
                    let ny = (cy as i32 + dy) as usize;
                    if nx < w && ny < h {
                        let nidx = ny * w + nx;
                        if !visited[nidx]
                            && grid.tile(nx, ny).kind == kind
                            && grid.tile(nx, ny).biome == biome
                        {
                            visited[nidx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }

            regions.push(Region { tiles, biome });
        }
    }

    regions
}

/// Build a mesh for a region with UV-mapped seamless texture.
/// Each tile is a perfect square quad; UVs are tile-coordinate based
/// so adjacent tiles line up seamlessly.  Vertex colors carry per-tile
/// ambient occlusion: tiles bordering water get a darker rim, and tiles
/// deeper inside a solid mass get slightly darker.
fn build_region_mesh(
    region: &Region,
    grid: &WorldGrid,
    tile_w: f32,
    tile_h: f32,
    half_w: f32,
    half_h: f32,
    rng: &mut StdRng,
) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();

    let uv_offset_x = rng.random::<f32>();
    let uv_offset_y = rng.random::<f32>();
    // P3-1: 512px textures cover 8x8 tiles at uv_per_tile = 0.125, so the
    // visible tiling period is at least 8 tiles wide (style guide spec).
    let uv_per_tile = 0.125;

    // One compact style id per region. No separate edge or water entities.
    let (x, y) = region.tiles[0];
    let kind = grid.tile(x, y).kind;
    let code = |kind| match kind {
        TileKind::Coral => 1,
        TileKind::Sand | TileKind::Dirt => 2,
        TileKind::Magma | TileKind::HeatSource => 3,
        TileKind::Glowstone => 4,
        TileKind::Ice | TileKind::Salt | TileKind::HeatSink => 5,
        TileKind::Slime => 6,
        _ => 0,
    };

    let style = code(kind);
    for (tx, ty) in &region.tiles {
        let tx = *tx as f32;
        let ty = *ty as f32;

        // World position of this tile's centre.
        let wx = (tx + 0.5) * tile_w - half_w;
        let wy = half_h - (ty + 0.5) * tile_h;
        let half_tw = tile_w * 0.5;
        let half_th = tile_h * 0.5;

        // Four corners of the tile quad.
        let bl = [wx - half_tw, wy - half_th];
        let br = [wx + half_tw, wy - half_th];
        let tr = [wx + half_tw, wy + half_th];
        let tl = [wx - half_tw, wy + half_th];

        // UVs are driven by tile coordinates.
        let base_u = tx * uv_per_tile + uv_offset_x;
        let base_v = ty * uv_per_tile + uv_offset_y;

        let u_bl = base_u;
        let v_bl = base_v + uv_per_tile;
        let u_br = base_u + uv_per_tile;
        let v_br = base_v + uv_per_tile;
        let u_tr = base_u + uv_per_tile;
        let v_tr = base_v;
        let u_tl = base_u;
        let v_tl = base_v;

        // P3-2: Compute per-vertex AO. Count solid neighbors (including
        // this region's tiles) around each vertex corner. Vertices on the
        // boundary between solid and water get darker.
        let itx = tx as i32;
        let ity = ty as i32;
        let is_solid = |x: i32, y: i32| -> bool {
            if x < 0 || y < 0 || x >= grid.width as i32 || y >= grid.height as i32 {
                return true; // out of bounds counts as solid (border)
            }
            !grid.tile(x as usize, y as usize).kind.is_water()
        };
        // Count solid neighbors in 4 directions for depth-based darkening.
        let solid_neighbors = [
            is_solid(itx + 1, ity),
            is_solid(itx - 1, ity),
            is_solid(itx, ity + 1),
            is_solid(itx, ity - 1),
        ]
        .iter()
        .filter(|&&s| s)
        .count();
        // Depth factor: tiles fully surrounded by solid are slightly darker.
        let depth_factor = 1.0 - 0.06 * solid_neighbors as f32 / 4.0;

        // Per-vertex AO: each vertex corner checks the 4 tiles sharing it.
        // More water neighbors = brighter (exposed), more solid = darker.
        let vertex_ao = |vx: i32, vy: i32| -> f32 {
            // vx, vy are the tile coords of the bottom-left tile sharing this vertex.
            let water_count = [
                is_solid(vx, vy),
                is_solid(vx + 1, vy),
                is_solid(vx, vy + 1),
                is_solid(vx + 1, vy + 1),
            ]
            .iter()
            .filter(|&&s| !s)
            .count();
            // More water neighbors = more exposed = brighter.
            // 0 water = fully enclosed = darkest.
            let ao = 0.82 + 0.18 * water_count as f32 / 4.0;
            ao * depth_factor
        };

        // Grid y increases downward. Share AO across adjoining corners.
        let ao_bl = vertex_ao(itx - 1, ity);
        let ao_br = vertex_ao(itx, ity);
        let ao_tr = vertex_ao(itx, ity - 1);
        let ao_tl = vertex_ao(itx - 1, ity - 1);
        let mut mask = 0;
        for (bit, x, y) in [
            (1, itx - 1, ity),
            (2, itx + 1, ity),
            (4, itx, ity - 1),
            (8, itx, ity + 1),
        ] {
            if x >= 0 && y >= 0 && x < grid.width as i32 && y < grid.height as i32 {
                let other = grid.tile(x as usize, y as usize).kind;
                if other != kind && !(kind.is_water() && other.is_water()) {
                    let neighbor = if other.is_water() { 7 } else { code(other) };
                    mask |= bit | (neighbor << (7 + 3 * (bit as u32).trailing_zeros()));
                }
            }
        }
        // Match terrain.wgsl: ambient light, local tile UV, style/edge flags.
        let c = |ao: f32, u: f32, v: f32| -> [f32; 4] {
            let depth = (ty + v) / grid.height as f32;
            [ao * (1.0 - 0.38 * depth), u, v, (16 * style + mask) as f32]
        };

        // Triangle 1: BL, BR, TR
        positions.push([bl[0], bl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_bl, v_bl]);
        colors.push(c(ao_bl, 0., 1.));
        positions.push([br[0], br[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_br, v_br]);
        colors.push(c(ao_br, 1., 1.));
        positions.push([tr[0], tr[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_tr, v_tr]);
        colors.push(c(ao_tr, 1., 0.));
        // Triangle 2: BL, TR, TL
        positions.push([bl[0], bl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_bl, v_bl]);
        colors.push(c(ao_bl, 0., 1.));
        positions.push([tr[0], tr[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_tr, v_tr]);
        colors.push(c(ao_tr, 1., 0.));
        positions.push([tl[0], tl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([u_tl, v_tl]);
        colors.push(c(ao_tl, 0., 0.));
    }

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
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
            Transform::from_translation(pos.extend(0.02)),
            DespawnOnExit(AppState::InGame),
        ));
    }
}

/// Update drift particle positions and wrap them within the world bounds.
pub(crate) fn drift_particle_system(
    time: Res<Time>,
    settings: Res<Settings>,
    mut query: Query<(&DriftParticle, &mut Transform)>,
) {
    let world_w = settings.simulation.world_width;
    let world_h = settings.simulation.world_height;
    let half_w = world_w * 0.5;
    let half_h = world_h * 0.5;
    let dt = time.delta_secs();

    for (particle, mut transform) in query.iter_mut() {
        transform.translation.x += particle.velocity.x * dt;
        transform.translation.y += particle.velocity.y * dt;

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

    #[test]
    fn fluid_regions_are_split_at_biome_boundaries() {
        let mut grid = WorldGrid::new(2, 11);
        grid.tile_mut(0, 10).kind = TileKind::Water;
        grid.tile_mut(0, 10).biome = Biome::SunlitShallows;
        grid.tile_mut(1, 10).kind = TileKind::Water;
        grid.tile_mut(1, 10).biome = Biome::AbyssalPlain;
        let regions = extract_regions(&grid, TileKind::Water);
        assert_eq!(regions.len(), 2);
        assert_ne!(regions[0].biome, regions[1].biome);
    }

    #[test]
    fn region_mesh_preserves_repeating_uv_coordinates() {
        let region = Region {
            tiles: vec![(4, 4)],
            biome: Biome::OpenOcean,
        };
        let grid = WorldGrid::new(8, 8);
        let mut rng = StdRng::seed_from_u64(42);
        let mesh = build_region_mesh(&region, &grid, 20.0, 20.0, 100.0, 100.0, &mut rng);
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("expected Float32x2 UV coordinates");
        };
        assert!(uvs.iter().flatten().any(|coordinate| *coordinate > 1.0));
    }
}

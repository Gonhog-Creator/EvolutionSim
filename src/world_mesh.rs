#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::collections::VecDeque;

use crate::config::Settings;
use crate::state::AppState;
use crate::world::{TileKind, WorldGrid};

/// Marker for terrain mesh entities.
#[derive(Component)]
pub struct TerrainMesh;

/// Build and spawn all terrain meshes for every non-Air tile kind.
/// Each tile is a perfect square quad; the visual edge detail comes from
/// the seamless texture, not from vertex deformation.
pub fn spawn_terrain_meshes(
    commands: Commands,
    meshes: ResMut<Assets<Mesh>>,
    materials: ResMut<Assets<ColorMaterial>>,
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
    materials: ResMut<Assets<ColorMaterial>>,
    asset_server: Res<AssetServer>,
    settings: Res<Settings>,
    grid: Res<WorldGrid>,
    existing: Query<Entity, Or<(With<TerrainMesh>, With<EdgeOverlay>)>>,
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
    mut materials: ResMut<Assets<ColorMaterial>>,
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

    let all_kinds = [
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

    for kind in all_kinds {
        let texture_path = match kind {
            TileKind::Stone => "tiles/stone.png",
            TileKind::Dirt => "tiles/dirt.png",
            TileKind::Sand => "tiles/sand.png",
            TileKind::Coral => "tiles/coral.png",
            TileKind::Ice => "tiles/ice.png",
            TileKind::Basalt => "tiles/basalt.png",
            TileKind::Slime => "tiles/slime.png",
            TileKind::Salt => "tiles/salt.png",
            TileKind::Glowstone => "tiles/glowstone.png",
            TileKind::Magma => "tiles/magma.png",
            TileKind::Water => "tiles/water.png",
            TileKind::PollutedWater => "tiles/polluted.png",
            TileKind::BrineWater => "tiles/brine.png",
            TileKind::Insulation => "tiles/stone.png",
            TileKind::HeatSource => "tiles/magma.png",
            TileKind::HeatSink => "tiles/ice.png",
            _ => continue,
        };

        let regions = extract_regions(&grid, kind);
        if regions.is_empty() {
            continue;
        }

        let texture_handle: Handle<Image> = asset_server.load(texture_path);
        // Fluid tiles sit behind solids.
        let z = if kind.is_fluid() { 0.005 } else { 0.01 };

        for region in regions {
            let mesh = build_region_mesh(&region, tile_w, tile_h, half_w, half_h, &mut rng);
            let mesh_handle = meshes.add(mesh);

            let mat_color = if kind == TileKind::Insulation {
                Color::srgba(0.45, 0.42, 0.38, 1.0) // darker stone tint
            } else if kind == TileKind::HeatSource {
                Color::srgba(1.0, 0.55, 0.15, 1.0) // bright orange tint
            } else if kind == TileKind::HeatSink {
                Color::srgba(0.35, 0.75, 1.0, 1.0) // icy blue tint
            } else {
                Color::WHITE
            };
            let material = materials.add(ColorMaterial {
                color: mat_color,
                texture: Some(texture_handle.clone()),
                ..default()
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

    // ── Edge & corner overlays ──
    // After all meshes are spawned, place thin textured sprites along
    // material boundaries and small corner pieces at junctions.
    // This gives the ONI-style "rough but square" look.
    spawn_edge_overlays(
        &mut commands,
        &asset_server,
        &grid,
        tile_w,
        tile_h,
        half_w,
        half_h,
        &mut rng,
    );
}

/// A connected region of tiles of the same kind.
struct Region {
    tiles: Vec<(usize, usize)>,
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
                        if !visited[nidx] && grid.tile(nx, ny).kind == kind {
                            visited[nidx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }

            regions.push(Region { tiles });
        }
    }

    regions
}

/// Build a mesh for a region with UV-mapped seamless texture.
/// Each tile is a perfect square quad; UVs are tile-coordinate based
/// so adjacent tiles line up seamlessly.
fn build_region_mesh(
    region: &Region,
    tile_w: f32,
    tile_h: f32,
    half_w: f32,
    half_h: f32,
    rng: &mut StdRng,
) -> Mesh {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut normals = Vec::new();

    let uv_offset_x = rng.random::<f32>();
    let uv_offset_y = rng.random::<f32>();
    let uv_per_tile = 0.5;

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
        let v_bl = base_v;
        let u_br = base_u + uv_per_tile;
        let v_br = base_v;
        let u_tr = base_u + uv_per_tile;
        let v_tr = base_v + uv_per_tile;
        let u_tl = base_u;
        let v_tl = base_v + uv_per_tile;

        let wrap = |v: f32| v.rem_euclid(1.0);

        // Triangle 1: BL, BR, TR
        positions.push([bl[0], bl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_bl), wrap(v_bl)]);
        positions.push([br[0], br[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_br), wrap(v_br)]);
        positions.push([tr[0], tr[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_tr), wrap(v_tr)]);
        // Triangle 2: BL, TR, TL
        positions.push([bl[0], bl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_bl), wrap(v_bl)]);
        positions.push([tr[0], tr[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_tr), wrap(v_tr)]);
        positions.push([tl[0], tl[1], 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([wrap(u_tl), wrap(v_tl)]);
    }

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh
}

/// Marker for edge/corner overlay sprites.
#[derive(Component)]
pub(crate) struct EdgeOverlay;

/// Spawn thin edge overlays and small corner overlays at material
/// boundaries.  Each overlay uses `edge_transition.png` tinted to the
/// darker of the two adjacent materials.
#[allow(clippy::too_many_arguments)]
fn spawn_edge_overlays(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    grid: &WorldGrid,
    tile_w: f32,
    tile_h: f32,
    half_w: f32,
    half_h: f32,
    rng: &mut StdRng,
) {
    let w = grid.width;
    let h = grid.height;

    let _edge_tex: Handle<Image> = asset_server.load("tiles/edge_transition.png");

    // Edge thickness as fraction of tile size.
    let edge_w = tile_w * 0.18;
    let edge_h = tile_h * 0.18;

    for y in 0..h {
        for x in 0..w {
            let kind = grid.tile(x, y).kind;
            if kind == TileKind::Air {
                continue;
            }

            let wx = (x as f32 + 0.5) * tile_w - half_w;
            let wy = half_h - (y as f32 + 0.5) * tile_h;

            // ── Right edge ──
            if x + 1 < w {
                let rkind = grid.tile(x + 1, y).kind;
                if rkind != kind && rkind != TileKind::Air {
                    let ex = wx + tile_w * 0.5;
                    let jitter_y = (rng.random::<f32>() - 0.5) * tile_h * 0.15;
                    let tint = darker(kind.color(), rkind.color());
                    commands.spawn((
                        EdgeOverlay,
                        Sprite {
                            color: tint.with_alpha(0.55),
                            custom_size: Some(Vec2::new(edge_w, tile_h * 1.06)),
                            ..default()
                        },
                        Transform::from_xyz(ex, wy + jitter_y, 0.015),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }

            // ── Bottom edge ──
            if y + 1 < h {
                let bkind = grid.tile(x, y + 1).kind;
                if bkind != kind && bkind != TileKind::Air {
                    let ey = wy - tile_h * 0.5;
                    let jitter_x = (rng.random::<f32>() - 0.5) * tile_w * 0.15;
                    let tint = darker(kind.color(), bkind.color());
                    commands.spawn((
                        EdgeOverlay,
                        Sprite {
                            color: tint.with_alpha(0.55),
                            custom_size: Some(Vec2::new(tile_w * 1.06, edge_h)),
                            ..default()
                        },
                        Transform::from_xyz(wx + jitter_x, ey, 0.015),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }

            // ── Bottom-right corner ──
            // Only place a corner piece when the 2x2 block is mixed.
            if x + 1 < w && y + 1 < h {
                let rkind = grid.tile(x + 1, y).kind;
                let bkind = grid.tile(x, y + 1).kind;
                let brkind = grid.tile(x + 1, y + 1).kind;
                let all_same = rkind == kind && bkind == kind && brkind == kind;
                let all_air = kind == TileKind::Air
                    && rkind == TileKind::Air
                    && bkind == TileKind::Air
                    && brkind == TileKind::Air;
                if !all_same && !all_air {
                    let cx = wx + tile_w * 0.5;
                    let cy = wy - tile_h * 0.5;
                    let corner_colors =
                        [kind.color(), rkind.color(), bkind.color(), brkind.color()]
                            .iter()
                            .filter(|c| **c != TileKind::Air.color())
                            .copied()
                            .collect::<Vec<_>>();
                    let tint = if corner_colors.len() >= 2 {
                        darker(corner_colors[0], corner_colors[1])
                    } else if !corner_colors.is_empty() {
                        corner_colors[0]
                    } else {
                        kind.color()
                    };
                    commands.spawn((
                        EdgeOverlay,
                        Sprite {
                            color: tint.with_alpha(0.50),
                            custom_size: Some(Vec2::new(edge_w * 1.4, edge_h * 1.4)),
                            ..default()
                        },
                        Transform::from_xyz(cx, cy, 0.016),
                        DespawnOnExit(AppState::InGame),
                    ));
                }
            }
        }
    }

    // Pre-load the edge texture so it is in the asset cache if we switch
    // to textured overlays later.  Currently the tint alone gives the look.
    let _ = _edge_tex;
}

/// Return the perceptually darker of two colours.
fn darker(a: Color, b: Color) -> Color {
    let luma_a =
        a.to_linear().red * 0.299 + a.to_linear().green * 0.587 + a.to_linear().blue * 0.114;
    let luma_b =
        b.to_linear().red * 0.299 + b.to_linear().green * 0.587 + b.to_linear().blue * 0.114;
    if luma_a < luma_b { a } else { b }
}

use bevy::prelude::*;
use evolution_sim::preview::{PreviewTileTextures, capture_after, preview_app};
use evolution_sim::world::TileKind;
use evolution_sim::world_mesh::TEXTURED_TILE_KINDS;

const TILE_SIZE: f32 = 24.0;

fn main() {
    let mut app = preview_app(
        "Tile Contact Sheet",
        1920,
        1080,
        Color::srgb(0.015, 0.025, 0.045),
    );
    app.insert_resource(capture_after(60, "test_output/tiles.png"))
        .add_systems(Startup, spawn_tiles)
        .run();
}

fn spawn_tiles(
    mut commands: Commands,
    textures: Res<PreviewTileTextures>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let columns = 4;
    let group_width = TILE_SIZE * 3.0 * columns as f32 + 80.0;
    let start_x = -590.0;
    let start_y = 410.0;

    for (index, kind) in TEXTURED_TILE_KINDS.into_iter().enumerate() {
        let group_x = start_x + (index % 4) as f32 * group_width;
        let group_y = start_y - (index / 4) as f32 * 190.0;
        if let Some(handles) = textures.by_kind.get(&kind) {
            for (variant, image) in handles.iter().enumerate() {
                spawn_repeating_block(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    image.clone(),
                    Vec2::new(group_x + variant as f32 * (TILE_SIZE * 3.0 + 4.0), group_y),
                    TILE_SIZE * 3.0,
                );
            }
        }
    }

    let solids = [
        TileKind::Stone,
        TileKind::Dirt,
        TileKind::Sand,
        TileKind::Coral,
        TileKind::Ice,
        TileKind::Basalt,
        TileKind::Slime,
        TileKind::Salt,
        TileKind::Glowstone,
    ];
    let fluids = [
        TileKind::Water,
        TileKind::PollutedWater,
        TileKind::BrineWater,
        TileKind::Magma,
    ];
    let pair_size = 28.0;
    let pair_start_x = -830.0;
    let pair_start_y = -180.0;

    for (index, (solid, fluid)) in solids
        .into_iter()
        .flat_map(|solid| fluids.into_iter().map(move |fluid| (solid, fluid)))
        .enumerate()
    {
        let x = pair_start_x + (index % 12) as f32 * 145.0;
        let y = pair_start_y - (index / 12) as f32 * 70.0;
        spawn_tile(&mut commands, &textures, solid, Vec2::new(x, y), pair_size);
        spawn_tile(
            &mut commands,
            &textures,
            fluid,
            Vec2::new(x + pair_size, y),
            pair_size,
        );
        commands.spawn((
            Sprite {
                image: textures.edges.get(&solid).cloned().unwrap_or_default(),
                custom_size: Some(Vec2::new(8.0, pair_size)),
                ..default()
            },
            Transform::from_xyz(x + pair_size * 0.5, y, 0.1),
        ));
        commands.spawn((
            Sprite {
                image: textures.corners.get(&solid).cloned().unwrap_or_default(),
                custom_size: Some(Vec2::splat(10.0)),
                ..default()
            },
            Transform::from_xyz(x + pair_size * 0.5, y - pair_size * 0.5, 0.2),
        ));
    }
}

fn spawn_repeating_block(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    image: Handle<Image>,
    position: Vec2,
    size: f32,
) {
    let mut mesh = Mesh::from(Rectangle::new(size, size));
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 6.0], [0.0, 0.0], [6.0, 6.0], [6.0, 0.0]],
    );
    let material = materials.add(ColorMaterial {
        texture: Some(image),
        ..default()
    });
    commands.spawn((
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(material),
        Transform::from_translation(position.extend(0.0)),
    ));
}

fn spawn_tile(
    commands: &mut Commands,
    textures: &PreviewTileTextures,
    kind: TileKind,
    position: Vec2,
    size: f32,
) {
    let Some(image) = textures
        .by_kind
        .get(&kind)
        .and_then(|images| images.first())
    else {
        return;
    };
    commands.spawn((
        Sprite {
            image: image.clone(),
            custom_size: Some(Vec2::splat(size)),
            ..default()
        },
        Transform::from_translation(position.extend(0.0)),
    ));
}

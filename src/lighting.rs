//! Light animals, plants and particles from the terrain light map.
//!
//! Presentation only. Sprites are tinted in the render world, after
//! extraction, because saves and body-part spawning read `Sprite::color`.
use bevy::asset::{AssetId, RenderAssetUsages};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use bevy::sprite_render::{
    AlphaMode2d, ExtractedSprites, Material2d, Material2dPlugin, SpriteSystems,
};

use crate::components::{
    CreaturePartTextures, FoodBud, PlantBase, PlantGlow, PlantPhenotype, PlantSpecies, StemSegment,
};
use crate::config::Settings;
use crate::world::WorldGrid;
use crate::world_mesh::TerrainMaps;

/// Share of an animal or plant that ignores darkness, so life stays visible.
/// Keep in step with `plant.wgsl`.
const VISIBILITY: f32 = 0.22;
/// Fraction of its colour that a glowfern or a crystal emits itself.
const FERN_GLOW: f32 = 0.55;

pub struct EntityLightPlugin;

impl Plugin for EntityLightPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<PlantMaterial>::default())
            .add_plugins(Material2dPlugin::<CreatureMaterial>::default())
            .add_plugins(crate::cell_skin::CellSkinPlugin)
            .add_systems(PostUpdate, (light_plants, light_creatures))
            .add_observer(add_bloom)
            .add_observer(soften_glow);
        // Worlds can spawn before any startup schedule, so do not wait for one.
        app.init_resource::<Halo>();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.init_resource::<SpriteLight>().add_systems(
                ExtractSchedule,
                (extract_light, tint_sprites)
                    .chain()
                    .after(SpriteSystems::ExtractSprites),
            );
        }
    }
}

/// Let lava, crystals and light organs spill onto their surroundings. Only
/// colours brighter than white bloom, so lit rock and animals stay crisp.
fn add_bloom(camera: On<Add, Camera2d>, mut commands: Commands) {
    commands.entity(camera.entity).insert((
        bevy::render::view::Hdr,
        Bloom {
            intensity: 0.30,
            low_frequency_boost: 0.55,
            prefilter: BloomPrefilter {
                threshold: 0.95,
                threshold_softness: 0.25,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
    ));
}

/// Soft round falloff shared by all glow sprites.
#[derive(Resource)]
struct Halo(Handle<Image>);

fn halo_image() -> Image {
    const SIZE: u32 = 64;
    let data = (0..SIZE * SIZE)
        .flat_map(|i| {
            let p = Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) + 0.5;
            let r = (p / SIZE as f32 * 2.0 - 1.0).length().min(1.0);
            let fade = (1.0 - r * r).powi(3);
            [255, 255, 255, (fade * 255.0).round() as u8]
        })
        .collect();
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

impl FromWorld for Halo {
    fn from_world(world: &mut World) -> Self {
        let image = halo_image();
        Self(world.resource_mut::<Assets<Image>>().add(image))
    }
}

/// Glow sprites are spawned as plain colour, which would draw a square.
fn soften_glow(
    glow: On<Add, PlantGlow>,
    halo: Res<Halo>,
    mut sprites: Query<(&mut Sprite, &PlantGlow)>,
    plants: Query<(&PlantSpecies, &PlantPhenotype)>,
) {
    if let Ok((mut sprite, glow)) = sprites.get_mut(glow.entity) {
        // Plants that live by light only shimmer. The others light their cave
        // in their own colour.
        if let Ok((species, traits)) = plants.get(glow.plant) {
            let faint = matches!(species, PlantSpecies::Kelp | PlantSpecies::Tubeworm);
            let strength = sprite.color.alpha() * if faint { 0.25 } else { 0.8 };
            sprite.color =
                crate::plants::species_stem_color(*species, &traits.0).with_alpha(strength);
        }
        sprite.image = halo.0.clone();
        // The falloff hides most of the sprite, so let it reach further.
        sprite.custom_size = sprite.custom_size.map(|size| size * 2.4);
    }
}

/// Vertex-coloured plant parts lit per pixel. All plants share two instances.
#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
pub struct PlantMaterial {
    /// World width, world height, self-illumination, unused.
    #[uniform(0)]
    pub info: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub light: Handle<Image>,
}

impl Material2d for PlantMaterial {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/plant.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Skin of jointed animals. The mesh from `pelt.rs` carries what differs
/// between animals, so all of them share one instance.
#[derive(AsBindGroup, Debug, Clone, Asset, TypePath)]
pub struct CreatureMaterial {
    /// World width, world height, unused, unused.
    #[uniform(0)]
    pub info: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub light: Handle<Image>,
}

impl Material2d for CreatureMaterial {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/creature.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

type UnlitSkin = (
    With<MeshMaterial2d<ColorMaterial>>,
    With<crate::jointed::JointedSkin>,
);

/// Move new jointed animals onto the shared skin material.
#[allow(clippy::type_complexity)]
fn light_creatures(
    mut commands: Commands,
    maps: Option<Res<TerrainMaps>>,
    settings: Option<Res<Settings>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut shared: Local<Option<(Handle<CreatureMaterial>, (AssetId<Image>, u32))>>,
    skins: Query<Entity, UnlitSkin>,
) {
    let (Some(maps), Some(settings)) = (maps, settings) else {
        return;
    };
    let version = (maps.light.id(), maps.uploads);
    let build = || CreatureMaterial {
        info: Vec4::new(
            settings.simulation.world_width,
            settings.simulation.world_height,
            0.0,
            0.0,
        ),
        light: maps.light.clone(),
    };
    let (material, built) = shared.get_or_insert_with(|| (materials.add(build()), version));
    if *built != version {
        // Replacing the value also refreshes its texture binding.
        if let Some(material) = materials.get_mut(&*material) {
            *material = build();
        }
        *built = version;
    }
    for entity in &skins {
        commands
            .entity(entity)
            .try_remove::<MeshMaterial2d<ColorMaterial>>()
            .try_insert(MeshMaterial2d(material.clone()));
    }
}

/// The shared plant materials and the light map version they were built for.
struct SharedPlants {
    plain: Handle<PlantMaterial>,
    glowing: Handle<PlantMaterial>,
    version: (AssetId<Image>, u32),
}

type PlantPart = (
    Entity,
    Option<&'static StemSegment>,
    Option<&'static PlantBase>,
    Option<&'static FoodBud>,
);
type UnlitPlantPart = (
    With<MeshMaterial2d<ColorMaterial>>,
    Or<(With<StemSegment>, With<PlantBase>, With<FoodBud>)>,
);

/// Move new plant parts onto the shared lit materials. Without terrain light,
/// as in isolated previews, they keep their original material.
fn light_plants(
    mut commands: Commands,
    maps: Option<Res<TerrainMaps>>,
    settings: Option<Res<Settings>>,
    mut materials: ResMut<Assets<PlantMaterial>>,
    mut shared: Local<Option<SharedPlants>>,
    species: Query<&PlantSpecies>,
    parts: Query<PlantPart, UnlitPlantPart>,
) {
    let (Some(maps), Some(settings)) = (maps, settings) else {
        return;
    };
    let version = (maps.light.id(), maps.uploads);
    let build = |glow: f32| PlantMaterial {
        info: Vec4::new(
            settings.simulation.world_width,
            settings.simulation.world_height,
            glow,
            0.0,
        ),
        light: maps.light.clone(),
    };
    let shared = shared.get_or_insert_with(|| SharedPlants {
        plain: materials.add(build(0.0)),
        glowing: materials.add(build(FERN_GLOW)),
        version,
    });
    if shared.version != version {
        // Replacing the values also refreshes their texture bindings.
        for (handle, glow) in [(&shared.plain, 0.0), (&shared.glowing, FERN_GLOW)] {
            if let Some(material) = materials.get_mut(handle) {
                *material = build(glow);
            }
        }
        shared.version = version;
    }
    for (entity, stem, base, bud) in &parts {
        let plant = stem
            .map(|s| s.plant)
            .or(base.map(|b| b.0))
            .or(bud.and_then(|b| b.plant));
        let glows = matches!(
            plant.and_then(|p| species.get(p).ok()),
            Some(PlantSpecies::Glowfern | PlantSpecies::Stalactite)
        );
        let material = if glows {
            &shared.glowing
        } else {
            &shared.plain
        };
        commands
            .entity(entity)
            .try_remove::<MeshMaterial2d<ColorMaterial>>()
            .try_insert(MeshMaterial2d(material.clone()));
    }
}

/// Render-world copy of the displayed light.
#[derive(Resource, Default)]
struct SpriteLight {
    version: Option<(AssetId<Image>, u32)>,
    width: usize,
    world: Vec2,
    cells: Vec<Vec3>,
    /// Bioluminescent organ textures, which keep their full colour.
    glowing: Vec<AssetId<Image>>,
}

impl SpriteLight {
    /// Bilinear light at a world position.
    fn at(&self, pos: Vec2) -> Vec3 {
        let height = self.cells.len() / self.width;
        let size = Vec2::new(self.width as f32, height as f32);
        let uv = Vec2::new(pos.x / self.world.x + 0.5, 0.5 - pos.y / self.world.y);
        let p = (uv * size - 0.5).clamp(Vec2::ZERO, size - 1.0);
        let (x, y) = (p.x as usize, p.y as usize);
        let (x1, y1) = ((x + 1).min(self.width - 1), (y + 1).min(height - 1));
        let f = p.fract();
        let cell = |x: usize, y: usize| self.cells[y * self.width + x];
        cell(x, y)
            .lerp(cell(x1, y), f.x)
            .lerp(cell(x, y1).lerp(cell(x1, y1), f.x), f.y)
    }
}

fn extract_light(
    mut field: ResMut<SpriteLight>,
    maps: Extract<Option<Res<TerrainMaps>>>,
    grid: Extract<Option<Res<WorldGrid>>>,
    settings: Extract<Option<Res<Settings>>>,
    organs: Extract<Option<Res<CreaturePartTextures>>>,
    halo: Extract<Option<Res<Halo>>>,
) {
    let (Some(maps), Some(grid), Some(settings)) = (&*maps, &*grid, &*settings) else {
        field.version = None;
        field.cells.clear();
        return;
    };
    let version = Some((maps.light.id(), maps.uploads));
    if field.version == version {
        return;
    }
    if maps.shown.len() != grid.width * grid.height {
        field.version = None;
        field.cells.clear();
        return;
    }
    field.version = version;
    field.width = grid.width;
    field.world = Vec2::new(
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    field.cells.clear();
    field.cells.extend(maps.shown.iter().map(|v| v.truncate()));
    field.glowing.clear();
    if let Some(organs) = &*organs {
        field
            .glowing
            .extend([organs.gland.id(), organs.glow_spot.id()]);
    }
    if let Some(halo) = &*halo {
        field.glowing.push(halo.0.id());
    }
}

/// Living things and food draw above 0.3; smoke and drifting motes sit
/// just above the water. The sky, the map border and the debug overlays stay
/// unlit.
fn is_lit_layer(z: f32) -> bool {
    z > 0.3 || (crate::world_mesh::ADRIFT_Z..0.03).contains(&z)
}

fn display_tint(light: Vec3) -> Vec3 {
    (light * 1.2)
        .lerp(Vec3::ONE, VISIBILITY)
        .min(Vec3::splat(1.35))
}

fn tint_sprites(field: Res<SpriteLight>, mut extracted: ResMut<ExtractedSprites>) {
    if field.cells.is_empty() {
        return;
    }
    for sprite in &mut extracted.sprites {
        let pos = sprite.transform.translation();
        if !is_lit_layer(pos.z) || field.glowing.contains(&sprite.image_handle_id) {
            continue;
        }
        let tint = display_tint(field.at(pos.truncate()));
        sprite.color.red *= tint.x;
        sprite.color.green *= tint.y;
        sprite.color.blue *= tint.z;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::query::QueryFilter;

    fn field() -> SpriteLight {
        SpriteLight {
            width: 2,
            world: Vec2::splat(40.0),
            cells: vec![Vec3::ZERO, Vec3::ONE, Vec3::splat(2.0), Vec3::splat(3.0)],
            ..default()
        }
    }

    #[test]
    fn light_lookup_matches_tile_centres_and_clamps_outside() {
        let field = field();
        // Row 0 is the top of the world.
        assert_eq!(field.at(Vec2::new(-10.0, 10.0)), Vec3::ZERO);
        assert_eq!(field.at(Vec2::new(10.0, 10.0)), Vec3::ONE);
        assert_eq!(field.at(Vec2::new(-10.0, -10.0)), Vec3::splat(2.0));
        assert_eq!(field.at(Vec2::ZERO), Vec3::splat(1.5));
        assert_eq!(field.at(Vec2::splat(-900.0)), Vec3::splat(2.0));
        assert_eq!(field.at(Vec2::new(900.0, -900.0)), Vec3::splat(3.0));
    }

    #[test]
    fn darkness_never_hides_life_and_overlays_stay_unlit() {
        assert!(display_tint(Vec3::ZERO).min_element() >= VISIBILITY);
        assert!(display_tint(Vec3::splat(9.0)).max_element() <= 1.35);
        for z in [0.001, 0.002, 0.1, 0.15] {
            assert!(!is_lit_layer(z));
        }
        for z in [crate::world_mesh::ADRIFT_Z, 0.4, 0.5, 1.0] {
            assert!(is_lit_layer(z));
        }
    }

    #[test]
    fn plant_glow_is_round_and_fades_out_before_its_edge() {
        let halo = halo_image();
        let alpha = |x: u32, y: u32| halo.get_color_at(x, y).unwrap().alpha();
        assert!(alpha(32, 32) > 0.95);
        for (x, y) in [(0, 0), (63, 0), (0, 32), (63, 32), (32, 0)] {
            assert!(alpha(x, y) < 0.01);
        }

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Halo>()
            .add_observer(soften_glow);
        let plant = Entity::PLACEHOLDER;
        let glow = app
            .world_mut()
            .spawn((
                PlantGlow { plant },
                Sprite::from_color(Color::WHITE, Vec2::ONE),
            ))
            .id();
        let expected = app.world().resource::<Halo>().0.id();
        assert_eq!(
            app.world().get::<Sprite>(glow).unwrap().image.id(),
            expected
        );
    }

    #[test]
    fn plant_parts_move_to_shared_materials_once_light_exists() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<PlantMaterial>()
            .init_asset::<ColorMaterial>()
            .init_asset::<Image>()
            .insert_resource(Settings::default())
            .add_systems(Update, light_plants);
        let fern = app.world_mut().spawn(PlantSpecies::Glowfern).id();
        let kelp = app.world_mut().spawn(PlantSpecies::Kelp).id();
        let mut part = |root| {
            let old = app
                .world_mut()
                .resource_mut::<Assets<ColorMaterial>>()
                .add(ColorMaterial::default());
            app.world_mut()
                .spawn((PlantBase(root), MeshMaterial2d(old)))
                .id()
        };
        let parts = [part(fern), part(kelp), part(kelp)];
        app.update();
        assert!(count::<With<MeshMaterial2d<PlantMaterial>>>(&mut app) == 0);
        app.insert_resource(TerrainMaps::default());
        app.update();
        assert!(count::<With<MeshMaterial2d<ColorMaterial>>>(&mut app) == 0);
        let id = |e| {
            app.world()
                .get::<MeshMaterial2d<PlantMaterial>>(e)
                .unwrap()
                .id()
        };
        assert_eq!(id(parts[1]), id(parts[2]));
        assert_ne!(id(parts[0]), id(parts[1]));
    }

    fn count<F: QueryFilter>(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query_filtered::<Entity, F>().iter(world).count()
    }
}

#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use std::fs;
use std::time::Instant;

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::biomes::{Biome, generate_world_biomes};
use crate::config::Settings;
use crate::state::AppState;
use crate::world::{TileKind, WorldGrid};

// ── Resources ────────────────────────────────────────────────────────────────

#[derive(Resource)]
pub struct WorldGenState {
    pub seed: u64,
    pub seed_str: String,
    pub preview_seed: u64,
    pub cursor_blink: bool,
    pub last_blink: Instant,
}

impl Default for WorldGenState {
    fn default() -> Self {
        let seed = random_seed();
        Self {
            seed,
            seed_str: seed.to_string(),
            preview_seed: u64::MAX,
            cursor_blink: true,
            last_blink: Instant::now(),
        }
    }
}

#[derive(Resource)]
struct PreviewImageHandle(Handle<Image>);

#[derive(Resource, Default)]
pub struct SaveFileList {
    pub files: Vec<SaveFileInfo>,
}

#[derive(Clone)]
pub struct SaveFileInfo {
    pub name: String,
    pub path: String,
    pub modified: std::time::SystemTime,
}

// ── Component markers ────────────────────────────────────────────────────────

#[derive(Component, Clone, Copy)]
enum WorldGenButtonAction {
    Randomize,
    Generate,
    Back,
}

#[derive(Component, Clone, Copy)]
enum LoadSaveButtonAction {
    Load(usize),
    Back,
}

#[derive(Component)]
struct SeedDisplay;

#[derive(Component)]
struct SeedInputBox;

#[derive(Component)]
struct SeedCursor;

#[derive(Component)]
struct SeedLabel;

// ── Plugin ───────────────────────────────────────────────────────────────────

pub struct WorldGenPlugin;

impl Plugin for WorldGenPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldGenState>()
            .init_resource::<SaveFileList>()
            .add_systems(OnEnter(AppState::WorldGen), setup_world_gen_screen)
            .add_systems(OnExit(AppState::WorldGen), teardown_world_gen_screen)
            .add_systems(
                Update,
                (
                    world_gen_interaction.run_if(in_state(AppState::WorldGen)),
                    update_preview.run_if(in_state(AppState::WorldGen)),
                    seed_input_system.run_if(in_state(AppState::WorldGen)),
                    update_cursor_blink.run_if(in_state(AppState::WorldGen)),
                ),
            )
            .add_systems(OnEnter(AppState::LoadSave), setup_load_save_screen)
            .add_systems(
                Update,
                load_save_interaction.run_if(in_state(AppState::LoadSave)),
            );
    }
}

// ── Factorio-style colors ────────────────────────────────────────────────────

const PANEL_BG: Color = Color::srgb(0.08, 0.09, 0.11);
const PANEL_BORDER: Color = Color::srgb(0.20, 0.22, 0.25);
const INPUT_BG_FOCUS: Color = Color::srgb(0.08, 0.10, 0.14);
const INPUT_BORDER: Color = Color::srgb(0.15, 0.17, 0.20);
const INPUT_BORDER_FOCUS: Color = Color::srgb(0.35, 0.55, 0.85);
const BTN_BG: Color = Color::srgb(0.14, 0.16, 0.19);
const BTN_HOVER: Color = Color::srgb(0.22, 0.26, 0.30);
const BTN_PRESSED: Color = Color::srgb(0.30, 0.45, 0.30);
const BTN_GENERATE_BG: Color = Color::srgb(0.18, 0.30, 0.18);
const BTN_GENERATE_HOVER: Color = Color::srgb(0.25, 0.42, 0.25);
const BTN_CANCEL_BG: Color = Color::srgb(0.25, 0.14, 0.14);
const BTN_CANCEL_HOVER: Color = Color::srgb(0.35, 0.20, 0.20);
const TEXT_BRIGHT: Color = Color::srgb(0.92, 0.93, 0.95);
const TEXT_DIM: Color = Color::srgb(0.50, 0.53, 0.57);
const TITLE_COLOR: Color = Color::srgb(0.55, 0.70, 0.45);

// ── World Gen Screen ─────────────────────────────────────────────────────────

fn setup_world_gen_screen(
    mut commands: Commands,
    gen_state: Res<WorldGenState>,
    mut images: ResMut<Assets<Image>>,
    settings: Res<Settings>,
    asset_server: Res<AssetServer>,
) {
    let image = create_preview_image(gen_state.seed, &settings);
    let handle = images.add(image);
    commands.insert_resource(PreviewImageHandle(handle.clone()));

    // Root: full-screen dark background
    let root_id = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgb(0.03, 0.04, 0.05)),
            DespawnOnExit(AppState::WorldGen),
        ))
        .id();

    // Main horizontal layout
    let main_id = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            width: percent(100),
            height: percent(100),
            padding: UiRect::all(px(20)),
            column_gap: px(16),
            ..default()
        },))
        .id();
    commands.entity(root_id).add_child(main_id);

    // ── Left settings panel ──
    let left_id = commands
        .spawn((
            Node {
                width: px(340),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16)),
                row_gap: px(12),
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(PANEL_BORDER),
            BackgroundColor(PANEL_BG),
        ))
        .id();
    commands.entity(main_id).add_child(left_id);

    // Panel title
    let title_id = commands
        .spawn((
            Text::new("MAP GENERATION"),
            TextFont {
                font_size: 22.0,
                ..default()
            },
            TextColor(TITLE_COLOR),
        ))
        .id();
    commands.entity(left_id).add_child(title_id);

    let div1 = commands
        .spawn((
            Node {
                height: px(4),
                width: percent(100),
                ..default()
            },
            BackgroundColor(PANEL_BORDER),
        ))
        .id();
    commands.entity(left_id).add_child(div1);

    // Seed section label
    let seed_label = commands
        .spawn((
            Text::new("Seed"),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(TEXT_DIM),
        ))
        .id();
    commands.entity(left_id).add_child(seed_label);

    // Seed input row
    let seed_row_id = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        },))
        .id();
    commands.entity(left_id).add_child(seed_row_id);

    // Input box (visual only, always focused since there's one field)
    let input_box_id = commands
        .spawn((
            Node {
                width: px(220),
                height: px(34),
                padding: UiRect::horizontal(px(10)),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(INPUT_BG_FOCUS),
            BorderColor::all(INPUT_BORDER_FOCUS),
            SeedInputBox,
        ))
        .id();
    commands.entity(seed_row_id).add_child(input_box_id);

    // Inner row for text + cursor
    let inner_row = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..default()
        },))
        .id();
    commands.entity(input_box_id).add_child(inner_row);

    let seed_text = commands
        .spawn((
            Text::new(&gen_state.seed_str),
            TextFont {
                font_size: 18.0,
                ..default()
            },
            TextColor(TEXT_BRIGHT),
            SeedDisplay,
        ))
        .id();
    commands.entity(inner_row).add_child(seed_text);

    let cursor = commands
        .spawn((
            Node {
                width: px(2),
                height: px(18),
                margin: UiRect::left(px(2)),
                ..default()
            },
            BackgroundColor(TEXT_BRIGHT),
            SeedCursor,
        ))
        .id();
    commands.entity(inner_row).add_child(cursor);

    // Randomize button with refresh icon
    let refresh_handle = asset_server.load("ui/refresh.png");
    let rand_btn = commands
        .spawn((
            Button,
            Node {
                width: px(34),
                height: px(34),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(BTN_BG),
            BorderColor::all(INPUT_BORDER),
            WorldGenButtonAction::Randomize,
            children![(
                ImageNode::new(refresh_handle),
                Node {
                    width: px(20),
                    height: px(20),
                    ..default()
                },
            )],
        ))
        .id();
    commands.entity(seed_row_id).add_child(rand_btn);

    // Help text
    let help = commands
        .spawn((
            Text::new(
                "Click the field and type digits to edit.\nBackspace deletes, Enter generates.",
            ),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(TEXT_DIM),
        ))
        .id();
    commands.entity(left_id).add_child(help);

    // Divider
    let div2 = commands
        .spawn((
            Node {
                height: px(2),
                width: percent(100),
                ..default()
            },
            BackgroundColor(PANEL_BORDER),
        ))
        .id();
    commands.entity(left_id).add_child(div2);

    // Map settings title
    let map_title = commands
        .spawn((
            Text::new("MAP SETTINGS"),
            TextFont {
                font_size: 16.0,
                ..default()
            },
            TextColor(TITLE_COLOR),
        ))
        .id();
    commands.entity(left_id).add_child(map_title);

    // Map dimensions rows
    let dim1 = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                width: percent(100),
                ..default()
            },
            children![
                (
                    Text::new("Width"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_DIM)
                ),
                (
                    Text::new(format!("{} tiles", settings.simulation.world_tiles_width).as_str()),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_BRIGHT)
                ),
            ],
        ))
        .id();
    commands.entity(left_id).add_child(dim1);

    let dim2 = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                width: percent(100),
                ..default()
            },
            children![
                (
                    Text::new("Height"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_DIM)
                ),
                (
                    Text::new(format!("{} tiles", settings.simulation.world_tiles_height).as_str()),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_BRIGHT)
                ),
            ],
        ))
        .id();
    commands.entity(left_id).add_child(dim2);

    let dim3 = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                width: percent(100),
                ..default()
            },
            children![
                (
                    Text::new("World Size"),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_DIM)
                ),
                (
                    Text::new(
                        format!(
                            "{} x {} units",
                            settings.simulation.world_width as u32,
                            settings.simulation.world_height as u32
                        )
                        .as_str()
                    ),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(TEXT_BRIGHT)
                ),
            ],
        ))
        .id();
    commands.entity(left_id).add_child(dim3);

    // Spacer
    let spacer = commands
        .spawn((Node {
            flex_grow: 1.0,
            ..default()
        },))
        .id();
    commands.entity(left_id).add_child(spacer);

    // Bottom buttons row
    let btn_row = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(10),
            ..default()
        },))
        .id();
    commands.entity(left_id).add_child(btn_row);

    let cancel_btn = commands
        .spawn(factorio_btn("Cancel", WorldGenButtonAction::Back, false))
        .id();
    commands.entity(btn_row).add_child(cancel_btn);

    let gen_btn = commands
        .spawn(factorio_btn(
            "Generate",
            WorldGenButtonAction::Generate,
            true,
        ))
        .id();
    commands.entity(btn_row).add_child(gen_btn);

    // ── Right preview panel ──
    let right_id = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(12)),
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(PANEL_BORDER),
            BackgroundColor(PANEL_BG),
        ))
        .id();
    commands.entity(main_id).add_child(right_id);

    // Preview header row
    let header_id = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            width: percent(100),
            margin: UiRect::bottom(px(8)),
            ..default()
        },))
        .id();
    commands.entity(right_id).add_child(header_id);

    let header_title = commands
        .spawn((
            Text::new("MAP PREVIEW"),
            TextFont {
                font_size: 16.0,
                ..default()
            },
            TextColor(TITLE_COLOR),
        ))
        .id();
    commands.entity(header_id).add_child(header_title);

    let header_seed = commands
        .spawn((
            Text::new(format!("Seed: {}", gen_state.seed).as_str()),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(TEXT_DIM),
            SeedLabel,
        ))
        .id();
    commands.entity(header_id).add_child(header_seed);

    // Preview image container
    let img_container = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                width: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(INPUT_BORDER),
            BackgroundColor(Color::srgb(0.01, 0.02, 0.03)),
            children![(
                ImageNode::new(handle),
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
            )],
        ))
        .id();
    commands.entity(right_id).add_child(img_container);

    // Legend row
    let legend_id = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(12),
            margin: UiRect::top(px(8)),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        },))
        .id();
    commands.entity(right_id).add_child(legend_id);

    for (name, biome) in biome_legend_entries() {
        let (r, g, b) = biome_water_color(biome);
        let entry = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(4),
                    ..default()
                },
                children![
                    (
                        Node {
                            width: px(10),
                            height: px(10),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(
                            r as f32 / 255.0,
                            g as f32 / 255.0,
                            b as f32 / 255.0
                        ))
                    ),
                    (
                        Text::new(name),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(TEXT_DIM)
                    ),
                ],
            ))
            .id();
        commands.entity(legend_id).add_child(entry);
    }
}

fn biome_legend_entries() -> Vec<(&'static str, Biome)> {
    vec![
        ("Shallows", Biome::SunlitShallows),
        ("Ocean", Biome::OpenOcean),
        ("Kelp", Biome::KelpForest),
        ("Reef", Biome::CoralReef),
        ("Abyss", Biome::AbyssalPlain),
        ("Vent", Biome::HydrothermalVent),
        ("Frozen", Biome::FrozenSea),
        ("Slime", Biome::SlimeBiome),
        ("Salt", Biome::SaltFlats),
        ("Cave", Biome::FossilCave),
    ]
}

fn biome_water_color(biome: Biome) -> (u8, u8, u8) {
    match biome {
        Biome::SunlitShallows => (40, 100, 150),
        Biome::OpenOcean => (20, 50, 90),
        Biome::KelpForest => (25, 60, 80),
        Biome::CoralReef => (35, 90, 120),
        Biome::AbyssalPlain => (10, 20, 40),
        Biome::HydrothermalVent => (15, 25, 35),
        Biome::FrozenSea => (60, 100, 130),
        Biome::SlimeBiome => (20, 30, 50),
        Biome::SaltFlats => (40, 70, 80),
        Biome::FossilCave => (50, 80, 90),
    }
}

fn factorio_btn(label: &str, action: WorldGenButtonAction, primary: bool) -> impl Bundle {
    let bg = if primary {
        BTN_GENERATE_BG
    } else {
        BTN_CANCEL_BG
    };
    (
        Button,
        Node {
            flex_grow: 1.0,
            height: px(40),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(bg),
        BorderColor::all(INPUT_BORDER),
        action,
        children![(
            Text::new(label),
            TextFont {
                font_size: 18.0,
                ..default()
            },
            TextColor(TEXT_BRIGHT)
        )],
    )
}

fn teardown_world_gen_screen(
    mut commands: Commands,
    preview_handle: Res<PreviewImageHandle>,
    mut images: ResMut<Assets<Image>>,
) {
    images.remove(&preview_handle.0);
    commands.remove_resource::<PreviewImageHandle>();
}

// ── Interaction systems ──────────────────────────────────────────────────────

fn world_gen_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &WorldGenButtonAction),
        (Changed<Interaction>, With<Button>),
    >,
    mut next_state: ResMut<NextState<AppState>>,
    mut gen_state: ResMut<WorldGenState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut seed_display: Query<&mut Text, With<SeedDisplay>>,
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BTN_PRESSED.into();
                match action {
                    WorldGenButtonAction::Randomize => {
                        gen_state.seed = random_seed();
                        gen_state.seed_str = gen_state.seed.to_string();
                        for mut text in &mut seed_display {
                            text.0 = gen_state.seed_str.clone();
                        }
                    }
                    WorldGenButtonAction::Generate => next_state.set(AppState::InGame),
                    WorldGenButtonAction::Back => next_state.set(AppState::Menu),
                }
            }
            Interaction::Hovered => match action {
                WorldGenButtonAction::Generate => *color = BTN_GENERATE_HOVER.into(),
                WorldGenButtonAction::Back => *color = BTN_CANCEL_HOVER.into(),
                WorldGenButtonAction::Randomize => *color = BTN_HOVER.into(),
            },
            Interaction::None => match action {
                WorldGenButtonAction::Generate => *color = BTN_GENERATE_BG.into(),
                WorldGenButtonAction::Back => *color = BTN_CANCEL_BG.into(),
                WorldGenButtonAction::Randomize => *color = BTN_BG.into(),
            },
        }
    }

    if keys.just_pressed(KeyCode::Enter) {
        next_state.set(AppState::InGame);
    }
}

// seed_box_click removed — input is always focused

fn seed_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut gen_state: ResMut<WorldGenState>,
    mut seed_display: Query<&mut Text, With<SeedDisplay>>,
) {
    // Always focused — only one input field on this screen

    let mut changed = false;
    for key in keys.get_just_pressed() {
        match key {
            KeyCode::Digit0 | KeyCode::Numpad0 => {
                gen_state.seed_str.push('0');
                changed = true;
            }
            KeyCode::Digit1 | KeyCode::Numpad1 => {
                gen_state.seed_str.push('1');
                changed = true;
            }
            KeyCode::Digit2 | KeyCode::Numpad2 => {
                gen_state.seed_str.push('2');
                changed = true;
            }
            KeyCode::Digit3 | KeyCode::Numpad3 => {
                gen_state.seed_str.push('3');
                changed = true;
            }
            KeyCode::Digit4 | KeyCode::Numpad4 => {
                gen_state.seed_str.push('4');
                changed = true;
            }
            KeyCode::Digit5 | KeyCode::Numpad5 => {
                gen_state.seed_str.push('5');
                changed = true;
            }
            KeyCode::Digit6 | KeyCode::Numpad6 => {
                gen_state.seed_str.push('6');
                changed = true;
            }
            KeyCode::Digit7 | KeyCode::Numpad7 => {
                gen_state.seed_str.push('7');
                changed = true;
            }
            KeyCode::Digit8 | KeyCode::Numpad8 => {
                gen_state.seed_str.push('8');
                changed = true;
            }
            KeyCode::Digit9 | KeyCode::Numpad9 => {
                gen_state.seed_str.push('9');
                changed = true;
            }
            KeyCode::Backspace => {
                gen_state.seed_str.pop();
                changed = true;
            }
            _ => {}
        }
    }
    if changed {
        if gen_state.seed_str.is_empty() {
            gen_state.seed = 0;
        } else if let Ok(seed) = gen_state.seed_str.parse::<u64>() {
            gen_state.seed = seed;
        }
        for mut text in &mut seed_display {
            text.0 = gen_state.seed_str.clone();
        }
    }
}

fn update_cursor_blink(
    mut gen_state: ResMut<WorldGenState>,
    mut cursor_query: Query<&mut Visibility, With<SeedCursor>>,
) {
    if gen_state.last_blink.elapsed().as_millis() > 500 {
        gen_state.cursor_blink = !gen_state.cursor_blink;
        gen_state.last_blink = Instant::now();
    }

    let cursor_vis = if gen_state.cursor_blink {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut vis in &mut cursor_query {
        *vis = cursor_vis;
    }
}

fn update_preview(
    mut gen_state: ResMut<WorldGenState>,
    preview_handle: Res<PreviewImageHandle>,
    mut images: ResMut<Assets<Image>>,
    settings: Res<Settings>,
    mut seed_label: Query<&mut Text, With<SeedLabel>>,
) {
    if gen_state.preview_seed == gen_state.seed {
        return;
    }
    let new_image = create_preview_image(gen_state.seed, &settings);
    if let Some(img) = images.get_mut(&preview_handle.0) {
        *img = new_image;
    }
    gen_state.preview_seed = gen_state.seed;
    for mut text in &mut seed_label {
        text.0 = format!("Seed: {}", gen_state.seed);
    }
}

fn random_seed() -> u64 {
    // Use a mix of time with bit mixing (splitmix64) to avoid common prefixes
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let mut z = nanos ^ 0x9E37_79B9_7F4A_7C15;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_115E);
    z ^ (z >> 31)
}

fn create_preview_image(seed: u64, settings: &Settings) -> Image {
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    let w = settings.simulation.world_tiles_width;
    let h = settings.simulation.world_tiles_height;
    let mut grid = WorldGrid::new(w, h);
    let mut rng = StdRng::seed_from_u64(seed ^ 0xB10E_5EED);
    generate_world_biomes(&mut grid, &mut rng, seed);
    let mut border_rng = StdRng::seed_from_u64(seed ^ 0x5701_4E20);
    grid.generate_stone_border(&mut border_rng);
    let mut pixels = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let tile = grid.tile(x, y);
            let (r, g, b) = tile_color(&tile.kind, tile.biome);
            let idx = (y * w + x) * 4;
            pixels[idx] = r;
            pixels[idx + 1] = g;
            pixels[idx + 2] = b;
            pixels[idx + 3] = 255;
        }
    }
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    )
}

fn tile_color(kind: &TileKind, biome: Biome) -> (u8, u8, u8) {
    match kind {
        TileKind::Air => (10, 10, 15),
        TileKind::Water => biome_water_color(biome),
        TileKind::Stone => (90, 90, 95),
        TileKind::Dirt => (80, 60, 40),
        TileKind::Sand => (200, 180, 130),
        TileKind::Coral => (220, 140, 120),
        TileKind::Ice => (180, 210, 230),
        TileKind::Basalt => (50, 45, 50),
        TileKind::Slime => (100, 160, 80),
        TileKind::Salt => (230, 230, 220),
        TileKind::Glowstone => (140, 200, 255),
        TileKind::Magma => (240, 100, 30),
        TileKind::PollutedWater => (50, 70, 40),
        TileKind::BrineWater => (70, 120, 130),
        TileKind::Insulation => (55, 50, 48),
        TileKind::HeatSource => (240, 65, 15),
        TileKind::HeatSink => (15, 115, 220),
    }
}

// ── Load Save Screen ─────────────────────────────────────────────────────────

fn setup_load_save_screen(mut commands: Commands, mut save_list: ResMut<SaveFileList>) {
    save_list.files.clear();
    if let Ok(entries) = fs::read_dir("saves") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "ron") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();
                let path_str = path.to_string_lossy().to_string();
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                save_list.files.push(SaveFileInfo {
                    name,
                    path: path_str,
                    modified,
                });
            }
        }
        save_list
            .files
            .sort_by_key(|b| std::cmp::Reverse(b.modified));
    }

    let has_saves = !save_list.files.is_empty();

    let root_id = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.03, 0.04, 0.05)),
            DespawnOnExit(AppState::LoadSave),
        ))
        .id();

    let panel_id = commands
        .spawn((
            Node {
                width: px(620),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(20)),
                row_gap: px(12),
                border: UiRect::all(px(2)),
                ..default()
            },
            BorderColor::all(PANEL_BORDER),
            BackgroundColor(PANEL_BG),
        ))
        .id();
    commands.entity(root_id).add_child(panel_id);

    let title_id = commands
        .spawn((
            Text::new("LOAD SAVE"),
            TextFont {
                font_size: 28.0,
                ..default()
            },
            TextColor(TITLE_COLOR),
        ))
        .id();
    commands.entity(panel_id).add_child(title_id);

    let divider_id = commands
        .spawn((
            Node {
                height: px(2),
                width: percent(100),
                ..default()
            },
            BackgroundColor(PANEL_BORDER),
        ))
        .id();
    commands.entity(panel_id).add_child(divider_id);

    if !has_saves {
        let msg_id = commands.spawn((
            Text::new("No save files found.\nPlay the game and press F5 or Save Game to create a save."),
            TextFont { font_size: 16.0, ..default() }, TextColor(TEXT_DIM),
        )).id();
        commands.entity(panel_id).add_child(msg_id);
    } else {
        let list_id = commands
            .spawn((Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                max_height: px(360),
                overflow: Overflow::scroll_y(),
                width: percent(100),
                ..default()
            },))
            .id();
        for (i, file) in save_list.files.iter().enumerate() {
            let datetime = format_datetime(file.modified);
            let btn_id = commands
                .spawn((
                    Button,
                    Node {
                        width: percent(100),
                        height: px(48),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        padding: UiRect::horizontal(px(14)),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BackgroundColor(BTN_BG),
                    BorderColor::all(INPUT_BORDER),
                    LoadSaveButtonAction::Load(i),
                    children![
                        (
                            Text::new(&file.name),
                            TextFont {
                                font_size: 18.0,
                                ..default()
                            },
                            TextColor(TEXT_BRIGHT)
                        ),
                        (
                            Text::new(&datetime),
                            TextFont {
                                font_size: 13.0,
                                ..default()
                            },
                            TextColor(TEXT_DIM)
                        ),
                    ],
                ))
                .id();
            commands.entity(list_id).add_child(btn_id);
        }
        commands.entity(panel_id).add_child(list_id);
    }

    let back_id = commands
        .spawn((
            Button,
            Node {
                width: px(140),
                height: px(38),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                margin: UiRect::top(px(8)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(BTN_CANCEL_BG),
            BorderColor::all(INPUT_BORDER),
            LoadSaveButtonAction::Back,
            children![(
                Text::new("Back"),
                TextFont {
                    font_size: 18.0,
                    ..default()
                },
                TextColor(TEXT_BRIGHT)
            )],
        ))
        .id();
    commands.entity(panel_id).add_child(back_id);
}

fn load_save_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &LoadSaveButtonAction),
        (Changed<Interaction>, With<Button>),
    >,
    mut next_state: ResMut<NextState<AppState>>,
    save_list: Res<SaveFileList>,
    mut pending_load: ResMut<crate::save::PendingLoad>,
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BTN_PRESSED.into();
                match action {
                    LoadSaveButtonAction::Load(i) => {
                        if let Some(file) = save_list.files.get(*i) {
                            bevy::log::info!("load_save: selected {}", file.name);
                            pending_load.path = Some(file.path.clone());
                            next_state.set(AppState::InGame);
                        }
                    }
                    LoadSaveButtonAction::Back => next_state.set(AppState::Menu),
                }
            }
            Interaction::Hovered => *color = BTN_HOVER.into(),
            Interaction::None => *color = BTN_BG.into(),
        }
    }
}

fn format_datetime(time: std::time::SystemTime) -> String {
    let secs = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let year = 1970 + (days / 365);
    let day_of_year = days % 365;
    let month = (day_of_year / 30) + 1;
    let day = (day_of_year % 30) + 1;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        year, month, day, hours, minutes
    )
}

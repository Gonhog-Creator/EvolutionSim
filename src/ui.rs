#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::app::AppExit;
use bevy::prelude::*;

use crate::charts::ChartsOpen;
use crate::config::Settings;
use crate::save::LoadedFromSave;
use crate::state::{
    AppState, DebugMenuOpen, DebugZones, DisableCameraDrag, PauseMenuOpen, Paused, SimLog,
    SimSpeed, SimStats, SystemTimings, TerrainMeshDirty, TestScenarioMode, UpsTracker,
};
use crate::world::{N_SPECTRAL_BANDS, SelectedLightBand, SpectralConfig, TileKind, WorldGrid, format_time_of_day};

const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.17, 0.20);
const HOVERED_BUTTON: Color = Color::srgb(0.25, 0.30, 0.35);
const PRESSED_BUTTON: Color = Color::srgb(0.35, 0.75, 0.45);

/// Action dispatched when a main-menu button is pressed.
#[derive(Component, Clone, Copy)]
enum MenuButtonAction {
    NewWorld,
    LoadSave,
    Quit,
}

/// Action dispatched when a test scenario button is pressed.
#[derive(Component, Clone, Copy)]
enum TestScenarioAction {
    PlantDiversity,
}

/// Action dispatched when a pause-menu button is pressed.
#[derive(Component, Clone, Copy)]
enum PauseButtonAction {
    Resume,
    SaveGame,
    SaveAndQuit,
    Analytics,
    MainMenu,
}

/// Marker for the live stats HUD text.
#[derive(Component)]
struct HudText;

/// Marker for the full-screen pause overlay.
#[derive(Component)]
struct PauseOverlay;

/// Marker for the test scenarios overlay.
#[derive(Component)]
struct TestScenariosOverlay;

/// Marker for the debug options panel.
#[derive(Component)]
struct DebugOptions;

/// Marker for the left-side debug info panel.
#[derive(Component)]
struct DebugInfo;

/// Marker for UPS text in the debug info panel.
#[derive(Component)]
struct UpsText;

/// Marker for UPS history text in the debug info panel.
#[derive(Component)]
struct UpsHistoryText;

/// Marker for profiler timings text in the debug info panel.
#[derive(Component)]
struct ProfilerText;

/// Marker for checkbox elements.
#[derive(Component)]
struct Checkbox;

/// Marker for checkmark (the inner tick) elements.
#[derive(Component)]
struct Checkmark;

/// Marker for a light-band selector button.
#[derive(Component)]
struct LightBandButton {
    band: usize,
}

/// Marker for the light-band info label.
#[derive(Component)]
struct LightBandLabel;

/// Marker for the Save Log button in the debug panel.
#[derive(Component)]
struct SaveLogButton;

/// Marker for the save dialog overlay root.
#[derive(Component)]
struct SaveDialogRoot;

/// Marker for the save name display text in the dialog.
#[derive(Component)]
struct SaveNameDisplay;

/// Marker for the save dialog cursor.
#[derive(Component)]
struct SaveDialogCursor;

/// Action for save dialog buttons.
#[derive(Component, Clone, Copy)]
enum SaveDialogAction {
    Confirm,
    Cancel,
}

/// A save file entry button in the save dialog.
#[derive(Component, Clone)]
struct SaveEntryButton {
    name: String,
}

/// Action for zone checkboxes in debug panel.
#[derive(Component, Clone, Copy)]
enum ZoneCheckboxAction {
    PlantZones,
    ShowNutrients,
    ShowTemperature,
    ShowLight,
    TileCreator,
}

/// Marker for the tile creator options panel.
#[derive(Component)]
struct TileCreatorPanel;

/// Marker for the tile creator selection label.
#[derive(Component)]
struct TileCreatorSelectedLabel;

const SELECTED_BUTTON: Color = Color::srgb(0.9, 0.85, 0.2);

/// Button that selects a tile type to paint.
#[derive(Component, Clone, Copy)]
struct TileTypeButton {
    kind: TileKind,
}

/// Button that selects a brush shape/size.
#[derive(Component, Clone, Copy)]
struct TileBrushButton {
    brush: TileBrush,
}

/// Brush sizes for the debug tile painter.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum TileBrush {
    #[default]
    Single,
    Small,
    Medium,
    Large,
}

impl TileBrush {
    fn radius(self) -> i32 {
        match self {
            TileBrush::Single => 0,
            TileBrush::Small => 1,
            TileBrush::Medium => 2,
            TileBrush::Large => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            TileBrush::Single => "1x1",
            TileBrush::Small => "3x3",
            TileBrush::Medium => "5x5",
            TileBrush::Large => "7x7",
        }
    }
}

/// State for the debug tile creator UI.
#[derive(Resource)]
struct DebugTileCreator {
    active: bool,
    selected_tile: TileKind,
    selected_brush: TileBrush,
}

impl Default for DebugTileCreator {
    fn default() -> Self {
        Self {
            active: false,
            selected_tile: TileKind::Water,
            selected_brush: TileBrush::default(),
        }
    }
}

/// Wall-clock time when the application started. Used for performance exports.
#[derive(Resource)]
pub struct AppStartTime(pub std::time::Instant);

impl Default for AppStartTime {
    fn default() -> Self {
        Self(std::time::Instant::now())
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AppStartTime>()
            .init_resource::<DebugZones>()
            .init_resource::<DebugMenuOpen>()
            .init_resource::<DebugTileCreator>()
            .init_resource::<DisableCameraDrag>()
            .init_resource::<TerrainMeshDirty>()
            .init_resource::<UpsTracker>()
            .init_resource::<SimSpeed>()
            .init_resource::<PauseMenuOpen>()
            .init_resource::<TestScenarioMode>()
            .add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(OnEnter(AppState::InGame), (setup_hud, start_paused))
            .add_systems(
                Update,
                (
                    menu_interaction.run_if(in_state(AppState::Menu)),
                    test_scenario_interaction.run_if(in_state(AppState::Menu)),
                    (
                        update_hud,
                        track_frame_time,
                        update_ups_display,
                        update_pause_overlay,
                        update_debug_checkmarks,
                        update_debug_zone_checkbox,
                        update_debug_info,
                        save_log_button_interaction,
                        pause_button_interaction,
                        light_band_button_interaction,
                        update_light_band_label,
                        update_light_band_button_highlights,
                        save_dialog_system,
                        save_dialog_interaction,
                        save_dialog_input,
                    )
                        .run_if(in_state(AppState::InGame)),
                    (
                        tile_creator_panel_system,
                        update_tile_creator_highlights,
                        sync_disable_camera_drag,
                        tile_type_button_interaction,
                        tile_brush_button_interaction,
                        tile_creator_paint,
                        crate::world_mesh::rebuild_terrain_meshes.after(tile_creator_paint),
                    )
                        .run_if(in_state(AppState::InGame)),
                    keyboard_controls,
                ),
            );
    }
}

fn menu_button(label: &str, action: MenuButtonAction) -> impl Bundle {
    (
        Button,
        Node {
            width: px(240),
            height: px(60),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(NORMAL_BUTTON),
        action,
        children![(
            Text::new(label),
            TextFont {
                font_size: 28.0,
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.9, 0.9)),
        )],
    )
}

fn test_scenario_button(label: &str, action: TestScenarioAction) -> impl Bundle {
    (
        Button,
        Node {
            width: px(300),
            height: px(60),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(NORMAL_BUTTON),
        action,
        children![(
            Text::new(label),
            TextFont {
                font_size: 24.0,
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.9, 0.9)),
        )],
    )
}

fn pause_button(label: &str, action: PauseButtonAction) -> impl Bundle {
    (
        Button,
        Node {
            width: px(250),
            height: px(40),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.47, 0.47, 0.47)),
        action,
        children![(
            Text::new(label),
            TextFont {
                font_size: 20.0,
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.9, 0.9)),
        )],
    )
}

fn setup_menu(mut commands: Commands) {
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(24),
            ..default()
        },
        BackgroundColor(Color::srgb(0.04, 0.06, 0.09)),
        DespawnOnExit(AppState::Menu),
        children![
            (
                Text::new("EVOLUTION SIM"),
                TextFont {
                    font_size: 64.0,
                    ..default()
                },
                TextColor(Color::srgb(0.4, 0.9, 0.55)),
            ),
            (
                Text::new("A deterministic neural-evolution sandbox"),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(Color::srgb(0.6, 0.65, 0.7)),
            ),
            menu_button("New World", MenuButtonAction::NewWorld),
            menu_button("Load Save", MenuButtonAction::LoadSave),
            menu_button("Quit", MenuButtonAction::Quit),
        ],
    ));
}

fn spawn_test_scenarios_menu(commands: &mut Commands) {
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(24),
            ..default()
        },
        BackgroundColor(Color::srgb(0.04, 0.06, 0.09)),
        TestScenariosOverlay,
        DespawnOnExit(AppState::Menu),
        children![
            (
                Text::new("Test Scenarios"),
                TextFont {
                    font_size: 64.0,
                    ..default()
                },
                TextColor(Color::srgb(0.4, 0.9, 0.55)),
            ),
            (
                Text::new("Ctrl+Click Load Save to open this menu"),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(Color::srgb(0.6, 0.65, 0.7)),
            ),
            test_scenario_button("Plant Diversity Test (20x20)", TestScenarioAction::PlantDiversity),
        ],
    ));
}

fn menu_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &MenuButtonAction),
        (Changed<Interaction>, With<Button>),
    >,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    for (interaction, mut color, action) in interaction_query.iter_mut() {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                match action {
                    MenuButtonAction::NewWorld => {
                        next_state.set(AppState::WorldGen);
                    }
                    MenuButtonAction::LoadSave => {
                        if keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight) ||
                           keyboard.pressed(KeyCode::SuperLeft) || keyboard.pressed(KeyCode::SuperRight) {
                            spawn_test_scenarios_menu(&mut commands);
                        } else {
                            next_state.set(AppState::LoadSave);
                        }
                    }
                    MenuButtonAction::Quit => {
                        exit.write(AppExit::Success);
                    }
                }
            }
            Interaction::Hovered => *color = HOVERED_BUTTON.into(),
            Interaction::None => *color = NORMAL_BUTTON.into(),
        }
    }
}

fn setup_hud(mut commands: Commands) {
    // Top-left live stats.
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 18.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            left: px(10),
            ..default()
        },
        HudText,
        DespawnOnExit(AppState::InGame),
    ));

    // UPS counter below the main HUD, toggled with debug mode.
    commands.spawn((
        Text::new("UPS: -- / 60"),
        TextFont {
            font_size: 14.0,
            ..default()
        },
        TextColor(Color::srgb(0.8, 0.8, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            top: px(85),
            left: px(10),
            ..default()
        },
        Visibility::Hidden,
        UpsText,
        DespawnOnExit(AppState::InGame),
    ));

    // Full-screen pause overlay, hidden until paused.
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.06, 0.04, 1.0)),
        Visibility::Hidden,
        PauseOverlay,
        DespawnOnExit(AppState::InGame),
        children![
            (
                Text::new("Game Menu"),
                TextFont {
                    font_size: 32.0,
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
            ),
            pause_button("Back to Game", PauseButtonAction::Resume),
            pause_button("Save Game", PauseButtonAction::SaveGame),
            pause_button("Analytics", PauseButtonAction::Analytics),
            pause_button("Save & Main Menu", PauseButtonAction::SaveAndQuit),
            pause_button("Main Menu", PauseButtonAction::MainMenu),
        ],
    ));

    // Left-side debug info panel (UPS, stats), hidden by default.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(110),
            left: px(10),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        Visibility::Hidden,
        DebugInfo,
        DespawnOnExit(AppState::InGame),
        children![
            (
                Text::new("History: --"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.8, 0.8, 0.8)),
                UpsHistoryText,
            ),
            (
                Text::new(""),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.7, 0.85, 0.7)),
                ProfilerText,
            ),
        ],
    ));

    // Debug options in HUD, hidden by default.
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            top: px(10),
            right: px(10),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
        Visibility::Hidden,
        DebugOptions,
        DespawnOnExit(AppState::InGame),
        children![
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (
                        Text::new("Show Plant Zones"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    (
                        Name::new("plant_zone_checkbox"),
                        Button,
                        Checkbox,
                        ZoneCheckboxAction::PlantZones,
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.3, 0.3, 0.3)),
                        children![(
                            Node {
                                width: px(14),
                                height: px(14),
                                margin: UiRect::all(Val::Auto),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.4, 0.9, 0.55)),
                            Visibility::Hidden,
                            Checkmark,
                            Name::new("checkmark"),
                        )],
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (
                        Text::new("Show Nutrients"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    (
                        Name::new("nutrient_checkbox"),
                        Button,
                        Checkbox,
                        ZoneCheckboxAction::ShowNutrients,
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.3, 0.3, 0.3)),
                        children![(
                            Node {
                                width: px(14),
                                height: px(14),
                                margin: UiRect::all(Val::Auto),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.4, 0.9, 0.55)),
                            Visibility::Hidden,
                            Checkmark,
                            Name::new("nutrient_checkmark"),
                        )],
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (
                        Text::new("Show Temperature"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    (
                        Name::new("temp_checkbox"),
                        Button,
                        Checkbox,
                        ZoneCheckboxAction::ShowTemperature,
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.3, 0.3, 0.3)),
                        children![(
                            Node {
                                width: px(14),
                                height: px(14),
                                margin: UiRect::all(Val::Auto),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.4, 0.9, 0.55)),
                            Visibility::Hidden,
                            Checkmark,
                            Name::new("temp_checkmark"),
                        )],
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (
                        Text::new("Show Light"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    (
                        Name::new("light_checkbox"),
                        Button,
                        Checkbox,
                        ZoneCheckboxAction::ShowLight,
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.3, 0.3, 0.3)),
                        children![(
                            Node {
                                width: px(14),
                                height: px(14),
                                margin: UiRect::all(Val::Auto),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.4, 0.9, 0.55)),
                            Visibility::Hidden,
                            Checkmark,
                            Name::new("light_checkmark"),
                        )],
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                children![
                    (
                        Text::new("Tile Creator"),
                        TextFont {
                            font_size: 16.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    (
                        Name::new("tile_creator_checkbox"),
                        Button,
                        Checkbox,
                        ZoneCheckboxAction::TileCreator,
                        Node {
                            width: px(20),
                            height: px(20),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.3, 0.3, 0.3)),
                        children![(
                            Node {
                                width: px(14),
                                height: px(14),
                                margin: UiRect::all(Val::Auto),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.4, 0.9, 0.55)),
                            Visibility::Hidden,
                            Checkmark,
                            Name::new("tile_creator_checkmark"),
                        )],
                    ),
                ],
            ),
            (
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(4),
                    margin: UiRect::top(px(8)),
                    ..default()
                },
                children![
                    (
                        Text::new("Band:"),
                        TextFont {
                            font_size: 14.0,
                            ..default()
                        },
                        TextColor(Color::WHITE)
                    ),
                    (
                        Button,
                        LightBandButton { band: 0 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.7, 0.4, 1.0)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 1 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.1, 0.4, 1.0)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 2 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.1, 0.9, 0.3)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 3 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.9, 0.8, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 4 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(1.0, 0.3, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 5 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.7, 0.15, 0.15)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 6 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.6, 0.1, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 7 },
                        Node {
                            width: px(18),
                            height: px(18),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.5, 0.05, 0.05)),
                        BorderColor::all(Color::NONE),
                    ),
                ],
            ),
            (
                Text::new("Band 0: 300-400 nm (UV)"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.8, 0.8, 0.8)),
                LightBandLabel,
                Node {
                    margin: UiRect::top(px(4)),
                    ..default()
                },
            ),
            (
                Button,
                SaveLogButton,
                Node {
                    padding: UiRect::all(px(8)),
                    margin: UiRect::top(px(8)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(NORMAL_BUTTON),
                children![(
                    Text::new("Save Log"),
                    TextFont {
                        font_size: 16.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.9, 0.9, 0.9)),
                )],
            ),
        ],
    ));
}

fn update_hud(
    stats: Res<SimStats>,
    paused: Res<Paused>,
    sim_speed: Res<SimSpeed>,
    mut query: Query<&mut Text, With<HudText>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let speed_label = match sim_speed.0 {
        1.0 => "1x",
        3.0 => "3x",
        _ => "10x",
    };
    for mut text in &mut query {
        text.0 = format!(
            "Population: {}\n{}\nBirths: {}   Deaths: {}\nSpeed: {}{}",
            stats.population,
            format_time_of_day(stats.elapsed),
            stats.births,
            stats.deaths,
            speed_label,
            if paused.0 { "\n\n[PAUSED]" } else { "" },
        );
    }
    timings.record("ui_hud", _start.elapsed());
}

/// New games start paused at 1x so the player can inspect the world before
/// anything moves. Loaded games keep their saved speed/pause state. The pause
/// menu overlay is always closed on entry.
fn start_paused(
    loaded: Res<LoadedFromSave>,
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut sim_speed: ResMut<SimSpeed>,
) {
    menu_open.0 = false;
    if !loaded.0 {
        paused.0 = true;
        sim_speed.0 = 1.0;
    }
}

fn update_pause_overlay(
    menu_open: Res<PauseMenuOpen>,
    mut query: Query<&mut Visibility, With<PauseOverlay>>,
) {
    for mut vis in &mut query {
        *vis = if menu_open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn test_scenario_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &TestScenarioAction),
        (Changed<Interaction>, With<Button>),
    >,
    mut test_mode: ResMut<TestScenarioMode>,
    mut next_state: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
) {
    for (interaction, mut color, action) in interaction_query.iter_mut() {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                match action {
                    TestScenarioAction::PlantDiversity => {
                        *test_mode = TestScenarioMode::PlantDiversity;
                        settings.simulation.seed = 0xDEADBEEF;
                        settings.simulation.world_width = 990.0;
                        settings.simulation.world_height = 810.0;
                        settings.simulation.world_tiles_width = crate::test_scenarios::TEST_MAP_WIDTH;
                        settings.simulation.world_tiles_height = crate::test_scenarios::TEST_MAP_HEIGHT;
                        next_state.set(AppState::InGame);
                    }
                }
            }
            Interaction::Hovered => *color = HOVERED_BUTTON.into(),
            Interaction::None => *color = NORMAL_BUTTON.into(),
        }
    }
}

fn update_debug_checkmarks(
    debug_open: Res<DebugMenuOpen>,
    debug_zones: Res<DebugZones>,
    tile_creator: Res<DebugTileCreator>,
    mut checkmark_query: Query<(&Name, &mut Visibility), With<Checkmark>>,
    mut debug_options_query: Query<&mut Visibility, (With<DebugOptions>, Without<Checkmark>)>,
) {
    for (name, mut vis) in checkmark_query.iter_mut() {
        match name.as_str() {
            "checkmark" => {
                *vis = if debug_zones.show_plant_zones {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            "nutrient_checkmark" => {
                *vis = if debug_zones.show_nutrients {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            "temp_checkmark" => {
                *vis = if debug_zones.show_temperature {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            "light_checkmark" => {
                *vis = if debug_zones.show_light {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            "tile_creator_checkmark" => {
                *vis = if tile_creator.active {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            _ => {}
        }
    }

    for mut vis in &mut debug_options_query {
        *vis = if debug_open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_debug_zone_checkbox(
    mut debug_zones: ResMut<DebugZones>,
    mut tile_creator: ResMut<DebugTileCreator>,
    mut disable_drag: ResMut<DisableCameraDrag>,
    mut query: Query<
        (&Interaction, &mut BackgroundColor, &ZoneCheckboxAction),
        (Changed<Interaction>, With<Button>, With<Checkbox>),
    >,
) {
    for (interaction, mut color, action) in query.iter_mut() {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                match action {
                    ZoneCheckboxAction::PlantZones => {
                        debug_zones.show_plant_zones = !debug_zones.show_plant_zones;
                    }
                    ZoneCheckboxAction::ShowNutrients => {
                        debug_zones.show_nutrients = !debug_zones.show_nutrients;
                    }
                    ZoneCheckboxAction::ShowTemperature => {
                        debug_zones.show_temperature = !debug_zones.show_temperature;
                    }
                    ZoneCheckboxAction::ShowLight => {
                        debug_zones.show_light = !debug_zones.show_light;
                    }
                    ZoneCheckboxAction::TileCreator => {
                        tile_creator.active = !tile_creator.active;
                        disable_drag.0 = tile_creator.active;
                    }
                }
            }
            Interaction::Hovered => *color = HOVERED_BUTTON.into(),
            Interaction::None => *color = NORMAL_BUTTON.into(),
        }
    }
}

fn pause_button_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &PauseButtonAction),
        (Changed<Interaction>, With<Button>),
    >,
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut next_state: ResMut<NextState<AppState>>,
    mut charts_open: ResMut<ChartsOpen>,
    _save_request: ResMut<crate::save::SaveRequest>,
    mut save_dialog: ResMut<crate::save::SaveDialogState>,
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = Color::srgb(0.35, 0.35, 0.35).into();
                match action {
                    PauseButtonAction::Resume => {
                        paused.0 = false;
                        menu_open.0 = false;
                    }
                    PauseButtonAction::SaveGame => {
                        save_dialog.open = true;
                        save_dialog.quit_after = false;
                        save_dialog.name.clear();
                    }
                    PauseButtonAction::SaveAndQuit => {
                        save_dialog.open = true;
                        save_dialog.quit_after = true;
                        save_dialog.name.clear();
                    }
                    PauseButtonAction::Analytics => {
                        charts_open.0 = true;
                        paused.0 = false;
                        menu_open.0 = false;
                    }
                    PauseButtonAction::MainMenu => {
                        paused.0 = false;
                        menu_open.0 = false;
                        next_state.set(AppState::Menu);
                    }
                }
            }
            Interaction::Hovered => *color = Color::srgb(0.55, 0.55, 0.55).into(),
            Interaction::None => *color = Color::srgb(0.47, 0.47, 0.47).into(),
        }
    }
}

fn save_log_button_interaction(
    mut query: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>, With<SaveLogButton>),
    >,
    log: Res<SimLog>,
    stats: Res<SimStats>,
) {
    for (interaction, mut color) in query.iter_mut() {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                let path = format!(
                    "logs/sim_log_{}.txt",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs()
                );
                if let Err(e) = std::fs::create_dir_all("logs") {
                    bevy::log::error!("save_log: failed to create logs dir: {e}");
                    continue;
                }
                let mut contents = String::new();
                contents.push_str("=== Simulation Log ===\n\n");
                contents.push_str(&format!(
                    "Elapsed: {:.1}s | Population: {} | Births: {} | Deaths: {}\n",
                    stats.elapsed, stats.population, stats.births, stats.deaths
                ));
                contents.push_str(&format!(
                    "Starvation: {} | Age: {} | Combat: {}\n",
                    stats.starvation_deaths, stats.age_deaths, stats.combat_deaths
                ));
                contents.push_str(&format!(
                    "Food eaten: {:.1} | Meat eaten: {:.1} | Nutrients eaten: {:.1} | Buds grown: {} | Biogenesis: {}\n\n",
                    stats.food_eaten, stats.meat_eaten, stats.nutrients_eaten, stats.buds_grown, stats.biogenesis
                ));
                contents.push_str("--- Events ---\n");
                for entry in &log.entries {
                    contents.push_str(entry);
                    contents.push('\n');
                }
                match std::fs::write(&path, contents) {
                    Ok(_) => {
                        bevy::log::info!("save_log: wrote {} entries to {path}", log.entries.len())
                    }
                    Err(e) => bevy::log::error!("save_log: write failed: {e}"),
                }
            }
            Interaction::Hovered => *color = HOVERED_BUTTON.into(),
            Interaction::None => *color = NORMAL_BUTTON.into(),
        }
    }
}

fn light_band_button_interaction(
    mut selected: ResMut<SelectedLightBand>,
    mut query: Query<(&Interaction, &LightBandButton), (Changed<Interaction>, With<Button>)>,
) {
    for (interaction, button) in query.iter_mut() {
        if *interaction == Interaction::Pressed {
            selected.band = button.band.min(N_SPECTRAL_BANDS - 1);
        }
    }
}

fn update_light_band_label(
    selected: Res<SelectedLightBand>,
    spectral_config: Res<SpectralConfig>,
    mut query: Query<&mut Text, With<LightBandLabel>>,
) {
    if selected.is_changed() || spectral_config.is_changed() {
        let band = selected.band.min(N_SPECTRAL_BANDS - 1);
        let start = crate::world::LightSpectrum::band_start_nm(band) as u32;
        let end = crate::world::LightSpectrum::band_start_nm(band + 1) as u32;
        let label = spectral_config.label_band(band);
        for mut text in query.iter_mut() {
            text.0 = format!("Band {}: {}-{} nm ({})", band, start, end, label);
        }
    }
}

fn update_light_band_button_highlights(
    selected: Res<SelectedLightBand>,
    mut query: Query<(&LightBandButton, &mut BorderColor), With<Button>>,
) {
    for (button, mut border) in query.iter_mut() {
        if button.band == selected.band {
            *border = BorderColor::all(Color::WHITE);
        } else {
            *border = BorderColor::all(Color::NONE);
        }
    }
}

fn track_frame_time(time: Res<Time>, mut tracker: ResMut<UpsTracker>) {
    let dt = time.delta_secs();
    tracker.accumulated_time += dt;
    tracker.frame_count += 1;

    // Update every ~0.5 seconds for responsive display
    if tracker.accumulated_time >= 0.5 {
        let avg_dt = tracker.accumulated_time / tracker.frame_count.max(1) as f32;
        let ups = 1.0 / avg_dt;
        let idx = tracker.history_idx;
        tracker.current = ups;
        tracker.history[idx] = ups;
        tracker.history_idx = (idx + 1) % tracker.history.len();
        tracker.accumulated_time = 0.0;
        tracker.frame_count = 0;
    }
}

fn update_ups_display(
    debug_open: Res<DebugMenuOpen>,
    tracker: Res<UpsTracker>,
    mut text_query: Query<(&mut Text, &mut Visibility), With<UpsText>>,
    mut timings: ResMut<SystemTimings>,
) {
    let _start = std::time::Instant::now();
    for (mut text, mut vis) in text_query.iter_mut() {
        *vis = if debug_open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        let ups = tracker.current;
        let ratio = ups / 60.0;
        let color_tag = if ratio >= 0.95 {
            "[OK]"
        } else if ratio >= 0.8 {
            "[WARN]"
        } else {
            "[LOW]"
        };
        text.0 = format!("UPS: {:.1} / 60 {}", ups, color_tag);
    }
    timings.record("ui_ups", _start.elapsed());
}

fn update_debug_info(
    debug_open: Res<DebugMenuOpen>,
    tracker: Res<UpsTracker>,
    mut timings: ResMut<SystemTimings>,
    mut text_query: Query<(&mut Text, Option<&ProfilerText>, Option<&UpsHistoryText>)>,
    mut vis_query: Query<&mut Visibility, With<DebugInfo>>,
) {
    let _start = std::time::Instant::now();
    for mut vis in &mut vis_query {
        *vis = if debug_open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if !debug_open.0 {
        timings.record("ui_debug", _start.elapsed());
        return;
    }

    for (mut text, profiler, history) in text_query.iter_mut() {
        if history.is_some() {
            let avg: f32 = tracker.history.iter().sum::<f32>() / tracker.history.len() as f32;
            let min = tracker
                .history
                .iter()
                .cloned()
                .fold(f32::INFINITY, f32::min);
            let max = tracker.history.iter().cloned().fold(0.0f32, f32::max);
            text.0 = format!("Avg: {:.1}  Min: {:.1}  Max: {:.1}", avg, min, max);
        } else if profiler.is_some() {
            let mut entries: Vec<(&String, &std::time::Duration)> =
                timings.current.iter().collect();
            entries.sort_by(|a, b| b.1.cmp(a.1));
            let total_us: u128 = entries.iter().map(|(_, d)| d.as_micros()).sum();
            let mut lines = Vec::with_capacity(entries.len() + 2);
            lines.push(format!(
                "--- System timings (total: {:.2}ms) ---",
                total_us as f64 / 1000.0
            ));
            for (name, dur) in &entries {
                let us = dur.as_micros();
                let pct = if total_us > 0 {
                    us as f64 / total_us as f64 * 100.0
                } else {
                    0.0
                };
                let bar_len = (pct / 5.0).round() as usize;
                let bar: String = "=".repeat(bar_len);
                lines.push(format!(
                    "{:<14} {:>6.2}ms {:>5.1}% {}",
                    name,
                    us as f64 / 1000.0,
                    pct,
                    bar
                ));
            }
            text.0 = lines.join("\n");
        }
    }
    timings.record("ui_debug", _start.elapsed());
}

fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut debug_open: ResMut<DebugMenuOpen>,
    mut sim_speed: ResMut<SimSpeed>,
    mut exit: MessageWriter<AppExit>,
    mut charts_open: ResMut<ChartsOpen>,
) {
    match state.get() {
        AppState::Menu => {
            if keys.just_pressed(KeyCode::Escape) {
                exit.write(AppExit::Success);
            }
        }
        AppState::WorldGen | AppState::LoadSave => {
            if keys.just_pressed(KeyCode::Escape) {
                next_state.set(AppState::Menu);
            }
        }
        AppState::InGame => {
            if keys.just_pressed(KeyCode::Escape) {
                if charts_open.0 {
                    charts_open.0 = false;
                } else if debug_open.0 {
                    debug_open.0 = false;
                } else {
                    let menu_open = &mut menu_open.0;
                    *menu_open = !*menu_open;
                    paused.0 = *menu_open;
                }
            }
            if keys.just_pressed(KeyCode::Space) {
                paused.0 = !paused.0;
                menu_open.0 = false;
            }
            if keys.just_pressed(KeyCode::KeyM) {
                debug_open.0 = !debug_open.0;
            }
            if keys.just_pressed(KeyCode::Tab) {
                let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                if shift {
                    // Shift+Tab: slow down (10x -> 3x -> 1x -> 10x)
                    sim_speed.0 = match sim_speed.0 {
                        1.0 => 10.0,
                        3.0 => 1.0,
                        _ => 3.0,
                    };
                } else {
                    // Tab: speed up (1x -> 3x -> 10x -> 1x)
                    sim_speed.0 = match sim_speed.0 {
                        1.0 => 3.0,
                        3.0 => 10.0,
                        _ => 1.0,
                    };
                }
            }
        }
    }
}

// ── Tile Creator ─────────────────────────────────────────────────────────────

fn tile_kind_name(kind: TileKind) -> &'static str {
    match kind {
        TileKind::Air => "Air",
        TileKind::Water => "Water",
        TileKind::Stone => "Stone",
        TileKind::Dirt => "Dirt",
        TileKind::Sand => "Sand",
        TileKind::Coral => "Coral",
        TileKind::Ice => "Ice",
        TileKind::Basalt => "Basalt",
        TileKind::Slime => "Slime",
        TileKind::Salt => "Salt",
        TileKind::Glowstone => "Glow",
        TileKind::Magma => "Magma",
        TileKind::PollutedWater => "Polluted",
        TileKind::BrineWater => "Brine",
        TileKind::Insulation => "Insul",
        TileKind::HeatSource => "Heater",
        TileKind::HeatSink => "Cooler",
    }
}

fn tile_type_button(kind: TileKind) -> impl Bundle {
    (
        Button,
        TileTypeButton { kind },
        Node {
            width: px(74),
            height: px(28),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            margin: UiRect::all(px(2)),
            ..default()
        },
        BackgroundColor(kind.color()),
        children![(
            Text::new(tile_kind_name(kind)),
            TextFont {
                font_size: 10.0,
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

fn tile_brush_button(brush: TileBrush) -> impl Bundle {
    (
        Button,
        TileBrushButton { brush },
        Node {
            width: px(46),
            height: px(28),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(NORMAL_BUTTON),
        children![(
            Text::new(brush.label()),
            TextFont {
                font_size: 12.0,
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

fn tile_creator_panel_system(
    mut commands: Commands,
    debug_open: Res<DebugMenuOpen>,
    tile_creator: Res<DebugTileCreator>,
    existing: Query<Entity, With<TileCreatorPanel>>,
) {
    let should_show = debug_open.0 && tile_creator.active;
    let exists = existing.iter().next();

    if !should_show {
        if let Some(entity) = exists {
            commands.entity(entity).despawn();
        }
        return;
    }

    if exists.is_some() {
        return;
    }

    let tile_kinds = [
        TileKind::Air,
        TileKind::Water,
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
        TileKind::PollutedWater,
        TileKind::BrineWater,
        TileKind::Insulation,
        TileKind::HeatSource,
        TileKind::HeatSink,
    ];

    let panel = commands
        .spawn((
            TileCreatorPanel,
            Node {
                position_type: PositionType::Absolute,
                top: px(340),
                right: px(10),
                width: px(260),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::all(px(10)),
                max_height: px(500),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
            DespawnOnExit(AppState::InGame),
        ))
        .id();

    let title = commands
        .spawn((
            Text::new("Tile Creator"),
            TextFont {
                font_size: 16.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ))
        .id();
    commands.entity(panel).add_child(title);

    let label = commands
        .spawn((
            Text::new(format!(
                "{} | {}",
                tile_kind_name(tile_creator.selected_tile),
                tile_creator.selected_brush.label()
            )),
            TextFont {
                font_size: 12.0,
                ..default()
            },
            TextColor(Color::srgb(0.8, 0.8, 0.8)),
            TileCreatorSelectedLabel,
        ))
        .id();
    commands.entity(panel).add_child(label);

    let tile_grid = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(2),
            row_gap: px(2),
            ..default()
        },))
        .id();
    commands.entity(panel).add_child(tile_grid);

    for kind in tile_kinds {
        let btn = commands.spawn(tile_type_button(kind)).id();
        commands.entity(tile_grid).add_child(btn);
    }

    let brush_label = commands
        .spawn((
            Text::new("Brush"),
            TextFont {
                font_size: 14.0,
                ..default()
            },
            TextColor(Color::WHITE),
            Node {
                margin: UiRect::top(px(6)),
                ..default()
            },
        ))
        .id();
    commands.entity(panel).add_child(brush_label);

    let brush_row = commands
        .spawn((Node {
            flex_direction: FlexDirection::Row,
            column_gap: px(4),
            ..default()
        },))
        .id();
    commands.entity(panel).add_child(brush_row);

    for brush in [
        TileBrush::Single,
        TileBrush::Small,
        TileBrush::Medium,
        TileBrush::Large,
    ] {
        let btn = commands.spawn(tile_brush_button(brush)).id();
        commands.entity(brush_row).add_child(btn);
    }
}

fn update_tile_creator_highlights(
    tile_creator: Res<DebugTileCreator>,
    mut type_buttons: Query<(&TileTypeButton, &mut BackgroundColor), Without<TileBrushButton>>,
    mut brush_buttons: Query<(&TileBrushButton, &mut BackgroundColor), Without<TileTypeButton>>,
    mut label: Query<&mut Text, With<TileCreatorSelectedLabel>>,
) {
    if !tile_creator.is_changed() {
        return;
    }

    for (btn, mut bg) in type_buttons.iter_mut() {
        *bg = if btn.kind == tile_creator.selected_tile {
            SELECTED_BUTTON
        } else {
            btn.kind.color()
        }
        .into();
    }

    for (btn, mut bg) in brush_buttons.iter_mut() {
        *bg = if btn.brush == tile_creator.selected_brush {
            SELECTED_BUTTON
        } else {
            NORMAL_BUTTON
        }
        .into();
    }

    for mut text in label.iter_mut() {
        text.0 = format!(
            "{} | {}",
            tile_kind_name(tile_creator.selected_tile),
            tile_creator.selected_brush.label()
        );
    }
}

fn sync_disable_camera_drag(
    debug_open: Res<DebugMenuOpen>,
    tile_creator: Res<DebugTileCreator>,
    mut disable_drag: ResMut<DisableCameraDrag>,
) {
    disable_drag.0 = debug_open.0 && tile_creator.active;
}

fn tile_type_button_interaction(
    mut tile_creator: ResMut<DebugTileCreator>,
    mut query: Query<(&Interaction, &TileTypeButton), Changed<Interaction>>,
) {
    for (interaction, button) in query.iter_mut() {
        if *interaction == Interaction::Pressed {
            tile_creator.selected_tile = button.kind;
        }
    }
}

fn tile_brush_button_interaction(
    mut tile_creator: ResMut<DebugTileCreator>,
    mut query: Query<(&Interaction, &TileBrushButton), Changed<Interaction>>,
) {
    for (interaction, button) in query.iter_mut() {
        if *interaction == Interaction::Pressed {
            tile_creator.selected_brush = button.brush;
        }
    }
}

fn tile_creator_paint(
    mouse_input: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    tile_creator: Res<DebugTileCreator>,
    settings: Res<Settings>,
    mut grid: ResMut<WorldGrid>,
    mut dirty: ResMut<TerrainMeshDirty>,
) {
    if !tile_creator.active || !mouse_input.just_pressed(MouseButton::Left) {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    // Ignore clicks inside the right-side debug UI panels.
    let win_w = window.width();
    let win_h = window.height();
    if cursor_pos.x > win_w - 280.0 && cursor_pos.y < (win_h * 0.75).min(860.0) {
        return;
    }

    let Ok((camera, cam_transform)) = camera_query.single() else {
        return;
    };
    let Ok(world_pos) = camera.viewport_to_world_2d(cam_transform, cursor_pos) else {
        return;
    };

    let (tx, ty) = grid.world_to_tile(
        world_pos,
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let radius = tile_creator.selected_brush.radius();

    let mut changed = false;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let nx = tx as i32 + dx;
            let ny = ty as i32 + dy;
            if nx < 0 || nx >= grid.width as i32 || ny < 0 || ny >= grid.height as i32 {
                continue;
            }
            paint_tile(&mut grid, nx as usize, ny as usize, tile_creator.selected_tile);
            changed = true;
        }
    }

    if changed {
        dirty.0 = true;
    }
}

fn paint_tile(grid: &mut WorldGrid, x: usize, y: usize, kind: TileKind) {
    let tile = grid.tile_mut(x, y);
    tile.kind = kind;
    tile.heat_source = kind.heat_source_value();
    match kind {
        TileKind::HeatSource => tile.temperature = 80.0,
        TileKind::HeatSink => tile.temperature = -2.0,
        _ => {}
    }
}

// ── Save Dialog ──────────────────────────────────────────────────────────────

fn save_dialog_system(
    mut commands: Commands,
    save_dialog: Res<crate::save::SaveDialogState>,
    existing: Query<Entity, With<SaveDialogRoot>>,
) {
    if save_dialog.open && existing.is_empty() {
        // Scan existing saves
        let mut saves: Vec<(String, std::time::SystemTime)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir("saves") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "ron") {
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let modified = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    saves.push((name, modified));
                }
            }
        }
        saves.sort_by_key(|a| std::cmp::Reverse(a.1));

        let root_id = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: percent(100),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                SaveDialogRoot,
            ))
            .id();

        let panel_id = commands
            .spawn((
                Node {
                    width: px(520),
                    max_height: px(560),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(px(20)),
                    row_gap: px(12),
                    border: UiRect::all(px(2)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.08, 0.09, 0.11)),
                BorderColor::all(Color::srgb(0.20, 0.22, 0.25)),
            ))
            .id();
        commands.entity(root_id).add_child(panel_id);

        let title = commands
            .spawn((
                Text::new("SAVE GAME"),
                TextFont {
                    font_size: 24.0,
                    ..default()
                },
                TextColor(Color::srgb(0.55, 0.70, 0.45)),
            ))
            .id();
        commands.entity(panel_id).add_child(title);

        // Save list (scrollable)
        let list_id = commands
            .spawn((Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                max_height: px(340),
                overflow: Overflow::scroll_y(),
                width: percent(100),
                ..default()
            },))
            .id();
        commands.entity(panel_id).add_child(list_id);

        if saves.is_empty() {
            let empty = commands
                .spawn((
                    Text::new("No existing saves. Type a name below and press Save."),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.50, 0.53, 0.57)),
                ))
                .id();
            commands.entity(list_id).add_child(empty);
        } else {
            for (name, modified) in &saves {
                let datetime = format_save_date(*modified);
                let entry_btn = commands
                    .spawn((
                        Button,
                        Node {
                            width: percent(100),
                            height: px(40),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::horizontal(px(12)),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.14, 0.16, 0.19)),
                        BorderColor::all(Color::srgb(0.15, 0.17, 0.20)),
                        SaveEntryButton { name: name.clone() },
                        children![
                            (
                                Text::new(name),
                                TextFont {
                                    font_size: 16.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.92, 0.93, 0.95))
                            ),
                            (
                                Text::new(&datetime),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.50, 0.53, 0.57))
                            ),
                        ],
                    ))
                    .id();
                commands.entity(list_id).add_child(entry_btn);
            }
        }

        // Name input field at bottom
        let label = commands
            .spawn((
                Text::new("Filename:"),
                TextFont {
                    font_size: 14.0,
                    ..default()
                },
                TextColor(Color::srgb(0.50, 0.53, 0.57)),
            ))
            .id();
        commands.entity(panel_id).add_child(label);

        let input_id = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: px(36),
                    padding: UiRect::horizontal(px(12)),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.08, 0.10, 0.14)),
                BorderColor::all(Color::srgb(0.35, 0.55, 0.85)),
                children![(
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    children![
                        (
                            Text::new(&save_dialog.name),
                            TextFont {
                                font_size: 18.0,
                                ..default()
                            },
                            TextColor(Color::srgb(0.92, 0.93, 0.95)),
                            SaveNameDisplay
                        ),
                        (
                            Node {
                                width: px(2),
                                height: px(18),
                                margin: UiRect::left(px(2)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.92, 0.93, 0.95)),
                            SaveDialogCursor
                        ),
                    ],
                ),],
            ))
            .id();
        commands.entity(panel_id).add_child(input_id);

        // Button row
        let btn_row = commands
            .spawn((Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(12),
                ..default()
            },))
            .id();
        commands.entity(panel_id).add_child(btn_row);

        let cancel_btn = commands
            .spawn((
                Button,
                Node {
                    flex_grow: 1.0,
                    height: px(38),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.25, 0.14, 0.14)),
                BorderColor::all(Color::srgb(0.15, 0.17, 0.20)),
                SaveDialogAction::Cancel,
                children![(
                    Text::new("Cancel"),
                    TextFont {
                        font_size: 18.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.92, 0.93, 0.95))
                )],
            ))
            .id();
        commands.entity(btn_row).add_child(cancel_btn);

        let confirm_btn = commands
            .spawn((
                Button,
                Node {
                    flex_grow: 1.0,
                    height: px(38),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.18, 0.30, 0.18)),
                BorderColor::all(Color::srgb(0.15, 0.17, 0.20)),
                SaveDialogAction::Confirm,
                children![(
                    Text::new("Save"),
                    TextFont {
                        font_size: 18.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.92, 0.93, 0.95))
                )],
            ))
            .id();
        commands.entity(btn_row).add_child(confirm_btn);
    }

    if !save_dialog.open {
        for entity in existing.iter() {
            commands.entity(entity).despawn();
        }
    }
}

fn save_dialog_interaction(
    mut interaction_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&SaveDialogAction>,
            Option<&SaveEntryButton>,
        ),
        (Changed<Interaction>, With<Button>),
    >,
    mut save_dialog: ResMut<crate::save::SaveDialogState>,
    mut save_request: ResMut<crate::save::SaveRequest>,
    mut name_display: Query<&mut Text, With<SaveNameDisplay>>,
) {
    for (interaction, mut color, action, entry) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                if let Some(action) = action {
                    *color = Color::srgb(0.30, 0.45, 0.30).into();
                    match action {
                        SaveDialogAction::Confirm => {
                            save_request.requested = true;
                            save_request.quit_after = save_dialog.quit_after;
                            save_request.name = if save_dialog.name.is_empty() {
                                None
                            } else {
                                Some(save_dialog.name.clone())
                            };
                            save_dialog.open = false;
                        }
                        SaveDialogAction::Cancel => {
                            save_dialog.open = false;
                        }
                    }
                } else if let Some(entry) = entry {
                    // Clicking a save entry fills the name field
                    *color = Color::srgb(0.22, 0.26, 0.30).into();
                    save_dialog.name = entry.name.clone();
                    for mut text in &mut name_display {
                        text.0 = save_dialog.name.clone();
                    }
                }
            }
            Interaction::Hovered => {
                *color = Color::srgb(0.22, 0.26, 0.30).into();
            }
            Interaction::None => {
                if action.is_some() {
                    match action {
                        Some(SaveDialogAction::Confirm) => {
                            *color = Color::srgb(0.18, 0.30, 0.18).into()
                        }
                        Some(SaveDialogAction::Cancel) => {
                            *color = Color::srgb(0.25, 0.14, 0.14).into()
                        }
                        None => {}
                    }
                } else {
                    *color = Color::srgb(0.14, 0.16, 0.19).into();
                }
            }
        }
    }
}

fn save_dialog_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut save_dialog: ResMut<crate::save::SaveDialogState>,
    mut save_request: ResMut<crate::save::SaveRequest>,
    mut name_display: Query<&mut Text, With<SaveNameDisplay>>,
) {
    if !save_dialog.open {
        return;
    }

    let mut changed = false;
    for key in keys.get_just_pressed() {
        match key {
            KeyCode::Enter => {
                save_request.requested = true;
                save_request.quit_after = save_dialog.quit_after;
                save_request.name = if save_dialog.name.is_empty() {
                    None
                } else {
                    Some(save_dialog.name.clone())
                };
                save_dialog.open = false;
                return;
            }
            KeyCode::Escape => {
                save_dialog.open = false;
                return;
            }
            KeyCode::Backspace => {
                save_dialog.name.pop();
                changed = true;
            }
            KeyCode::Space => {
                save_dialog.name.push(' ');
                changed = true;
            }
            KeyCode::Minus => {
                save_dialog.name.push('-');
                changed = true;
            }
            _ => {}
        }
    }

    for key in keys.get_just_pressed() {
        let c = match key {
            KeyCode::KeyA => 'a',
            KeyCode::KeyB => 'b',
            KeyCode::KeyC => 'c',
            KeyCode::KeyD => 'd',
            KeyCode::KeyE => 'e',
            KeyCode::KeyF => 'f',
            KeyCode::KeyG => 'g',
            KeyCode::KeyH => 'h',
            KeyCode::KeyI => 'i',
            KeyCode::KeyJ => 'j',
            KeyCode::KeyK => 'k',
            KeyCode::KeyL => 'l',
            KeyCode::KeyM => 'm',
            KeyCode::KeyN => 'n',
            KeyCode::KeyO => 'o',
            KeyCode::KeyP => 'p',
            KeyCode::KeyQ => 'q',
            KeyCode::KeyR => 'r',
            KeyCode::KeyS => 's',
            KeyCode::KeyT => 't',
            KeyCode::KeyU => 'u',
            KeyCode::KeyV => 'v',
            KeyCode::KeyW => 'w',
            KeyCode::KeyX => 'x',
            KeyCode::KeyY => 'y',
            KeyCode::KeyZ => 'z',
            KeyCode::Digit0 | KeyCode::Numpad0 => '0',
            KeyCode::Digit1 | KeyCode::Numpad1 => '1',
            KeyCode::Digit2 | KeyCode::Numpad2 => '2',
            KeyCode::Digit3 | KeyCode::Numpad3 => '3',
            KeyCode::Digit4 | KeyCode::Numpad4 => '4',
            KeyCode::Digit5 | KeyCode::Numpad5 => '5',
            KeyCode::Digit6 | KeyCode::Numpad6 => '6',
            KeyCode::Digit7 | KeyCode::Numpad7 => '7',
            KeyCode::Digit8 | KeyCode::Numpad8 => '8',
            KeyCode::Digit9 | KeyCode::Numpad9 => '9',
            _ => continue,
        };
        if save_dialog.name.len() < 30 {
            save_dialog.name.push(c);
            changed = true;
        }
    }

    if changed {
        for mut text in &mut name_display {
            text.0 = save_dialog.name.clone();
        }
    }
}

fn format_save_date(time: std::time::SystemTime) -> String {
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

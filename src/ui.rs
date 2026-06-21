use bevy::app::AppExit;
use bevy::prelude::*;

use crate::charts::ChartsOpen;
use crate::config::Settings;
use crate::state::{AppState, DebugMenuOpen, DebugZones, Paused, SimLog, SimSpeed, SimStats, SystemTimings, UpsTracker};
use crate::world::{format_time_of_day, SelectedLightBand, SpectralConfig, N_SPECTRAL_BANDS};

const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.17, 0.20);
const HOVERED_BUTTON: Color = Color::srgb(0.25, 0.30, 0.35);
const PRESSED_BUTTON: Color = Color::srgb(0.35, 0.75, 0.45);

/// Action dispatched when a main-menu button is pressed.
#[derive(Component, Clone, Copy)]
enum MenuButtonAction {
    Play,
    Quit,
}

/// Action dispatched when a pause-menu button is pressed.
#[derive(Component, Clone, Copy)]
enum PauseButtonAction {
    Resume,
    MainMenu,
    Analytics,
}

/// Marker for the live stats HUD text.
#[derive(Component)]
struct HudText;

/// Marker for the full-screen pause overlay.
#[derive(Component)]
struct PauseOverlay;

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

/// Action for zone checkboxes in debug panel.
#[derive(Component, Clone, Copy)]
enum ZoneCheckboxAction {
    PlantZones,
    ShowNutrients,
    ShowTemperature,
    ShowLight,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DebugZones>()
            .init_resource::<DebugMenuOpen>()
            .init_resource::<UpsTracker>()
            .init_resource::<SimSpeed>()
            .add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(OnEnter(AppState::InGame), setup_hud)
            .add_systems(
                Update,
                (
                    menu_interaction.run_if(in_state(AppState::Menu)),
                    (update_hud, track_frame_time, update_ups_display, update_pause_overlay, update_debug_checkmarks, update_debug_zone_checkbox, update_debug_info, save_log_button_interaction, pause_button_interaction, light_band_button_interaction, update_light_band_label, update_light_band_button_highlights).run_if(in_state(AppState::InGame)),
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
            menu_button("Play", MenuButtonAction::Play),
            menu_button("Quit", MenuButtonAction::Quit),
        ],
    ));
}

fn menu_interaction(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor, &MenuButtonAction),
        (Changed<Interaction>, With<Button>),
    >,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut settings: ResMut<Settings>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                match action {
                    MenuButtonAction::Play => {
                        // Randomize world seed on every new start
                        // unless the user holds Shift for a deterministic run.
                        let shift_held = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                        if !shift_held {
                            let time_seed = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap()
                                .as_nanos() as u64;
                            settings.simulation.seed = time_seed;
                        }
                        next_state.set(AppState::InGame);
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
            pause_button("Analytics", PauseButtonAction::Analytics),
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
                    column_gap: px(4),
                    margin: UiRect::top(px(8)),
                    ..default()
                },
                children![
                    (Text::new("Band:"), TextFont { font_size: 14.0, ..default() }, TextColor(Color::WHITE)),
                    (
                        Button,
                        LightBandButton { band: 0 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.7, 0.4, 1.0)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 1 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.1, 0.4, 1.0)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 2 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.1, 0.9, 0.3)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 3 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.9, 0.8, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 4 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(1.0, 0.3, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 5 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.7, 0.15, 0.15)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 6 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.6, 0.1, 0.1)),
                        BorderColor::all(Color::NONE),
                    ),
                    (
                        Button,
                        LightBandButton { band: 7 },
                        Node { width: px(18), height: px(18), border: UiRect::all(px(2)), ..default() },
                        BackgroundColor(Color::srgb(0.5, 0.05, 0.05)),
                        BorderColor::all(Color::NONE),
                    ),
                ],
            ),
            (
                Text::new("Band 0: 300-400 nm (UV)"),
                TextFont { font_size: 12.0, ..default() },
                TextColor(Color::srgb(0.8, 0.8, 0.8)),
                LightBandLabel,
                Node { margin: UiRect::top(px(4)), ..default() },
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
) {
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
}

fn update_pause_overlay(
    paused: Res<Paused>,
    mut query: Query<&mut Visibility, With<PauseOverlay>>,
) {
    for mut vis in &mut query {
        *vis = if paused.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn update_debug_checkmarks(
    debug_open: Res<DebugMenuOpen>,
    debug_zones: Res<DebugZones>,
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
    mut query: Query<(&Interaction, &mut BackgroundColor, &ZoneCheckboxAction), (Changed<Interaction>, With<Button>, With<Checkbox>)>,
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
    mut next_state: ResMut<NextState<AppState>>,
    mut charts_open: ResMut<ChartsOpen>,
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = Color::srgb(0.35, 0.35, 0.35).into();
                match action {
                    PauseButtonAction::Resume => {
                        paused.0 = false;
                    }
                    PauseButtonAction::Analytics => {
                        charts_open.0 = true;
                        paused.0 = false;
                    }
                    PauseButtonAction::MainMenu => {
                        paused.0 = false;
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
    mut query: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<Button>, With<SaveLogButton>)>,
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
                    Ok(_) => bevy::log::info!("save_log: wrote {} entries to {path}", log.entries.len()),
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

fn track_frame_time(
    time: Res<Time>,
    mut tracker: ResMut<UpsTracker>,
) {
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
) {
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
}

fn update_debug_info(
    debug_open: Res<DebugMenuOpen>,
    tracker: Res<UpsTracker>,
    timings: Res<SystemTimings>,
    mut text_query: Query<(&mut Text, Option<&ProfilerText>, Option<&UpsHistoryText>)>,
    mut vis_query: Query<&mut Visibility, With<DebugInfo>>,
) {
    for mut vis in &mut vis_query {
        *vis = if debug_open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if !debug_open.0 {
        return;
    }

    for (mut text, profiler, history) in text_query.iter_mut() {
        if let Some(_) = history {
            let avg: f32 = tracker.history.iter().sum::<f32>() / tracker.history.len() as f32;
            let min = tracker.history.iter().cloned().fold(f32::INFINITY, f32::min);
            let max = tracker.history.iter().cloned().fold(0.0f32, f32::max);
            text.0 = format!("Avg: {:.1}  Min: {:.1}  Max: {:.1}", avg, min, max);
        } else if profiler.is_some() {
            let mut entries: Vec<(&String, &std::time::Duration)> = timings.0.iter().collect();
            entries.sort_by(|a, b| b.1.cmp(a.1));
            let total_us: u128 = entries.iter().map(|(_, d)| d.as_micros()).sum();
            let mut lines = Vec::with_capacity(entries.len() + 2);
            lines.push(format!("--- System timings (total: {:.2}ms) ---", total_us as f64 / 1000.0));
            for (name, dur) in &entries {
                let us = dur.as_micros();
                let pct = if total_us > 0 { us as f64 / total_us as f64 * 100.0 } else { 0.0 };
                let bar_len = (pct / 5.0).round() as usize;
                let bar: String = "=".repeat(bar_len);
                lines.push(format!("{:<14} {:>6.2}ms {:>5.1}% {}", name, us as f64 / 1000.0, pct, bar));
            }
            text.0 = lines.join("\n");
        }
    }
}

fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut paused: ResMut<Paused>,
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
        AppState::InGame => {
            if keys.just_pressed(KeyCode::Escape) {
                if charts_open.0 {
                    charts_open.0 = false;
                } else if debug_open.0 {
                    debug_open.0 = false;
                } else {
                    paused.0 = !paused.0;
                }
            }
            if !paused.0 && keys.just_pressed(KeyCode::KeyM) {
                debug_open.0 = !debug_open.0;
            }
            if !paused.0 && keys.just_pressed(KeyCode::Tab) {
                // Cycle: Normal (1x) -> Fast (3x) -> Ultrafast (10x) -> Normal
                sim_speed.0 = match sim_speed.0 {
                    1.0 => 3.0,
                    3.0 => 10.0,
                    _ => 1.0,
                };
            }
        }
    }
}

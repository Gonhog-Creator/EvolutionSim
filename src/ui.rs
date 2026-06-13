use bevy::app::AppExit;
use bevy::prelude::*;

use crate::state::{AppState, Paused, SimStats};

const NORMAL_BUTTON: Color = Color::srgb(0.15, 0.17, 0.20);
const HOVERED_BUTTON: Color = Color::srgb(0.25, 0.30, 0.35);
const PRESSED_BUTTON: Color = Color::srgb(0.35, 0.75, 0.45);

/// Action dispatched when a main-menu button is pressed.
#[derive(Component, Clone, Copy)]
enum MenuButtonAction {
    Play,
    Quit,
}

/// Marker for the live stats HUD text.
#[derive(Component)]
struct HudText;

/// Marker for the full-screen pause overlay.
#[derive(Component)]
struct PauseOverlay;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Menu), setup_menu)
            .add_systems(OnEnter(AppState::InGame), setup_hud)
            .add_systems(
                Update,
                (
                    menu_interaction.run_if(in_state(AppState::Menu)),
                    (update_hud, update_pause_overlay).run_if(in_state(AppState::InGame)),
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
) {
    for (interaction, mut color, action) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                *color = PRESSED_BUTTON.into();
                match action {
                    MenuButtonAction::Play => next_state.set(AppState::InGame),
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

    // Full-screen pause overlay, hidden until paused.
    commands.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
        Visibility::Hidden,
        PauseOverlay,
        DespawnOnExit(AppState::InGame),
        children![
            (
                Text::new("PAUSED"),
                TextFont {
                    font_size: 56.0,
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.95, 0.95)),
            ),
            (
                Text::new("Esc: Resume     M: Main Menu     F5: Save     F9: Load"),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.8, 0.85)),
            ),
        ],
    ));
}

fn update_hud(
    stats: Res<SimStats>,
    paused: Res<Paused>,
    mut query: Query<&mut Text, With<HudText>>,
) {
    for mut text in &mut query {
        text.0 = format!(
            "Population: {}\nTime: {:.0}s\nBirths: {}   Deaths: {}{}",
            stats.population,
            stats.elapsed,
            stats.births,
            stats.deaths,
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

fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut paused: ResMut<Paused>,
    mut exit: MessageWriter<AppExit>,
) {
    match state.get() {
        AppState::Menu => {
            if keys.just_pressed(KeyCode::Escape) {
                exit.write(AppExit::Success);
            }
        }
        AppState::InGame => {
            if keys.just_pressed(KeyCode::Escape) {
                paused.0 = !paused.0;
            }
            if paused.0 && keys.just_pressed(KeyCode::KeyM) {
                paused.0 = false;
                next_state.set(AppState::Menu);
            }
        }
    }
}

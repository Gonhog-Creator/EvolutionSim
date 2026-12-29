//! Central keymap resource — single source of truth for bindings (P4-9),
//! plus the `keyboard_controls` system handling global hotkeys (P4-11).

#![allow(dead_code)]

use bevy::app::AppExit;
use bevy::prelude::*;

use crate::charts::ChartsOpen;
use crate::state::{AppState, PauseMenuOpen, Paused, SimSpeed};
use crate::ui::layout::{RightTab, UiLayout};

/// One hotkey binding: human label + the key that triggers it.
#[derive(Debug, Clone)]
pub struct Binding {
    pub action: &'static str,
    pub key: KeyCode,
    pub key_label: &'static str,
}

/// Single source of truth for the game's keyboard bindings.
#[derive(Resource, Debug)]
pub struct Keymap {
    pub bindings: Vec<Binding>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self {
            bindings: vec![
                Binding {
                    action: "Pan camera",
                    key: KeyCode::KeyW,
                    key_label: "WASD / arrows",
                },
                Binding {
                    action: "Zoom",
                    key: KeyCode::Equal,
                    key_label: "Scroll / + / −",
                },
                Binding {
                    action: "Go to where most life is",
                    key: KeyCode::KeyH,
                    key_label: "H",
                },
                Binding {
                    action: "Watch mode",
                    key: KeyCode::F2,
                    key_label: "F2",
                },
                Binding {
                    action: "Journal",
                    key: KeyCode::KeyJ,
                    key_label: "J",
                },
                Binding {
                    action: "Layers",
                    key: KeyCode::KeyL,
                    key_label: "L",
                },
                Binding {
                    action: "Look at heat, oxygen, food and more",
                    key: KeyCode::Digit1,
                    key_label: "1 to 7, 0 for none",
                },
                Binding {
                    action: "Quick load · replaces current ocean",
                    key: KeyCode::F9,
                    key_label: "F9",
                },
                Binding {
                    action: "Pause / Play",
                    key: KeyCode::Space,
                    key_label: "Space",
                },
                Binding {
                    action: "Cycle speed",
                    key: KeyCode::Tab,
                    key_label: "Tab",
                },
                Binding {
                    action: "Cycle speed backwards",
                    key: KeyCode::Tab,
                    key_label: "Shift+Tab",
                },
                Binding {
                    action: "Follow selected",
                    key: KeyCode::KeyF,
                    key_label: "F",
                },
                Binding {
                    action: "Analytics panel",
                    key: KeyCode::KeyG,
                    key_label: "G",
                },
                Binding {
                    action: "Tools panel",
                    key: KeyCode::KeyM,
                    key_label: "M",
                },
                Binding {
                    action: "Break a wall",
                    key: KeyCode::KeyB,
                    key_label: "B",
                },
                Binding {
                    action: "Quick save",
                    key: KeyCode::F5,
                    key_label: "F5",
                },
                Binding {
                    action: "Pause menu",
                    key: KeyCode::Escape,
                    key_label: "Esc",
                },
                Binding {
                    action: "Help",
                    key: KeyCode::F1,
                    key_label: "F1",
                },
            ],
        }
    }
}

impl Keymap {
    pub fn show(&self, ui: &mut bevy_egui::egui::Ui) {
        let accent = crate::ui::theme::ThemeColors::load().accent;
        bevy_egui::egui::Grid::new("controls")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for b in &self.bindings {
                    ui.colored_label(accent, b.key_label);
                    ui.label(b.action);
                    ui.end_row();
                }
            });
    }
    /// Look up the key label for an action name (for tooltips).
    pub fn label_for(&self, action: &str) -> Option<&'static str> {
        self.bindings
            .iter()
            .find(|b| b.action == action)
            .map(|b| b.key_label)
    }
}

/// Global keyboard controls (moved from legacy.rs in P4-11).
///
#[allow(clippy::too_many_arguments)]
pub fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut onboarding: ResMut<crate::ui::onboarding::OnboardingState>,
    mut sim_speed: ResMut<SimSpeed>,
    mut exit: MessageWriter<AppExit>,
    mut charts_open: ResMut<ChartsOpen>,
    mut layout: ResMut<UiLayout>,
    mut dialog: Option<ResMut<crate::save::SaveDialogState>>,
    mut settings: Option<ResMut<crate::ui::settings::SettingsState>>,
) {
    match state.get() {
        AppState::Menu => {
            if keys.just_pressed(KeyCode::Escape) {
                exit.write(AppExit::Success);
            }
        }
        AppState::WorldGen | AppState::Lab | AppState::LoadSave => {
            if keys.just_pressed(KeyCode::Escape) {
                next_state.set(AppState::Menu);
            }
        }
        AppState::InGame => {
            if let Some(d) = dialog.as_mut()
                && d.open
            {
                if keys.just_pressed(KeyCode::Escape) {
                    d.open = false;
                }
                return;
            }
            if let Some(s) = settings.as_mut()
                && s.open
            {
                if keys.just_pressed(KeyCode::Escape) {
                    s.open = false;
                    s.working = None;
                }
                return;
            }
            let escape = keys.just_pressed(KeyCode::Escape);
            if onboarding.show_onboarding && keys.just_pressed(KeyCode::Space) && !escape {
                onboarding.show_onboarding = false;
                paused.0 = false;
                return;
            }
            if onboarding.help_open || onboarding.show_onboarding {
                if escape {
                    onboarding.help_open = false;
                    onboarding.show_onboarding = false;
                }
                return;
            }
            if menu_open.0 {
                if escape {
                    menu_open.0 = false;
                    paused.0 = false;
                }
                return;
            }
            if keys.just_pressed(KeyCode::F2) {
                layout.watch = !layout.watch;
            }
            if escape {
                if layout.watch {
                    layout.watch = false;
                } else if charts_open.0 || layout.right_panel_open {
                    charts_open.0 = false;
                    layout.right_panel_open = false;
                } else {
                    menu_open.0 = true;
                    paused.0 = true;
                }
                return;
            }
            for (key, tab) in [
                (KeyCode::KeyG, RightTab::Analytics),
                (KeyCode::KeyJ, RightTab::Journal),
                (KeyCode::KeyL, RightTab::Layers),
                (KeyCode::KeyM, RightTab::Tools),
            ] {
                if keys.just_pressed(key) {
                    layout.toggle_panel(tab, &mut charts_open);
                }
            }
            if keys.just_pressed(KeyCode::Space) {
                paused.0 = !paused.0;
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

/// Bevy still receives raw input when egui owns a modal. Gate world controls
/// separately from pause so a player can inspect a frozen ocean.
pub(crate) fn world_input_enabled(
    state: Res<State<AppState>>,
    menu: Option<Res<PauseMenuOpen>>,
    save: Option<Res<crate::save::SaveDialogState>>,
    settings: Option<Res<crate::ui::settings::SettingsState>>,
    guide: Option<Res<crate::ui::onboarding::OnboardingState>>,
) -> bool {
    *state.get() == AppState::InGame
        && !menu.is_some_and(|m| m.0)
        && !save.is_some_and(|s| s.open)
        && !settings.is_some_and(|s| s.open)
        && !guide.is_some_and(|s| s.help_open || s.show_onboarding)
}

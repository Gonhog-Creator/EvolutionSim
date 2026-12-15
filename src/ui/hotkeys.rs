//! Central keymap resource — single source of truth for bindings (P4-9),
//! plus the `keyboard_controls` system handling global hotkeys (P4-11).

#![allow(dead_code)]

use bevy::app::AppExit;
use bevy::prelude::*;

use crate::charts::ChartsOpen;
use crate::state::{AppState, DebugMenuOpen, PauseMenuOpen, Paused, SimSpeed};
use crate::ui::layout::UiLayout;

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
                    action: "Slow down",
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
                    action: "Debug menu",
                    key: KeyCode::KeyM,
                    key_label: "M",
                },
                Binding {
                    action: "Save game",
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
/// Menu: Esc quits. WorldGen/LoadSave: Esc returns to Menu.
/// InGame: Esc closes panels (charts > debug > pause menu), Space pauses,
/// M toggles the debug flag, Tab/Shift+Tab cycles sim speed.
#[allow(clippy::too_many_arguments)]
pub fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut paused: ResMut<Paused>,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut debug_open: ResMut<DebugMenuOpen>,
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
        AppState::WorldGen | AppState::LoadSave => {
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
                }
                return;
            }
            if keys.just_pressed(KeyCode::F2) && !menu_open.0 {
                layout.watch = !layout.watch;
            }
            if layout.watch && keys.just_pressed(KeyCode::Escape) {
                layout.watch = false;
                return;
            }
            if keys.just_pressed(KeyCode::KeyG) && !menu_open.0 {
                layout.watch = false;
                if layout.right_panel_open || charts_open.0 {
                    layout.right_panel_open = false;
                    charts_open.0 = false;
                } else {
                    layout.right_tab = crate::ui::layout::RightTab::Analytics;
                    layout.right_panel_open = true;
                }
            }
            if keys.just_pressed(KeyCode::Escape) {
                if charts_open.0 || layout.right_panel_open {
                    charts_open.0 = false;
                    layout.right_panel_open = false;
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

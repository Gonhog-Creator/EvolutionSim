//! egui settings screen for EvolutionSim (P4-5).
//!
//! Tabs: Graphics (resolution, vsync, UI scale), Simulation (target UPS,
//! autosave interval/slots, pop cap), Controls (read-only keymap),
//! Accessibility (session UI scale). Writes `settings.ron`.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use serde::Serialize;

use crate::config::Settings;
use crate::ui::theme;

/// Resource tracking whether the settings screen is open and which tab.
#[derive(Resource, Default)]
pub struct SettingsState {
    pub open: bool,
    pub tab: SettingsTab,
    /// Working copy of settings (edited in the UI, applied on Save).
    pub working: Option<Settings>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Graphics,
    Simulation,
    Controls,
    Accessibility,
}

/// Render the egui settings screen modal.
#[allow(clippy::too_many_arguments)]
pub fn settings_screen_system(
    mut ctx: EguiContexts,
    mut state: ResMut<SettingsState>,
    mut current_settings: ResMut<Settings>,
    keymap: Res<crate::ui::hotkeys::Keymap>,
    mut clock: ResMut<Time<Fixed>>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut error: Local<Option<String>>,
    mut zoom: Local<f32>,
    mut scale: Single<&mut bevy_egui::EguiContextSettings, With<bevy_egui::PrimaryEguiContext>>,
) {
    if !state.open {
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    // Initialize working copy on first open
    if state.working.is_none() {
        state.working = Some(current_settings.clone());
        *error = None;
        *zoom = scale.scale_factor;
    }

    egui::Modal::new(egui::Id::new("settings")).show(ctx, |ui| {
        ui.set_width(430.0_f32.min(ctx.content_rect().width() * 0.86));
        ui.heading("Settings");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut state.tab, SettingsTab::Graphics, "Graphics");
            ui.selectable_value(&mut state.tab, SettingsTab::Simulation, "Simulation");
            ui.selectable_value(&mut state.tab, SettingsTab::Controls, "Controls");
            ui.selectable_value(&mut state.tab, SettingsTab::Accessibility, "Accessibility");
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .max_height(ctx.content_rect().height() * 0.54)
            .show(ui, |ui| {
                // Tab content — borrow working copy mutably only in this scope
                {
                    let tab = state.tab;
                    let working = state.working.as_mut().unwrap();
                    match tab {
                        SettingsTab::Graphics => {
                            theme::section_header(ui, "Graphics");
                            ui.horizontal(|ui| {
                                ui.label("Resolution:");
                                ui.add(
                                    egui::DragValue::new(&mut working.graphics.width)
                                        .range(800..=3840)
                                        .suffix("px"),
                                );
                                ui.label("x");
                                ui.add(
                                    egui::DragValue::new(&mut working.graphics.height)
                                        .range(600..=2160)
                                        .suffix("px"),
                                );
                            });
                            ui.checkbox(&mut working.graphics.vsync, "VSync");
                        }
                        SettingsTab::Simulation => {
                            theme::section_header(ui, "Simulation");
                            ui.horizontal(|ui| {
                                ui.label("Target UPS:");
                                ui.add(
                                    egui::DragValue::new(&mut working.simulation.target_ups)
                                        .range(10.0..=120.0)
                                        .speed(0.1),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label("Population Cap:");
                                ui.add(
                                    egui::DragValue::new(&mut working.simulation.population_cap)
                                        .range(50..=10000)
                                        .speed(1.0),
                                );
                            });
                            ui.checkbox(
                                &mut working.simulation.autosave_enabled,
                                "Autosave Enabled",
                            );
                            if working.simulation.autosave_enabled {
                                ui.horizontal(|ui| {
                                    ui.label("Autosave Interval (s):");
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut working.simulation.autosave_interval_seconds,
                                        )
                                        .range(30.0..=3600.0)
                                        .speed(1.0),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Autosave Slots:");
                                    ui.add(
                                        egui::DragValue::new(
                                            &mut working.simulation.autosave_slots,
                                        )
                                        .range(1..=10),
                                    );
                                });
                            }
                        }
                        SettingsTab::Controls => {
                            keymap.show(ui);
                        }
                        SettingsTab::Accessibility => {
                            theme::section_header(ui, "Interface scale");
                            ui.add(
                                egui::Slider::new(&mut *zoom, 0.85..=1.5)
                                    .step_by(0.05)
                                    .suffix("×"),
                            );
                            if ui.button("Reset scale").clicked() {
                                *zoom = 1.0;
                            }
                            ui.weak("Applies to all menus for this session.");
                        }
                    }
                }
            });
        if let Some(message) = error.as_ref() {
            ui.colored_label(theme::ThemeColors::load().warning, message);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if theme::retro_button(ui, "CANCEL", egui::vec2(120.0, 30.0)).clicked() {
                state.open = false;
                state.working = None;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::retro_button_fill(
                    ui,
                    "SAVE & APPLY",
                    egui::vec2(160.0, 30.0),
                    Some(egui::Color32::from_rgb(0x2e, 0x5e, 0x2e)),
                )
                .clicked()
                {
                    let working = state.working.as_ref().unwrap();
                    if let Err(e) = persist_preferences(working) {
                        *error = Some(format!("Could not save settings. {e}"));
                        return;
                    }
                    if let Ok(mut window) = windows.single_mut() {
                        let g = &working.graphics;
                        if (g.width, g.height)
                            != (
                                current_settings.graphics.width,
                                current_settings.graphics.height,
                            )
                        {
                            window.resolution.set(g.width, g.height);
                        }
                        window.present_mode = if g.vsync {
                            bevy::window::PresentMode::AutoVsync
                        } else {
                            bevy::window::PresentMode::AutoNoVsync
                        };
                    }
                    let hz = working.simulation.target_ups;
                    clock.set_timestep_hz(hz);
                    virtual_time.set_max_delta(std::time::Duration::from_secs_f64(2.0 / hz));
                    scale.scale_factor = *zoom;
                    *current_settings = working.clone();
                    state.open = false;
                    state.working = None;
                }
            });
        });
    });
}

/// Serializable wrapper for Settings (for writing to RON).
#[derive(Serialize)]
struct SerializableSettings {
    simulation: SerializableSimulation,
    graphics: SerializableGraphics,
}

#[derive(Serialize)]
struct SerializableSimulation {
    target_ups: f64,
    seed: u64,
    world_width: f32,
    world_height: f32,
    world_tiles_width: usize,
    world_tiles_height: usize,
    population_cap: usize,
    autosave_enabled: bool,
    autosave_interval_seconds: f32,
    autosave_slots: usize,
}

#[derive(Serialize)]
struct SerializableGraphics {
    width: f32,
    height: f32,
    vsync: bool,
}

impl From<&Settings> for SerializableSettings {
    fn from(s: &Settings) -> Self {
        Self {
            simulation: SerializableSimulation {
                target_ups: s.simulation.target_ups,
                seed: s.simulation.seed,
                world_width: s.simulation.world_width,
                world_height: s.simulation.world_height,
                world_tiles_width: s.simulation.world_tiles_width,
                world_tiles_height: s.simulation.world_tiles_height,
                population_cap: s.simulation.population_cap,
                autosave_enabled: s.simulation.autosave_enabled,
                autosave_interval_seconds: s.simulation.autosave_interval_seconds,
                autosave_slots: s.simulation.autosave_slots,
            },
            graphics: SerializableGraphics {
                width: s.graphics.width,
                height: s.graphics.height,
                vsync: s.graphics.vsync,
            },
        }
    }
}

// A running scenario may have a custom seed and map size. Keep the startup
// defaults on disk and update only preferences exposed in this dialog.
fn persist_preferences(working: &Settings) -> Result<(), String> {
    use crate::config::SETTINGS_PATH;
    let mut defaults: Settings = match std::fs::read_to_string(SETTINGS_PATH) {
        Ok(text) => ron::from_str(&text).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e.to_string()),
    };
    defaults.graphics = working.graphics.clone();
    let src = &working.simulation;
    let dst = &mut defaults.simulation;
    dst.target_ups = src.target_ups;
    dst.population_cap = src.population_cap;
    dst.autosave_enabled = src.autosave_enabled;
    dst.autosave_interval_seconds = src.autosave_interval_seconds;
    dst.autosave_slots = src.autosave_slots;
    let text = ron::ser::to_string_pretty(
        &SerializableSettings::from(&defaults),
        ron::ser::PrettyConfig::default(),
    )
    .map_err(|e| e.to_string())?;
    let tmp = format!("{SETTINGS_PATH}.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, SETTINGS_PATH))
        .map_err(|e| e.to_string())
}

//! egui settings screen for EvolutionSim (P4-5).
//!
//! Tabs: Graphics (resolution, vsync, UI scale), Simulation (target UPS,
//! autosave interval/slots, pop cap), Controls (read-only keymap),
//! Accessibility (font scale, colorblind palette). Writes `settings.ron`.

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
pub fn settings_screen_system(
    mut ctx: EguiContexts,
    mut state: ResMut<SettingsState>,
    current_settings: Res<Settings>,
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
    }

    egui::Window::new("Settings")
        .resizable(true)
        .collapsible(false)
        .default_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.tab, SettingsTab::Graphics, "Graphics");
                ui.selectable_value(&mut state.tab, SettingsTab::Simulation, "Simulation");
                ui.selectable_value(&mut state.tab, SettingsTab::Controls, "Controls");
                ui.selectable_value(&mut state.tab, SettingsTab::Accessibility, "Accessibility");
            });
            ui.separator();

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
                        ui.checkbox(&mut working.simulation.autosave_enabled, "Autosave Enabled");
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
                                    egui::DragValue::new(&mut working.simulation.autosave_slots)
                                        .range(1..=10),
                                );
                            });
                        }
                    }
                    SettingsTab::Controls => {
                        theme::section_header(ui, "Controls (Read-Only)");
                        let keymap = [
                            ("WASD / Arrows", "Pan camera"),
                            ("Scroll", "Zoom"),
                            ("Left Click", "Select creature/food"),
                            ("Right Click", "Deselect"),
                            ("Space", "Pause/Resume"),
                            ("F", "Toggle camera follow"),
                            ("G", "Toggle analytics charts"),
                            ("Esc", "Pause menu"),
                            ("F1", "Help (future)"),
                            ("F5", "Quicksave"),
                            ("F9", "Quickload"),
                        ];
                        for (key, action) in keymap {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(key)
                                        .strong()
                                        .color(theme::ThemeColors::load().accent)
                                        .size(12.0),
                                );
                                ui.label(action);
                            });
                        }
                    }
                    SettingsTab::Accessibility => {
                        theme::section_header(ui, "Accessibility");
                        ui.label("Font scale and colorblind palette variants are future hooks.");
                        ui.label("(Placeholder for P4-5 accessibility settings)");
                    }
                }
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
                        // Serialize working copy to settings.ron
                        if let Some(settings) = &state.working {
                            let serializable = SerializableSettings::from(settings);
                            if let Ok(text) = ron::ser::to_string_pretty(
                                &serializable,
                                ron::ser::PrettyConfig::default(),
                            ) {
                                let _ = std::fs::write(crate::config::SETTINGS_PATH, text);
                            }
                        }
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

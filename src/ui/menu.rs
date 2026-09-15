//! egui main menu, world gen, and load/save screens for EvolutionSim (P4-3).
//!
//! Ports the legacy Bevy UI menu screens to egui with the theme system.
//! Writes to the real `crate::world_gen::WorldGenState` / `SaveFileList` /
//! `PendingLoad` resources so world generation and loading behave identically.

#![allow(dead_code)]

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::config::Settings;
use crate::state::AppState;
use crate::ui::theme;
use crate::world_gen::{SaveFileList, WorldGenState, format_datetime, random_seed};

/// Render the egui main menu screen.
#[allow(clippy::too_many_arguments)]
pub fn main_menu_system(
    mut ctx: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut settings: ResMut<Settings>,
    mut test_mode: ResMut<crate::state::TestScenarioMode>,
    mut test_menu_open: Local<bool>,
    mut crash_report: ResMut<crate::save::CrashReport>,
    keyboard: Res<ButtonInput<KeyCode>>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);
    let colors = theme::ThemeColors::load();

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(0x0d, 0x0f, 0x12)))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(100.0);
                ui.label(
                    egui::RichText::new("EVOLUTION SIM")
                        .strong()
                        .monospace()
                        .color(colors.accent)
                        .size(42.0),
                );
                ui.label(
                    egui::RichText::new("an underwater evolution sandbox")
                        .monospace()
                        .color(colors.muted)
                        .size(13.0),
                );
                ui.add_space(50.0);

                if theme::retro_button(ui, "NEW WORLD", egui::vec2(240.0, 38.0)).clicked() {
                    next_state.set(AppState::WorldGen);
                }
                ui.add_space(10.0);
                if theme::retro_button(ui, "LOAD SAVE", egui::vec2(240.0, 38.0)).clicked() {
                    // Ctrl/Cmd+click opens the test-scenarios menu (dev feature).
                    if keyboard.pressed(KeyCode::ControlLeft)
                        || keyboard.pressed(KeyCode::ControlRight)
                        || keyboard.pressed(KeyCode::SuperLeft)
                        || keyboard.pressed(KeyCode::SuperRight)
                    {
                        *test_menu_open = true;
                    } else {
                        next_state.set(AppState::LoadSave);
                    }
                }
                ui.add_space(10.0);
                if theme::retro_button(ui, "QUIT", egui::vec2(240.0, 38.0)).clicked() {
                    exit.write(AppExit::Success);
                }
            });
        });

    // Previous-session crash report (P5-5).
    if let Some(msg) = crash_report.message.clone() {
        egui::Window::new("PREVIOUS SESSION CRASHED")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    egui::RichText::new(
                        "The last session ended unexpectedly. Your most recent autosave \
                         was preserved as saves/emergency-save.ron.",
                    )
                    .monospace()
                    .size(12.0),
                );
                ui.add_space(8.0);
                theme::sunken_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .monospace()
                            .color(colors.muted)
                            .size(11.0),
                    );
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::retro_button(ui, "DISMISS", egui::vec2(120.0, 28.0)).clicked() {
                        crash_report.message = None;
                        crate::save::dismiss_crash_log();
                    }
                });
            });
    }

    // Dev test-scenarios overlay (Ctrl/Cmd+Load Save).
    if *test_menu_open {
        egui::Window::new("Test Scenarios")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Ctrl+Click Load Save to open this menu")
                        .size(11.0)
                        .weak(),
                );
                ui.add_space(8.0);
                if theme::retro_button(ui, "Plant Diversity Test (66x54)", egui::vec2(260.0, 30.0))
                    .clicked()
                {
                    *test_mode = crate::state::TestScenarioMode::PlantDiversity;
                    settings.simulation.seed = 0xDEADBEEF;
                    settings.simulation.world_width = 990.0;
                    settings.simulation.world_height = 810.0;
                    settings.simulation.world_tiles_width = crate::test_scenarios::TEST_MAP_WIDTH;
                    settings.simulation.world_tiles_height = crate::test_scenarios::TEST_MAP_HEIGHT;
                    *test_menu_open = false;
                    next_state.set(AppState::InGame);
                }
                ui.add_space(6.0);
                if theme::retro_button(ui, "CLOSE", egui::vec2(100.0, 26.0)).clicked() {
                    *test_menu_open = false;
                }
            });
    }
}

/// World size presets (tiles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WorldSizePreset {
    Small,
    #[default]
    Medium,
    Large,
}

impl WorldSizePreset {
    fn dims(self) -> (usize, usize) {
        match self {
            Self::Small => (80, 80),
            Self::Medium => (120, 120),
            Self::Large => (160, 160),
        }
    }
}

/// Render the egui world gen screen — Factorio-style: a left "MAP GENERATION"
/// control panel (seed, size, buttons) beside a live world preview.
/// Writes the real `WorldGenState` (seed) and `Settings` (world size) so
/// `apply_world_gen_seed` picks it up.
pub fn world_gen_screen_system(
    mut ctx: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut gen_state: ResMut<WorldGenState>,
    mut settings: ResMut<Settings>,
    mut size_preset: Local<WorldSizePreset>,
    mut images: ResMut<Assets<Image>>,
    mut preview_tex: Local<Option<(Handle<Image>, egui::TextureId)>>,
) {
    // Regenerate the preview when the seed or size changes.
    let (pw, ph) = size_preset.dims();
    let settings_changed =
        settings.simulation.world_tiles_width != pw || settings.simulation.world_tiles_height != ph;
    if settings_changed {
        settings.simulation.world_tiles_width = pw;
        settings.simulation.world_tiles_height = ph;
    }
    if gen_state.preview_seed != gen_state.seed || settings_changed {
        let image = crate::world_gen::create_preview_image(gen_state.seed, &settings);
        let handle = images.add(image);
        let tex_id = ctx.add_image(bevy_egui::EguiTextureHandle::Strong(handle.clone()));
        *preview_tex = Some((handle, tex_id));
        gen_state.preview_seed = gen_state.seed;
    }

    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);
    let colors = theme::ThemeColors::load();

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(0x0d, 0x0f, 0x12)))
        .show(ctx, |ui| {
            // Center the whole layout vertically.
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    // ── Left control panel ──
                    ui.vertical(|ui| {
                        theme::panel_frame().show(ui, |ui| {
                            ui.set_width(340.0);
                            ui.set_min_height(ui.available_height() - 24.0);

                    ui.label(
                        egui::RichText::new("MAP GENERATION")
                            .strong()
                            .monospace()
                            .color(colors.accent)
                            .size(22.0),
                    );
                    ui.separator();
                    ui.add_space(8.0);

                    ui.label(
                        egui::RichText::new("Seed")
                            .monospace()
                            .color(colors.muted)
                            .size(12.0),
                    );
                    ui.horizontal(|ui| {
                        theme::sunken_frame().show(ui, |ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut gen_state.seed_str)
                                    .desired_width(190.0)
                                    .font(egui::FontId::monospace(14.0))
                                    .frame(false),
                            );
                            if resp.changed() {
                                gen_state.seed =
                                    gen_state.seed_str.parse::<u64>().unwrap_or(0);
                            }
                        });
                        if theme::retro_button(ui, "RND", egui::vec2(60.0, 28.0)).clicked() {
                            gen_state.seed = random_seed();
                            gen_state.seed_str = gen_state.seed.to_string();
                        }
                    });
                    ui.add_space(14.0);

                    ui.label(
                        egui::RichText::new("World Size")
                            .monospace()
                            .color(colors.muted)
                            .size(12.0),
                    );
                    ui.horizontal(|ui| {
                        for preset in [
                            WorldSizePreset::Small,
                            WorldSizePreset::Medium,
                            WorldSizePreset::Large,
                        ] {
                            let selected = *size_preset == preset;
                            let label = match preset {
                                WorldSizePreset::Small => "S",
                                WorldSizePreset::Medium => "M",
                                WorldSizePreset::Large => "L",
                            };
                            let fill = if selected {
                                Some(egui::Color32::from_rgb(0x4a, 0x5e, 0x3a))
                            } else {
                                None
                            };
                            if theme::retro_button_fill(
                                ui,
                                label,
                                egui::vec2(48.0, 28.0),
                                fill,
                            )
                            .clicked()
                            {
                                *size_preset = preset;
                            }
                        }
                        ui.label(
                            egui::RichText::new(match *size_preset {
                                WorldSizePreset::Small => "80x80",
                                WorldSizePreset::Medium => "120x120",
                                WorldSizePreset::Large => "160x160",
                            })
                            .monospace()
                            .color(colors.muted)
                            .size(11.0),
                        );
                    });
                    ui.add_space(14.0);

                    ui.label(
                        egui::RichText::new("Options")
                            .monospace()
                            .color(colors.muted)
                            .size(12.0),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Biomes, ores, and water are generated\nfrom the seed. Same seed = same world.",
                        )
                        .monospace()
                        .color(colors.text)
                        .size(11.0),
                    );

                    // Push buttons to the bottom.
                    let remaining = ui.available_height() - 84.0;
                    if remaining > 0.0 {
                        ui.add_space(remaining);
                    }

                    ui.separator();
                    ui.add_space(8.0);
                    let valid = !gen_state.seed_str.is_empty();
                    ui.add_enabled_ui(valid, |ui| {
                        if theme::retro_button_fill(
                            ui,
                            "GENERATE",
                            egui::vec2(160.0, 34.0),
                            Some(egui::Color32::from_rgb(0x2e, 0x5e, 0x2e)),
                        )
                        .clicked()
                        {
                            next_state.set(AppState::InGame);
                        }
                    });
                    ui.add_space(6.0);
                    if theme::retro_button(ui, "BACK", egui::vec2(160.0, 30.0)).clicked() {
                        next_state.set(AppState::Menu);
                    }
                    });
                });

                // ── Right: live world preview + legend ──
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    if let Some((_, tex_id)) = preview_tex.as_ref() {
                        let avail = ui.available_size();
                        let side = (avail.x.min(avail.y - 60.0)).max(64.0);
                        theme::panel_frame().show(ui, |ui| {
                            ui.add(
                                egui::Image::new((*tex_id, egui::vec2(side, side)))
                                    .corner_radius(0.0),
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("SEED: {}", gen_state.seed))
                                .monospace()
                                .color(colors.muted)
                                .size(11.0),
                        );
                    } else {
                        ui.label("generating preview...");
                    }
                });
                });
            });
        });
}

/// Render the egui load/save screen. Lists `SaveFileList` (populated by
/// `refresh_save_file_list` on state enter); clicking a save sets
/// `PendingLoad.path` and transitions to InGame.
pub fn load_save_screen_system(
    mut ctx: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    save_list: Res<SaveFileList>,
    mut pending_load: ResMut<crate::save::PendingLoad>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);
    let colors = theme::ThemeColors::load();

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(0x0d, 0x0f, 0x12)))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.label(
                    egui::RichText::new("LOAD SAVE")
                        .strong()
                        .monospace()
                        .color(colors.accent)
                        .size(28.0),
                );
                ui.add_space(24.0);

                if save_list.files.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No save files found.\nPress F5 or Save Game in-game to create a save.",
                        )
                        .monospace()
                        .color(colors.muted),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .show(ui, |ui| {
                            for file in &save_list.files {
                                let datetime = format_datetime(file.modified);
                                let label = format!("{:<20}  {}", file.name, datetime);
                                if theme::retro_button(ui, &label, egui::vec2(520.0, 32.0))
                                    .clicked()
                                {
                                    bevy::log::info!("load_save: selected {}", file.name);
                                    pending_load.path = Some(file.path.clone());
                                    next_state.set(AppState::InGame);
                                }
                                ui.add_space(4.0);
                            }
                        });
                }
                ui.add_space(20.0);
                if theme::retro_button(ui, "BACK", egui::vec2(160.0, 32.0)).clicked() {
                    next_state.set(AppState::Menu);
                }
            });
        });
}

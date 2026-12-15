//! egui pause menu and save dialog for EvolutionSim (P4-4).
//!
//! Semi-transparent dimmed backdrop with a centered modal: Resume, Save,
//! Save & Quit, Settings, Main Menu. Save dialog has a name field with
//! validation and overwrite confirm.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::save::{SaveDialogState, SaveRequest};
use crate::state::{AppState, PauseMenuOpen, Paused};
use crate::ui::settings::SettingsState;
use crate::ui::theme;

/// Render the egui pause menu modal.
pub fn pause_menu_system(
    mut ctx: EguiContexts,
    mut menu_open: ResMut<PauseMenuOpen>,
    mut paused: ResMut<Paused>,
    mut next_state: ResMut<NextState<AppState>>,
    mut save_dialog: ResMut<SaveDialogState>,
    mut settings: ResMut<SettingsState>,
) {
    if !menu_open.0 || save_dialog.open || settings.open {
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    // Dimmed backdrop
    egui::Area::new(egui::Id::new("pause_backdrop"))
        .order(egui::Order::Background)
        .show(ctx, |ui| {
            let (rect, _) =
                ui.allocate_at_least(ui.ctx().content_rect().size(), egui::Sense::hover());
            let _ = rect;
            let painter = ui.painter().clone();
            painter.rect_filled(
                ui.ctx().content_rect(),
                0.0,
                egui::Color32::from_black_alpha(120),
            );
        });

    // Centered modal
    egui::Window::new("PAUSED")
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(220.0);
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);
                if theme::retro_button(ui, "RESUME", egui::vec2(180.0, 32.0)).clicked() {
                    paused.0 = false;
                    menu_open.0 = false;
                }
                ui.add_space(4.0);
                if theme::retro_button(ui, "SAVE", egui::vec2(180.0, 32.0)).clicked() {
                    save_dialog.open = true;
                    save_dialog.quit_after = false;
                    save_dialog.name.clear();
                    save_dialog.replace = false;
                }
                ui.add_space(4.0);
                if theme::retro_button(ui, "SAVE & QUIT", egui::vec2(180.0, 32.0)).clicked() {
                    save_dialog.open = true;
                    save_dialog.quit_after = true;
                    save_dialog.name.clear();
                    save_dialog.replace = false;
                }
                ui.add_space(4.0);
                if theme::retro_button(ui, "SETTINGS", egui::vec2(180.0, 32.0)).clicked() {
                    settings.open = true;
                }
                ui.add_space(4.0);
                if theme::retro_button(ui, "MAIN MENU", egui::vec2(180.0, 32.0)).clicked() {
                    paused.0 = false;
                    menu_open.0 = false;
                    next_state.set(AppState::Menu);
                }
            });
        });
}

/// Render the egui save dialog modal.
pub fn save_dialog_system(
    mut ctx: EguiContexts,
    mut save_dialog: ResMut<SaveDialogState>,
    mut save_request: ResMut<SaveRequest>,
) {
    if !save_dialog.open {
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    // Dimmed backdrop
    egui::Area::new(egui::Id::new("save_backdrop"))
        .order(egui::Order::Background)
        .show(ctx, |ui| {
            let (rect, _) =
                ui.allocate_at_least(ui.ctx().content_rect().size(), egui::Sense::hover());
            let _ = rect;
            let painter = ui.painter().clone();
            painter.rect_filled(
                ui.ctx().content_rect(),
                0.0,
                egui::Color32::from_black_alpha(140),
            );
        });

    egui::Window::new("SAVE GAME")
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(300.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Save name:").monospace());
                ui.add_space(4.0);
                theme::sunken_frame().show(ui, |ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut save_dialog.name)
                            .desired_width(268.0)
                            .font(egui::FontId::monospace(13.0))
                            .frame(false),
                    );
                    if response.changed() {
                        save_dialog.replace = false;
                    }
                    let stem = crate::save::manual_stem(&save_dialog.name);
                    let lower = stem.to_lowercase();
                    let reserved = lower.starts_with("autosave-") || lower == "emergency-save";
                    let exists = std::path::Path::new("saves")
                        .join(format!("{stem}.ron"))
                        .exists();
                    if reserved {
                        ui.colored_label(
                            theme::ThemeColors::load().warning,
                            "Choose a name outside the recovery slots.",
                        );
                    } else if exists {
                        ui.checkbox(&mut save_dialog.replace, format!("Replace {stem}.ron"));
                    } else if !stem.is_empty() {
                        ui.weak(format!("{stem}.ron"));
                    }
                    let enter_pressed =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        if theme::retro_button(ui, "CANCEL", egui::vec2(120.0, 30.0)).clicked() {
                            save_dialog.open = false;
                        }
                        let name = save_dialog.name.trim().to_string();
                        let can_save =
                            !name.is_empty() && !reserved && (!exists || save_dialog.replace);
                        let quit_after = save_dialog.quit_after;
                        ui.add_enabled_ui(can_save, |ui| {
                            let confirm_label = if quit_after { "SAVE & QUIT" } else { "SAVE" };
                            if theme::retro_button_fill(
                                ui,
                                confirm_label,
                                egui::vec2(140.0, 30.0),
                                Some(egui::Color32::from_rgb(0x2e, 0x5e, 0x2e)),
                            )
                            .clicked()
                                || (enter_pressed && can_save)
                            {
                                save_request.requested = true;
                                save_request.name = if name.is_empty() { None } else { Some(name) };
                                save_request.quit_after = quit_after;
                                save_dialog.open = false;
                            }
                        });
                    });
                });
            });
        });
}

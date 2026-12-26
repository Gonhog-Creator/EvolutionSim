//! egui pause menu and save dialog for EvolutionSim (P4-4).
//!
//! Semi-transparent dimmed backdrop with a centered modal: Resume, Save,
//! Save & Return, Settings, Main Menu. Save dialog has a name field with
//! validation and overwrite confirm.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::save::{SaveDialogState, SaveRequest};
use crate::state::{AppState, PauseMenuOpen, Paused};
use crate::ui::icons::Icon;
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
    mut discard: Local<bool>,
) {
    if !menu_open.0 || save_dialog.open || settings.open {
        *discard = false;
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    egui::Modal::new(egui::Id::new("PAUSED")).show(ctx, |ui| {
        ui.heading("PAUSED");
        ui.set_min_width(220.0);
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            if theme::menu_button(ui, Icon::Play, "RESUME", egui::vec2(180.0, 32.0)).clicked() {
                paused.0 = false;
                menu_open.0 = false;
            }
            ui.add_space(4.0);
            if theme::menu_button(ui, Icon::Save, "SAVE", egui::vec2(180.0, 32.0)).clicked() {
                save_dialog.open = true;
                save_dialog.quit_after = false;
                save_dialog.name.clear();
                save_dialog.replace = false;
            }
            ui.add_space(4.0);
            if theme::menu_button(ui, Icon::Home, "SAVE & RETURN", egui::vec2(180.0, 32.0))
                .clicked()
            {
                save_dialog.open = true;
                save_dialog.quit_after = true;
                save_dialog.name.clear();
                save_dialog.replace = false;
            }
            ui.add_space(4.0);
            if theme::menu_button(ui, Icon::Settings, "SETTINGS", egui::vec2(180.0, 32.0)).clicked()
            {
                settings.open = true;
            }
            ui.add_space(4.0);
            if *discard {
                ui.colored_label(
                    theme::ThemeColors::load().warning,
                    "Unsaved progress will be lost.",
                );
                if ui.button("Leave without saving").clicked() {
                    *discard = false;
                    paused.0 = false;
                    menu_open.0 = false;
                    next_state.set(AppState::Menu);
                }
                if ui.button("Cancel").clicked() {
                    *discard = false;
                }
            } else if theme::menu_button(ui, Icon::Leave, "MAIN MENU", egui::vec2(180.0, 32.0))
                .clicked()
            {
                *discard = true;
            }
        });
    });
}

/// Render the egui save dialog modal.
pub fn save_dialog_system(
    mut ctx: EguiContexts,
    mut save_dialog: ResMut<SaveDialogState>,
    mut save_request: ResMut<SaveRequest>,
    mut focused: Local<bool>,
) {
    if !save_dialog.open {
        *focused = false;
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    egui::Modal::new(egui::Id::new("SAVE GAME")).show(ctx, |ui| {
        ui.heading(if save_dialog.quit_after {
            "Save and return to main menu"
        } else {
            "Save ocean"
        });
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
                if !*focused {
                    response.request_focus();
                    *focused = true;
                }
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
                        let confirm_label = if quit_after { "SAVE & RETURN" } else { "SAVE" };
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

//! First-run onboarding overlay and F1 help modal (P4-10).
//!
//! `OnboardingState` tracks whether the welcome cards have been dismissed.
//! The F1 help modal lists every keybinding from the `Keymap` resource.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::ui::hotkeys::Keymap;
use crate::ui::theme;

/// Onboarding + help modal state, persisted across runs via settings file.
#[derive(Resource)]
pub struct OnboardingState {
    /// Whether the first-run welcome overlay should show on entering InGame.
    pub show_onboarding: bool,
    /// Whether the F1 help modal is open.
    pub help_open: bool,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            show_onboarding: true,
            help_open: false,
        }
    }
}

/// Toggle the help modal on F1 and dismiss onboarding when dismissed.
pub fn onboarding_keys_system(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<OnboardingState>) {
    if keys.just_pressed(KeyCode::F1) {
        state.help_open = !state.help_open;
    }
}

/// Render the first-run onboarding overlay and the F1 help modal.
pub fn onboarding_system(
    mut ctx: EguiContexts,
    mut state: ResMut<OnboardingState>,
    keymap: Res<Keymap>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);
    let colors = theme::ThemeColors::load();

    // ── First-run onboarding overlay ──
    if state.show_onboarding {
        // Dim backdrop
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("onboarding_dim"))
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(0, 0, 0, 140),
                );
            });

        egui::Window::new("Welcome to Evolution Sim")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        "An underwater evolution sandbox. Watch microbes evolve into \
                         creatures with neural-network brains.",
                    )
                    .color(colors.text)
                    .size(13.0),
                );
                ui.add_space(10.0);
                for (title, desc) in [
                    ("Camera", "Drag to pan, scroll to zoom. WASD also pans."),
                    (
                        "Speed",
                        "Space pauses; Tab cycles 1x/3x/10x; Shift+Tab slows.",
                    ),
                    (
                        "Inspect",
                        "Click any creature to open the Inspector on the left.",
                    ),
                    (
                        "Analytics",
                        "Pin a family to follow descendants. F2 hides the panels.",
                    ),
                    ("Journal", "Bookmark an ocean before leaving it to run."),
                    (
                        "Layers",
                        "Inspect light, temperature and nutrients in Layers.",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title)
                                .strong()
                                .color(colors.accent)
                                .size(13.0),
                        );
                        ui.label(egui::RichText::new(desc).color(colors.text).size(12.0));
                    });
                    ui.add_space(2.0);
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if theme::retro_button(ui, "GOT IT", egui::vec2(100.0, 28.0)).clicked() {
                        state.show_onboarding = false;
                    }
                    if theme::retro_button(ui, "DON'T SHOW AGAIN", egui::vec2(170.0, 28.0))
                        .clicked()
                    {
                        state.show_onboarding = false;
                        // TODO: persist to settings file.
                    }
                });
            });
    }

    // ── F1 help / keymap modal ──
    if state.help_open {
        // Esc or F1 closes.
        if keys.just_pressed(KeyCode::Escape) {
            state.help_open = false;
        }
        egui::Window::new("Help — Keybindings")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .default_width(340.0)
            .show(ctx, |ui| {
                egui::Grid::new("keymap_grid")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Key").strong().size(12.0));
                        ui.label(egui::RichText::new("Action").strong().size(12.0));
                        ui.end_row();
                        for b in &keymap.bindings {
                            ui.label(
                                egui::RichText::new(b.key_label)
                                    .family(egui::FontFamily::Monospace)
                                    .size(12.0)
                                    .color(colors.accent),
                            );
                            ui.label(egui::RichText::new(b.action).size(12.0));
                            ui.end_row();
                        }
                    });
                ui.add_space(10.0);
                if theme::retro_button(ui, "CLOSE", egui::vec2(100.0, 28.0)).clicked() {
                    state.help_open = false;
                }
            });
    }
}

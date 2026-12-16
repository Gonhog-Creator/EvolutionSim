//! First-run onboarding overlay and F1 help modal (P4-10).
//!
//! `OnboardingState` tracks whether the welcome cards have been dismissed.
//! The F1 help modal lists every keybinding from the `Keymap` resource.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::ui::hotkeys::Keymap;
use crate::ui::theme;

/// Onboarding + help modal state, shared between oceans in this session.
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
pub fn onboarding_keys_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<OnboardingState>,
    menu: Res<crate::state::PauseMenuOpen>,
    mut layout: ResMut<crate::ui::layout::UiLayout>,
) {
    if keys.just_pressed(KeyCode::F1) && !menu.0 && !keys.just_pressed(KeyCode::Escape) {
        layout.watch = false;
        state.show_onboarding = false;
        state.help_open = !state.help_open;
    }
}

/// Render the first-run onboarding overlay and the F1 help modal.
pub fn onboarding_system(
    mut ctx: EguiContexts,
    mut state: ResMut<OnboardingState>,
    keymap: Res<Keymap>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    let colors = theme::ThemeColors::load();

    // ── First-run onboarding overlay ──
    if state.show_onboarding {
        egui::Modal::new(egui::Id::new("welcome")).show(ctx, |ui| {
            ui.set_width(400.0_f32.min(ctx.content_rect().width() * 0.82));
            ui.heading("Welcome to Evolution Sim");
            ui.label(
                egui::RichText::new(
                    "Your ocean starts paused. Press Space to start, then follow the \
                         families that survive.",
                )
                .color(colors.text)
                .size(13.0),
            );
            ui.add_space(10.0);
            for (title, desc) in [
                ("Camera", "Drag to pan, scroll to zoom. WASD also pans."),
                ("Speed", "Tab cycles 1× / 3× / 10×. Shift+Tab reverses."),
                (
                    "Inspect",
                    "Click any creature to open the Inspector on the left.",
                ),
                (
                    "Families",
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
                if ui.button("View shortcuts   F1").clicked() {
                    state.show_onboarding = false;
                    state.help_open = true;
                }
            });
        });
    } else if state.help_open {
        egui::Modal::new(egui::Id::new("shortcut_help")).show(ctx, |ui| {
            ui.heading("Controls");
            egui::ScrollArea::vertical()
                .max_height(ctx.content_rect().height() * 0.64)
                .show(ui, |ui| keymap.show(ui));
            ui.add_space(10.0);
            if theme::retro_button(ui, "CLOSE", egui::vec2(100.0, 28.0)).clicked() {
                state.help_open = false;
            }
        });
    }
}

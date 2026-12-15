//! egui layout shell for EvolutionSim (P4-2).
//!
//! Provides the TopPanel (time of day, sim clock, speed controls, UPS/FPS,
//! population, species count), LeftPanel (Inspector), RightPanel (Analytics
//! / Layers / Tools tabs), and BottomBar (tool palette). Panels remember
//! collapsed state in a `UiLayout` resource.

#![allow(dead_code)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::state::{Paused, SimSpeed, SimStats};
use crate::ui::theme;

/// Persistent UI layout state.
#[derive(Resource, Default)]
pub struct UiLayout {
    pub left_panel_open: bool,
    pub right_panel_open: bool,
    pub right_tab: RightTab,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RightTab {
    #[default]
    Analytics,
    Families,
    Layers,
    Tools,
}

/// Render the egui layout shell: TopPanel + BottomBar.
/// Left/Right panels are rendered by their respective modules.
pub fn layout_shell_system(
    mut ctx: EguiContexts,
    stats: Res<SimStats>,
    tracker: Option<Res<crate::state::UpsTracker>>,
    mut paused: ResMut<Paused>,
    mut sim_speed: ResMut<SimSpeed>,
    mut layout: ResMut<UiLayout>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);

    // ── TopPanel ──
    egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
        ui.horizontal(|ui| {
            // Time of day / sim clock
            let tod = crate::world::format_time_of_day(stats.elapsed);
            ui.label(
                egui::RichText::new(&tod)
                    .strong()
                    .color(theme::ThemeColors::load().text)
                    .size(14.0),
            );
            ui.separator();

            // Speed controls
            let speed_label = match sim_speed.0 {
                1.0 => "1x",
                3.0 => "3x",
                _ => "10x",
            };
            if theme::icon_button(
                ui,
                if paused.0 { "Play" } else { "Pause" },
                "Toggle Pause (Space)",
            ) {
                paused.0 = !paused.0;
            }
            if theme::icon_button(ui, "Fwd", "Cycle Speed (Tab / Shift+Tab)") {
                sim_speed.0 = match sim_speed.0 {
                    1.0 => 3.0,
                    3.0 => 10.0,
                    _ => 1.0,
                };
            }
            let label=ui.label(speed_label);
            if let Some(t)=&tracker {
                label.on_hover_text(format!(
                    "Requested speed {speed_label}\n{:.1} simulation updates/s\n{:.1} ms/frame\n{:.2} s of wall time skipped by the catch-up limit",
                    t.current, t.frame_ms, t.clipped_seconds));
            }
            ui.separator();

            // Population stats
            theme::stat_row(ui, "Pop", &stats.population.to_string());
            theme::stat_row(ui, "Microbes", &stats.microbes.to_string());
            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "H:{} O:{} C:{}",
                    stats.herbivores, stats.omnivores, stats.carnivores
                ))
                .color(theme::ThemeColors::load().text)
                .size(12.0),
            );
            ui.separator();
            theme::stat_row(ui, "Births", &stats.births.to_string());
            theme::stat_row(ui, "Deaths", &stats.deaths.to_string());

            // Right-aligned toggles
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_button(ui, "Layers", "Toggle Layers panel") {
                    layout.right_panel_open = !layout.right_panel_open;
                    layout.right_tab = RightTab::Layers;
                }
                if theme::icon_button(ui, "Charts", "Toggle Analytics (G)") {
                    layout.right_panel_open = !layout.right_panel_open;
                    layout.right_tab = RightTab::Analytics;
                }
                if theme::icon_button(ui, "Inspect", "Toggle Inspector") {
                    layout.left_panel_open = !layout.left_panel_open;
                }
            });
        });
    });

    // ── BottomBar ──
    egui::TopBottomPanel::bottom("bottom_bar")
        .exact_height(32.0)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    egui::RichText::new("WASD: Pan  |  Scroll: Zoom  |  Click: Select  |  F: Follow  |  G: Charts  |  Space: Pause")
                        .color(theme::ThemeColors::load().muted)
                        .size(10.0),
                );
            });
        });
}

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
    pub watch: bool,
    pub left_panel_open: bool,
    pub right_panel_open: bool,
    pub right_tab: RightTab,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RightTab {
    #[default]
    Analytics,
    Families,
    Journal,
    Layers,
    Tools,
}

impl UiLayout {
    pub fn toggle_panel(&mut self, tab: RightTab, charts: &mut crate::charts::ChartsOpen) {
        let visible = !self.watch && self.right_tab == tab && (self.right_panel_open || charts.0);
        self.watch = false;
        charts.0 = false;
        self.right_panel_open = !visible;
        self.right_tab = tab;
    }
}

/// Render the egui layout shell: TopPanel + BottomBar.
/// Left/Right panels are rendered by their respective modules.
#[allow(clippy::too_many_arguments)]
pub fn layout_shell_system(
    mut ctx: EguiContexts,
    stats: Res<SimStats>,
    tracker: Option<Res<crate::state::UpsTracker>>,
    mut paused: ResMut<Paused>,
    mut sim_speed: ResMut<SimSpeed>,
    mut layout: ResMut<UiLayout>,
    mut charts: ResMut<crate::charts::ChartsOpen>,
    mut menu: ResMut<crate::state::PauseMenuOpen>,
    mut help: ResMut<crate::ui::onboarding::OnboardingState>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    let palette = theme::ThemeColors::load();
    egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(
                palette.accent,
                crate::world::format_time_of_day(stats.elapsed),
            );
            if ui
                .button(if paused.0 { "Play" } else { "Pause" })
                .on_hover_text("Space")
                .clicked()
            {
                paused.0 = !paused.0;
            }
            for speed in [1., 3., 10.] {
                ui.selectable_value(&mut sim_speed.0, speed, format!("{speed}×"));
            }
            if let Some(t) = &tracker {
                ui.weak(format!("{:.0} UPS", t.current))
                    .on_hover_text(format!(
                        "Updates per second\n{:.1} ms per frame\n{:.2} s skipped",
                        t.frame_ms, t.clipped_seconds
                    ));
            }
            ui.separator();
            ui.strong(format!("{} creatures", stats.population))
                .on_hover_text(format!(
                    "{} herbivores · {} omnivores · {} carnivores",
                    stats.herbivores, stats.omnivores, stats.carnivores
                ));
            ui.label(format!("{} microbes", stats.microbes));
            ui.weak(format!("{} births   {} deaths", stats.births, stats.deaths));
            if ui
                .button("Menu")
                .on_hover_text("Pause and save · Esc")
                .clicked()
            {
                menu.0 = true;
                paused.0 = true;
            }
        });
    });
    egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut layout.left_panel_open, "Inspector");
            for (tab, label) in [
                (RightTab::Journal, "Journal"),
                (RightTab::Families, "Families"),
                (RightTab::Analytics, "Charts"),
                (RightTab::Layers, "Layers"),
                (RightTab::Tools, "Tools"),
            ] {
                let selected = layout.right_tab == tab && (layout.right_panel_open || charts.0);
                if ui.selectable_label(selected, label).clicked() {
                    layout.toggle_panel(tab, &mut charts);
                }
            }
            ui.separator();
            if ui
                .button("Watch   F2")
                .on_hover_text("Hide panels. F2 or Escape brings them back.")
                .clicked()
            {
                layout.watch = true;
            }
            if ui.button("Help   F1").clicked() {
                help.help_open = true;
            }
            ui.weak("WASD pan    Scroll zoom    F follow");
        });
    });
}

pub fn panels_visible(layout: Res<UiLayout>) -> bool {
    !layout.watch
}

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
use crate::ui::icons::{self, Icon};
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

impl RightTab {
    /// Every tab in the order the toolbars show them.
    pub const ALL: [(Self, Icon, &'static str); 5] = [
        (Self::Journal, Icon::Journal, "Journal"),
        (Self::Families, Icon::Family, "Families"),
        (Self::Analytics, Icon::Chart, "Charts"),
        (Self::Layers, Icon::Layers, "Layers"),
        (Self::Tools, Icon::Tools, "Tools"),
    ];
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
    analytics: Res<crate::analytics::AnalyticsData>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    let palette = theme::ThemeColors::load();
    egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
        // Rows start as tall as a button, so text lines up with it.
        ui.spacing_mut().interact_size.y = 30.0;
        ui.horizontal_wrapped(|ui| {
            let sky = if crate::world::is_day(stats.elapsed) {
                (Icon::Sun, palette.warning)
            } else {
                (Icon::Moon, palette.accent)
            };
            icons::show(ui, sky.0, sky.1);
            ui.colored_label(
                palette.accent,
                crate::world::format_time_of_day(stats.elapsed),
            );
            let (icon, label) = if paused.0 {
                (Icon::Play, "Play")
            } else {
                (Icon::Pause, "Pause")
            };
            if icons::button(ui, icon, label, label, paused.0)
                .on_hover_text("Space")
                .clicked()
            {
                paused.0 = !paused.0;
            }
            for (arrows, speed) in [(1, 1.), (2, 3.), (3, 10.)] {
                let label = format!("{speed}×");
                let on = sim_speed.0 == speed;
                if icons::button(ui, Icon::Speed(arrows), &label, &label, on).clicked() {
                    sim_speed.0 = speed;
                }
            }
            if let Some(t) = &tracker {
                ui.weak(format!("{:.0} UPS", t.current))
                    .on_hover_text(format!(
                        "Updates per second\n{:.1} ms per frame\n{:.2} s skipped",
                        t.frame_ms, t.clipped_seconds
                    ));
            }
            ui.separator();
            icons::show(ui, Icon::Fish, palette.accent);
            // `population` counts microbes too.
            let animals = stats.herbivores + stats.omnivores + stats.carnivores;
            ui.strong(format!("{animals} creatures"))
                .on_hover_text(format!(
                    "{} herbivores · {} omnivores · {} carnivores",
                    stats.herbivores, stats.omnivores, stats.carnivores
                ));
            icons::show(ui, Icon::Microbe, palette.accent);
            ui.label(format!("{} microbes", stats.microbes));
            ui.weak(format!("{} births   {} deaths", stats.births, stats.deaths))
                .on_hover_text("Births include animals that grew from microbes.");
            let points = analytics.discoveries.left(&analytics.journal);
            let label = format!("{points} points");
            let journal = layout.right_panel_open && layout.right_tab == RightTab::Journal;
            if icons::button(ui, Icon::Journal, &label, &label, journal)
                .on_hover_text("Earned by what evolution leads to. See what to discover next in the Journal, and press B to open a dark water with them.")
                .clicked()
            {
                layout.toggle_panel(RightTab::Journal, &mut charts);
            }
            if icons::button(ui, Icon::Menu, "Menu", "Menu", false)
                .on_hover_text("Pause and save · Esc")
                .clicked()
            {
                menu.0 = true;
                paused.0 = true;
            }
        });
    });
    egui::TopBottomPanel::bottom("bottom_bar").show(ctx, |ui| {
        ui.spacing_mut().interact_size.y = 30.0;
        ui.horizontal_wrapped(|ui| {
            let open = layout.left_panel_open;
            if icons::button(ui, Icon::Inspect, "Inspector", "Inspector", open).clicked() {
                layout.left_panel_open = !open;
            }
            for (tab, icon, label) in RightTab::ALL {
                let selected = layout.right_tab == tab && (layout.right_panel_open || charts.0);
                if icons::button(ui, icon, label, label, selected).clicked() {
                    layout.toggle_panel(tab, &mut charts);
                }
            }
            ui.separator();
            if icons::button(ui, Icon::Watch, "Watch   F2", "Watch", false)
                .on_hover_text("Hide panels. F2 or Escape brings them back.")
                .clicked()
            {
                layout.watch = true;
            }
            if icons::button(ui, Icon::Help, "Help   F1", "Help", false).clicked() {
                help.help_open = true;
            }
            ui.weak("WASD pan    Scroll zoom    F follow    H find life");
        });
    });
}

pub fn panels_visible(layout: Res<UiLayout>) -> bool {
    !layout.watch
}

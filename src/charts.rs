use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use egui_plot::{Line, Plot, PlotPoints};

use crate::analytics::AnalyticsData;
use crate::state::AppState;

/// Whether the analytics charts window is open.
#[derive(Resource, Default)]
pub struct ChartsOpen(pub bool);

/// Currently selected chart tab.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum ChartTab {
    #[default]
    Population,
    Genealogy,
}

/// Selected time range for charts.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum TimeRange {
    #[default]
    All,
    OneMinute,
    FiveMinutes,
    TenMinutes,
    OneHour,
}

impl TimeRange {
    fn duration_secs(&self) -> Option<f32> {
        match self {
            TimeRange::OneMinute => Some(60.0),
            TimeRange::FiveMinutes => Some(300.0),
            TimeRange::TenMinutes => Some(600.0),
            TimeRange::OneHour => Some(3600.0),
            TimeRange::All => None,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            TimeRange::OneMinute => "1m",
            TimeRange::FiveMinutes => "5m",
            TimeRange::TenMinutes => "10m",
            TimeRange::OneHour => "1h",
            TimeRange::All => "All",
        }
    }
}

/// Selected species for detail view in genealogy tab.
#[derive(Resource, Default)]
pub struct SelectedSpecies(pub Option<crate::genome::SpeciesId>);

pub struct ChartsPlugin;

impl Plugin for ChartsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .init_resource::<ChartsOpen>()
            .init_resource::<ChartTab>()
            .init_resource::<TimeRange>()
            .init_resource::<SelectedSpecies>()
            .add_systems(
                EguiPrimaryContextPass,
                charts_window_system.run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                charts_key_toggle.run_if(in_state(AppState::InGame)),
            );
    }
}

fn charts_key_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<ChartsOpen>,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        open.0 = !open.0;
    }
}

fn charts_window_system(
    mut contexts: EguiContexts,
    mut open: ResMut<ChartsOpen>,
    mut tab: ResMut<ChartTab>,
    mut time_range: ResMut<TimeRange>,
    mut selected: ResMut<SelectedSpecies>,
    analytics: Res<AnalyticsData>,
) {
    if !open.0 {
        return;
    }

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    egui::Window::new("Analytics")
        .default_size([800.0, 600.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut *tab, ChartTab::Population, "Population");
                ui.selectable_value(&mut *tab, ChartTab::Genealogy, "Genealogy");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        open.0 = false;
                    }
                });
            });
            ui.separator();

            match *tab {
                ChartTab::Population => render_population_tab(ui, &analytics, &mut *time_range),
                ChartTab::Genealogy => render_genealogy_tab(ui, &analytics, &mut *selected),
            }
        });
}

fn render_population_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    time_range: &mut TimeRange,
) {
    ui.horizontal(|ui| {
        ui.label("Time range:");
        for range in [
            TimeRange::OneMinute,
            TimeRange::FiveMinutes,
            TimeRange::TenMinutes,
            TimeRange::OneHour,
            TimeRange::All,
        ] {
            ui.selectable_value(time_range, range, range.label());
        }
    });
    ui.add_space(8.0);

    let end_time = analytics
        .population
        .points
        .last()
        .map(|p| p.time)
        .unwrap_or(0.0);
    let start_time = time_range
        .duration_secs()
        .map(|d| (end_time - d).max(0.0))
        .unwrap_or(0.0);

    // Population plot.
    ui.label("Population");
    Plot::new("population_plot")
        .height(180.0)
        .show_x(false)
        .show(ui, |plot_ui| {
            let points: Vec<[f64; 2]> = analytics
                .population
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if points.len() > 1 {
                plot_ui.line(Line::new("Population", PlotPoints::new(points)));
            }
        });

    ui.add_space(8.0);

    // Births & Deaths plot.
    ui.label("Births & Deaths");
    Plot::new("births_deaths_plot")
        .height(180.0)
        .show_x(false)
        .legend(egui_plot::Legend::default())
        .show(ui, |plot_ui| {
            let birth_points: Vec<[f64; 2]> = analytics
                .births
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if birth_points.len() > 1 {
                plot_ui.line(Line::new("Births", PlotPoints::new(birth_points)));
            }

            let death_points: Vec<[f64; 2]> = analytics
                .deaths
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if death_points.len() > 1 {
                plot_ui.line(Line::new("Deaths", PlotPoints::new(death_points)));
            }
        });

    ui.add_space(8.0);

    // Death causes plot.
    ui.label("Death Causes");
    Plot::new("death_causes_plot")
        .height(150.0)
        .show_x(false)
        .legend(egui_plot::Legend::default())
        .show(ui, |plot_ui| {
            let starve: Vec<[f64; 2]> = analytics
                .starvation_deaths
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if starve.len() > 1 {
                plot_ui.line(Line::new("Starvation", PlotPoints::new(starve)));
            }

            let age: Vec<[f64; 2]> = analytics
                .age_deaths
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if age.len() > 1 {
                plot_ui.line(Line::new("Age", PlotPoints::new(age)));
            }

            let combat: Vec<[f64; 2]> = analytics
                .combat_deaths
                .window(start_time, end_time)
                .map(|p| [p.time as f64, p.value as f64])
                .collect();
            if combat.len() > 1 {
                plot_ui.line(Line::new("Combat", PlotPoints::new(combat)));
            }
        });
}

fn render_genealogy_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    selected: &mut SelectedSpecies,
) {
    ui.horizontal_top(|ui| {
        let available = ui.available_size();
        let tree_width = available.x * 0.72;
        let detail_width = available.x * 0.28;

        // ---- Left: interactive tree canvas ----
        ui.allocate_ui_with_layout(
            egui::vec2(tree_width, available.y),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.label("Tree of Life");
                ui.separator();

                let layout = analytics.genealogy.compute_layout();
                if layout.is_empty() {
                    ui.label("No species data yet.");
                    return;
                }

                const NODE_W: f32 = 110.0;
                const NODE_H: f32 = 44.0;
                const V_GAP: f32 = 90.0;
                const MARGIN: f32 = 30.0;

                let max_depth = layout.iter().map(|(_, _, d)| *d).max().unwrap_or(0);
                let max_x = layout.iter().map(|(_, x, _)| *x).fold(0.0f32, |a, b| a.max(b));
                let canvas_w = max_x + NODE_W + MARGIN * 2.0;
                let canvas_h = max_depth as f32 * V_GAP + NODE_H + MARGIN * 2.0;

                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (response, painter) = ui.allocate_painter(
                            egui::vec2(canvas_w, canvas_h),
                            egui::Sense::click(),
                        );
                        let canvas_min = response.rect.min;
                        let pointer = response.interact_pointer_pos();

                        // Pre-compute rects for hit testing.
                        let node_rects: Vec<_> = layout
                            .iter()
                            .map(|(id, x, depth)| {
                                let pos = canvas_min
                                    + egui::vec2(*x + MARGIN, *depth as f32 * V_GAP + MARGIN);
                                (*id, egui::Rect::from_min_size(pos, egui::vec2(NODE_W, NODE_H)))
                            })
                            .collect();

                        // Click detection.
                        if response.clicked() {
                            if let Some(p) = pointer {
                                for (id, rect) in &node_rects {
                                    if rect.contains(p) {
                                        selected.0 = Some(*id);
                                        break;
                                    }
                                }
                            }
                        }

                        // Draw connections (parent -> child).
                        for (id, _, _) in &layout {
                            if let Some(node) = analytics.genealogy.get(*id) {
                                if let Some(parent_id) = node.parent_id {
                                    if let Some((_, parent_rect)) =
                                        node_rects.iter().find(|(pid, _)| *pid == parent_id)
                                    {
                                        if let Some((_, child_rect)) =
                                            node_rects.iter().find(|(cid, _)| *cid == *id)
                                        {
                                            let is_extinct = analytics
                                                .species_population
                                                .get(id)
                                                .copied()
                                                .unwrap_or(0)
                                                == 0;
                                            let line_color = if is_extinct {
                                                egui::Color32::from_gray(50)
                                            } else {
                                                egui::Color32::from_gray(140)
                                            };
                                            let top = egui::pos2(
                                                child_rect.center().x,
                                                child_rect.min.y,
                                            );
                                            let bottom = egui::pos2(
                                                parent_rect.center().x,
                                                parent_rect.max.y,
                                            );
                                            let mid = (top + bottom.to_vec2()) * 0.5;
                                            painter.line_segment(
                                                [bottom, mid],
                                                egui::Stroke::new(1.5, line_color),
                                            );
                                            painter.line_segment(
                                                [mid, top],
                                                egui::Stroke::new(1.5, line_color),
                                            );
                                        }
                                    }
                                }
                            }
                        }

                        // Draw nodes.
                        for (id, rect) in &node_rects {
                            let Some(node) = analytics.genealogy.get(*id) else { continue };
                            let is_extinct = analytics
                                .species_population
                                .get(id)
                                .copied()
                                .unwrap_or(0)
                                == 0;
                            let color = species_color(&node.representative_genome);
                            let base_color = if is_extinct {
                                color.linear_multiply(0.35)
                            } else {
                                color
                            };
                            let is_selected = selected.0 == Some(*id);
                            let is_hovered = pointer.map_or(false, |p| rect.contains(p));

                            let bg = if is_selected {
                                base_color.linear_multiply(1.3)
                            } else if is_hovered {
                                base_color.linear_multiply(1.15)
                            } else {
                                base_color
                            };
                            let stroke = if is_selected {
                                egui::Stroke::new(3.0, egui::Color32::YELLOW)
                            } else {
                                egui::Stroke::new(1.5, egui::Color32::from_gray(60))
                            };

                            painter.rect_filled(*rect, 6.0, bg);
                            painter.rect_stroke(*rect, 6.0, stroke, egui::StrokeKind::Inside);

                            // Name label (truncated if needed).
                            let name = if node.latin_name.len() > 14 {
                                format!("{}..", &node.latin_name[..12])
                            } else {
                                node.latin_name.clone()
                            };
                            let galley = ui.painter().layout_no_wrap(
                                name,
                                egui::FontId::proportional(12.0),
                                egui::Color32::WHITE,
                            );
                            let text_pos = rect.center() - galley.size() * 0.5;
                            painter.galley(text_pos, galley, egui::Color32::WHITE);

                            // Small pop count badge.
                            let pop = analytics.species_population.get(id).copied().unwrap_or(0);
                            let badge_text = format!("{pop}");
                            let badge_galley = ui.painter().layout_no_wrap(
                                badge_text,
                                egui::FontId::proportional(10.0),
                                egui::Color32::LIGHT_GRAY,
                            );
                            let badge_pos =
                                rect.left_bottom() + egui::vec2(4.0, -badge_galley.size().y - 2.0);
                            painter.galley(badge_pos, badge_galley, egui::Color32::LIGHT_GRAY);
                        }
                    });
            },
        );

        ui.add_space(8.0);

        // ---- Right: detail panel ----
        ui.allocate_ui_with_layout(
            egui::vec2(detail_width, available.y),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.label("Species Details");
                ui.separator();
                if let Some(sid) = selected.0 {
                    if let Some(node) = analytics.genealogy.get(sid) {
                        ui.heading(&node.latin_name);
                        ui.add_space(4.0);
                        ui.label(format!("First seen: {:.0}s", node.first_seen));
                        ui.label(format!("Last seen: {:.0}s", node.last_seen));
                        ui.label(format!("Peak population: {}", node.peak_population));
                        ui.label(format!("Total births: {}", node.total_births));
                        ui.label(format!("Total deaths: {}", node.total_deaths));
                        ui.label(format!("Children: {}", node.children.len()));

                        if let Some(parent) = node.parent_id {
                            if let Some(pnode) = analytics.genealogy.get(parent) {
                                ui.label(format!("Parent: {}", pnode.latin_name));
                            }
                        } else {
                            ui.label("Parent: (root species)");
                        }

                        ui.add_space(8.0);
                        ui.label("Creature Preview:");
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                        let color = species_color(&node.representative_genome);
                        ui.painter().rect_filled(rect, 4.0, color);

                        ui.add_space(8.0);
                        if let Some((_, stats)) = node.stats_history.last() {
                            ui.label("Latest Stats:");
                            ui.label(format!("  Count: {}", stats.count));
                            ui.label(format!("  Avg Speed: {:.1}", stats.avg_speed));
                            ui.label(format!("  Avg Size: {:.1}", stats.avg_size));
                            ui.label(format!("  Avg Metabolism: {:.1}", stats.avg_metabolism));
                            ui.label(format!("  Avg Thermal Pref: {:.0}C", stats.avg_thermal_pref));
                            ui.label(format!("  Dominant Diet: {}", stats.dominant_diet));
                        }
                    } else {
                        ui.label("Species not found.");
                    }
                } else {
                    ui.label("Click a node in the tree to view details.");
                }
            },
        );
    });
}

/// Derive a display color from the first 3 bytes of a genome fingerprint.
fn species_color(bytes: &[u8; 32]) -> egui::Color32 {
    egui::Color32::from_rgb(
        bytes[0],
        bytes[1],
        bytes[2],
    )
}

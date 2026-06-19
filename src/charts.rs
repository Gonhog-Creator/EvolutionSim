use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};
use egui_plot::{Line, Plot, PlotPoints};

use crate::analytics::{AnalyticsData, TimeSeries};
use crate::genome::{derive_diet, Diet, Genome, OFF_COLOR};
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

/// Whether to show extinct species in the genealogy tree.
#[derive(Resource, Default)]
pub struct ShowExtinct(pub bool);

/// Zoom level for the genealogy tree (1.0 = default).
#[derive(Resource)]
pub struct TreeZoom(pub f32);

impl Default for TreeZoom {
    fn default() -> Self {
        Self(1.0)
    }
}

pub struct ChartsPlugin;

impl Plugin for ChartsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .init_resource::<ChartsOpen>()
            .init_resource::<ChartTab>()
            .init_resource::<TimeRange>()
            .init_resource::<SelectedSpecies>()
            .init_resource::<ShowExtinct>()
            .init_resource::<TreeZoom>()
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
    mut show_extinct: ResMut<ShowExtinct>,
    mut tree_zoom: ResMut<TreeZoom>,
    analytics: Res<AnalyticsData>,
    spectral_config: Res<crate::world::SpectralConfig>,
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
                ChartTab::Genealogy => render_genealogy_tab(
                    ui,
                    &analytics,
                    &mut *selected,
                    &mut *show_extinct,
                    &mut *tree_zoom,
                    &spectral_config,
                ),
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
        .map(|d| end_time - d)
        .unwrap_or(0.0);

    // Population plot.
    ui.label("Population");
    Plot::new("population_plot")
        .height(180.0)
        .show_x(false)
        .include_x(start_time)
        .include_x(end_time)
        .show(ui, |plot_ui| {
            let points = build_line_points(&analytics.population, start_time, end_time);
            plot_ui.line(Line::new("Population", PlotPoints::new(points)));
        });

    ui.add_space(8.0);

    // Births & Deaths plot.
    ui.label("Births & Deaths");
    Plot::new("births_deaths_plot")
        .height(180.0)
        .show_x(false)
        .legend(egui_plot::Legend::default())
        .include_x(start_time)
        .include_x(end_time)
        .show(ui, |plot_ui| {
            let birth_points = build_line_points(&analytics.births, start_time, end_time);
            plot_ui.line(Line::new("Births", PlotPoints::new(birth_points)));

            let death_points = build_line_points(&analytics.deaths, start_time, end_time);
            plot_ui.line(Line::new("Deaths", PlotPoints::new(death_points)));
        });

    ui.add_space(8.0);

    // Death causes plot.
    ui.label("Death Causes");
    Plot::new("death_causes_plot")
        .height(150.0)
        .show_x(false)
        .legend(egui_plot::Legend::default())
        .include_x(start_time)
        .include_x(end_time)
        .show(ui, |plot_ui| {
            let starve = build_line_points(&analytics.starvation_deaths, start_time, end_time);
            plot_ui.line(Line::new("Starvation", PlotPoints::new(starve)));

            let age = build_line_points(&analytics.age_deaths, start_time, end_time);
            plot_ui.line(Line::new("Age", PlotPoints::new(age)));

            let combat = build_line_points(&analytics.combat_deaths, start_time, end_time);
            plot_ui.line(Line::new("Combat", PlotPoints::new(combat)));
        });
}

/// Build plot points for a time series over [start_time, end_time].
/// If the window starts before the first real data point, the line is anchored
/// to a zero value at the left edge. The line is always extended to the right
/// edge at the most recent value, so the chart window stays fixed to "now".
fn build_line_points(series: &TimeSeries, start_time: f32, end_time: f32) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = Vec::new();

    if let Some(first) = series.points.first() {
        if first.time > start_time {
            points.push([start_time as f64, 0.0]);
        }
    } else {
        points.push([start_time as f64, 0.0]);
        points.push([end_time as f64, 0.0]);
        return points;
    }

    let mut last_real_time = start_time;
    let mut last_value = 0.0;
    for p in series.window(start_time, end_time) {
        points.push([p.time as f64, p.value as f64]);
        last_real_time = p.time;
        last_value = p.value as f64;
    }

    // Extend the line to the right edge of the window if the latest sample
    // is slightly behind the current game time.
    if last_real_time < end_time - 0.001 {
        points.push([end_time as f64, last_value]);
    }

    points
}

fn render_genealogy_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    selected: &mut SelectedSpecies,
    show_extinct: &mut ShowExtinct,
    tree_zoom: &mut TreeZoom,
    spectral_config: &crate::world::SpectralConfig,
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
                ui.horizontal(|ui| {
                    ui.label("Tree of Life");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut show_extinct.0, "Show extinct");
                        ui.add(egui::Slider::new(&mut tree_zoom.0, 0.3..=3.0).text("Zoom"));
                    });
                });
                ui.separator();

                // Build the set of visible species IDs.
                // When hiding extinct, keep living species and all their ancestors.
                let mut visible: std::collections::HashSet<crate::genome::SpeciesId> =
                    std::collections::HashSet::new();
                if show_extinct.0 {
                    for id in analytics.genealogy.nodes.keys() {
                        visible.insert(*id);
                    }
                } else {
                    for id in analytics.genealogy.nodes.keys() {
                        let pop = analytics.species_population.get(id).copied().unwrap_or(0);
                        if pop > 0 {
                            visible.insert(*id);
                            // Trace ancestors back to root.
                            let mut cur = *id;
                            while let Some(node) = analytics.genealogy.get(cur) {
                                if let Some(parent) = node.parent_id {
                                    visible.insert(parent);
                                    cur = parent;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                }

                let layout = analytics.genealogy.compute_layout(&visible);
                if layout.is_empty() {
                    ui.label("No species data yet.");
                    return;
                }

                let zoom = tree_zoom.0.clamp(0.3, 3.0);
                const NODE_W: f32 = 110.0;
                const NODE_H: f32 = 44.0;
                const V_GAP: f32 = 90.0;
                const MARGIN: f32 = 30.0;

                let max_depth = layout.iter().map(|(_, _, d)| *d).max().unwrap_or(0);
                let max_x = layout.iter().map(|(_, x, _)| *x).fold(0.0f32, |a, b| a.max(b));
                let canvas_w = (max_x + NODE_W + MARGIN * 2.0) * zoom;
                let canvas_h = (max_depth as f32 * V_GAP + NODE_H + MARGIN * 2.0) * zoom;

                egui::ScrollArea::both()
                    .id_salt("genealogy_tree")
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
                                    + egui::vec2(
                                        (*x + MARGIN) * zoom,
                                        *depth as f32 * V_GAP * zoom + MARGIN * zoom,
                                    );
                                (
                                    *id,
                                    egui::Rect::from_min_size(
                                        pos,
                                        egui::vec2(NODE_W * zoom, NODE_H * zoom),
                                    ),
                                    *depth,
                                )
                            })
                            .collect();

                        // Click detection.
                        if response.clicked() {
                            if let Some(p) = pointer {
                                for (id, rect, _) in &node_rects {
                                    if rect.contains(p) {
                                        selected.0 = Some(*id);
                                        break;
                                    }
                                }
                            }
                        }

                        // Draw connections (parent -> child) only when both are visible.
                        for (id, _, _) in &layout {
                            if let Some(node) = analytics.genealogy.get(*id) {
                                if let Some(parent_id) = node.parent_id {
                                    if !visible.contains(&parent_id) {
                                        continue;
                                    }
                                    if let Some((_, parent_rect, _)) =
                                        node_rects.iter().find(|(pid, _, _)| *pid == parent_id)
                                    {
                                        if let Some((_, child_rect, _)) =
                                            node_rects.iter().find(|(cid, _, _)| *cid == *id)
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
                        for (id, rect, _depth) in &node_rects {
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

                            // Decode diet for border color.
                            let genome = Genome {
                                bytes: {
                                    let mut b = [0u8; 128];
                                    b[..32].copy_from_slice(&node.representative_genome);
                                    b
                                },
                            };
                            let diet = derive_diet(genome.decode().food_mask);
                            let diet_color = match diet {
                                Diet::Herbivore => egui::Color32::from_rgb(50, 180, 80),
                                Diet::Omnivore => egui::Color32::from_rgb(255, 150, 50),
                                Diet::Carnivore => egui::Color32::from_rgb(220, 60, 60),
                            };

                            let stroke = if is_selected {
                                egui::Stroke::new(3.0, egui::Color32::YELLOW)
                            } else {
                                egui::Stroke::new(2.5, diet_color)
                            };

                            let corner_radius = 6.0 * zoom;
                            painter.rect_filled(*rect, corner_radius, bg);
                            painter.rect_stroke(*rect, corner_radius, stroke, egui::StrokeKind::Inside);

                            // Name label (truncated if needed).
                            let name = if node.latin_name.len() > 14 {
                                format!("{}..", &node.latin_name[..12])
                            } else {
                                node.latin_name.clone()
                            };
                            let font_size = (12.0 * zoom).clamp(8.0, 18.0);
                            let galley = ui.painter().layout_no_wrap(
                                name,
                                egui::FontId::proportional(font_size),
                                egui::Color32::WHITE,
                            );
                            let text_pos = rect.center() - galley.size() * 0.5;
                            painter.galley(text_pos, galley, egui::Color32::WHITE);

                            // Small pop count badge.
                            let pop = analytics.species_population.get(id).copied().unwrap_or(0);
                            let badge_text = format!("{pop}");
                            let badge_font = (10.0 * zoom).clamp(7.0, 14.0);
                            let badge_galley = ui.painter().layout_no_wrap(
                                badge_text,
                                egui::FontId::proportional(badge_font),
                                egui::Color32::LIGHT_GRAY,
                            );
                            let badge_pos =
                                rect.left_bottom() + egui::vec2(4.0 * zoom, -badge_galley.size().y - 2.0 * zoom);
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

                egui::ScrollArea::vertical()
                    .id_salt("genealogy_detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(sid) = selected.0 {
                            if let Some(node) = analytics.genealogy.get(sid) {
                                let pop = analytics.species_population.get(&sid).copied().unwrap_or(0);
                                let status = if pop > 0 { "Alive" } else { "Extinct" };

                                ui.heading(&node.latin_name);
                                ui.add_space(4.0);
                                ui.label(format!("Status: {status}"));
                                ui.label(format!("Current population: {pop}"));
                                ui.label(format!("Peak population: {}", node.peak_population));
                                ui.label(format!("Total births: {}", node.total_births));
                                ui.label(format!("Total deaths: {}", node.total_deaths));
                                ui.label(format!("Children: {}", node.children.len()));
                                ui.label(format!("First seen: {:.0}s", node.first_seen));
                                ui.label(format!("Last seen: {:.0}s", node.last_seen));
                                let lifespan = node.last_seen - node.first_seen;
                                ui.label(format!("Lifespan: {:.0}s", lifespan));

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
                                // Decode representative genome to show full phenotype.
                                let genome = Genome {
                                    bytes: {
                                        let mut b = [0u8; 128];
                                        b[..32].copy_from_slice(&node.representative_genome);
                                        b
                                    },
                                };
                                let ph = genome.decode();

                                ui.label("Phenotype (decoded from genome):");
                                ui.separator();

                                let green = egui::Color32::from_rgb(50, 180, 80);

                                // --- Movement ---
                                ui.label("Movement:");
                                stat_bar(ui, "Speed", ph.speed, 10.0, 120.0, green);
                                stat_bar(ui, "Size", ph.size, 0.3, 2.5, green);
                                stat_bar(ui, "Buoyancy", ph.buoyancy, -1.0, 1.0, green);
                                stat_bar(ui, "Personal space", ph.personal_space, 10.0, 60.0, green);

                                // --- Combat ---
                                ui.add_space(4.0);
                                ui.label("Combat:");
                                stat_bar(ui, "Max health", ph.max_health, 80.0, 200.0, green);
                                stat_bar(ui, "Regeneration", ph.regeneration, 0.0, 3.0, green);
                                stat_bar(ui, "Attack speed", ph.attack_speed, 0.5, 5.0, green);
                                let foods: Vec<&str> = [
                                    ("Plant", crate::genome::FOOD_PLANT),
                                    ("Meat", crate::genome::FOOD_MEAT),
                                    ("Nutrient", crate::genome::FOOD_NUTRIENT),
                                ]
                                .iter()
                                .filter(|(_, mask)| ph.food_mask & *mask != 0)
                                .map(|(name, _)| *name)
                                .collect();
                                ui.label(format!("  Diet: {:?} ({})", derive_diet(ph.food_mask), foods.join(", ")));

                                // --- Metabolism ---
                                ui.add_space(4.0);
                                ui.label("Metabolism:");
                                stat_bar(ui, "Base cost", ph.metabolism, 0.5, 4.0, green);
                                stat_bar(ui, "Gill efficiency", ph.gill_efficiency, 0.3, 3.0, green);
                                stat_bar(ui, "Forage threshold", ph.forage_threshold, 0.1, 0.9, green);

                                // --- Senses ---
                                ui.add_space(4.0);
                                ui.label("Senses:");
                                ui.label(format!("  Eyes: {}", ph.eye_count));
                                ui.label(format!("  Eye angles: {:.2}, {:.2}, {:.2}", ph.eye_angles[0], ph.eye_angles[1], ph.eye_angles[2]));
                                stat_bar(ui, "Eye FOV", ph.eye_fov, 0.2, 2.0, green);
                                stat_bar(ui, "Vision range", ph.vision_range, 50.0, 200.0, green);
                                stat_bar(ui, "Color sensitivity", ph.color_sensitivity, 0.1, 0.5, green);
                                stat_bar(ui, "Sens peak", ph.sens_peak, 0.0, crate::world::N_SPECTRAL_BANDS as f32, green);
                                let sens_band = ph.sens_peak as usize % crate::world::N_SPECTRAL_BANDS;
                                ui.label(format!("  Sens band: {} ({} nm)",
                                    spectral_config.label_band(sens_band),
                                    crate::world::LightSpectrum::band_center_nm(sens_band) as u32));
                                stat_bar(ui, "Sens width", ph.sens_width, 0.5, crate::world::N_SPECTRAL_BANDS as f32, green);
                                stat_bar(ui, "Sens strength", ph.sens_strength, 0.0, 1.0, green);
                                stat_bar(ui, "Mark peak", ph.mark_peak, 0.0, crate::world::N_SPECTRAL_BANDS as f32, green);
                                let mark_band = ph.mark_peak as usize % crate::world::N_SPECTRAL_BANDS;
                                ui.label(format!("  Mark band: {} ({} nm)",
                                    spectral_config.label_band(mark_band),
                                    crate::world::LightSpectrum::band_center_nm(mark_band) as u32));
                                stat_bar(ui, "Mark width", ph.mark_width, 0.5, crate::world::N_SPECTRAL_BANDS as f32, green);
                                stat_bar(ui, "Mark strength", ph.mark_strength, 0.0, 1.0, green);
                                let vision_cost = 0.10 * ph.eye_count as f32 + 0.05 * ph.eye_fov * ph.eye_count as f32;
                                ui.label(format!("  Vision cost: +{:.2}", vision_cost));

                                // --- Environment ---
                                ui.add_space(4.0);
                                ui.label("Environment:");
                                stat_bar(ui, "Thermal preference", ph.thermal_pref, -10.0, 60.0, green);
                                stat_bar(ui, "Pressure tolerance", ph.pressure_tolerance, 500.0, 5000.0, green);

                                // --- Traits ---
                                ui.add_space(4.0);
                                ui.label("Traits:");
                                stat_bar(ui, "Dietary flexibility", ph.dietary_flexibility, 0.0, 1.0, green);
                                ui.label(format!("  Neural seed: {}", ph.neural_seed));

                                // --- Population averages (latest snapshot) ---
                                ui.add_space(8.0);
                                if let Some((_, stats)) = node.stats_history.last() {
                                    ui.label("Population averages (latest):");
                                    ui.separator();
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
                    });
            },
        );
    });
}

/// Derive a display color from the same genome bytes as the creature phenotype.
fn species_color(bytes: &[u8; 32]) -> egui::Color32 {
    egui::Color32::from_rgb(
        bytes[OFF_COLOR],
        bytes[OFF_COLOR + 1],
        bytes[OFF_COLOR + 2],
    )
}

/// Draw a stat label with a small green progress bar showing the value relative to its min/max range.
fn stat_bar(ui: &mut egui::Ui, label: &str, value: f32, min: f32, max: f32, color: egui::Color32) {
    let ratio = ((value - min) / (max - min)).clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        ui.label(format!("  {}: {:.1}", label, value));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::ProgressBar::new(ratio)
                    .desired_width(80.0)
                    .fill(color)
                    .text(""),
            );
        });
    });
}

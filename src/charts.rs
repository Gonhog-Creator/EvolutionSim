#![allow(clippy::type_complexity, clippy::too_many_arguments)]
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use egui_plot::{Bar, BarChart, Line, Plot, PlotPoints};

use crate::analytics::{AnalyticsData, TimeSeries, genome_from_vec};
use crate::components::CreaturePhenotype;
use crate::genome::{BodyPlan, Diet, OFF_COLOR, Phenotype, derive_diet};
use crate::neat::{NeatGenome, NodeKind};
use crate::neural::{Activation, Brain, N_INPUTS, N_OUTPUTS};
use crate::state::{AppState, PerformanceMetrics};

/// Apply a legend click result: left toggles the line, right isolates it.
macro_rules! handle_legend_click {
    ($lines:expr, $key:expr, $flag:expr, $button:expr) => {
        match $button {
            Some(egui::PointerButton::Primary) => $flag = !$flag,
            Some(egui::PointerButton::Secondary) => $lines.set_only($key),
            _ => {}
        }
    };
}

/// Whether the analytics charts window is open.
#[derive(Resource, Default)]
pub struct ChartsOpen(pub bool);

/// Bundled resource params for the analytics right-panel system (keeps the
/// function under the 16-element SystemParam tuple limit).
#[derive(bevy::ecs::system::SystemParam)]
pub struct ChartsPanelParams<'w> {
    pub open: ResMut<'w, ChartsOpen>,
    pub tab: ResMut<'w, ChartTab>,
    pub time_range: ResMut<'w, TimeRange>,
    pub selected: ResMut<'w, SelectedSpecies>,
    pub show_extinct: ResMut<'w, ShowExtinct>,
    pub tree_zoom: ResMut<'w, TreeZoom>,
    pub pop_lines: ResMut<'w, PopulationLines>,
    pub bd_lines: ResMut<'w, BirthsDeathsLines>,
    pub dc_lines: ResMut<'w, DeathCausesLines>,
    pub bc_lines: ResMut<'w, BrainComplexityLines>,
    pub perf_lines: ResMut<'w, PerformanceLines>,
    pub layout: ResMut<'w, crate::ui::layout::UiLayout>,
    pub debug_zones: ResMut<'w, crate::state::DebugZones>,
    pub light_band: ResMut<'w, crate::world::SelectedLightBand>,
    pub tile_creator: ResMut<'w, crate::ui::legacy::DebugTileCreator>,
    pub sim_log: Res<'w, crate::state::SimLog>,
    pub walls: Option<ResMut<'w, crate::ui::walls::WallTool>>,
    pub falls: Option<ResMut<'w, crate::ui::falls::FallTool>>,
}

/// Currently selected chart tab.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum ChartTab {
    #[default]
    Population,
    BirthsDeaths,
    DeathCauses,
    BrainComplexity,
    Performance,
    Genealogy,
    Traits,
}

/// Toggleable lines for the Population chart.
#[derive(Resource, Clone, Copy)]
pub struct PopulationLines {
    pub total: bool,
    pub herbivores: bool,
    pub omnivores: bool,
    pub carnivores: bool,
    pub microbes: bool,
    pub plant_species: bool,
    pub plant_population: bool,
}

impl Default for PopulationLines {
    fn default() -> Self {
        Self {
            total: true,
            herbivores: true,
            omnivores: true,
            carnivores: true,
            microbes: true,
            plant_species: false,
            plant_population: false,
        }
    }
}

impl PopulationLines {
    fn set_only(&mut self, key: &str) {
        self.total = false;
        self.herbivores = false;
        self.omnivores = false;
        self.carnivores = false;
        self.microbes = false;
        self.plant_species = false;
        self.plant_population = false;
        match key {
            "Total" => self.total = true,
            "Herbivores" => self.herbivores = true,
            "Omnivores" => self.omnivores = true,
            "Carnivores" => self.carnivores = true,
            "Microbes" => self.microbes = true,
            "Plant Species" => self.plant_species = true,
            "Plant Population" => self.plant_population = true,
            _ => {}
        }
    }

    fn set_all(&mut self, value: bool) {
        self.total = value;
        self.herbivores = value;
        self.omnivores = value;
        self.carnivores = value;
        self.microbes = value;
        self.plant_species = value;
        self.plant_population = value;
    }
}

/// Toggleable lines for the Births & Deaths chart.
#[derive(Resource, Clone, Copy)]
pub struct BirthsDeathsLines {
    pub births: bool,
    pub deaths: bool,
    pub biogenesis: bool,
}

impl Default for BirthsDeathsLines {
    fn default() -> Self {
        Self {
            births: true,
            deaths: true,
            biogenesis: true,
        }
    }
}

impl BirthsDeathsLines {
    fn set_only(&mut self, key: &str) {
        self.births = false;
        self.deaths = false;
        self.biogenesis = false;
        match key {
            "Births" => self.births = true,
            "Deaths" => self.deaths = true,
            "Biogenesis" => self.biogenesis = true,
            _ => {}
        }
    }

    fn set_all(&mut self, value: bool) {
        self.births = value;
        self.deaths = value;
        self.biogenesis = value;
    }
}

/// Toggleable lines for the Death Causes chart.
#[derive(Resource, Clone, Copy)]
pub struct DeathCausesLines {
    pub starvation: bool,
    pub age: bool,
    pub combat: bool,
}

impl Default for DeathCausesLines {
    fn default() -> Self {
        Self {
            starvation: true,
            age: true,
            combat: true,
        }
    }
}

impl DeathCausesLines {
    fn set_only(&mut self, key: &str) {
        self.starvation = false;
        self.age = false;
        self.combat = false;
        match key {
            "Starvation" => self.starvation = true,
            "Age" => self.age = true,
            "Combat" => self.combat = true,
            _ => {}
        }
    }

    fn set_all(&mut self, value: bool) {
        self.starvation = value;
        self.age = value;
        self.combat = value;
    }
}

/// Toggleable lines for the Brain Complexity chart.
#[derive(Resource, Clone, Copy)]
pub struct BrainComplexityLines {
    pub fixed: bool,
    pub level_0: bool,
    pub level_1: bool,
    pub level_2: bool,
    pub level_3: bool,
    pub level_4: bool,
    pub level_5: bool,
    pub avg_latch: bool,
    pub avg_neat_connections: bool,
    pub neat_species_count: bool,
}

impl Default for BrainComplexityLines {
    fn default() -> Self {
        Self {
            fixed: true,
            level_0: true,
            level_1: true,
            level_2: true,
            level_3: true,
            level_4: true,
            level_5: true,
            avg_latch: true,
            avg_neat_connections: true,
            neat_species_count: true,
        }
    }
}

impl BrainComplexityLines {
    fn set_only(&mut self, key: &str) {
        self.fixed = false;
        self.level_0 = false;
        self.level_1 = false;
        self.level_2 = false;
        self.level_3 = false;
        self.level_4 = false;
        self.level_5 = false;
        self.avg_latch = false;
        self.avg_neat_connections = false;
        self.neat_species_count = false;
        match key {
            "Fixed" => self.fixed = true,
            "Level 0" => self.level_0 = true,
            "Level 1" => self.level_1 = true,
            "Level 2" => self.level_2 = true,
            "Level 3" => self.level_3 = true,
            "Level 4" => self.level_4 = true,
            "Level 5" => self.level_5 = true,
            "Avg latch" => self.avg_latch = true,
            "Avg NEAT connections" => self.avg_neat_connections = true,
            "NEAT species" => self.neat_species_count = true,
            _ => {}
        }
    }

    fn set_all(&mut self, value: bool) {
        self.fixed = value;
        self.level_0 = value;
        self.level_1 = value;
        self.level_2 = value;
        self.level_3 = value;
        self.level_4 = value;
        self.level_5 = value;
        self.avg_latch = value;
        self.avg_neat_connections = value;
        self.neat_species_count = value;
    }
}

/// Toggleable lines for the Performance chart.
#[derive(Resource, Clone, Copy)]
pub struct PerformanceLines {
    pub ups: bool,
    pub frame_time_ms: bool,
    pub creatures: bool,
    pub sensor_ms: bool,
    pub motor_ms: bool,
    pub neural_ai_ms: bool,
    pub neural_ai_neat_ms: bool,
    pub movement_ms: bool,
    pub forage_ms: bool,
    pub metabolism_ms: bool,
    pub reproduction_ms: bool,
    pub spatial_hash_ms: bool,
    pub light_grid_ms: bool,
    pub sync_transforms_ms: bool,
    pub save_ms: bool,
    pub plant_ms: bool,
    pub ui_ms: bool,
    pub export_requested: bool,
}

impl Default for PerformanceLines {
    fn default() -> Self {
        Self {
            ups: true,
            frame_time_ms: true,
            creatures: false,
            sensor_ms: false,
            motor_ms: false,
            neural_ai_ms: false,
            neural_ai_neat_ms: false,
            movement_ms: false,
            forage_ms: false,
            metabolism_ms: false,
            reproduction_ms: false,
            spatial_hash_ms: false,
            light_grid_ms: false,
            sync_transforms_ms: false,
            save_ms: false,
            plant_ms: false,
            ui_ms: false,
            export_requested: false,
        }
    }
}

impl PerformanceLines {
    fn set_only(&mut self, key: &str) {
        self.ups = false;
        self.frame_time_ms = false;
        self.creatures = false;
        self.sensor_ms = false;
        self.motor_ms = false;
        self.neural_ai_ms = false;
        self.neural_ai_neat_ms = false;
        self.movement_ms = false;
        self.forage_ms = false;
        self.metabolism_ms = false;
        self.reproduction_ms = false;
        self.spatial_hash_ms = false;
        self.light_grid_ms = false;
        self.sync_transforms_ms = false;
        self.save_ms = false;
        self.plant_ms = false;
        self.ui_ms = false;
        match key {
            "UPS" => self.ups = true,
            "Frame ms" => self.frame_time_ms = true,
            "Creatures" => self.creatures = true,
            "Sensor" => self.sensor_ms = true,
            "Motor" => self.motor_ms = true,
            "Neural AI" => self.neural_ai_ms = true,
            "Neural NEAT" => self.neural_ai_neat_ms = true,
            "Movement" => self.movement_ms = true,
            "Forage" => self.forage_ms = true,
            "Metabolism" => self.metabolism_ms = true,
            "Reproduction" => self.reproduction_ms = true,
            "Spatial hash" => self.spatial_hash_ms = true,
            "Light grid" => self.light_grid_ms = true,
            "Sync transforms" => self.sync_transforms_ms = true,
            "Save" => self.save_ms = true,
            "Plants" => self.plant_ms = true,
            "UI" => self.ui_ms = true,
            _ => {}
        }
    }

    fn set_all(&mut self, value: bool) {
        self.ups = value;
        self.frame_time_ms = value;
        self.creatures = value;
        self.sensor_ms = value;
        self.motor_ms = value;
        self.neural_ai_ms = value;
        self.neural_ai_neat_ms = value;
        self.movement_ms = value;
        self.forage_ms = value;
        self.metabolism_ms = value;
        self.reproduction_ms = value;
        self.spatial_hash_ms = value;
        self.light_grid_ms = value;
        self.sync_transforms_ms = value;
        self.save_ms = value;
        self.plant_ms = value;
        self.ui_ms = value;
    }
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

    /// Returns an egui_plot formatter that displays the x-axis in the unit
    /// matching the selected time range (seconds, minutes, or hours).
    fn x_axis_formatter(
        &self,
    ) -> impl Fn(egui_plot::GridMark, &std::ops::RangeInclusive<f64>) -> String + Copy {
        match self {
            TimeRange::OneMinute => {
                |mark: egui_plot::GridMark, _: &std::ops::RangeInclusive<f64>| {
                    format!("{:.0}s", mark.value)
                }
            }
            TimeRange::FiveMinutes | TimeRange::TenMinutes => {
                |mark: egui_plot::GridMark, _: &std::ops::RangeInclusive<f64>| {
                    format!("{:.1}m", mark.value / 60.0)
                }
            }
            TimeRange::OneHour => |mark: egui_plot::GridMark, _: &std::ops::RangeInclusive<f64>| {
                format!("{:.0}m", mark.value / 60.0)
            },
            TimeRange::All => |mark: egui_plot::GridMark, _: &std::ops::RangeInclusive<f64>| {
                if mark.value >= 3600.0 {
                    format!("{:.2}h", mark.value / 3600.0)
                } else if mark.value >= 60.0 {
                    format!("{:.0}m", mark.value / 60.0)
                } else {
                    format!("{:.0}s", mark.value)
                }
            },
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
            .init_resource::<PopulationLines>()
            .init_resource::<BirthsDeathsLines>()
            .init_resource::<DeathCausesLines>()
            .init_resource::<BrainComplexityLines>()
            .init_resource::<PerformanceLines>()
            .init_resource::<crate::ui::layout::UiLayout>()
            .init_resource::<crate::ui::settings::SettingsState>()
            .init_resource::<crate::ui::notifications::Toasts>()
            .init_resource::<crate::ui::hotkeys::Keymap>()
            .init_resource::<crate::ui::onboarding::OnboardingState>()
            .add_systems(
                EguiPrimaryContextPass,
                (
                    crate::ui::theme::apply_theme_system,
                    // Menu screens (non-InGame states)
                    crate::ui::menu::main_menu_system.run_if(in_state(AppState::Menu)),
                    crate::ui::menu::lab_system.run_if(in_state(AppState::Lab)),
                    crate::ui::menu::world_gen_screen_system.run_if(in_state(AppState::WorldGen)),
                    crate::ui::menu::load_save_screen_system.run_if(in_state(AppState::LoadSave)),
                    // In-game layout and panels
                    crate::ui::layout::layout_shell_system
                        .run_if(in_state(AppState::InGame))
                        .run_if(crate::ui::layout::panels_visible),
                    crate::ui::inspector::inspector_panel_system
                        .run_if(in_state(AppState::InGame))
                        .run_if(crate::ui::layout::panels_visible),
                    crate::ui::pause_menu::pause_menu_system.run_if(in_state(AppState::InGame)),
                    crate::ui::pause_menu::save_dialog_system.run_if(in_state(AppState::InGame)),
                    crate::ui::settings::settings_screen_system.run_if(in_state(AppState::InGame)),
                    charts_window_system
                        .run_if(in_state(AppState::InGame))
                        .run_if(crate::ui::layout::panels_visible),
                    crate::ui::notifications::toast_system.run_if(in_state(AppState::InGame)),
                    crate::ui::onboarding::onboarding_system
                        .run_if(in_state(AppState::InGame))
                        .run_if(crate::ui::layout::panels_visible),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                crate::ui::onboarding::onboarding_keys_system.run_if(in_state(AppState::InGame)),
            );
    }
}

/// Outline color for a neuron's activation gene in the brain visualizers.
/// Plain functions keep the default gray; stateful/exotic variants get a hue.
fn activation_outline_color(act: Activation) -> egui::Color32 {
    match act {
        Activation::Latch => egui::Color32::from_rgb(255, 165, 0),
        Activation::Differential => egui::Color32::from_rgb(255, 215, 0),
        Activation::Multiply => egui::Color32::from_rgb(186, 85, 211),
        Activation::Inhibitory => egui::Color32::from_rgb(220, 80, 120),
        Activation::Sine | Activation::Gaussian => egui::Color32::from_rgb(120, 180, 255),
        _ => egui::Color32::from_gray(60),
    }
}

fn journal_clock(seconds: f32) -> String {
    let s = seconds as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn journal_entry(
    ui: &mut egui::Ui,
    event: &crate::journal::Entry,
    families: &mut crate::lineage::Families,
) {
    ui.horizontal_wrapped(|ui| {
        ui.monospace(journal_clock(event.seconds));
        ui.label(&event.text);
        if let Some(id) = event.root
            && families.active.get(&id).is_none_or(|f| f.living == 0)
        {
            ui.weak(format!("{} family · extinct", crate::lineage::name(id)));
        }
        if let Some(id) = event.root
            && families.active.get(&id).is_some_and(|f| f.living > 0)
        {
            let verb = if families.pinned == Some(id) {
                "Unpin"
            } else {
                "Pin"
            };
            if ui
                .small_button(format!("{verb} {}", crate::lineage::name(id)))
                .on_hover_text("Use Families to follow a living member.")
                .clicked()
            {
                families.toggle(id);
            }
        }
    });
    ui.separator();
}

fn draw_discoveries(
    ui: &mut egui::Ui,
    found: &crate::discoveries::Discoveries,
    journal: &crate::journal::Journal,
    families: &crate::lineage::Families,
    tool: Option<&mut crate::ui::walls::WallTool>,
    fall: Option<&mut crate::ui::falls::FallTool>,
) {
    let colors = crate::ui::theme::ThemeColors::load();
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            colors.accent,
            egui::RichText::new(found.left(journal).to_string()).size(22.0),
        );
        ui.strong("discovery points");
        if let Some(tool) = tool {
            let label = if tool.on { "Stop" } else { "Break a wall" };
            if ui
                .button(label)
                .on_hover_text("Open a dark water to the sea. You choose the spot. Thick rock costs more, and so does every further wall.")
                .clicked()
            {
                tool.on = !tool.on;
            }
        }
        if let Some(tool) = fall.filter(|t| t.possible) {
            let price = format!("Food fall · {} points", found.fall_price());
            let label = if tool.on { "Stop" } else { price.as_str() };
            if ui
                .button(label)
                .on_hover_text("Let a large dead animal sink where you click. A feast for whoever finds it, though one body changes little in a full ocean. What nobody eats rots into the water. Each one costs more than the last.")
                .clicked()
            {
                tool.on = !tool.on;
            }
        }
    })
    .response
    .on_hover_text("Earned by what evolution leads to. Births, mutations and waiting pay nothing by themselves. They open waters that rock keeps shut, and pay for food falls.");
    let lasting = crate::discoveries::lasting_families(families);
    ui.label(match lasting {
        0 => "No lasting family yet".to_string(),
        n => format!(
            "{n} lasting famil{}   ·   {:.1} points a day",
            if n == 1 { "y" } else { "ies" },
            crate::discoveries::income(n)
        ),
    })
    .on_hover_text("Ten living members and eight generations. Each further family adds less than the one before.");
    let goals = found.goals(journal);
    let line = |ui: &mut egui::Ui, goal: &crate::discoveries::Goal| {
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("{:>3}", goal.points));
            if goal.done {
                ui.label(&goal.text);
            } else {
                ui.weak(&goal.text);
            }
        });
        if let Some((share, text)) = found.progress(goal, families) {
            ui.add(
                egui::ProgressBar::new(share)
                    .desired_width(180.0)
                    .desired_height(5.0),
            );
            ui.weak(egui::RichText::new(text).size(12.0));
            ui.add_space(4.0);
        }
    };
    ui.add_space(4.0);
    ui.weak("Still to discover");
    goals.iter().filter(|g| !g.done).for_each(|g| line(ui, g));
    let done = goals.iter().filter(|g| g.done).count();
    egui::CollapsingHeader::new(format!("Discovered · {done}"))
        .id_salt("ocean_discoveries")
        .show(ui, |ui| {
            goals.iter().filter(|g| g.done).for_each(|g| line(ui, g));
        });
}

fn draw_journal(
    ui: &mut egui::Ui,
    analytics: &mut AnalyticsData,
    tool: Option<&mut crate::ui::walls::WallTool>,
    fall: Option<&mut crate::ui::falls::FallTool>,
) {
    let colors = crate::ui::theme::ThemeColors::load();
    let journal = &mut analytics.journal;
    let families = &mut analytics.families;
    ui.heading("Ocean journal");
    let Some(now) = journal.latest else {
        ui.label("Press Play to begin recording this ocean.");
        ui.separator();
        draw_discoveries(ui, &analytics.discoveries, journal, families, tool, fall);
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.monospace(journal_clock(now.seconds));
        ui.weak("simulation time");
        if ui
            .button("Bookmark now")
            .on_hover_text("Start a new comparison from this moment. Recent events are kept.")
            .clicked()
        {
            journal.mark();
            // Selection may have changed since the last tick while paused.
            if let Some(start) = journal.bookmark.as_mut() {
                start.pin = families
                    .pinned
                    .and_then(|id| families.active.get(&id).map(|f| (id, f.living)));
            }
        }
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("ocean_journal")
        .show(ui, |ui| {
            draw_discoveries(ui, &analytics.discoveries, journal, families, tool, fall);
            ui.separator();
            if let Some(start) = journal.bookmark {
                ui.colored_label(
                    colors.accent,
                    format!(
                        "Since {}   ·   {} elapsed",
                        journal_clock(start.seconds),
                        journal_clock(now.seconds - start.seconds)
                    ),
                );
                ui.strong(format!(
                    "{} then, {} creatures now",
                    start.population, now.population
                ));
                ui.label(format!("Low {}   ·   High {}", journal.low, journal.high));
                if start.living_families > 0 {
                    let (count, members) = start.surviving_families(families);
                    ui.label(format!("{count} of {} bookmarked families survive · {members} living members",start.living_families))
                        .on_hover_text("Membership follows the parent that funded birth. Genes may survive through mates.");
                    if count == 0 && now.population > 0 {
                        ui.colored_label(colors.warning,"All families present at the bookmark have died out.");
                    }
                }
                if let Some((id, initial)) = start.pin {
                    let alive = families.active.get(&id).map_or(0, |f| f.living);
                    ui.label(format!(
                        "{} family at bookmark   ·   {initial} then, {alive} alive now",
                        crate::lineage::name(id)
                    ));
                }
                let photo = now.photo.saturating_sub(start.photo);
                let chemo = now.chemo.saturating_sub(start.chemo);
                let offspring = now.offspring.saturating_sub(start.offspring);
                let crashes = now.crashes.saturating_sub(start.crashes);
                let recoveries = now.recoveries.saturating_sub(start.recoveries);
                ui.add_space(6.);
                ui.label(format!(
                    "{offspring} offspring   ·   {} new founders",
                    photo + chemo
                ));
                ui.weak(format!(
                    "Founder origins   ·   Light {photo}   ·   Nutrients {chemo}"
                ));
                ui.label(format!(
                    "{} families went extinct",
                    now.extinct.saturating_sub(start.extinct)
                ));
                ui.label(format!(
                    "Generation record   {} then, {} now",
                    start.deepest, now.deepest
                ));
                if crashes > 0 || recoveries > 0 {
                    ui.colored_label(
                        colors.warning,
                        format!(
                            "Population reached zero {crashes} times   ·   Recoveries {recoveries}"
                        ),
                    );
                }
                ui.label(format!(
                    "Deaths   ·   Starvation {}   ·   Age {}   ·   Combat {}",
                    now.starvation.saturating_sub(start.starvation),
                    now.age.saturating_sub(start.age),
                    now.combat.saturating_sub(start.combat)
                ));
                ui.separator();
            }
            let guide = egui::CollapsingHeader::new(format!("Field guide · {}", journal.firsts.len())).id_salt("ocean_firsts");
            guide.show(ui, |ui| {
                if journal.firsts.is_empty(){
                    ui.weak("First observations will appear here as the ocean develops.");
                } else {
                    ui.weak("First observations stay here after the timeline rolls over.");
                    for event in &journal.firsts {
                        journal_entry(ui,event,families);
                    }
                }
            });
            ui.separator();
            ui.strong("Recent events · newest first");
            if journal.events.is_empty() {
                ui.weak("No events recorded yet.");
            }
            for event in journal.events.iter().rev() {
                journal_entry(ui,event,families);
            }
            if journal.dropped > 0 {
                ui.weak(format!(
                    "{} older events have left the journal.",
                    journal.dropped
                ));
            }
        });
}

fn draw_families(
    ui: &mut egui::Ui,
    analytics: &mut AnalyticsData,
    individuals: &crate::ui::ancestry::Members,
    selected: &mut Option<ResMut<crate::creature_inspect::SelectedCreature>>,
    food: &mut Option<ResMut<crate::creature_inspect::SelectedFood>>,
    follow: &mut Option<ResMut<crate::creature_inspect::FollowSelected>>,
) {
    let f = &analytics.families;
    ui.heading("Family history");
    ui.label(format!(
        "Founders from light {}  ·  From nutrients {}  ·  Imported {}",
        f.photo, f.chemo, f.imports
    ));
    ui.label(format!(
        "Offspring {}  ·  Extinct families {}  ·  Deepest generation {}",
        f.descendants, f.extinct, f.deepest
    ));
    ui.label("Each founder starts a family. Offspring follow the parent that paid for birth. A mate can pass on genes across families.");
    ui.separator();
    let mut rows: Vec<_> = f.active.iter().collect();
    let rank = |&(&id, f): &(&u64, &crate::lineage::Family)| {
        (
            Some(id) != analytics.families.pinned,
            std::cmp::Reverse(f.living),
            id,
        )
    };
    if rows.len() > 12 {
        rows.select_nth_unstable_by_key(12, rank);
        rows.truncate(12);
    }
    rows.sort_unstable_by_key(rank);
    ui.strong("Largest families · pinned first");
    let mut toggle = None;
    for (place, (&id, family)) in rows.into_iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            crate::ui::markers::dot(ui, id);
            ui.strong(format!(
                "{}  ·  {} alive",
                crate::lineage::name(id),
                family.living
            ))
            .on_hover_text(format!("Family #{id}"));
            if ui
                .button(if f.pinned == Some(id) { "Unpin" } else { "Pin" })
                .clicked()
            {
                toggle = Some(id);
            }
            if family.living > 0
                && ui.button("Follow youngest generation").clicked()
                && let Some((e, ..)) = individuals
                    .iter()
                    .filter(|m| m.1.root == id)
                    .max_by_key(|m| (m.1.generation, m.1.id))
            {
                if let Some(x) = selected.as_mut() {
                    x.0 = Some(e);
                }
                if let Some(x) = food.as_mut() {
                    x.0 = None;
                }
                if let Some(x) = follow.as_mut() {
                    x.0 = true;
                }
            }
        });
        // Open for the pinned or largest family, which stands first.
        if place == 0 {
            crate::ui::ancestry::draw(ui, id, family, individuals);
        } else if family.living > 0 {
            egui::CollapsingHeader::new("Then and now")
                .id_salt(("then_and_now_header", id))
                .show(ui, |ui| {
                    crate::ui::ancestry::draw(ui, id, family, individuals);
                });
        }
        if let Some((kind, biome)) = family.origin {
            ui.label(format!(
                "{kind:?} · {} · began at {:.0}s",
                biome.name(),
                family.started
            ));
        } else {
            ui.label("Imported · prior ancestry unknown");
        }
        ui.label(format!(
            "Peak {} · All members {} · Deepest generation {}",
            family.peak, family.total, family.depth
        ));
        if let Some((cell, generation)) = family.cell {
            ui.label(format!(
                "Grew from generation {generation} of cell family #{cell}"
            ));
        }
        if let Some([grazed, dead, hunted]) = family.diet() {
            ui.label(format!(
                "Food {grazed}% grazed · {dead}% found dead · {hunted}% hunted"
            ))
            .on_hover_text("What all members together have eaten. What a hunter comes back to after the kill counts as found dead.");
        }
        if let Some(end) = family.ended {
            ui.label(format!("Extinct at {end:.0}s"));
        }
        ui.separator();
    }
    if !f.lost.is_empty() {
        ui.strong("Remembered")
            .on_hover_text("Families that died out after having 20 living members or being pinned. The 12 with the most members stay.");
        for (id, family) in f.lost.iter().rev() {
            ui.label(family.obituary(*id));
            if let Some((kin, relative)) = f.kin(*id, family) {
                ui.horizontal_wrapped(|ui| {
                    let kin_name = crate::lineage::name(kin);
                    ui.label(format!(
                        "Its line of cells lives on in the {kin_name} family, {} alive.",
                        relative.living
                    ));
                    if f.pinned != Some(kin) && ui.small_button(format!("Pin {kin_name}")).clicked()
                    {
                        toggle = Some(kin);
                    }
                });
            }
            if family.first.is_some() {
                egui::CollapsingHeader::new("Its founder")
                    .id_salt(("lost_founder", id))
                    .show(ui, |ui| crate::ui::ancestry::founder(ui, family));
            }
            ui.separator();
        }
    }
    if let Some(id) = toggle {
        analytics.families.toggle(id);
    }
}

fn charts_window_system(
    mut contexts: EguiContexts,
    mut p: ChartsPanelParams,
    mut analytics: ResMut<AnalyticsData>,
    individuals: crate::ui::ancestry::Members,
    creatures: Query<&CreaturePhenotype>,
    mut selected: Option<ResMut<crate::creature_inspect::SelectedCreature>>,
    mut food: Option<ResMut<crate::creature_inspect::SelectedFood>>,
    mut follow: Option<ResMut<crate::creature_inspect::FollowSelected>>,
    metrics: Res<PerformanceMetrics>,
    spectral_config: Res<crate::world::SpectralConfig>,
    mut timings: ResMut<crate::state::SystemTimings>,
) {
    let _start = std::time::Instant::now();
    let panel_open = p.open.0 || p.layout.right_panel_open;
    if !panel_open {
        timings.record("ui_charts", _start.elapsed());
        return;
    }

    let Ok(ctx) = contexts.ctx_mut() else {
        timings.record("ui_charts", _start.elapsed());
        return;
    };

    egui::SidePanel::right("analytics_panel")
        .resizable(true)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                use crate::ui::{icons, layout::RightTab};
                for (tab, icon, label) in RightTab::ALL {
                    let on = p.layout.right_tab == tab;
                    if icons::button(ui, icon, label, label, on).clicked() {
                        p.layout.right_tab = tab;
                    }
                }
                if ui.small_button("×").on_hover_text("Close panel").clicked() {
                    p.open.0 = false;
                    p.layout.right_panel_open = false;
                }
            });
            ui.separator();

            use crate::ui::layout::RightTab;
            match p.layout.right_tab {
                RightTab::Journal => draw_journal(
                    ui,
                    &mut analytics,
                    p.walls.as_deref_mut(),
                    p.falls.as_deref_mut(),
                ),
                RightTab::Families => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        draw_families(
                            ui,
                            &mut analytics,
                            &individuals,
                            &mut selected,
                            &mut food,
                            &mut follow,
                        );
                    });
                }
                RightTab::Analytics => {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut *p.tab, ChartTab::Population, "Population");
                        ui.selectable_value(&mut *p.tab, ChartTab::BirthsDeaths, "Births & Deaths");
                        ui.selectable_value(&mut *p.tab, ChartTab::DeathCauses, "Death Causes");
                        ui.selectable_value(
                            &mut *p.tab,
                            ChartTab::BrainComplexity,
                            "Brain Complexity",
                        );
                        ui.selectable_value(&mut *p.tab, ChartTab::Performance, "Performance");
                        ui.selectable_value(&mut *p.tab, ChartTab::Genealogy, "Genealogy");
                        ui.selectable_value(&mut *p.tab, ChartTab::Traits, "Traits");
                    });
                    ui.separator();

                    match *p.tab {
                        ChartTab::Population => render_population_tab(
                            ui,
                            &analytics,
                            &mut p.time_range,
                            &mut p.pop_lines,
                        ),
                        ChartTab::BirthsDeaths => render_births_deaths_tab(
                            ui,
                            &analytics,
                            &mut p.time_range,
                            &mut p.bd_lines,
                        ),
                        ChartTab::DeathCauses => render_death_causes_tab(
                            ui,
                            &analytics,
                            &mut p.time_range,
                            &mut p.dc_lines,
                        ),
                        ChartTab::BrainComplexity => render_brain_complexity_tab(
                            ui,
                            &analytics,
                            &metrics,
                            &mut p.time_range,
                            &mut p.bc_lines,
                        ),
                        ChartTab::Performance => render_performance_tab(
                            ui,
                            &metrics,
                            &mut p.time_range,
                            &mut p.perf_lines,
                        ),
                        ChartTab::Genealogy => render_genealogy_tab(
                            ui,
                            &analytics,
                            &mut p.selected,
                            &mut p.show_extinct,
                            &mut p.tree_zoom,
                            &spectral_config,
                        ),
                        ChartTab::Traits => render_traits_tab(ui, &creatures),
                    }
                }
                RightTab::Layers => {
                    render_layers_tab(
                        ui,
                        &mut p.debug_zones,
                        &mut p.light_band,
                        &mut p.tile_creator,
                        &spectral_config,
                        p.walls.as_deref_mut(),
                    );
                }
                RightTab::Tools => {
                    render_tools_tab(ui, &timings, &p.sim_log);
                }
            }
        });
    timings.record("ui_charts", _start.elapsed());
}

/// Layers tab — overlay toggles, spectral band selector, and tile painter (P4-8).
fn render_layers_tab(
    ui: &mut egui::Ui,
    debug_zones: &mut crate::state::DebugZones,
    light_band: &mut crate::world::SelectedLightBand,
    tile_creator: &mut crate::ui::legacy::DebugTileCreator,
    spectral_config: &crate::world::SpectralConfig,
    walls: Option<&mut crate::ui::walls::WallTool>,
) {
    use crate::world::{N_SPECTRAL_BANDS, TileKind};

    crate::ui::theme::section_header(ui, "Overlays");
    ui.checkbox(&mut debug_zones.show_plant_zones, "Show Plant Zones");
    ui.checkbox(&mut debug_zones.show_nutrients, "Show Nutrients");
    ui.checkbox(&mut debug_zones.show_plankton, "Show Plankton")
        .on_hover_text(
            "Life too small to draw. Green lives on light, pink on vent gas. Empty unless this ocean has plankton. Shows the moment you switched it on.",
        );
    ui.checkbox(&mut debug_zones.show_temperature, "Show Temperature");
    ui.checkbox(&mut debug_zones.show_currents, "Show Currents")
        .on_hover_text(
            "Paths of moving water. Empty unless this ocean was created with heat-driven currents.",
        );
    ui.checkbox(&mut debug_zones.show_light, "Show Light");
    if let Some(walls) = walls {
        ui.checkbox(&mut walls.reveal, "Show Shut Waters")
            .on_hover_text("Look into waters that no wall has opened yet.");
    }
    ui.add_space(8.0);

    crate::ui::theme::section_header(ui, "Spectral Band");
    let band = light_band.band.min(N_SPECTRAL_BANDS - 1);
    egui::ComboBox::from_id_salt("light_band_combo")
        .selected_text(format!(
            "Band {} ({:.0}-{:.0} nm)",
            band,
            crate::world::LightSpectrum::band_start_nm(band),
            crate::world::LightSpectrum::band_start_nm(band + 1),
        ))
        .show_ui(ui, |ui| {
            for b in 0..N_SPECTRAL_BANDS {
                let lo = crate::world::LightSpectrum::band_start_nm(b);
                let hi = crate::world::LightSpectrum::band_start_nm(b + 1);
                let label = if b < spectral_config.uv_end {
                    format!("Band {} ({:.0}-{:.0} nm, UV)", b, lo, hi)
                } else if b < spectral_config.visible_end {
                    format!("Band {} ({:.0}-{:.0} nm)", b, lo, hi)
                } else {
                    format!("Band {} ({:.0}-{:.0} nm, IR)", b, lo, hi)
                };
                ui.selectable_value(&mut light_band.band, b, label);
            }
        });
    ui.add_space(8.0);

    if !crate::ui::legacy::developer_terrain_enabled() {
        return;
    }
    crate::ui::theme::section_header(ui, "Developer tile painter");
    ui.checkbox(
        &mut tile_creator.active,
        "Enable tile painter (drag to paint)",
    );
    if tile_creator.active {
        ui.label(
            egui::RichText::new("Tile:")
                .color(crate::ui::theme::ThemeColors::load().text)
                .size(11.0),
        );
        egui::ComboBox::from_id_salt("tile_kind_combo")
            .selected_text(crate::ui::legacy::tile_kind_name(
                tile_creator.selected_tile,
            ))
            .show_ui(ui, |ui| {
                for kind in [
                    TileKind::Water,
                    TileKind::Stone,
                    TileKind::Dirt,
                    TileKind::Sand,
                    TileKind::Coral,
                    TileKind::Ice,
                    TileKind::Basalt,
                    TileKind::Slime,
                    TileKind::Salt,
                    TileKind::Glowstone,
                    TileKind::Magma,
                    TileKind::PollutedWater,
                    TileKind::BrineWater,
                    TileKind::Insulation,
                    TileKind::HeatSource,
                    TileKind::HeatSink,
                    TileKind::Air,
                ] {
                    ui.selectable_value(
                        &mut tile_creator.selected_tile,
                        kind,
                        crate::ui::legacy::tile_kind_name(kind),
                    );
                }
            });
        ui.label(
            egui::RichText::new("Brush:")
                .color(crate::ui::theme::ThemeColors::load().text)
                .size(11.0),
        );
        ui.horizontal(|ui| {
            for brush in [
                crate::ui::legacy::TileBrush::Single,
                crate::ui::legacy::TileBrush::Small,
                crate::ui::legacy::TileBrush::Medium,
                crate::ui::legacy::TileBrush::Large,
            ] {
                ui.selectable_value(&mut tile_creator.selected_brush, brush, brush.label());
            }
        });
    }
}

/// Tools tab — per-system profiler table and event log viewer (P4-8).
fn render_tools_tab(
    ui: &mut egui::Ui,
    timings: &crate::state::SystemTimings,
    sim_log: &crate::state::SimLog,
) {
    crate::ui::theme::section_header(ui, "System Timings");
    let mut rows: Vec<(&String, &std::time::Duration)> = timings.current.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1));
    egui::Grid::new("profiler_grid")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            ui.label(egui::RichText::new("system").strong().size(11.0));
            ui.label(egui::RichText::new("ms").strong().size(11.0));
            ui.end_row();
            for (name, dur) in rows.iter().take(24) {
                ui.label(egui::RichText::new(name.as_str()).size(11.0));
                ui.label(
                    egui::RichText::new(format!("{:.3}", dur.as_secs_f64() * 1000.0))
                        .family(egui::FontFamily::Monospace)
                        .size(11.0),
                );
                ui.end_row();
            }
        });
    ui.add_space(8.0);

    crate::ui::theme::section_header(ui, "Event Log");
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let start = sim_log.entries.len().saturating_sub(300);
            for entry in sim_log.entries.iter().skip(start) {
                ui.label(
                    egui::RichText::new(entry)
                        .family(egui::FontFamily::Monospace)
                        .size(10.0),
                );
            }
        });
}

fn render_population_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    time_range: &mut TimeRange,
    lines: &mut PopulationLines,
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

    Plot::new("population_plot")
        .height(300.0)
        .include_x(start_time)
        .include_x(end_time)
        .x_axis_formatter(time_range.x_axis_formatter())
        .show(ui, |plot_ui| {
            if lines.total {
                let points = build_line_points(&analytics.population, start_time, end_time);
                plot_ui.line(Line::new("Total", PlotPoints::new(points)).color(POP_COLOR_TOTAL));
            }
            if lines.herbivores {
                let herb = build_line_points(&analytics.herbivore_pop, start_time, end_time);
                plot_ui.line(
                    Line::new("Herbivores", PlotPoints::new(herb)).color(POP_COLOR_HERBIVORE),
                );
            }
            if lines.omnivores {
                let omni = build_line_points(&analytics.omnivore_pop, start_time, end_time);
                plot_ui
                    .line(Line::new("Omnivores", PlotPoints::new(omni)).color(POP_COLOR_OMNIVORE));
            }
            if lines.carnivores {
                let carn = build_line_points(&analytics.carnivore_pop, start_time, end_time);
                plot_ui.line(
                    Line::new("Carnivores", PlotPoints::new(carn)).color(POP_COLOR_CARNIVORE),
                );
            }
            if lines.microbes {
                let microbe = build_line_points(&analytics.microbe_pop, start_time, end_time);
                plot_ui
                    .line(Line::new("Microbes", PlotPoints::new(microbe)).color(POP_COLOR_MICROBE));
            }
            if lines.plant_species {
                let plant_sp = build_line_points(&analytics.plant_species, start_time, end_time);
                plot_ui.line(
                    Line::new("Plant Species", PlotPoints::new(plant_sp))
                        .color(POP_COLOR_PLANT_SPECIES),
                );
            }
            if lines.plant_population {
                let plant_pop =
                    build_line_points(&analytics.plant_population, start_time, end_time);
                plot_ui.line(
                    Line::new("Plant Population", PlotPoints::new(plant_pop))
                        .color(POP_COLOR_PLANT_POP),
                );
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Reset").clicked() {
            lines.set_all(true);
        }
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .show(ui, |ui| {
            handle_legend_click!(
                lines,
                "Total",
                lines.total,
                legend_item(
                    ui,
                    "Total",
                    POP_COLOR_TOTAL,
                    &analytics.population,
                    lines.total
                )
            );
            handle_legend_click!(
                lines,
                "Herbivores",
                lines.herbivores,
                legend_item(
                    ui,
                    "Herbivores",
                    POP_COLOR_HERBIVORE,
                    &analytics.herbivore_pop,
                    lines.herbivores
                )
            );
            handle_legend_click!(
                lines,
                "Omnivores",
                lines.omnivores,
                legend_item(
                    ui,
                    "Omnivores",
                    POP_COLOR_OMNIVORE,
                    &analytics.omnivore_pop,
                    lines.omnivores
                )
            );
            handle_legend_click!(
                lines,
                "Carnivores",
                lines.carnivores,
                legend_item(
                    ui,
                    "Carnivores",
                    POP_COLOR_CARNIVORE,
                    &analytics.carnivore_pop,
                    lines.carnivores
                )
            );
            handle_legend_click!(
                lines,
                "Microbes",
                lines.microbes,
                legend_item(
                    ui,
                    "Microbes",
                    POP_COLOR_MICROBE,
                    &analytics.microbe_pop,
                    lines.microbes
                )
            );
            handle_legend_click!(
                lines,
                "Plant Species",
                lines.plant_species,
                legend_item(
                    ui,
                    "Plant Species",
                    POP_COLOR_PLANT_SPECIES,
                    &analytics.plant_species,
                    lines.plant_species
                )
            );
            handle_legend_click!(
                lines,
                "Plant Population",
                lines.plant_population,
                legend_item(
                    ui,
                    "Plant Population",
                    POP_COLOR_PLANT_POP,
                    &analytics.plant_population,
                    lines.plant_population
                )
            );
        });
}

fn render_births_deaths_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    time_range: &mut TimeRange,
    lines: &mut BirthsDeathsLines,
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

    Plot::new("births_deaths_plot")
        .height(300.0)
        .include_x(start_time)
        .include_x(end_time)
        .x_axis_formatter(time_range.x_axis_formatter())
        .show(ui, |plot_ui| {
            if lines.births {
                let birth_points = build_line_points(&analytics.births, start_time, end_time);
                plot_ui.line(
                    Line::new("Births", PlotPoints::new(birth_points)).color(BD_COLOR_BIRTHS),
                );
            }
            if lines.deaths {
                let death_points = build_line_points(&analytics.deaths, start_time, end_time);
                plot_ui.line(
                    Line::new("Deaths", PlotPoints::new(death_points)).color(BD_COLOR_DEATHS),
                );
            }
            if lines.biogenesis {
                let bio_points = build_line_points(&analytics.biogenesis, start_time, end_time);
                plot_ui.line(
                    Line::new("Biogenesis", PlotPoints::new(bio_points)).color(BD_COLOR_BIOGENESIS),
                );
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Reset").clicked() {
            lines.set_all(true);
        }
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .show(ui, |ui| {
            handle_legend_click!(
                lines,
                "Births",
                lines.births,
                legend_item(
                    ui,
                    "Births",
                    BD_COLOR_BIRTHS,
                    &analytics.births,
                    lines.births
                )
            );
            handle_legend_click!(
                lines,
                "Deaths",
                lines.deaths,
                legend_item(
                    ui,
                    "Deaths",
                    BD_COLOR_DEATHS,
                    &analytics.deaths,
                    lines.deaths
                )
            );
            handle_legend_click!(
                lines,
                "Biogenesis",
                lines.biogenesis,
                legend_item(
                    ui,
                    "Biogenesis",
                    BD_COLOR_BIOGENESIS,
                    &analytics.biogenesis,
                    lines.biogenesis
                )
            );
        });
}

/// Color used for the trait histogram bars.
const TRAIT_COLOR: egui::Color32 = egui::Color32::from_rgb(23, 190, 207);

/// Number of histogram bins per trait.
const TRAIT_BINS: usize = 12;

/// Sample one trait value per living creature.
fn trait_samples(phenotypes: &[&Phenotype], trait_name: &str) -> Vec<f32> {
    phenotypes
        .iter()
        .filter_map(|p| match trait_name {
            "Speed" => Some(p.speed),
            "Size" => Some(p.size),
            "Metabolism" => Some(p.metabolism),
            "Vision Range" => Some(p.vision_range),
            "Dietary Flexibility" => Some(p.dietary_flexibility),
            "Attack Power" => Some(p.attack_power),
            "Maternal Investment" => Some(p.maternal_investment),
            "Maturation Period" => Some(p.maturation_period),
            _ => None,
        })
        .collect()
}

/// Build histogram bars over data-driven [min, max] with 12 bins.
fn histogram_bars(samples: &[f32]) -> Vec<Bar> {
    if samples.is_empty() {
        return Vec::new();
    }
    let min = samples.iter().copied().fold(f32::MAX, f32::min);
    let max = samples.iter().copied().fold(f32::MIN, f32::max);
    if max - min <= f32::EPSILON {
        return vec![
            Bar::new(0.5, samples.len() as f64)
                .name(format!("{min:.3}: {} creatures", samples.len())),
        ];
    }
    let width = (max - min) / TRAIT_BINS as f32;
    let mut counts = [0usize; TRAIT_BINS];
    for &value in samples {
        let index = (((value - min) / width) as usize).min(TRAIT_BINS - 1);
        counts[index] += 1;
    }
    counts
        .iter()
        .enumerate()
        .map(|(index, &count)| {
            let lo = min + index as f32 * width;
            let hi = lo + width;
            Bar::new(index as f64 + 0.5, count as f64).name(format!("{lo:.2}-{hi:.2}: {count}"))
        })
        .collect()
}

/// Trait distribution histograms over all living creatures, sampled live from
/// the ECS (observation only — no simulation state is touched).
fn render_traits_tab(ui: &mut egui::Ui, creatures: &Query<&CreaturePhenotype>) {
    let phenotypes: Vec<&Phenotype> = creatures.iter().map(|c| &c.0).collect();
    if phenotypes.is_empty() {
        ui.label("No living creatures.");
        return;
    }
    ui.label(format!("{} living creatures", phenotypes.len()));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for trait_name in [
            "Speed",
            "Size",
            "Metabolism",
            "Vision Range",
            "Dietary Flexibility",
            "Attack Power",
            "Maternal Investment",
            "Maturation Period",
        ] {
            let samples = trait_samples(&phenotypes, trait_name);
            if samples.is_empty() {
                continue;
            }
            ui.label(trait_name);
            let bars = histogram_bars(&samples);
            Plot::new(format!("trait_{trait_name}"))
                .height(90.0)
                .allow_drag(false)
                .allow_scroll(false)
                .allow_zoom(false)
                .show_x(false)
                .show(ui, |plot_ui| {
                    plot_ui.bar_chart(BarChart::new(trait_name, bars).color(TRAIT_COLOR));
                });
            ui.add_space(6.0);
        }
    });
}

fn render_death_causes_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    time_range: &mut TimeRange,
    lines: &mut DeathCausesLines,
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

    Plot::new("death_causes_plot")
        .height(300.0)
        .include_x(start_time)
        .include_x(end_time)
        .x_axis_formatter(time_range.x_axis_formatter())
        .show(ui, |plot_ui| {
            if lines.starvation {
                let starve = build_line_points(&analytics.starvation_deaths, start_time, end_time);
                plot_ui.line(
                    Line::new("Starvation", PlotPoints::new(starve)).color(DC_COLOR_STARVATION),
                );
            }
            if lines.age {
                let age = build_line_points(&analytics.age_deaths, start_time, end_time);
                plot_ui.line(Line::new("Age", PlotPoints::new(age)).color(DC_COLOR_AGE));
            }
            if lines.combat {
                let combat = build_line_points(&analytics.combat_deaths, start_time, end_time);
                plot_ui.line(Line::new("Combat", PlotPoints::new(combat)).color(DC_COLOR_COMBAT));
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Reset").clicked() {
            lines.set_all(true);
        }
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .show(ui, |ui| {
            handle_legend_click!(
                lines,
                "Starvation",
                lines.starvation,
                legend_item(
                    ui,
                    "Starvation",
                    DC_COLOR_STARVATION,
                    &analytics.starvation_deaths,
                    lines.starvation
                )
            );
            handle_legend_click!(
                lines,
                "Age",
                lines.age,
                legend_item(ui, "Age", DC_COLOR_AGE, &analytics.age_deaths, lines.age)
            );
            handle_legend_click!(
                lines,
                "Combat",
                lines.combat,
                legend_item(
                    ui,
                    "Combat",
                    DC_COLOR_COMBAT,
                    &analytics.combat_deaths,
                    lines.combat
                )
            );
        });
}

fn render_brain_complexity_tab(
    ui: &mut egui::Ui,
    analytics: &AnalyticsData,
    metrics: &PerformanceMetrics,
    time_range: &mut TimeRange,
    lines: &mut BrainComplexityLines,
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

    Plot::new("brain_complexity_plot")
        .height(300.0)
        .include_x(start_time)
        .include_x(end_time)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .x_axis_formatter(time_range.x_axis_formatter())
        .show(ui, |plot_ui| {
            if lines.fixed && series_has_data(&analytics.fixed_brain_count) {
                let fixed = build_line_points(&analytics.fixed_brain_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Fixed brains", PlotPoints::new(fixed)).color(BRAIN_COLOR_FIXED),
                );
            }
            if lines.level_0 && series_has_data(&analytics.level_0_count) {
                let v = build_line_points(&analytics.level_0_count, start_time, end_time);
                plot_ui
                    .line(Line::new("Level 0 (Microbe)", PlotPoints::new(v)).color(BRAIN_COLOR_L0));
            }
            if lines.level_1 && series_has_data(&analytics.level_1_count) {
                let v = build_line_points(&analytics.level_1_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Level 1 (Simple Fixed)", PlotPoints::new(v)).color(BRAIN_COLOR_L1),
                );
            }
            if lines.level_2 && series_has_data(&analytics.level_2_count) {
                let v = build_line_points(&analytics.level_2_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Level 2 (Variable Fixed)", PlotPoints::new(v)).color(BRAIN_COLOR_L2),
                );
            }
            if lines.level_3 && series_has_data(&analytics.level_3_count) {
                let v = build_line_points(&analytics.level_3_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Level 3 (Simple NEAT)", PlotPoints::new(v)).color(BRAIN_COLOR_L3),
                );
            }
            if lines.level_4 && series_has_data(&analytics.level_4_count) {
                let v = build_line_points(&analytics.level_4_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Level 4 (Topology NEAT)", PlotPoints::new(v)).color(BRAIN_COLOR_L4),
                );
            }
            if lines.level_5 && series_has_data(&analytics.level_5_count) {
                let v = build_line_points(&analytics.level_5_count, start_time, end_time);
                plot_ui.line(
                    Line::new("Level 5 (Recurrent NEAT)", PlotPoints::new(v)).color(BRAIN_COLOR_L5),
                );
            }
            if lines.avg_latch && series_has_data(&analytics.avg_latch_nodes) {
                let latch = build_line_points(&analytics.avg_latch_nodes, start_time, end_time);
                plot_ui.line(
                    Line::new("Avg latch nodes", PlotPoints::new(latch)).color(BRAIN_COLOR_LATCH),
                );
            }
            if lines.avg_neat_connections && series_has_data(&metrics.avg_neat_connections) {
                let conns = build_line_points(&metrics.avg_neat_connections, start_time, end_time);
                plot_ui.line(
                    Line::new("Avg NEAT connections", PlotPoints::new(conns))
                        .color(BRAIN_COLOR_NEAT_CONNECTIONS),
                );
            }
            if lines.neat_species_count && series_has_data(&metrics.neat_species_count) {
                let species = build_line_points(&metrics.neat_species_count, start_time, end_time);
                plot_ui.line(
                    Line::new("NEAT species", PlotPoints::new(species))
                        .color(BRAIN_COLOR_SPECIES_COUNT),
                );
            }
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Reset").clicked() {
            lines.set_all(true);
        }
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .show(ui, |ui| {
            handle_legend_click!(
                lines,
                "Fixed",
                lines.fixed,
                legend_item(
                    ui,
                    "Fixed",
                    BRAIN_COLOR_FIXED,
                    &analytics.fixed_brain_count,
                    lines.fixed
                )
            );
            handle_legend_click!(
                lines,
                "Level 0",
                lines.level_0,
                legend_item(
                    ui,
                    "Level 0",
                    BRAIN_COLOR_L0,
                    &analytics.level_0_count,
                    lines.level_0
                )
            );
            handle_legend_click!(
                lines,
                "Level 1",
                lines.level_1,
                legend_item(
                    ui,
                    "Level 1",
                    BRAIN_COLOR_L1,
                    &analytics.level_1_count,
                    lines.level_1
                )
            );
            handle_legend_click!(
                lines,
                "Level 2",
                lines.level_2,
                legend_item(
                    ui,
                    "Level 2",
                    BRAIN_COLOR_L2,
                    &analytics.level_2_count,
                    lines.level_2
                )
            );
            handle_legend_click!(
                lines,
                "Level 3",
                lines.level_3,
                legend_item(
                    ui,
                    "Level 3",
                    BRAIN_COLOR_L3,
                    &analytics.level_3_count,
                    lines.level_3
                )
            );
            handle_legend_click!(
                lines,
                "Level 4",
                lines.level_4,
                legend_item(
                    ui,
                    "Level 4",
                    BRAIN_COLOR_L4,
                    &analytics.level_4_count,
                    lines.level_4
                )
            );
            handle_legend_click!(
                lines,
                "Level 5",
                lines.level_5,
                legend_item(
                    ui,
                    "Level 5",
                    BRAIN_COLOR_L5,
                    &analytics.level_5_count,
                    lines.level_5
                )
            );
            handle_legend_click!(
                lines,
                "Avg latch",
                lines.avg_latch,
                legend_item(
                    ui,
                    "Avg latch",
                    BRAIN_COLOR_LATCH,
                    &analytics.avg_latch_nodes,
                    lines.avg_latch
                )
            );
            handle_legend_click!(
                lines,
                "Avg NEAT connections",
                lines.avg_neat_connections,
                legend_item(
                    ui,
                    "Avg NEAT connections",
                    BRAIN_COLOR_NEAT_CONNECTIONS,
                    &metrics.avg_neat_connections,
                    lines.avg_neat_connections
                )
            );
            handle_legend_click!(
                lines,
                "NEAT species",
                lines.neat_species_count,
                legend_item(
                    ui,
                    "NEAT species",
                    BRAIN_COLOR_SPECIES_COUNT,
                    &metrics.neat_species_count,
                    lines.neat_species_count
                )
            );
        });
}

/// Returns true if the time series has at least one point with a non-zero value.
fn series_has_data(series: &TimeSeries) -> bool {
    series.points.iter().any(|p| p.value != 0.0)
}

/// Colors used for the Population chart lines and their matching legend.
const POP_COLOR_TOTAL: egui::Color32 = egui::Color32::from_rgb(55, 126, 184);
const POP_COLOR_HERBIVORE: egui::Color32 = egui::Color32::from_rgb(77, 175, 74);
const POP_COLOR_OMNIVORE: egui::Color32 = egui::Color32::from_rgb(255, 193, 7);
const POP_COLOR_CARNIVORE: egui::Color32 = egui::Color32::from_rgb(222, 45, 38);
const POP_COLOR_MICROBE: egui::Color32 = egui::Color32::from_rgb(152, 78, 163);
const POP_COLOR_PLANT_SPECIES: egui::Color32 = egui::Color32::from_rgb(34, 139, 34);
const POP_COLOR_PLANT_POP: egui::Color32 = egui::Color32::from_rgb(107, 142, 35);

/// Colors used for the Births/Deaths chart lines and their matching legend.
const BD_COLOR_BIRTHS: egui::Color32 = egui::Color32::from_rgb(77, 175, 74);
const BD_COLOR_DEATHS: egui::Color32 = egui::Color32::from_rgb(222, 45, 38);
const BD_COLOR_BIOGENESIS: egui::Color32 = egui::Color32::from_rgb(55, 126, 184);

/// Colors used for the Death Causes chart lines and their matching legend.
const DC_COLOR_STARVATION: egui::Color32 = egui::Color32::from_rgb(222, 45, 38);
const DC_COLOR_AGE: egui::Color32 = egui::Color32::from_rgb(150, 150, 150);
const DC_COLOR_COMBAT: egui::Color32 = egui::Color32::from_rgb(228, 87, 46);

/// Colors used for the Brain Complexity chart lines and their matching legend.
const BRAIN_COLOR_FIXED: egui::Color32 = egui::Color32::from_rgb(55, 126, 184);
const BRAIN_COLOR_L0: egui::Color32 = egui::Color32::from_rgb(150, 150, 150);
const BRAIN_COLOR_L1: egui::Color32 = egui::Color32::from_rgb(77, 175, 74);
const BRAIN_COLOR_L2: egui::Color32 = egui::Color32::from_rgb(255, 193, 7);
const BRAIN_COLOR_L3: egui::Color32 = egui::Color32::from_rgb(228, 87, 46);
const BRAIN_COLOR_L4: egui::Color32 = egui::Color32::from_rgb(152, 78, 163);
const BRAIN_COLOR_L5: egui::Color32 = egui::Color32::from_rgb(222, 45, 38);
const BRAIN_COLOR_LATCH: egui::Color32 = egui::Color32::from_rgb(23, 190, 207);
const BRAIN_COLOR_NEAT_CONNECTIONS: egui::Color32 = egui::Color32::from_rgb(255, 127, 0);
const BRAIN_COLOR_SPECIES_COUNT: egui::Color32 = egui::Color32::from_rgb(128, 177, 211);

/// Draw a full-width clickable row with a colored square and the series name/value.
/// Returns the pointer button that clicked the row, if any.
fn legend_item(
    ui: &mut egui::Ui,
    label: &str,
    color: egui::Color32,
    series: &TimeSeries,
    enabled: bool,
) -> Option<egui::PointerButton> {
    if !series_has_data(series) {
        return None;
    }
    let value = series.points.last().map(|p| p.value).unwrap_or(0.0);
    let display_color = if enabled { color } else { egui::Color32::GRAY };

    let row_height = ui.text_style_height(&egui::TextStyle::Body).max(16.0);
    let (rect, response) = ui.allocate_at_least(
        egui::vec2(ui.available_width(), row_height),
        egui::Sense::click(),
    );

    let clicked = if response.clicked_by(egui::PointerButton::Primary) {
        Some(egui::PointerButton::Primary)
    } else if response.clicked_by(egui::PointerButton::Secondary) {
        Some(egui::PointerButton::Secondary)
    } else {
        None
    };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 0.0, ui.visuals().widgets.hovered.bg_fill);
    }
    if ui.is_rect_visible(rect) {
        let color_rect = egui::Rect::from_min_size(
            rect.min + egui::vec2(2.0, (row_height - 10.0) * 0.5),
            egui::vec2(10.0, 10.0),
        );
        ui.painter().rect_filled(color_rect, 0.0, display_color);
        let value_text = if value.fract().abs() < 0.05 {
            format!("{:.0}", value)
        } else {
            format!("{:.1}", value)
        };
        ui.painter().text(
            rect.min + egui::vec2(16.0, 0.0),
            egui::Align2::LEFT_TOP,
            format!("{}: {}", label, value_text),
            egui::FontId::default(),
            ui.visuals().text_color(),
        );
    }
    clicked
}

/// Colors for the performance chart lines.
const PERF_COLOR_UPS: egui::Color32 = egui::Color32::from_rgb(55, 126, 184);
const PERF_COLOR_FRAME_TIME: egui::Color32 = egui::Color32::from_rgb(222, 45, 38);
const PERF_COLOR_CREATURES: egui::Color32 = egui::Color32::from_rgb(152, 78, 163);
const PERF_COLOR_SENSOR: egui::Color32 = egui::Color32::from_rgb(228, 87, 46);
const PERF_COLOR_MOTOR: egui::Color32 = egui::Color32::from_rgb(255, 193, 7);
const PERF_COLOR_NEURAL_AI: egui::Color32 = egui::Color32::from_rgb(23, 190, 207);
const PERF_COLOR_NEURAL_AI_NEAT: egui::Color32 = egui::Color32::from_rgb(166, 86, 40);
const PERF_COLOR_MOVEMENT: egui::Color32 = egui::Color32::from_rgb(102, 102, 102);
const PERF_COLOR_FORAGE: egui::Color32 = egui::Color32::from_rgb(175, 100, 200);
const PERF_COLOR_METABOLISM: egui::Color32 = egui::Color32::from_rgb(100, 150, 50);
const PERF_COLOR_REPRODUCTION: egui::Color32 = egui::Color32::from_rgb(200, 100, 100);
const PERF_COLOR_SPATIAL_HASH: egui::Color32 = egui::Color32::from_rgb(50, 100, 150);
const PERF_COLOR_LIGHT_GRID: egui::Color32 = egui::Color32::from_rgb(150, 150, 50);
const PERF_COLOR_SYNC_TRANSFORMS: egui::Color32 = egui::Color32::from_rgb(100, 100, 100);
const PERF_COLOR_SAVE: egui::Color32 = egui::Color32::from_rgb(200, 50, 50);
const PERF_COLOR_PLANT: egui::Color32 = egui::Color32::from_rgb(34, 139, 34);
const PERF_COLOR_UI: egui::Color32 = egui::Color32::from_rgb(138, 43, 226);

fn render_performance_tab(
    ui: &mut egui::Ui,
    metrics: &PerformanceMetrics,
    time_range: &mut TimeRange,
    lines: &mut PerformanceLines,
) {
    ui.horizontal(|ui| {
        for range in [
            TimeRange::All,
            TimeRange::OneMinute,
            TimeRange::FiveMinutes,
            TimeRange::TenMinutes,
            TimeRange::OneHour,
        ] {
            ui.selectable_value(time_range, range, range.label());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Export CSV").clicked() {
                lines.export_requested = true;
            }
        });
    });
    ui.add_space(8.0);

    let end_time = metrics.ups.points.last().map(|p| p.time).unwrap_or(0.0);
    let start_time = time_range
        .duration_secs()
        .map(|d| end_time - d)
        .unwrap_or(0.0);

    Plot::new("performance_plot")
        .height(300.0)
        .include_x(start_time)
        .include_x(end_time)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .x_axis_formatter(time_range.x_axis_formatter())
        .show(ui, |plot_ui| {
            let mut draw =
                |enabled: bool, series: &TimeSeries, label: &str, color: egui::Color32| {
                    if enabled && series_has_data(series) {
                        let pts = build_line_points(series, start_time, end_time);
                        plot_ui.line(Line::new(label, PlotPoints::new(pts)).color(color));
                    }
                };
            draw(lines.ups, &metrics.ups, "UPS", PERF_COLOR_UPS);
            draw(
                lines.frame_time_ms,
                &metrics.frame_time_ms,
                "Frame time (ms)",
                PERF_COLOR_FRAME_TIME,
            );
            draw(
                lines.creatures,
                &metrics.creatures,
                "Creatures",
                PERF_COLOR_CREATURES,
            );
            draw(
                lines.sensor_ms,
                &metrics.sensor_ms,
                "Sensor (ms)",
                PERF_COLOR_SENSOR,
            );
            draw(
                lines.motor_ms,
                &metrics.motor_ms,
                "Motor (ms)",
                PERF_COLOR_MOTOR,
            );
            draw(
                lines.neural_ai_ms,
                &metrics.neural_ai_ms,
                "Neural AI (ms)",
                PERF_COLOR_NEURAL_AI,
            );
            draw(
                lines.neural_ai_neat_ms,
                &metrics.neural_ai_neat_ms,
                "Neural AI NEAT (ms)",
                PERF_COLOR_NEURAL_AI_NEAT,
            );
            draw(
                lines.movement_ms,
                &metrics.movement_ms,
                "Movement (ms)",
                PERF_COLOR_MOVEMENT,
            );
            draw(
                lines.forage_ms,
                &metrics.forage_ms,
                "Forage (ms)",
                PERF_COLOR_FORAGE,
            );
            draw(
                lines.metabolism_ms,
                &metrics.metabolism_ms,
                "Metabolism (ms)",
                PERF_COLOR_METABOLISM,
            );
            draw(
                lines.reproduction_ms,
                &metrics.reproduction_ms,
                "Reproduction (ms)",
                PERF_COLOR_REPRODUCTION,
            );
            draw(
                lines.spatial_hash_ms,
                &metrics.spatial_hash_ms,
                "Spatial hash (ms)",
                PERF_COLOR_SPATIAL_HASH,
            );
            draw(
                lines.light_grid_ms,
                &metrics.light_grid_ms,
                "Light grid (ms)",
                PERF_COLOR_LIGHT_GRID,
            );
            draw(
                lines.sync_transforms_ms,
                &metrics.sync_transforms_ms,
                "Sync transforms (ms)",
                PERF_COLOR_SYNC_TRANSFORMS,
            );
            draw(
                lines.save_ms,
                &metrics.save_ms,
                "Save (ms)",
                PERF_COLOR_SAVE,
            );
            draw(
                lines.plant_ms,
                &metrics.plant_ms,
                "Plants (ms)",
                PERF_COLOR_PLANT,
            );
            draw(lines.ui_ms, &metrics.ui_ms, "UI (ms)", PERF_COLOR_UI);
        });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Reset").clicked() {
            lines.set_all(true);
        }
    });
    ui.add_space(2.0);
    egui::ScrollArea::vertical()
        .max_height(120.0)
        .show(ui, |ui| {
            handle_legend_click!(
                lines,
                "UPS",
                lines.ups,
                legend_item(ui, "UPS", PERF_COLOR_UPS, &metrics.ups, lines.ups)
            );
            handle_legend_click!(
                lines,
                "Frame ms",
                lines.frame_time_ms,
                legend_item(
                    ui,
                    "Frame ms",
                    PERF_COLOR_FRAME_TIME,
                    &metrics.frame_time_ms,
                    lines.frame_time_ms
                )
            );
            handle_legend_click!(
                lines,
                "Creatures",
                lines.creatures,
                legend_item(
                    ui,
                    "Creatures",
                    PERF_COLOR_CREATURES,
                    &metrics.creatures,
                    lines.creatures
                )
            );
            handle_legend_click!(
                lines,
                "Sensor",
                lines.sensor_ms,
                legend_item(
                    ui,
                    "Sensor",
                    PERF_COLOR_SENSOR,
                    &metrics.sensor_ms,
                    lines.sensor_ms
                )
            );
            handle_legend_click!(
                lines,
                "Motor",
                lines.motor_ms,
                legend_item(
                    ui,
                    "Motor",
                    PERF_COLOR_MOTOR,
                    &metrics.motor_ms,
                    lines.motor_ms
                )
            );
            handle_legend_click!(
                lines,
                "Neural AI",
                lines.neural_ai_ms,
                legend_item(
                    ui,
                    "Neural AI",
                    PERF_COLOR_NEURAL_AI,
                    &metrics.neural_ai_ms,
                    lines.neural_ai_ms
                )
            );
            handle_legend_click!(
                lines,
                "Neural NEAT",
                lines.neural_ai_neat_ms,
                legend_item(
                    ui,
                    "Neural NEAT",
                    PERF_COLOR_NEURAL_AI_NEAT,
                    &metrics.neural_ai_neat_ms,
                    lines.neural_ai_neat_ms
                )
            );
            handle_legend_click!(
                lines,
                "Movement",
                lines.movement_ms,
                legend_item(
                    ui,
                    "Movement",
                    PERF_COLOR_MOVEMENT,
                    &metrics.movement_ms,
                    lines.movement_ms
                )
            );
            handle_legend_click!(
                lines,
                "Forage",
                lines.forage_ms,
                legend_item(
                    ui,
                    "Forage",
                    PERF_COLOR_FORAGE,
                    &metrics.forage_ms,
                    lines.forage_ms
                )
            );
            handle_legend_click!(
                lines,
                "Metabolism",
                lines.metabolism_ms,
                legend_item(
                    ui,
                    "Metabolism",
                    PERF_COLOR_METABOLISM,
                    &metrics.metabolism_ms,
                    lines.metabolism_ms
                )
            );
            handle_legend_click!(
                lines,
                "Reproduction",
                lines.reproduction_ms,
                legend_item(
                    ui,
                    "Reproduction",
                    PERF_COLOR_REPRODUCTION,
                    &metrics.reproduction_ms,
                    lines.reproduction_ms
                )
            );
            handle_legend_click!(
                lines,
                "Spatial hash",
                lines.spatial_hash_ms,
                legend_item(
                    ui,
                    "Spatial hash",
                    PERF_COLOR_SPATIAL_HASH,
                    &metrics.spatial_hash_ms,
                    lines.spatial_hash_ms
                )
            );
            handle_legend_click!(
                lines,
                "Light grid",
                lines.light_grid_ms,
                legend_item(
                    ui,
                    "Light grid",
                    PERF_COLOR_LIGHT_GRID,
                    &metrics.light_grid_ms,
                    lines.light_grid_ms
                )
            );
            handle_legend_click!(
                lines,
                "Sync transforms",
                lines.sync_transforms_ms,
                legend_item(
                    ui,
                    "Sync transforms",
                    PERF_COLOR_SYNC_TRANSFORMS,
                    &metrics.sync_transforms_ms,
                    lines.sync_transforms_ms
                )
            );
            handle_legend_click!(
                lines,
                "Save",
                lines.save_ms,
                legend_item(ui, "Save", PERF_COLOR_SAVE, &metrics.save_ms, lines.save_ms)
            );
            handle_legend_click!(
                lines,
                "Plants",
                lines.plant_ms,
                legend_item(
                    ui,
                    "Plants",
                    PERF_COLOR_PLANT,
                    &metrics.plant_ms,
                    lines.plant_ms
                )
            );
            handle_legend_click!(
                lines,
                "UI",
                lines.ui_ms,
                legend_item(ui, "UI", PERF_COLOR_UI, &metrics.ui_ms, lines.ui_ms)
            );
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
                let max_x = layout
                    .iter()
                    .map(|(_, x, _)| *x)
                    .fold(0.0f32, |a, b| a.max(b));
                let canvas_w = (max_x + NODE_W + MARGIN * 2.0) * zoom;
                let canvas_h = (max_depth as f32 * V_GAP + NODE_H + MARGIN * 2.0) * zoom;

                egui::ScrollArea::both()
                    .id_salt("genealogy_tree")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (response, painter) = ui
                            .allocate_painter(egui::vec2(canvas_w, canvas_h), egui::Sense::click());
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
                        if response.clicked()
                            && let Some(p) = pointer
                        {
                            for (id, rect, _) in &node_rects {
                                if rect.contains(p) {
                                    selected.0 = Some(*id);
                                    break;
                                }
                            }
                        }

                        // Draw connections (parent -> child) only when both are visible.
                        for (id, _, _) in &layout {
                            if let Some(node) = analytics.genealogy.get(*id)
                                && let Some(parent_id) = node.parent_id
                            {
                                if !visible.contains(&parent_id) {
                                    continue;
                                }
                                if let Some((_, parent_rect, _)) =
                                    node_rects.iter().find(|(pid, _, _)| *pid == parent_id)
                                    && let Some((_, child_rect, _)) =
                                        node_rects.iter().find(|(cid, _, _)| *cid == *id)
                                {
                                    let is_extinct =
                                        analytics.species_population.get(id).copied().unwrap_or(0)
                                            == 0;
                                    let line_color = if is_extinct {
                                        egui::Color32::from_gray(50)
                                    } else {
                                        egui::Color32::from_gray(140)
                                    };
                                    let top = egui::pos2(child_rect.center().x, child_rect.min.y);
                                    let bottom =
                                        egui::pos2(parent_rect.center().x, parent_rect.max.y);
                                    let mid = (top + bottom.to_vec2()) * 0.5;
                                    painter.line_segment(
                                        [bottom, mid],
                                        egui::Stroke::new(1.5f32, line_color),
                                    );
                                    painter.line_segment(
                                        [mid, top],
                                        egui::Stroke::new(1.5f32, line_color),
                                    );
                                }
                            }
                        }

                        // Draw nodes.
                        for (id, rect, _depth) in &node_rects {
                            let Some(node) = analytics.genealogy.get(*id) else {
                                continue;
                            };
                            let is_extinct =
                                analytics.species_population.get(id).copied().unwrap_or(0) == 0;
                            let color = species_color(&node.representative_genome);
                            let base_color = if is_extinct {
                                color.linear_multiply(0.35)
                            } else {
                                color
                            };
                            let is_selected = selected.0 == Some(*id);
                            let is_hovered = pointer.is_some_and(|p| rect.contains(p));

                            let bg = if is_selected {
                                base_color.linear_multiply(1.3)
                            } else if is_hovered {
                                base_color.linear_multiply(1.15)
                            } else {
                                base_color
                            };

                            // Decode diet for border color.
                            let genome = genome_from_vec(&node.representative_genome);
                            let diet = derive_diet(genome.decode().food_mask);
                            let diet_color = match diet {
                                Diet::Herbivore => egui::Color32::from_rgb(50, 180, 80),
                                Diet::Omnivore => egui::Color32::from_rgb(255, 150, 50),
                                Diet::Carnivore => egui::Color32::from_rgb(220, 60, 60),
                            };

                            let stroke = if is_selected {
                                egui::Stroke::new(3.0f32, egui::Color32::YELLOW)
                            } else {
                                egui::Stroke::new(2.5f32, diet_color)
                            };

                            let corner_radius = 6.0 * zoom;
                            painter.rect_filled(*rect, corner_radius, bg);
                            painter.rect_stroke(
                                *rect,
                                corner_radius,
                                stroke,
                                egui::StrokeKind::Inside,
                            );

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
                            let badge_pos = rect.left_bottom()
                                + egui::vec2(4.0 * zoom, -badge_galley.size().y - 2.0 * zoom);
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
                                let pop =
                                    analytics.species_population.get(&sid).copied().unwrap_or(0);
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
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(120.0, 80.0),
                                    egui::Sense::hover(),
                                );
                                let color = species_color(&node.representative_genome);
                                let genome = genome_from_vec(&node.representative_genome);
                                let bp = genome.build_body_plan();
                                let ph = genome.decode();
                                draw_creature_preview(ui, rect, color, &bp, ph.eye_count);

                                ui.add_space(8.0);
                                // Decode representative genome to show full phenotype.
                                let genome = genome_from_vec(&node.representative_genome);
                                let ph = genome.decode();

                                ui.label("Phenotype (decoded from genome):");
                                ui.separator();

                                let green = egui::Color32::from_rgb(50, 180, 80);

                                // --- Movement ---
                                ui.label("Movement:");
                                stat_bar(ui, "Speed", ph.speed, 0.5, 2.0, green);
                                stat_bar(ui, "Size", ph.size, 0.3, 2.5, green);
                                stat_bar(ui, "Buoyancy", ph.buoyancy, -1.0, 1.0, green);
                                stat_bar(
                                    ui,
                                    "Personal space",
                                    ph.personal_space,
                                    10.0,
                                    60.0,
                                    green,
                                );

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
                                ui.label(format!(
                                    "  Diet: {:?} ({})",
                                    derive_diet(ph.food_mask),
                                    foods.join(", ")
                                ));

                                // --- Metabolism ---
                                ui.add_space(4.0);
                                ui.label("Metabolism:");
                                stat_bar(ui, "Base cost", ph.metabolism, 0.5, 5.0, green);
                                stat_bar(
                                    ui,
                                    "Gill efficiency",
                                    ph.gill_efficiency,
                                    0.3,
                                    3.0,
                                    green,
                                );
                                stat_bar(
                                    ui,
                                    "Forage threshold",
                                    ph.forage_threshold,
                                    0.1,
                                    0.9,
                                    green,
                                );

                                // --- Senses ---
                                ui.add_space(4.0);
                                ui.label("Senses:");
                                if ph.eye_count > 0 {
                                    ui.label(format!("  Eyes: {}", ph.eye_count));
                                    match ph.eye_count {
                                        1 => ui.label(format!(
                                            "  Eye angles: {:.2}",
                                            ph.eye_angles[0]
                                        )),
                                        _ => ui.label(format!(
                                            "  Eye angles: {:.2}, {:.2}",
                                            ph.eye_angles[0], ph.eye_angles[1]
                                        )),
                                    };
                                    stat_bar(ui, "Eye FOV", ph.eye_fov, 0.2, 2.0, green);
                                    stat_bar(
                                        ui,
                                        "Vision range",
                                        ph.vision_range,
                                        50.0,
                                        200.0,
                                        green,
                                    );
                                    let vision_cost = 0.10 * ph.eye_count as f32
                                        + 0.05 * ph.eye_fov * ph.eye_count as f32;
                                    ui.label(format!("  Vision cost: +{:.2}", vision_cost));
                                } else {
                                    ui.label("  Eyes: none");
                                }
                                stat_bar(
                                    ui,
                                    "Color sensitivity",
                                    ph.color_sensitivity,
                                    0.1,
                                    0.5,
                                    green,
                                );
                                stat_bar(
                                    ui,
                                    "Sens peak",
                                    ph.sens_peak,
                                    0.0,
                                    crate::world::N_SPECTRAL_BANDS as f32,
                                    green,
                                );
                                let sens_band =
                                    ph.sens_peak as usize % crate::world::N_SPECTRAL_BANDS;
                                ui.label(format!(
                                    "  Sens band: {} ({} nm)",
                                    spectral_config.label_band(sens_band),
                                    crate::world::LightSpectrum::band_center_nm(sens_band) as u32
                                ));
                                stat_bar(
                                    ui,
                                    "Sens width",
                                    ph.sens_width,
                                    0.5,
                                    crate::world::N_SPECTRAL_BANDS as f32,
                                    green,
                                );
                                stat_bar(ui, "Sens strength", ph.sens_strength, 0.0, 1.0, green);
                                stat_bar(
                                    ui,
                                    "Mark peak",
                                    ph.mark_peak,
                                    0.0,
                                    crate::world::N_SPECTRAL_BANDS as f32,
                                    green,
                                );
                                let mark_band =
                                    ph.mark_peak as usize % crate::world::N_SPECTRAL_BANDS;
                                ui.label(format!(
                                    "  Mark band: {} ({} nm)",
                                    spectral_config.label_band(mark_band),
                                    crate::world::LightSpectrum::band_center_nm(mark_band) as u32
                                ));
                                stat_bar(
                                    ui,
                                    "Mark width",
                                    ph.mark_width,
                                    0.5,
                                    crate::world::N_SPECTRAL_BANDS as f32,
                                    green,
                                );
                                stat_bar(ui, "Mark strength", ph.mark_strength, 0.0, 1.0, green);

                                // --- Environment ---
                                ui.add_space(4.0);
                                ui.label("Environment:");
                                stat_bar(
                                    ui,
                                    "Thermal preference",
                                    ph.thermal_pref,
                                    0.0,
                                    40.0,
                                    green,
                                );
                                stat_bar(
                                    ui,
                                    "Pressure tolerance",
                                    ph.pressure_tolerance,
                                    500.0,
                                    5000.0,
                                    green,
                                );

                                // --- Traits ---
                                ui.add_space(4.0);
                                ui.label("Traits:");
                                stat_bar(
                                    ui,
                                    "Dietary flexibility",
                                    ph.dietary_flexibility,
                                    0.0,
                                    1.0,
                                    green,
                                );
                                ui.label(format!("  Neural seed: {}", ph.neural_seed));

                                // --- Population averages (latest snapshot) ---
                                ui.add_space(8.0);
                                if let Some((_, stats)) = node.stats_history.last() {
                                    ui.label("Population averages (latest):");
                                    ui.separator();
                                    ui.label(format!("  Count: {}", stats.count));
                                    ui.label(format!("  Avg Speed: {:.1}", stats.avg_speed));
                                    ui.label(format!("  Avg Size: {:.1}", stats.avg_size));
                                    ui.label(format!(
                                        "  Avg Metabolism: {:.1}",
                                        stats.avg_metabolism
                                    ));
                                    ui.label(format!(
                                        "  Avg Thermal Pref: {:.0}C",
                                        stats.avg_thermal_pref
                                    ));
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
fn species_color(bytes: &[u8]) -> egui::Color32 {
    egui::Color32::from_rgb(bytes[OFF_COLOR], bytes[OFF_COLOR + 1], bytes[OFF_COLOR + 2])
}

/// Draw a stat label with a small green progress bar showing the value relative to its min/max range.
pub fn stat_bar(
    ui: &mut egui::Ui,
    label: &str,
    value: f32,
    min: f32,
    max: f32,
    color: egui::Color32,
) {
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

/// Draw a creature preview using its body plan: main body, segments, tail, and fins.
/// Autoscales to fill the preview rect. Draws an organic creature silhouette
/// (elliptical body, head bump, eye, triangular tail/fins) rather than flat rectangles.
pub fn draw_creature_preview(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    color: egui::Color32,
    bp: &BodyPlan,
    eye_count: usize,
) {
    let painter = ui.painter();

    let n_segs = bp.segments.len();

    // --- Compute total extent in body-units (bu) for autoscaling ---
    let right_extent = 0.5; // front of body
    let seg_left = if n_segs > 0 {
        bp.segments
            .iter()
            .map(|&(ox, sc)| ox - sc * 0.5)
            .fold(-0.5f32, f32::min)
    } else {
        -0.5
    };
    let tail_left = if bp.tail_len > 0.05 {
        let tail_start = if n_segs > 0 {
            bp.segments.last().unwrap().0 - bp.tail_len
        } else {
            -0.5 - bp.tail_len
        };
        seg_left.min(tail_start)
    } else {
        seg_left
    };

    let total_width_bu = (right_extent - tail_left).max(0.1);
    let total_height_bu = 1.0
        + if bp.fin_size > 0.05 {
            bp.fin_size * 0.8
        } else {
            0.0
        };

    let avail_w = rect.width() * 0.85;
    let avail_h = rect.height() * 0.85;
    let scale = (avail_w / total_width_bu).min(avail_h / total_height_bu);

    let body_w = scale;
    let body_h = scale * 0.67;
    let center = rect.center();

    // Center the full creature extent within the rect
    let creature_center_offset = ((right_extent + tail_left) * 0.5) * body_w;
    let cx = center.x - creature_center_offset;
    let cy = center.y;

    let c = [color.r() as f32, color.g() as f32, color.b() as f32];

    // Helper to shade a color darker/brighter
    let shade = |c: [f32; 3], factor: f32| {
        egui::Color32::from_rgb(
            ((c[0] * factor).clamp(0.0, 255.0)) as u8,
            ((c[1] * factor).clamp(0.0, 255.0)) as u8,
            ((c[2] * factor).clamp(0.0, 255.0)) as u8,
        )
    };

    // --- Tail: triangle pointing backward ---
    if bp.tail_len > 0.05 {
        let tail_len = bp.tail_len * body_w;
        let tail_thickness = body_h * 0.35;
        let tail_base_x = if n_segs > 0 {
            cx + bp.segments.last().unwrap().0 * body_w
                - bp.segments.last().unwrap().1 * body_w * 0.5
        } else {
            cx - body_w * 0.5
        };
        let tail_tip_x = tail_base_x - tail_len;
        let tail_color = shade(c, 0.7);
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(tail_base_x, cy - tail_thickness * 0.5),
                egui::pos2(tail_base_x, cy + tail_thickness * 0.5),
                egui::pos2(tail_tip_x, cy),
            ],
            tail_color,
            egui::Stroke::NONE,
        ));
    }

    // --- Fins: triangular fins on top and bottom ---
    if bp.fin_size > 0.05 {
        let fin_len = bp.fin_size * body_w * 0.7;
        let fin_height = bp.fin_size * body_h * 0.8;
        let fin_color = shade(c, 0.6);
        // Top fin
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(cx - fin_len * 0.5, cy - body_h * 0.5),
                egui::pos2(cx + fin_len * 0.5, cy - body_h * 0.5),
                egui::pos2(cx, cy - body_h * 0.5 - fin_height),
            ],
            fin_color,
            egui::Stroke::NONE,
        ));
        // Bottom fin
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(cx - fin_len * 0.5, cy + body_h * 0.5),
                egui::pos2(cx + fin_len * 0.5, cy + body_h * 0.5),
                egui::pos2(cx, cy + body_h * 0.5 + fin_height),
            ],
            fin_color,
            egui::Stroke::NONE,
        ));
    }

    // --- Body segments: ellipses behind the main body ---
    for (i, &(offset_x, seg_scale)) in bp.segments.iter().enumerate() {
        let seg_w = body_w * seg_scale;
        let seg_h = body_h * seg_scale;
        let seg_x = cx + offset_x * body_w;
        let t = (i + 1) as f32 / n_segs.max(1) as f32;
        let seg_color = if bp.gradient_dir > 0.5 {
            shade(c, 0.6 + 0.4 * t)
        } else {
            shade(c, 1.0 - 0.4 * t)
        };
        draw_ellipse(
            painter,
            egui::pos2(seg_x, cy),
            seg_w * 0.5,
            seg_h * 0.5,
            seg_color,
        );
    }

    // --- Main body: ellipse ---
    draw_ellipse(
        painter,
        egui::pos2(cx, cy),
        body_w * 0.5,
        body_h * 0.5,
        color,
    );

    // --- Head: slightly lighter bump at the front ---
    let head_r = body_h * 0.35;
    let head_x = cx + body_w * 0.35;
    let head_color = shade(c, 1.15);
    painter.circle_filled(egui::pos2(head_x, cy), head_r, head_color);

    // --- Eye: small dark dot on the head ---
    if eye_count > 0 {
        let eye_r = head_r * 0.35;
        let eye_x = head_x + head_r * 0.4;
        painter.circle_filled(
            egui::pos2(eye_x, cy - head_r * 0.2),
            eye_r,
            egui::Color32::from_rgb(20, 20, 30),
        );
        // Eye highlight
        painter.circle_filled(
            egui::pos2(eye_x + eye_r * 0.3, cy - head_r * 0.35),
            eye_r * 0.35,
            egui::Color32::from_rgb(200, 200, 220),
        );
    }
}

/// Draw a filled ellipse using a convex polygon approximation.
fn draw_ellipse(
    painter: &egui::Painter,
    center: egui::Pos2,
    rx: f32,
    ry: f32,
    color: egui::Color32,
) {
    const N: usize = 24;
    let mut points = Vec::with_capacity(N);
    for i in 0..N {
        let angle = i as f32 / N as f32 * std::f32::consts::TAU;
        points.push(egui::pos2(
            center.x + rx * angle.cos(),
            center.y + ry * angle.sin(),
        ));
    }
    painter.add(egui::Shape::convex_polygon(
        points,
        color,
        egui::Stroke::NONE,
    ));
}

// ============================================================================
// NEURAL NETWORK VISUALIZATION
// ============================================================================

const SENSOR_LABELS: [&str; N_INPUTS] = [
    // Proprioception
    "Energy",
    "Health",
    "Age",
    "Hunger",
    "Temp",
    "Momentum",
    "Ang Vel",
    "Oscillator",
    // Tactile
    "Touch F",
    "Touch L",
    "Touch R",
    "Touch B",
    // Chemoreception
    "Food F",
    "Food LR",
    "Pher F",
    "Pher LR",
    "Nutrient",
    // Vision (2 eyes x 5)
    "E0 Int",
    "E0 Hue",
    "Scent F",
    "E0 Cr",
    "E0 Food",
    "E1 Int",
    "E1 Hue",
    "Scent LR",
    "E1 Cr",
    "E1 Food",
    // Vibration
    "Sound Dir",
    "Sound Int",
    // Social
    "Kin F",
    "Kin LR",
    "Gen Sim",
    // World
    "Pressure",
    "Light",
];

const OUTPUT_LABELS: [&str; N_OUTPUTS] = ["Left Motor", "Right Motor", "Eat", "Attack", "Emit"];

pub fn draw_neural_network(
    ui: &mut egui::Ui,
    activations: &crate::neural::BrainActivations,
    brain: Option<&Brain>,
) {
    use crate::neural::{DEFAULT_H1, DEFAULT_H2, MAX_H1, MAX_H2, N_INPUTS};

    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ui.available_height().min(350.0)),
        egui::Sense::hover(),
    );
    let painter = ui.painter();

    // Background
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(15, 15, 20));

    // Active hidden-layer sizes depend on the brain's chosen size class.
    let h1_active = brain.map(|b| b.size.h1_count()).unwrap_or(DEFAULT_H1);
    let h2_active = brain.map(|b| b.size.h2_count()).unwrap_or(DEFAULT_H2);

    // Layer layout: inputs (left), hidden1, hidden2, outputs (right)
    let layers: [&[f32]; 4] = [
        &activations.inputs,
        &activations.hidden1[..h1_active],
        &activations.hidden2[..h2_active],
        &activations.outputs,
    ];
    let layer_labels: [&str; 4] = ["Inputs", "Hidden 1", "Hidden 2", "Outputs"];

    let n_layers = layers.len();
    let margin = 60.0;
    let layer_spacing = if n_layers > 1 {
        (rect.width() - 2.0 * margin) / (n_layers - 1) as f32
    } else {
        0.0
    };

    // Compute node positions for each layer
    let node_positions: Vec<Vec<egui::Pos2>> = layers
        .iter()
        .enumerate()
        .map(|(li, layer)| {
            let x = rect.left() + margin + li as f32 * layer_spacing;
            let n = layer.len();
            let usable_h = rect.height() - 2.0 * margin;
            let spacing = if n > 1 {
                usable_h / (n - 1) as f32
            } else {
                0.0
            };
            (0..n)
                .map(|i| {
                    let y = rect.top() + margin + i as f32 * spacing;
                    egui::pos2(x, y)
                })
                .collect()
        })
        .collect();

    // Weight matrix strides (max-size for hidden layers, fixed for inputs).
    let weight_strides: [usize; 3] = [N_INPUTS, MAX_H1, MAX_H2];

    // Draw connections between layers (sampled — too many to draw all)
    // For each pair of adjacent layers, draw a subset of connections.
    for li in 0..n_layers - 1 {
        let from_layer = layers[li];
        let to_layer = layers[li + 1];
        let from_pos = &node_positions[li];
        let to_pos = &node_positions[li + 1];

        // To keep it readable, sample connections: for each target node,
        // draw lines from a few source nodes with the strongest activations.
        let max_lines_per_node = match li {
            0 => 3, // inputs -> h1: sample 3
            1 => 2, // h1 -> h2: sample 2
            _ => 2,
        };

        // Real weight matrix for this layer pair, if a brain snapshot is
        // available, used to scale line width by connection strength. The
        // storage strides are max-size (MAX_H1 / MAX_H2), independent of the
        // active layer size.
        let weights: Option<&[f32]> = brain.map(|b| match li {
            0 => b.w1(),
            1 => b.w2(),
            _ => b.w3(),
        });
        let weight_stride = weight_strides[li];

        for (ti, &t_val) in to_layer.iter().enumerate() {
            // Find top source nodes by |activation|
            let mut indices: Vec<usize> = (0..from_layer.len()).collect();
            indices.sort_by(|&a, &b| {
                from_layer[b]
                    .abs()
                    .partial_cmp(&from_layer[a].abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for &si in indices.iter().take(max_lines_per_node) {
                let s_val = from_layer[si];
                let strength = (s_val * t_val).abs(); // correlation
                let alpha = (strength * 180.0).min(160.0) as u8;
                let color = if s_val * t_val > 0.0 {
                    egui::Color32::from_rgba_unmultiplied(80, 160, 255, alpha) // excitatory: blue
                } else {
                    egui::Color32::from_rgba_unmultiplied(255, 80, 80, alpha) // inhibitory: red
                };
                let line_width = if let Some(w) = weights {
                    let weight_mag = w[ti * weight_stride + si].abs();
                    0.5 + weight_mag.min(3.0) / 3.0 * 3.0
                } else {
                    0.8
                };
                painter.line_segment(
                    [from_pos[si], to_pos[ti]],
                    egui::Stroke::new(line_width, color),
                );
            }
        }
    }

    // Draw nodes
    let node_radius = 4.0;
    for (li, layer) in layers.iter().enumerate() {
        let positions = &node_positions[li];
        for (i, &val) in layer.iter().enumerate() {
            let pos = positions[i];
            let intensity = val.abs().min(1.0);
            let color = if val >= 0.0 {
                egui::Color32::from_rgb(
                    40 + (intensity * 80.0) as u8,
                    100 + (intensity * 155.0) as u8,
                    40 + (intensity * 80.0) as u8,
                )
            } else {
                egui::Color32::from_rgb(
                    100 + (intensity * 155.0) as u8,
                    40 + (intensity * 60.0) as u8,
                    40 + (intensity * 60.0) as u8,
                )
            };
            painter.circle_filled(pos, node_radius, color);
            // Outline color encodes the neuron's activation gene (inputs and
            // outputs have no activation type and keep the default gray).
            let act = brain.map(|b| match li {
                1 => b.act_h1[i],
                2 => b.act_h2[i],
                _ => Activation::Tanh,
            });
            let outline = match act {
                Some(a) if li == 1 || li == 2 => {
                    egui::Stroke::new(1.5f32, activation_outline_color(a))
                }
                _ => egui::Stroke::new(0.5f32, egui::Color32::from_gray(60)),
            };
            painter.circle_stroke(pos, node_radius, outline);
        }
    }

    // Draw labels for input and output layers
    let font = egui::FontId::proportional(9.0);
    // Input labels (left side)
    for (i, &pos) in node_positions[0].iter().enumerate() {
        let label = SENSOR_LABELS.get(i).copied().unwrap_or("");
        let text_pos = egui::pos2(pos.x - node_radius - 4.0, pos.y);
        painter.text(
            text_pos,
            egui::Align2::RIGHT_CENTER,
            label,
            font.clone(),
            egui::Color32::from_gray(160),
        );
    }
    // Output labels (right side)
    for (i, &pos) in node_positions[3].iter().enumerate() {
        let label = OUTPUT_LABELS.get(i).copied().unwrap_or("");
        let text_pos = egui::pos2(pos.x + node_radius + 4.0, pos.y);
        painter.text(
            text_pos,
            egui::Align2::LEFT_CENTER,
            label,
            font.clone(),
            egui::Color32::from_gray(160),
        );
    }

    // Layer labels at top
    let label_font = egui::FontId::proportional(10.0);
    for (li, &label) in layer_labels.iter().enumerate() {
        let x = rect.left() + margin + li as f32 * layer_spacing;
        painter.text(
            egui::pos2(x, rect.top() + 4.0),
            egui::Align2::CENTER_TOP,
            label,
            label_font.clone(),
            egui::Color32::from_gray(200),
        );
    }

    // Brain complexity summary: at a glance, how many hidden neurons use a
    // plain activation vs. a Latch (memory) activation, plus the creature's
    // evolutionary brain level and size class.
    if let Some(b) = brain {
        let latch_count = b.latch_neuron_count();
        let total_hidden = h1_active + h2_active;
        ui.add_space(4.0);
        ui.label(format!(
            "{} — {}: {} hidden neurons ({} normal, {} latch)",
            b.level().name(),
            b.size.name(),
            total_hidden,
            total_hidden - latch_count,
            latch_count
        ));
    }
}

pub fn draw_neat_network(ui: &mut egui::Ui, genome: &NeatGenome, values: &[f32]) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ui.available_height().min(350.0)),
        egui::Sense::hover(),
    );
    let painter = ui.painter();

    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(15, 15, 20));

    let nodes = genome.nodes();
    if values.len() != nodes.len() {
        ui.label("Invalid NEAT activation data");
        return;
    }

    // Compute topological depth for each node. Inputs and bias start at 0;
    // other nodes are one step past their deepest enabled predecessor.
    let mut depth = vec![0usize; nodes.len()];
    let mut changed = true;
    while changed {
        changed = false;
        for (idx, node) in nodes.iter().enumerate() {
            if node.kind == NodeKind::Input || node.kind == NodeKind::Bias {
                continue;
            }
            let mut d = 0;
            for conn in genome
                .connections()
                .iter()
                .filter(|c| c.enabled && c.out_node == node.id)
            {
                if let Some(src_idx) = genome.index_of(conn.in_node) {
                    d = d.max(depth[src_idx] + 1);
                }
            }
            if d != depth[idx] {
                depth[idx] = d;
                changed = true;
            }
        }
    }

    // Force outputs into a dedicated rightmost column so the output layer is
    // visually aligned and separated from any hidden nodes.
    let max_hidden_depth = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind != NodeKind::Output)
        .map(|(idx, _)| depth[idx])
        .max()
        .unwrap_or(0);
    let output_col = max_hidden_depth + 1;
    for (idx, node) in nodes.iter().enumerate() {
        if node.kind == NodeKind::Output {
            depth[idx] = output_col;
        }
    }
    let total_cols = output_col + 1;

    // Group nodes by depth. Within each column, keep inputs/bias first, then
    // hidden, then outputs, all in their original order.
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); total_cols];
    for (idx, _node) in nodes.iter().enumerate() {
        let col = depth[idx];
        columns[col].push(idx);
    }
    for col in columns.iter_mut() {
        col.sort_by_key(|&idx| (nodes[idx].kind as u8, idx));
    }

    // Compute screen positions.
    let margin = 60.0;
    let col_spacing = if total_cols > 1 {
        (rect.width() - 2.0 * margin) / (total_cols - 1) as f32
    } else {
        0.0
    };
    let usable_h = (rect.height() - 2.0 * margin).max(0.0);
    let mut positions: Vec<Option<egui::Pos2>> = vec![None; nodes.len()];
    for (col, indices) in columns.iter().enumerate() {
        let n = indices.len();
        let x = rect.left() + margin + col as f32 * col_spacing;
        let spacing = if n > 1 {
            usable_h / (n - 1) as f32
        } else {
            0.0
        };
        for (i, &idx) in indices.iter().enumerate() {
            let y = if n <= 1 {
                rect.top() + margin + usable_h * 0.5
            } else {
                rect.top() + margin + i as f32 * spacing
            };
            positions[idx] = Some(egui::pos2(x, y));
        }
    }

    // Draw enabled connections.
    for conn in genome.connections().iter().filter(|c| c.enabled) {
        let Some(from_idx) = genome.index_of(conn.in_node) else {
            continue;
        };
        let Some(to_idx) = genome.index_of(conn.out_node) else {
            continue;
        };
        let Some(from_pos) = positions[from_idx] else {
            continue;
        };
        let Some(to_pos) = positions[to_idx] else {
            continue;
        };
        let s_val = values[from_idx];
        let t_val = values[to_idx];
        let strength = (s_val * t_val).abs();
        let alpha = (40.0 + strength * 140.0).min(180.0) as u8;
        let width = 0.5 + conn.weight.abs().min(3.0) / 3.0 * 2.5;
        if conn.recurrent {
            // Recurrent edges (Level 5 delay lines) render as purple arcs —
            // visibly distinct from feedforward connections.
            let color = egui::Color32::from_rgba_unmultiplied(200, 120, 255, alpha);
            let mid = egui::pos2(
                (from_pos.x + to_pos.x) * 0.5,
                (from_pos.y + to_pos.y) * 0.5 - 24.0,
            );
            let curve = egui::epaint::QuadraticBezierShape::from_points_stroke(
                [from_pos, mid, to_pos],
                false,
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(width.max(1.0), color),
            );
            painter.add(egui::Shape::QuadraticBezier(curve));
        } else {
            let color = if conn.weight > 0.0 {
                egui::Color32::from_rgba_unmultiplied(80, 160, 255, alpha)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 80, 80, alpha)
            };
            painter.line_segment([from_pos, to_pos], egui::Stroke::new(width, color));
        }
    }

    // Draw nodes.
    let node_radius = 4.0;
    for (idx, node) in nodes.iter().enumerate() {
        let Some(pos) = positions[idx] else {
            continue;
        };
        let val = values[idx];
        let intensity = val.abs().clamp(0.0, 1.0);
        let color = if val >= 0.0 {
            egui::Color32::from_rgb(
                40 + (intensity * 80.0) as u8,
                100 + (intensity * 155.0) as u8,
                40 + (intensity * 80.0) as u8,
            )
        } else {
            egui::Color32::from_rgb(
                100 + (intensity * 155.0) as u8,
                40 + (intensity * 60.0) as u8,
                40 + (intensity * 60.0) as u8,
            )
        };
        painter.circle_filled(pos, node_radius, color);
        // Outline color encodes the per-node activation gene so the visualizer
        // shows activation diversity at a glance.
        let outline = match node.kind {
            NodeKind::Hidden => {
                egui::Stroke::new(1.5f32, activation_outline_color(node.activation))
            }
            _ => egui::Stroke::new(0.5f32, egui::Color32::from_gray(60)),
        };
        painter.circle_stroke(pos, node_radius, outline);
    }

    // Draw labels for inputs, bias, and outputs.
    let font = egui::FontId::proportional(9.0);
    let mut input_i = 0;
    let mut output_i = 0;
    for (idx, node) in nodes.iter().enumerate() {
        let Some(pos) = positions[idx] else {
            continue;
        };
        let (text, align, dx) = match node.kind {
            NodeKind::Input => {
                let label = SENSOR_LABELS.get(input_i).copied().unwrap_or("");
                input_i += 1;
                (label, egui::Align2::RIGHT_CENTER, -node_radius - 4.0)
            }
            NodeKind::Bias => ("Bias", egui::Align2::RIGHT_CENTER, -node_radius - 4.0),
            NodeKind::Output => {
                let label = OUTPUT_LABELS.get(output_i).copied().unwrap_or("");
                output_i += 1;
                (label, egui::Align2::LEFT_CENTER, node_radius + 4.0)
            }
            NodeKind::Hidden => continue,
        };
        let text_pos = egui::pos2(pos.x + dx, pos.y);
        painter.text(
            text_pos,
            align,
            text,
            font.clone(),
            egui::Color32::from_gray(160),
        );
    }

    // Brain complexity summary.
    let hidden = nodes.iter().filter(|n| n.kind == NodeKind::Hidden).count();
    let enabled = genome.connections().iter().filter(|c| c.enabled).count();
    let latch = nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Hidden && n.activation == Activation::Latch)
        .count();
    let recurrent = genome
        .connections()
        .iter()
        .filter(|c| c.enabled && c.recurrent)
        .count();
    let plastic = genome
        .connections()
        .iter()
        .filter(|c| c.enabled && c.plasticity != 0.0)
        .count();
    // Compact per-activation counts for the non-default variants (the ones
    // with a colored outline) so mutation progress is visible.
    let interesting: [(Activation, &str); 3] = [
        (Activation::Differential, "diff"),
        (Activation::Multiply, "mult"),
        (Activation::Inhibitory, "inhib"),
    ];
    let mut extra = String::new();
    for (act, name) in interesting {
        let n = nodes
            .iter()
            .filter(|node| node.kind == NodeKind::Hidden && node.activation == act)
            .count();
        if n > 0 {
            extra.push_str(&format!(", {n} {name}"));
        }
    }
    ui.add_space(4.0);
    ui.label(format!(
        "{} — {} nodes ({} hidden), {} connections ({} enabled), {} latch{}, {} recur, {} plastic",
        crate::neural::BrainLevel::SimpleNeat.name(),
        nodes.len(),
        hidden,
        genome.connections().len(),
        enabled,
        latch,
        extra,
        recurrent,
        plastic
    ));
}

#[test]
fn journal_draws_without_mutating_history() {
    let ctx = egui::Context::default();
    let mut data = AnalyticsData::default();
    for populated in [false, true] {
        if populated {
            let root = data.families.imported();
            data.journal.latest = Some(crate::journal::Snapshot::default());
            data.journal.mark();
            data.journal.events.push_back(crate::journal::Entry {
                seconds: 1.,
                text: "Observation".into(),
                root: Some(root.id),
            });
        }
        let before = ron::to_string(&data.journal).unwrap();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| draw_journal(ui, &mut data, None, None));
        });
        assert!(!output.shapes.is_empty());
        assert_eq!(before, ron::to_string(&data.journal).unwrap());
    }
}

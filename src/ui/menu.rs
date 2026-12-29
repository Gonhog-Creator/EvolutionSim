//! egui main menu, world gen, and load/save screens for EvolutionSim (P4-3).
//!
//! Ports the legacy Bevy UI menu screens to egui with the theme system.
//! Writes to the real `crate::world_gen::WorldGenState` / `SaveFileList` /
//! `PendingLoad` resources so world generation and loading behave identically.

#![allow(dead_code)]

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::config::Settings;
use crate::first_sea::Shape;
use crate::state::AppState;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use crate::world_gen::{Map, SaveFileList, WorldGenState, format_datetime, random_seed};

/// Decorative bathymetry. The home screen consumes no simulation randomness.
fn paint_basin(ui: &egui::Ui) {
    use egui::{Color32, Stroke, pos2};
    let r = ui.max_rect();
    let painter = ui.painter();
    let xy = |u: f32, v: f32| pos2(r.left() + u * r.width(), r.top() + v * r.height());
    let mut water = egui::Mesh::default();
    for (y, col) in [
        (0., Color32::from_rgb(19, 66, 79)),
        (0.43, Color32::from_rgb(8, 29, 44)),
        (1., Color32::from_rgb(3, 12, 25)),
    ] {
        water.colored_vertex(xy(0., y), col);
        water.colored_vertex(xy(1., y), col);
    }
    water.indices.extend([0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]);
    painter.add(water);
    for band in 0..19 {
        let j = band as f32;
        let points = (0..=120)
            .map(|i| {
                let x = i as f32 / 120.;
                let y = 0.58
                    + 0.023 * j
                    + 0.29 * (x * std::f32::consts::PI).sin()
                    + 0.038 * (x * 22. + j * 0.15).sin()
                    + 0.016 * (x * 47. + j * 0.12).cos();
                xy(x, y)
            })
            .collect();
        painter.add(egui::Shape::line(
            points,
            Stroke::new(1_f32, Color32::from_rgba_unmultiplied(83, 191, 186, 62)),
        ));
    }
    // Match the articulated silhouettes in the lab without running a second tank.
    if r.width() >= 720. {
        let unit = (r.width() / 1200.).min(1.6);
        for (u, v, size, angle) in [
            (0.18, 0.47, 28., -0.50_f32),
            (0.215, 0.52, 16., -0.31),
            (0.106, 0.45, 13., -0.62),
            (0.132, 0.575, 19., -0.41),
            (0.84, 0.38, 20., 2.8),
            (0.80, 0.335, 15., 2.95),
            (0.90, 0.29, 11., 2.63),
        ] {
            let scale = size * unit;
            let dir = egui::Vec2::angled(angle) * scale;
            let head = xy(u, v);
            let bend = dir.rot90() * (u * 56.).sin();
            crate::lab::swimmer(
                painter,
                [
                    head - dir * 3. + bend * 0.28,
                    head - dir * 2. - bend * 0.27,
                    head - dir,
                    head,
                ],
                scale,
                Color32::from_rgb(70, 168, 165),
            );
        }
    }
    for i in 0..160 {
        let n = i as f32;
        let x = (n * 0.618034).fract();
        let y = (n * 1.812 + n.sin()).rem_euclid(1.);
        if (x - 0.5).abs() > 0.21 || y < 0.12 {
            painter.circle_filled(
                xy(x, y),
                0.7 + (n * 0.127).fract(),
                Color32::from_rgba_unmultiplied(132, 245, 221, 85),
            );
        }
    }
}
pub fn lab_system(
    mut ctx: EguiContexts,
    mut lab: Local<crate::lab::Lab>,
    mut next: ResMut<NextState<AppState>>,
) {
    if let Ok(ctx) = ctx.ctx_mut() {
        theme::apply_theme(ctx);
        if crate::lab::draw(ctx, &mut lab) {
            next.set(AppState::Menu);
        }
    }
}
/// Render the egui main menu screen.
#[allow(clippy::too_many_arguments)]
pub fn main_menu_system(
    mut ctx: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut settings: ResMut<Settings>,
    mut test_mode: ResMut<crate::state::TestScenarioMode>,
    mut test_menu_open: Local<bool>,
    mut crash_report: ResMut<crate::save::CrashReport>,
    keyboard: Res<ButtonInput<KeyCode>>,
    list: Res<SaveFileList>,
    mut pending: ResMut<crate::save::PendingLoad>,
) {
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };
    theme::apply_theme(ctx);
    let colors = theme::ThemeColors::load();

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_rgb(0x0d, 0x0f, 0x12)))
        .show(ctx, |ui| {
            paint_basin(ui);
            ui.vertical_centered(|ui| {
                ui.add_space(((ui.available_height() - 382.) * 0.36).clamp(4., 130.));
                ui.label(
                    egui::RichText::new("EVOLUTION SIM")
                        .strong()
                        .monospace()
                        .color(colors.accent)
                        .size(42.0),
                );
                ui.label(
                    egui::RichText::new(
                        "Observe an ocean. Follow a family. Discover what survived.",
                    )
                    .monospace()
                    .color(colors.muted)
                    .size(13.0),
                );
                ui.add_space(28.);
                if let Some(f) = list.files.first() {
                    let resume = theme::retro_button_fill(
                        ui,
                        "CONTINUE",
                        egui::vec2(240., 44.),
                        Some(egui::Color32::from_rgb(24, 91, 92)),
                    );
                    if icons::on_button(ui, resume, Icon::Play).clicked() {
                        open_world(&mut pending, &mut next_state, &f.path);
                    }
                    ui.weak(format!("{}   ·   {}", f.name, format_datetime(f.modified)));
                    ui.add_space(10.);
                }
                if let Some(err) = &pending.message {
                    ui.colored_label(colors.danger, err);
                }

                if theme::menu_button(ui, Icon::NewOcean, "NEW OCEAN", egui::vec2(240.0, 38.0))
                    .clicked()
                {
                    next_state.set(AppState::WorldGen);
                }
                ui.add_space(10.0);
                if theme::menu_button(ui, Icon::Archive, "OCEAN ARCHIVE", egui::vec2(240.0, 38.0))
                    .clicked()
                {
                    // Ctrl/Cmd+click opens the test-scenarios menu (dev feature).
                    if keyboard.pressed(KeyCode::ControlLeft)
                        || keyboard.pressed(KeyCode::ControlRight)
                        || keyboard.pressed(KeyCode::SuperLeft)
                        || keyboard.pressed(KeyCode::SuperRight)
                    {
                        *test_menu_open = true;
                    } else {
                        next_state.set(AppState::LoadSave);
                    }
                }
                ui.add_space(10.0);
                if theme::menu_button(ui, Icon::Lab, "SWIMMER LAB", egui::vec2(240., 38.))
                    .on_hover_text(
                        "Explore joint-powered swimming in a separate experimental tank.",
                    )
                    .clicked()
                {
                    next_state.set(AppState::Lab);
                }
                ui.add_space(10.);
                if theme::menu_button(ui, Icon::Leave, "QUIT", egui::vec2(240.0, 38.0)).clicked() {
                    exit.write(AppExit::Success);
                }
            });
        });

    // Previous-session crash report (P5-5).
    if let Some(msg) = crash_report.message.clone() {
        egui::Window::new("PREVIOUS SESSION CRASHED")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    egui::RichText::new(
                        "The last session ended unexpectedly. Check the Ocean Archive \
                         for a recovery save.",
                    )
                    .monospace()
                    .size(12.0),
                );
                ui.add_space(8.0);
                theme::sunken_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .monospace()
                            .color(colors.muted)
                            .size(11.0),
                    );
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if theme::retro_button(ui, "DISMISS", egui::vec2(120.0, 28.0)).clicked() {
                        crash_report.message = None;
                        crate::save::dismiss_crash_log();
                    }
                });
            });
    }

    // Dev test-scenarios overlay (Ctrl/Cmd+Load Save).
    if *test_menu_open {
        egui::Window::new("Test Scenarios")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Ctrl+Click Load Save to open this menu")
                        .size(11.0)
                        .weak(),
                );
                ui.add_space(8.0);
                if theme::retro_button(ui, "Plant Diversity Test (66x54)", egui::vec2(260.0, 30.0))
                    .clicked()
                {
                    *test_mode = crate::state::TestScenarioMode::PlantDiversity;
                    settings.simulation.seed = 0xDEADBEEF;
                    settings.simulation.world_width = 990.0;
                    settings.simulation.world_height = 810.0;
                    settings.simulation.world_tiles_width = crate::test_scenarios::TEST_MAP_WIDTH;
                    settings.simulation.world_tiles_height = crate::test_scenarios::TEST_MAP_HEIGHT;
                    *test_menu_open = false;
                    next_state.set(AppState::InGame);
                }
                ui.add_space(6.0);
                if theme::retro_button(ui, "CLOSE", egui::vec2(100.0, 26.0)).clicked() {
                    *test_menu_open = false;
                }
            });
    }
}

/// World size presets (tiles).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WorldSizePreset {
    Small,
    #[default]
    Medium,
    Large,
}

impl WorldSizePreset {
    fn dims(self, map: Map) -> (usize, usize) {
        let height = match self {
            Self::Small => 80,
            Self::Medium => 120,
            Self::Large => 160,
        };
        let height = match map {
            Map::FirstSea(Shape::Hollow) => Shape::HOLLOW,
            _ => height,
        };
        (map.width(height), height)
    }
}

/// The places a new ocean can be, with what to expect there.
const MAPS: [(Map, &str, &str); 5] = [
    (
        Map::FirstSea(Shape::Volcano),
        "First sea: Volcano",
        "One large open sea. Vents climb a volcano from the dark into sunlight, beside shallows where plants can grow. Other waters lie behind rock.",
    ),
    (
        Map::FirstSea(Shape::Terraces),
        "First sea: Terraces",
        "One large open sea that steps down from a beach to a deep vent field.",
    ),
    (
        Map::FirstSea(Shape::Chimneys),
        "First sea: Chimneys",
        "One large open sea with thin vent towers. The tallest reaches sunlight.",
    ),
    (
        Map::FirstSea(Shape::Hollow),
        "Vent hollow (trial)",
        "A small, crowded bowl of sea around one hot chimney, with no other waters. It has a size of its own.",
    ),
    (
        Map::Chambers,
        "Chambers",
        "Ten habitats, each in its own chamber of rock. Too closed in for four of the newer rules, so they start unticked here.",
    ),
];

pub struct Survey {
    /// Frames that the notice has been on screen before a new ocean opens.
    opening: Option<u8>,
    map: Map,
    size: WorldSizePreset,
    jointed: bool,
    real_energy: bool,
    warmth: bool,
    plankton: bool,
    minerals: bool,
    currents: bool,
    tide: bool,
    microbes: bool,
    colonies: bool,
    engulfing: bool,
    sizes: bool,
    rooting: bool,
    clinging: bool,
    sinking: bool,
    forms: bool,
    blobs: bool,
    squeeze: bool,
    layer: usize,
    preview: Option<(
        Map,
        u64,
        usize,
        usize,
        crate::world::WorldGrid,
        egui::TextureHandle,
    )>,
}

/// A new ocean has every rule that has proved itself, in the sea made for beginners.
impl Default for Survey {
    fn default() -> Self {
        Self {
            map: Map::FirstSea(Shape::Volcano),
            size: default(),
            jointed: true,
            opening: None,
            real_energy: true,
            warmth: true,
            plankton: true,
            minerals: true,
            currents: true,
            tide: true,
            microbes: true,
            colonies: true,
            engulfing: true,
            sizes: false,
            rooting: true,
            clinging: true,
            sinking: false,
            forms: false,
            blobs: false,
            squeeze: false,
            layer: 0,
            preview: None,
        }
    }
}

impl Survey {
    /// Animals died out in 3 of 4 trials of the chambers where food had to be
    /// alive, against none without. See docs/research/food-chain.md.
    fn suit_map(&mut self) {
        let open = self.map != Map::Chambers;
        self.plankton = open;
        self.warmth = open;
        self.minerals = open;
        self.rooting = open;
        self.clinging = open;
    }
}

fn survey_texture(
    ctx: &egui::Context,
    grid: &crate::world::WorldGrid,
    layer: usize,
) -> egui::TextureHandle {
    let mut pixels = Vec::with_capacity(grid.width * grid.height);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let t = grid.tile(x, y);
            let (r, g, b) = crate::world_gen::tile_color(&t.kind, t.biome);
            let v = match layer {
                1 => (t.temperature + 10.) / 60.,
                2 => t.oxygen / 12.,
                3 => t.nutrients,
                _ => 0.,
            }
            .clamp(0., 1.);
            let color = if layer == 0 {
                egui::Color32::from_rgb(r, g, b)
            } else if layer == 1 {
                egui::Color32::from_rgb(
                    (32. + 220. * v) as u8,
                    (70. + 86. * v) as u8,
                    (193. - 150. * v) as u8,
                )
            } else {
                egui::Color32::from_rgb(
                    (8. + 85. * v) as u8,
                    (24. + 207. * v) as u8,
                    (46. + 140. * v) as u8,
                )
            };
            pixels.push(color);
        }
    }
    ctx.load_texture(
        "world-survey",
        egui::ColorImage::new([grid.width, grid.height], pixels),
        egui::TextureOptions::NEAREST,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn world_gen_screen_system(
    mut ctx: EguiContexts,
    mut next: ResMut<NextState<AppState>>,
    mut draft: ResMut<WorldGenState>,
    mut settings: ResMut<Settings>,
    mut survey: Local<Survey>,
    mut scenario: ResMut<crate::state::TestScenarioMode>,
    mut rule: ResMut<crate::jointed::JointedWorld>,
    mut energy: ResMut<crate::budget::RealEnergy>,
    mut currents: ResMut<crate::currents::Currents>,
    mut living: ResMut<crate::microbes::LivingMicrobes>,
) {
    let Ok(ctx) = ctx.ctx_mut() else { return };
    theme::apply_theme(ctx);
    draw_survey(
        ctx,
        &mut next,
        &mut draft,
        &mut settings,
        &mut survey,
        &mut scenario,
        &mut rule,
        &mut energy,
        &mut currents,
        &mut living,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_survey(
    ctx: &egui::Context,
    next: &mut NextState<AppState>,
    draft: &mut WorldGenState,
    settings: &mut Settings,
    survey: &mut Survey,
    scenario: &mut crate::state::TestScenarioMode,
    rule: &mut crate::jointed::JointedWorld,
    energy: &mut crate::budget::RealEnergy,
    currents: &mut crate::currents::Currents,
    living: &mut crate::microbes::LivingMicrobes,
) {
    let c = theme::ThemeColors::load();
    if let Some(frames) = &mut survey.opening {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.42);
                ui.heading("Letting the water settle");
                ui.add_space(6.);
                ui.weak("Currents and plankton run for a while before life begins. This takes a few seconds.");
            });
        });
        ctx.request_repaint();
        // The window stands still while the water runs, so this has to be on
        // screen first. A frame may be drawn one or two behind.
        *frames += 1;
        if *frames > 3 {
            survey.opening = None;
            next.set(AppState::InGame);
        }
        return;
    }
    egui::SidePanel::left("survey-controls")
        .exact_width(280.)
        .resizable(false)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(24.);
                ui.colored_label(c.accent, "NEW OCEAN");
                ui.heading("Choose a habitat");
                ui.label("Explore the starting conditions before life takes hold.");
                ui.add_space(20.);
                ui.strong("World seed");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut draft.seed_str).desired_width(165.));
                    if ui.button("Reroll").clicked() {
                        draft.seed_str = random_seed().to_string();
                    }
                });
                let seed = draft.seed_str.trim().parse::<u64>();
                if seed.is_err() {
                    ui.colored_label(
                        c.warning,
                        "Enter a whole number from 0 to 18446744073709551615.",
                    );
                }
                ui.add_space(16.);
                ui.strong("Map");
                for (map, name, about) in MAPS {
                    let choice = ui.selectable_value(&mut survey.map, map, name);
                    if choice.on_hover_text(about).changed() {
                        survey.suit_map();
                    }
                }
                ui.add_space(16.);
                ui.strong("Basin size");
                for (size, name) in [
                    (WorldSizePreset::Small, "Cove"),
                    (WorldSizePreset::Medium, "Bay"),
                    (WorldSizePreset::Large, "Sea"),
                ] {
                    let (w, h) = size.dims(survey.map);
                    ui.selectable_value(
                        &mut survey.size,
                        size,
                        format!("{name}   ·   {w} × {h} tiles"),
                    );
                }
                ui.add_space(16.);
                egui::CollapsingHeader::new("Advanced rules").show(ui, |ui| {
                ui.weak("Untick a rule to see an ocean without it. Those marked as trials start off.");
                ui.checkbox(&mut survey.jointed, "Jointed swimmers")
                    .on_hover_text("Brains pull muscles on a three-part body, and water resistance moves it. Cannot be changed after the ocean is created.");
                ui.checkbox(&mut survey.real_energy, "Real energy budget")
                    .on_hover_text("Bodies are built from food, and a corpse holds what the animal was made of. Eating never yields more than was eaten. Cannot be changed after the ocean is created.");
                ui.add_enabled(
                    survey.real_energy,
                    egui::Checkbox::new(&mut survey.warmth, "Temperature matters"),
                )
                .on_hover_text("Bodies and cells slow down in water they are not made for, and warm water costs more. Without it, animals live cheaply in water that is wrong for them.");
                ui.add_enabled(
                    survey.real_energy,
                    egui::Checkbox::new(&mut survey.plankton, "Animals need living food"),
                )
                .on_hover_text("Tiny plankton grows in sunlit water and around vents, and turns the water green. Animals strain it from the water and can no longer live on dissolved food. Without it, there are more animals early on.");
                ui.add_enabled(
                    survey.real_energy && survey.plankton && survey.microbes,
                    egui::Checkbox::new(&mut survey.minerals, "Minerals are not food"),
                )
                .on_hover_text("Minerals from the sea floor build living matter but feed nobody. Everything that can be eaten comes from light, vent gas, waste or the dead. Needs heritable microbes.");
                ui.checkbox(&mut survey.currents, "Heat-driven currents")
                    .on_hover_text("Hot vents push warm water up and draw cool water in. The flow carries heat, gases, nutrients and anything afloat. Without it, vents feed few plants. Cannot be changed after the ocean is created.");
                ui.add_enabled(
                    survey.currents,
                    egui::Checkbox::new(&mut survey.tide, "Tides"),
                )
                .on_hover_text("Seas open to the sky slide back and forth, twice a day. Water sealed in rock stays still until something digs it open.");
                ui.checkbox(&mut survey.microbes, "Heritable microbes")
                    .on_hover_text("Microbes have genes, pay for what they build, and can evolve to swim. Animals still start with random genes. Cannot be changed after the ocean is created.");
                ui.add_enabled(
                    survey.microbes,
                    egui::Checkbox::new(&mut survey.colonies, "Microbes can form colonies"),
                )
                .on_hover_text("An inherited trait makes daughter cells stay attached. Attached cells share energy and move together.");
                ui.add_enabled(
                    survey.microbes,
                    egui::Checkbox::new(&mut survey.engulfing, "Microbes can eat each other"),
                )
                .on_hover_text("An inherited trait builds a mouth. A cell then takes in any other cell or colony it touches that is smaller than itself.");
                ui.add_enabled(
                    survey.microbes,
                    egui::Checkbox::new(&mut survey.sizes, "Cells of many sizes (trial)"),
                )
                .on_hover_text("Cells can evolve from tiny to large. Small ones feed better for their size, and large ones swim faster. Up to three times as many cells, so it runs slower.");
                ui.add_enabled(
                    survey.microbes && survey.colonies,
                    egui::Checkbox::new(&mut survey.rooting, "Life starts with cells"),
                )
                .on_hover_text("The ocean begins without plants. Colonies that live on light can hold on to rock and grow into them. Colonies that eat become animals.");
                ui.add_enabled(
                    survey.microbes && survey.colonies,
                    egui::Checkbox::new(&mut survey.clinging, "Microbes cling to rock"),
                )
                .on_hover_text("Sticky cells hold on to rock that they touch, and their colony grows there as a mat. Currents no longer carry them.");
                ui.add_enabled(
                    survey.microbes,
                    egui::Checkbox::new(&mut survey.sinking, "Microbes sink (trial)"),
                )
                .on_hover_text("Microbes are a little heavier than water, and colonies sink faster than single cells. More of them may reach rock and grow into plants, which helped on Chimneys and not on the volcano.");
                ui.add_enabled(
                    survey.microbes && survey.colonies && survey.jointed && !survey.blobs,
                    egui::Checkbox::new(&mut survey.forms, "First animals have many shapes (trial)"),
                )
                .on_hover_text("Random mutation shapes the first animals: short or long, with or without limbs and fins. Without this, all begin with three segments and no limbs. The ocean runs a little slower.");
                ui.add_enabled(
                    survey.microbes && survey.colonies,
                    egui::Checkbox::new(&mut survey.blobs, "Animals start as clumps of cells (trial)"),
                )
                .on_hover_text("The first animals are round and swim slowly with cilia. Muscle, fins, limbs and longer bodies have to evolve.");
                ui.add_enabled(
                    survey.microbes && survey.colonies && survey.blobs,
                    egui::Checkbox::new(&mut survey.squeeze, "Muscle can squeeze (trial)"),
                )
                .on_hover_text("Muscle in a clump of cells pushes water out behind it, as in small jellyfish. Without this, muscle only bends bodies.");
                });
                ui.add_space(20.);
                ui.label("Hover over the survey to inspect a tile. The world starts paused.");
                ui.add_space(12.);
                if ui
                    .add_enabled(
                        seed.is_ok(),
                        egui::Button::new("Create ocean").min_size(egui::vec2(215., 38.)),
                    )
                    .clicked()
                    && let Ok(seed) = seed
                {
                    draft.seed = seed;
                    let (w, h) = survey.size.dims(survey.map);
                    let cfg = &mut settings.simulation;
                    cfg.map = survey.map;
                    cfg.seed = seed;
                    cfg.plankton = survey.real_energy && survey.plankton;
                    cfg.minerals = cfg.plankton && survey.microbes && survey.minerals;
                    cfg.world_tiles_width = w;
                    cfg.world_tiles_height = h;
                    cfg.world_width = w as f32 * 20.;
                    cfg.world_height = h as f32 * 20.;
                    *scenario = crate::state::TestScenarioMode::None;
                    rule.0 = survey.jointed;
                    *energy = crate::budget::RealEnergy {
                        on: survey.real_energy,
                        warmth: survey.real_energy && survey.warmth,
                        barred: f32::from(survey.real_energy && survey.plankton),
                    };
                    *currents = crate::currents::Currents::new(survey.currents)
                        .with_tide(survey.currents && survey.tide);
                    *living = crate::microbes::LivingMicrobes::new(survey.microbes);
                    living.colonies = survey.microbes && survey.colonies;
                    living.engulfing = survey.microbes && survey.engulfing;
                    living.sizes = survey.microbes && survey.sizes;
                    living.rooting = living.colonies && survey.rooting;
                    living.clinging = living.colonies && survey.clinging;
                    living.sinking = survey.microbes && survey.sinking;
                    living.blobs = living.colonies && survey.blobs;
                    living.forms =
                        living.colonies && survey.jointed && survey.forms && !living.blobs;
                    living.squeeze = living.blobs && survey.squeeze;
                    if cfg.plankton {
                        survey.opening = Some(0);
                    } else {
                        next.set(AppState::InGame);
                    }
                }
                if ui.button("Back to home").clicked() {
                    next.set(AppState::Menu);
                }
            });
        });
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["Terrain", "Temperature", "Oxygen", "Nutrients"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut survey.layer, i, *label);
            }
        });
        let Ok(seed) = draft.seed_str.trim().parse::<u64>() else {
            return;
        };
        let (w, h) = survey.size.dims(survey.map);
        if survey
            .preview
            .as_ref()
            .is_none_or(|p| (p.0, p.1, p.2, p.3) != (survey.map, seed, h, survey.layer))
        {
            let grid = survey.map.generate(seed, w, h);
            let texture = survey_texture(ctx, &grid, survey.layer);
            survey.preview = Some((survey.map, seed, h, survey.layer, grid, texture));
        }
        let (_, _, _, _, grid, texture) = survey.preview.as_ref().unwrap();
        let tile = (ui.available_width() / w as f32)
            .min((ui.available_height() - 60.) / h as f32)
            .max(0.2);
        let size = egui::vec2(w as f32, h as f32) * tile;
        ui.vertical_centered(|ui| {
            let response =
                ui.add(egui::Image::new((texture.id(), size)).sense(egui::Sense::hover()));
            ui.label(
                [
                    "Terrain and biomes",
                    "Blue   −10 °C   to   amber   50 °C",
                    "Dark   0   to   bright   12 mg/L",
                    "Dark   depleted   to   bright   full",
                ][survey.layer],
            );
            if let Some(p) = response.hover_pos() {
                let uv = (p - response.rect.min) / size;
                let x = ((uv.x * w as f32) as usize).min(w - 1);
                let y = ((uv.y * h as f32) as usize).min(h - 1);
                let t = grid.tile(x, y);
                ui.monospace(format!(
                    "({x}, {y})   {:?}   {:?}   {:.1} °C   O₂ {:.1} mg/L   Food {:.0}%",
                    t.biome,
                    t.kind,
                    t.temperature,
                    t.oxygen,
                    t.nutrients * 100.
                ));
            }
        });
    });
}

fn open_world(pending: &mut crate::save::PendingLoad, next: &mut NextState<AppState>, path: &str) {
    if pending.prepare(path) {
        next.set(AppState::InGame);
    }
}

pub fn load_save_screen_system(
    mut ctx: EguiContexts,
    mut next: ResMut<NextState<AppState>>,
    mut list: ResMut<SaveFileList>,
    mut pending: ResMut<crate::save::PendingLoad>,
    mut search: Local<String>,
    mut filter: Local<usize>,
) {
    let Ok(ctx) = ctx.ctx_mut() else { return };
    theme::apply_theme(ctx);
    let c = theme::ThemeColors::load();
    egui::CentralPanel::default().show(ctx, |ui| {
        let margin = ((ui.available_width() - 820.) * 0.5).max(8.);
        ui.horizontal_top(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().min(820.));
                ui.add_space(32.);
                ui.colored_label(
                    c.accent,
                    format!("OCEAN ARCHIVE    /    {} saved", list.files.len()),
                );
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if ui.button("Home").clicked() {
                        pending.message = None;
                        next.set(AppState::Menu);
                    }
                    ui.heading("Resume an ocean");
                    if ui.button("Refresh").clicked() {
                        list.files = crate::world_gen::scan_save_files();
                    }
                });
                ui.add_space(14.);
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut *search).hint_text("Find a save"));
                    for (i, name) in ["All", "Manual", "Autosaves", "Recovery"]
                        .iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut *filter, i, *name);
                    }
                });
                if let Some(m) = &pending.message {
                    ui.colored_label(c.danger, m);
                }
                ui.separator();
                let term = search.trim().to_lowercase();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut shown = 0;
                    for f in &list.files {
                        let kind = if f.name == "emergency-save" {
                            3
                        } else if f.name.starts_with("autosave-") {
                            2
                        } else {
                            1
                        };
                        if (*filter != 0 && kind != *filter)
                            || !f.name.to_lowercase().contains(&term)
                        {
                            continue;
                        }
                        shown += 1;
                        ui.push_id(&f.path, |ui| {
                            egui::Frame::new()
                                .inner_margin(14)
                                .corner_radius(6)
                                .fill(c.panel_light)
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        if theme::retro_button_fill(
                                            ui,
                                            "Open",
                                            egui::vec2(84., 36.),
                                            Some(egui::Color32::from_rgb(23, 83, 86)),
                                        )
                                        .clicked()
                                        {
                                            open_world(&mut pending, &mut next, &f.path);
                                        }
                                        ui.add_space(6.);
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(&f.name).strong().size(16.),
                                            );
                                            ui.horizontal_wrapped(|ui| {
                                                ui.colored_label(
                                                    c.accent,
                                                    ["", "Manual", "Autosave", "Recovery"][kind],
                                                );
                                                ui.label(format_datetime(f.modified));
                                                ui.label(format!(
                                                    "·  {:.1} MB",
                                                    f.bytes as f64 / 1e6
                                                ));
                                            });
                                        });
                                    });
                                });
                        });
                    }
                    if shown == 0 {
                        ui.label(if list.files.is_empty() {
                            "No saved oceans yet. Press F5 in a world for a quick save."
                        } else {
                            "No matches. Try another name or filter."
                        });
                    }
                });
            });
        });
    });
}

#[test]
fn survey_draws_all_sizes_and_layers_without_committing_draft() {
    let ctx = egui::Context::default();
    let mut settings = Settings::default();
    let mut draft = WorldGenState {
        seed_str: "4242".into(),
        ..default()
    };
    let mut next = NextState::default();
    let mut scenario = default();
    let mut survey = Survey::default();
    for (size, map) in [
        WorldSizePreset::Small,
        WorldSizePreset::Medium,
        WorldSizePreset::Large,
    ]
    .into_iter()
    .flat_map(|size| MAPS.map(|m| (size, m.0)))
    {
        survey.size = size;
        survey.map = map;
        for layer in 0..4 {
            survey.layer = layer;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                ..default()
            };
            let output = ctx.run(input, |ctx| {
                theme::apply_theme(ctx);
                draw_survey(
                    ctx,
                    &mut next,
                    &mut draft,
                    &mut settings,
                    &mut survey,
                    &mut scenario,
                    &mut default(),
                    &mut default(),
                    &mut default(),
                    &mut default(),
                );
            });
            assert!(!output.shapes.is_empty());
            let preview = survey.preview.as_ref().unwrap();
            assert_eq!(
                (preview.0, preview.1, preview.2, preview.3),
                (map, 4242, size.dims(map).1, layer)
            );
            let (w, h) = size.dims(map);
            assert_eq!(preview.5.size(), [w, h]);
        }
    }
    assert_eq!(
        settings.simulation.seed,
        Settings::default().simulation.seed
    );
    assert_eq!(settings.simulation.world_tiles_width, 120);
}

/// Presses "Create ocean" on the drawn screen, as a player would.
#[test]
fn a_new_ocean_gets_the_rules_that_the_screen_shows() {
    let create = |mut survey: Survey| {
        let ctx = egui::Context::default();
        let mut draft = WorldGenState {
            seed_str: "4242".into(),
            ..default()
        };
        let (mut settings, mut next) = (Settings::default(), NextState::default());
        let (mut energy, mut living) = (default(), default());
        let mut at = egui::Pos2::ZERO;
        let mut told = 0;
        for frame in 0..10 {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: default(),
            };
            let events = match frame {
                3 => vec![egui::Event::PointerMoved(at)],
                4 => vec![button(true)],
                5 => vec![button(false)],
                _ => vec![],
            };
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 1000.));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..default()
            };
            let output = ctx.run(input, |ctx| {
                draw_survey(
                    ctx,
                    &mut next,
                    &mut draft,
                    &mut settings,
                    &mut survey,
                    &mut default(),
                    &mut default(),
                    &mut energy,
                    &mut default(),
                    &mut living,
                );
            });
            for shape in output.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    match text.galley.text() {
                        "Create ocean" => at = text.visual_bounding_rect().center(),
                        "Letting the water settle" => {
                            // Seen while the game still waits, or it never is.
                            told += 1;
                            assert!(told > 3 || matches!(next, NextState::Unchanged));
                        }
                        _ => {}
                    }
                }
            }
        }
        assert!(matches!(next, NextState::Pending(AppState::InGame)));
        assert_eq!(told, if settings.simulation.plankton { 4 } else { 0 });
        assert_eq!(settings.simulation.seed, 4242);
        let sim = settings.simulation;
        (
            [sim.plankton, sim.minerals, living.rooting, living.clinging],
            energy.barred,
            energy.warmth,
        )
    };
    assert_eq!(create(Survey::default()), ([true; 4], 1.0, true));
    // Each of the four can still be left out, with what cannot do without it.
    let without = |change: fn(&mut Survey)| {
        let mut survey = Survey::default();
        change(&mut survey);
        create(survey)
    };
    let no_plankton = without(|s| s.plankton = false);
    assert_eq!(no_plankton, ([false, false, true, true], 0.0, true));
    let chambers = without(|s| {
        s.map = Map::Chambers;
        s.suit_map();
    });
    assert_eq!(chambers, ([false; 4], 0.0, false));
    let back = without(|s| {
        s.map = Map::Chambers;
        s.suit_map();
        s.map = Map::FirstSea(Shape::Terraces);
        s.suit_map();
    });
    assert_eq!(back, ([true; 4], 1.0, true));
    let no_cells = without(|s| s.microbes = false);
    assert_eq!(no_cells, ([true, false, false, false], 1.0, true));
}

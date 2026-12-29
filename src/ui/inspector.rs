//! egui Inspector docked in the LeftPanel (P4-6).
//!
//! Shows the selected creature/microbe/food: species header, vitals bars,
//! diet, body plan preview, brain structure, traits, lineage, plus Follow/Pin
//! buttons. Replaces the floating creature info windows.

#![allow(dead_code, clippy::type_complexity)]

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::analytics::AnalyticsData;
use crate::charts::{
    ChartTab, SelectedSpecies, draw_creature_preview, draw_neat_network, draw_neural_network,
    stat_bar,
};
use crate::components::*;
use crate::creature_ai::{NeuralOutputs, motor};
use crate::creature_inspect::{FollowSelected, NeuralNetData, SelectedCreature, SelectedFood};
use crate::genome::{SpeciesId, derive_diet, genetic_complexity};
use crate::lineage::Lineage;
use crate::ui::icons::{self, Icon};
use crate::ui::layout::UiLayout;
use crate::ui::theme;

/// Muscle tension below which an animal only drifts.
const SLACK: f64 = 0.1;

/// The living animal closest to a dead one: a child, then a sibling, then the
/// member of the family nearest in generation.
fn relative(dead: Lineage, living: impl Iterator<Item = (Entity, Lineage)>) -> Option<Entity> {
    let near = |l: &Lineage| {
        let close = if l.parent == dead.id {
            0
        } else if dead.parent != 0 && l.parent == dead.parent {
            1
        } else {
            2
        };
        (close, l.generation.abs_diff(dead.generation), l.id)
    };
    living
        .filter(|(_, l)| l.root == dead.root)
        .min_by_key(|(_, l)| near(l))
        .map(|(e, _)| e)
}

/// Render the Inspector into the egui LeftPanel.
#[allow(clippy::too_many_arguments)]
pub fn inspector_panel_system(
    mut ctx: EguiContexts,
    mut layout: ResMut<UiLayout>,
    mut selected_creature: ResMut<SelectedCreature>,
    selected_food: Res<SelectedFood>,
    mut analytics: ResMut<AnalyticsData>,
    nn_data: Res<NeuralNetData>,
    creature_query: Query<
        (
            &Energy,
            &Health,
            &Age,
            &CreaturePhenotype,
            &CreatureBodyPlan,
            &SpeciesId,
            &CreatureBrain,
            &CreatureGenome,
            &Lineage,
            Option<&JuvenileState>,
            Option<(&crate::jointed::JointedBody, &NeuralOutputs)>,
        ),
        With<Creature>,
    >,
    members: Query<(Entity, &Lineage), With<Creature>>,
    microbe_query: Query<
        (
            &Energy,
            &Position,
            &MicrobeType,
            Option<&crate::microbes::Cell>,
        ),
        With<Microbe>,
    >,
    food_query: Query<(&FoodBud, &Position), With<FoodBud>>,
    plant_query: Query<(&PlantPhenotype, &Position, &PlantSpecies, &PlantGrowth), With<Plant>>,
    mut follow: ResMut<FollowSelected>,
    mut chart_tab: ResMut<ChartTab>,
    mut selected_species: ResMut<SelectedSpecies>,
    mut carry: Option<ResMut<crate::ui::carry::CarryTool>>,
    (mut prev_selection, mut last_seen): (
        Local<(Option<Entity>, Option<Entity>)>,
        Local<Option<(Entity, Lineage)>>,
    ),
) {
    // Auto-open the panel when a new selection is made.
    if selected_creature.0.is_some() && selected_creature.0 != prev_selection.0 {
        layout.left_panel_open = true;
    }
    if selected_food.0.is_some() && selected_food.0 != prev_selection.1 {
        layout.left_panel_open = true;
    }
    // Auto-close when a selection is cleared (click on empty space).
    let had_selection = prev_selection.0.is_some() || prev_selection.1.is_some();
    let has_selection = selected_creature.0.is_some() || selected_food.0.is_some();
    if had_selection && !has_selection {
        layout.left_panel_open = false;
    }
    *prev_selection = (selected_creature.0, selected_food.0);

    if !layout.left_panel_open {
        return;
    }
    let Ok(ctx) = ctx.ctx_mut() else {
        return;
    };

    egui::SidePanel::left("inspector_panel")
        .resizable(true)
        .default_width(280.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Inspector");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text("Close Inspector")
                        .clicked()
                    {
                        layout.left_panel_open = false;
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                // ── Selected creature / microbe ──
                if let Some(entity) = selected_creature.0 {
                    if let Ok((
                        energy,
                        health,
                        age,
                        phenotype,
                        body_plan,
                        species_id,
                        brain,
                        genome,
                        line,
                        juvenile,
                        jointed,
                    )) = creature_query.get(entity)
                    {
                        *last_seen = Some((entity, *line));
                        if line.id != 0 {
                            ui.horizontal(|ui| {
                                crate::ui::markers::dot(ui, line.root);
                                ui.strong(format!(
                                    "{} family · Generation {} · #{}",
                                    crate::lineage::name(line.root),
                                    line.generation,
                                    line.id
                                ));
                            });
                            if line.parent != 0 {
                                ui.label(if line.mate == 0 {
                                    format!("Parent #{}", line.parent)
                                } else {
                                    format!("Parents #{} and #{}", line.parent, line.mate)
                                });
                            }
                            if ui
                                .button(if analytics.families.pinned == Some(line.root) {
                                    "Unpin family"
                                } else {
                                    "Pin family"
                                })
                                .clicked()
                            {
                                analytics.families.toggle(line.root);
                                layout.right_panel_open = true;
                                layout.right_tab = crate::ui::layout::RightTab::Families;
                            }
                            if let Some(tool) = carry.as_mut().filter(|_| jointed.is_some()) {
                                let price = analytics.discoveries.journey_price();
                                let label = match tool.leader {
                                    Some(_) => "Stop".to_string(),
                                    None => format!("Carry elsewhere · {price} points"),
                                };
                                if ui
                                    .button(label)
                                    .on_hover_text("Take this animal and up to five relatives near it to open water that you click. Their genes stay as they are, and what lives there decides the rest. Each journey costs more than the last.")
                                    .clicked()
                                {
                                    tool.leader = match tool.leader {
                                        Some(_) => None,
                                        None => Some(entity),
                                    };
                                }
                            }
                        }
                        draw_creature(
                            ui,
                            energy,
                            health,
                            age,
                            phenotype,
                            body_plan,
                            species_id,
                            brain,
                            genome,
                            juvenile,
                            jointed,
                            &analytics,
                            &nn_data,
                            &mut follow,
                            &mut layout,
                            &mut chart_tab,
                            &mut selected_species,
                        );
                        return;
                    }
                    if let Ok((energy, pos, microbe_type, cell)) = microbe_query.get(entity) {
                        draw_microbe(ui, energy, pos, microbe_type, cell);
                        return;
                    }
                    let lost = last_seen.filter(|l| l.0 == entity && l.1.id != 0);
                    let Some((_, line)) = lost else {
                        ui.label("Selected entity is gone.");
                        return;
                    };
                    let family = crate::lineage::name(line.root);
                    ui.strong(format!("{family} family · Generation {}", line.generation));
                    ui.label("This animal is dead.");
                    let living = members.iter().map(|(e, l)| (e, *l));
                    match relative(line, living) {
                        Some(kin) => {
                            if ui.button("Go to its closest living relative").clicked() {
                                selected_creature.0 = Some(kin);
                                follow.0 = true;
                            }
                        }
                        None => _ = ui.label("None of its family is left."),
                    }
                    return;
                }

                // ── Selected food ──
                if let Some(entity) = selected_food.0 {
                    if let Ok((bud, pos)) = food_query.get(entity) {
                        draw_food(ui, bud, pos);
                        return;
                    }
                    if let Ok((phenotype, pos, species, growth)) = plant_query.get(entity) {
                        draw_plant(ui, phenotype, pos, species, growth);
                        return;
                    }
                    ui.label("Selected food is gone.");
                    return;
                }

                ui.label(
                    egui::RichText::new("Click a creature, microbe, food, or plant to inspect it.")
                        .color(theme::ThemeColors::load().muted)
                        .size(12.0),
                );
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_creature(
    ui: &mut egui::Ui,
    energy: &Energy,
    health: &Health,
    age: &Age,
    phenotype: &CreaturePhenotype,
    body_plan: &CreatureBodyPlan,
    species_id: &SpeciesId,
    brain: &CreatureBrain,
    genome: &CreatureGenome,
    juvenile: Option<&JuvenileState>,
    swimmer: Option<(&crate::jointed::JointedBody, &NeuralOutputs)>,
    analytics: &AnalyticsData,
    nn_data: &NeuralNetData,
    follow: &mut FollowSelected,
    layout: &mut UiLayout,
    chart_tab: &mut ChartTab,
    selected_species: &mut SelectedSpecies,
) {
    let colors = theme::ThemeColors::load();
    let ph = &phenotype.0;
    let bp = &body_plan.0;

    // ── Header: species swatch + name/id + brain badge ──
    ui.horizontal(|ui| {
        let species_name = analytics
            .genealogy
            .get(*species_id)
            .map(|n| n.latin_name.as_str())
            .unwrap_or("Unknown species");
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        let swatch = {
            let c = crate::components::pigment(ph.color).to_srgba();
            egui::Color32::from_rgb(
                (c.red * 255.) as u8,
                (c.green * 255.) as u8,
                (c.blue * 255.) as u8,
            )
        };
        ui.painter().rect_filled(rect, 2.0, swatch);
        if ui
            .link(species_name)
            .on_hover_text("Open species genealogy")
            .clicked()
        {
            selected_species.0 = Some(*species_id);
            *chart_tab = ChartTab::Genealogy;
            layout.right_tab = crate::ui::layout::RightTab::Analytics;
            layout.right_panel_open = true;
        }
        ui.label(
            egui::RichText::new(match brain {
                CreatureBrain::Fixed(_) => "Fixed",
                CreatureBrain::Neat(_) => "NEAT",
            })
            .color(colors.warning)
            .size(11.0),
        );
    });
    ui.add_space(4.0);

    // Body plan mini-preview
    let (rect, _) = ui.allocate_exact_size(egui::vec2(240.0, 110.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, egui::Color32::from_rgb(10, 14, 18));
    if let Some((body, _)) = swimmer {
        crate::jointed::draw_portrait(ui.painter(), rect.shrink(6.0), body, ph);
    } else {
        draw_creature_preview(
            ui,
            rect,
            {
                let c = crate::components::pigment(ph.color).to_srgba();
                egui::Color32::from_rgb(
                    (c.red * 255.) as u8,
                    (c.green * 255.) as u8,
                    (c.blue * 255.) as u8,
                )
            },
            bp,
            ph.eye_count,
        );
    }
    ui.add_space(4.0);

    // ── Vitals ──
    theme::icon_header(ui, Icon::Heart, "Vitals");
    stat_bar(
        ui,
        "Energy",
        energy.current,
        0.0,
        energy.max * 2.0,
        egui::Color32::from_rgb(50, 180, 80),
    );
    stat_bar(
        ui,
        "Health",
        health.current,
        0.0,
        health.max,
        egui::Color32::from_rgb(220, 60, 60),
    );
    stat_row(ui, "Age", &format!("{:.0}s", age.0));
    let maturity = juvenile
        .map(|j| (j.elapsed / j.period.max(f32::EPSILON)).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    stat_row(ui, "Maturity", &format!("{:.0}%", maturity * 100.0));
    if let Some((_, outputs)) = swimmer {
        let pull = |side: usize| crate::jointed::tension(outputs.values[side]);
        let pull = pull(motor::LEFT).max(pull(motor::RIGHT));
        let manner = if pull < SLACK { "drifting" } else { "swimming" };
        stat_row(ui, "Muscles", &format!("{:.0}% · {manner}", pull * 100.0));
        if pull < SLACK {
            ui.weak("It keeps its muscles slack and lets the water carry it, which costs next to nothing.");
        }
    }
    ui.add_space(4.0);

    // ── Diet / lineage ──
    theme::icon_header(ui, Icon::Genome, "Genome");
    stat_row(ui, "Diet", &format!("{:?}", derive_diet(ph.food_mask)));
    stat_row(
        ui,
        "Gen. complexity",
        &format!("{:.1}", genetic_complexity(ph, bp)),
    );
    let pop = analytics
        .species_population
        .get(species_id)
        .copied()
        .unwrap_or(0);
    stat_row(ui, "Species pop.", &pop.to_string());
    ui.add_space(4.0);

    // ── Follow / Pin ──
    ui.horizontal(|ui| {
        let follow_label = if follow.0 {
            "Unfollow (F)"
        } else {
            "Follow (F)"
        };
        if icons::button(ui, Icon::Follow, follow_label, follow_label, follow.0).clicked() {
            follow.0 = !follow.0;
        }
    });
    // ── Genome hex strip ──
    ui.collapsing("Raw genome bytes", |ui| {
        egui::Grid::new("genome_hex")
            .num_columns(8)
            .min_col_width(16.)
            .show(ui, |ui| {
                for (i, b) in genome.0.bytes.iter().enumerate() {
                    let label = ui.label(
                        egui::RichText::new(format!("{:02x}", b))
                            .family(egui::FontFamily::Monospace)
                            .size(9.0)
                            .color(colors.text),
                    );
                    label.on_hover_text(format!("byte {} = {} (0x{:02x})", i, b, b));
                    if i % 8 == 7 {
                        ui.end_row();
                    }
                }
            });
    });
    ui.add_space(4.0);

    // ── Traits ──
    theme::icon_header(ui, Icon::Traits, "Traits");
    stat_bar(
        ui,
        "Speed",
        ph.speed,
        0.5,
        2.0,
        egui::Color32::from_rgb(50, 180, 80),
    );
    stat_bar(
        ui,
        "Size",
        ph.size,
        0.3,
        2.5,
        egui::Color32::from_rgb(50, 180, 80),
    );
    stat_bar(
        ui,
        "Metabolism",
        ph.metabolism,
        0.5,
        5.0,
        egui::Color32::from_rgb(50, 180, 80),
    );
    stat_bar(
        ui,
        "Thermal pref",
        ph.thermal_pref,
        0.0,
        40.0,
        egui::Color32::from_rgb(50, 180, 80),
    );
    ui.add_space(4.0);

    // ── Brain graph (from NeuralNetData snapshot) ──
    theme::icon_header(ui, Icon::Brain, "Brain");
    draw_brain_stats(ui, brain, nn_data);
    if nn_data.valid {
        if let Some(ref g) = nn_data.neat_genome {
            let values = nn_data.neat_values.as_deref().unwrap_or(&[]);
            draw_neat_network(ui, g, values);
        } else {
            draw_neural_network(ui, &nn_data.activations, nn_data.brain.as_ref());
        }
    } else {
        ui.label(
            egui::RichText::new("No neural data")
                .color(colors.muted)
                .size(11.0),
        );
    }
    ui.add_space(4.0);
}

fn draw_brain_stats(ui: &mut egui::Ui, brain: &CreatureBrain, nn_data: &NeuralNetData) {
    // Count nonzero activations in the same sample shown by the graph.
    // A missing sample is different from a completely silent network.
    let (hidden, active) = match brain {
        CreatureBrain::Fixed(b) => {
            let h1 = b.size.h1_count();
            let h2 = b.size.h2_count();
            stat_row(ui, "Fixed network", b.size.name());
            stat_row(ui, "Hidden layers", &format!("{h1} + {h2}"));
            let active = (nn_data.valid
                && nn_data
                    .brain
                    .as_ref()
                    .is_some_and(|sample| sample.size == b.size))
            .then(|| {
                let sample = &nn_data.activations;
                sample.hidden1[..h1]
                    .iter()
                    .chain(&sample.hidden2[..h2])
                    .filter(|&&v| v != 0.0)
                    .count()
            });
            (h1 + h2, active)
        }
        CreatureBrain::Neat(g) => {
            let mut enabled = 0;
            let mut recurrent = 0;
            let mut plastic = 0;
            for link in g.connections().iter().filter(|link| link.enabled) {
                enabled += 1;
                recurrent += usize::from(link.recurrent);
                plastic += usize::from(link.plasticity != 0.0);
            }
            stat_row(
                ui,
                "Enabled links",
                &format!("{enabled} / {}", g.connection_count()),
            );
            stat_row(ui, "Recurrent links", &recurrent.to_string());
            stat_row(ui, "Plastic synapses", &plastic.to_string());
            let active = nn_data
                .neat_values
                .as_deref()
                .filter(|values| nn_data.valid && values.len() == g.node_count())
                .map(|values| {
                    g.nodes()
                        .iter()
                        .zip(values)
                        .filter(|(node, value)| {
                            node.kind == crate::neat::NodeKind::Hidden && **value != 0.0
                        })
                        .count()
                });
            (g.hidden_node_count(), active)
        }
    };
    if let Some(active) = active {
        stat_row(ui, "Active hidden", &format!("{active} / {hidden}"));
    } else {
        stat_row(ui, "Hidden neurons", &hidden.to_string());
    }
    stat_row(
        ui,
        "Memory (latches)",
        &brain.latch_neuron_count().to_string(),
    );
}

fn draw_microbe(
    ui: &mut egui::Ui,
    energy: &Energy,
    pos: &Position,
    microbe_type: &MicrobeType,
    cell: Option<&crate::microbes::Cell>,
) {
    let (type_name, type_desc) = match microbe_type {
        MicrobeType::Nutrient => (
            "Nutrient (Chemotroph)",
            "Absorbs dissolved nutrients from the tile",
        ),
        MicrobeType::Photosynthetic => (
            "Photosynthetic (Phototroph)",
            "Gains energy from light via photosynthesis",
        ),
    };
    theme::section_header(ui, type_name);
    ui.label(type_desc);
    stat_row(ui, "Position", &format!("({:.0}, {:.0})", pos.0.x, pos.0.y));
    stat_bar(
        ui,
        "Energy",
        energy.current,
        0.0,
        energy.max,
        egui::Color32::from_rgb(50, 180, 80),
    );
    if let Some(cell) = cell {
        let build = cell.genes.build();
        stat_row(ui, "Generation", &cell.generation.to_string());
        stat_row(ui, "Family", &format!("#{}", cell.root));
        ui.label("Share of its budget spent on");
        for (part, share) in [
            ("Catching light", build.light),
            ("Absorbing nutrients", build.uptake),
            ("Swimming", build.motor),
            ("Sensing", build.sense),
        ] {
            stat_row(ui, part, &format!("{:.0}%", share * 100.0));
        }
        stat_row(ui, "Divides at", &format!("{:.0} energy", build.divide));
        if build.stick > 0.0 {
            let chance = format!("{:.0}% of the time", build.stick * 100.0);
            stat_row(ui, "Daughters stay", &chance);
        }
        if cell.colony != 0 {
            stat_row(ui, "Colony", &format!("#{}", cell.colony));
        }
    }
}

fn draw_food(ui: &mut egui::Ui, bud: &FoodBud, pos: &Position) {
    let kind = if bud.is_meat { "Meat" } else { "Plant" };
    let state = if bud.is_meat && bud.growth_rate == 0.0 {
        "Decaying (will despawn)"
    } else if bud.growth_rate > 0.0 {
        "Regrowing"
    } else {
        "Static"
    };
    theme::section_header(ui, &format!("{} Food", kind));
    stat_row(ui, "Position", &format!("({:.0}, {:.0})", pos.0.x, pos.0.y));
    stat_row(
        ui,
        "Remaining",
        &format!("{:.1} / {:.1}", bud.remaining, bud.max_energy),
    );
    stat_row(
        ui,
        "Saturation",
        &format!("{:.0}%", bud.remaining / bud.max_energy * 100.0),
    );
    stat_row(ui, "State", state);
    stat_row(ui, "Base size", &format!("{:.1}", bud.base_size));
}

fn draw_plant(
    ui: &mut egui::Ui,
    phenotype: &PlantPhenotype,
    pos: &Position,
    species: &PlantSpecies,
    growth: &PlantGrowth,
) {
    let p = &phenotype.0;
    theme::section_header(ui, &format!("{:?}", species));
    stat_row(ui, "Position", &format!("({:.0}, {:.0})", pos.0.x, pos.0.y));
    stat_row(
        ui,
        "Age",
        &format!("{:.0}s / {:.0}s max", growth.age, p.max_age),
    );
    stat_row(
        ui,
        "Stems",
        &format!("{} / {}", growth.stem_count, growth.max_stems),
    );
    stat_row(
        ui,
        "Depth",
        &format!("{} / {}", growth.current_depth, growth.max_depth),
    );
    stat_row(ui, "Growth x", &format!("{:.2}", growth.growth_multiplier));
    ui.add_space(4.0);
    theme::section_header(ui, "Energy Sources");
    stat_bar(
        ui,
        "Photosynthesis",
        p.photosynthesis_efficiency,
        0.0,
        1.0,
        egui::Color32::from_rgb(80, 200, 80),
    );
    stat_bar(
        ui,
        "Chemosynthesis",
        p.chemosynthesis_efficiency,
        0.0,
        1.0,
        egui::Color32::from_rgb(200, 140, 40),
    );
    stat_bar(
        ui,
        "Bioluminescence",
        p.bioluminescence,
        0.0,
        1.0,
        egui::Color32::from_rgb(98, 229, 196),
    );
    ui.add_space(4.0);
    theme::section_header(ui, "Reproduction");
    stat_row(ui, "Spore rate", &format!("{:.2}/s", p.spore_emission_rate));
    stat_row(
        ui,
        "Bud energy",
        &format!("{:.0}–{:.0}", p.bud_energy_min, p.bud_energy_max),
    );
    stat_row(ui, "Toxicity", &format!("{:.2}", p.toxicity));
}

/// stat_row wrapper that borrows theme internally (kept for parity with the
/// theme helper, but the inspector uses it heavily).
fn stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    theme::stat_row(ui, label, value);
}

#[test]
fn the_closest_relative_is_a_child_then_a_sibling_then_kin() {
    let line = |id, root, parent, generation| Lineage {
        id,
        root,
        parent,
        mate: 0,
        generation,
    };
    let mut world = World::new();
    let dead = line(5, 1, 2, 3);
    let mut all = vec![
        line(20, 9, 5, 4), // Another family.
        line(21, 1, 8, 3), // Same generation.
        line(22, 1, 2, 3), // Sibling.
        line(23, 1, 5, 4), // Child.
    ];
    let mut found = Vec::new();
    let lived: Vec<_> = all.iter().map(|_| world.spawn_empty().id()).collect();
    let mut living: Vec<_> = lived.into_iter().zip(all.drain(..)).collect();
    while let Some(kin) = relative(dead, living.iter().copied()) {
        let at = living.iter().position(|l| l.0 == kin).unwrap();
        found.push(living.remove(at).1.id);
    }
    assert_eq!(found, [23, 22, 21]);
}

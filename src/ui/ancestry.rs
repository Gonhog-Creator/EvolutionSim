//! A family then and now: its founder beside a living descendant, and what
//! really changed between them.
use crate::{
    analytics::AnalyticsData,
    components::{Creature, CreatureGenome, CreaturePhenotype},
    genome::{Genome, Phenotype},
    jointed::JointedBody,
    lineage::{Family, Lineage},
    state::AppState,
};
use bevy::prelude::*;
use bevy_egui::egui;

/// Living members that a comparison needs. Fewer are a matter of luck.
const ENOUGH: usize = 5;

pub type Members<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Lineage,
        &'static CreatureGenome,
        &'static CreaturePhenotype,
        Option<&'static JointedBody>,
    ),
    With<Creature>,
>;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, remember_founders.run_if(in_state(AppState::InGame)));
}

/// Keep the genes of each founder with its family. Outside the simulation steps,
/// so it cannot change their order.
fn remember_founders(
    mut analytics: ResMut<AnalyticsData>,
    founders: Query<(&Lineage, &CreatureGenome), Added<CreatureGenome>>,
) {
    for (line, genome) in &founders {
        if line.id != line.root {
            continue;
        }
        if let Some(family) = analytics.families.active.get_mut(&line.root)
            && family.first.is_none()
        {
            family.first = Some(genome.0.to_bytes());
        }
    }
}

/// One measured trait. `least` is the smallest difference worth a word.
struct Trait {
    name: &'static str,
    unit: &'static str,
    digits: usize,
    least: f32,
    of: fn(&Phenotype, &Genome) -> f32,
}

const TRAITS: [Trait; 9] = [
    Trait {
        name: "Size",
        unit: "",
        digits: 2,
        least: 0.1,
        of: |p, _| p.size,
    },
    Trait {
        name: "Body links",
        unit: "",
        digits: 0,
        least: 1.0,
        of: |_, g| g.body_links().len() as f32,
    },
    Trait {
        name: "Fins",
        unit: "",
        digits: 0,
        least: 1.0,
        of: |_, g| g.body_links().iter().filter(|l| l.limb.is_some()).count() as f32,
    },
    Trait {
        name: "Eyes",
        unit: "",
        digits: 0,
        least: 1.0,
        of: |p, _| p.eye_count as f32,
    },
    Trait {
        name: "Metabolism",
        unit: "",
        digits: 1,
        least: 0.3,
        of: |p, _| p.metabolism,
    },
    Trait {
        name: "Preferred warmth",
        unit: " °C",
        digits: 0,
        least: 2.0,
        of: |p, _| p.thermal_pref,
    },
    Trait {
        name: "Bite",
        unit: "",
        digits: 1,
        least: 0.2,
        of: |p, _| p.attack_power,
    },
    Trait {
        name: "Share given to each young",
        unit: " %",
        digits: 0,
        least: 3.0,
        of: |p, _| p.maternal_investment * 100.0,
    },
    Trait {
        name: "Growing up takes",
        unit: " s",
        digits: 0,
        least: 5.0,
        of: |p, _| p.maturation_period,
    },
];

/// Traits in which the founder lies outside the middle 80% of its living
/// relatives, with the founder's value and their median, largest change first.
fn changes(first: &Genome, living: &[(&Phenotype, &Genome)]) -> Vec<(&'static Trait, f32, f32)> {
    let founder = first.decode();
    let mut found: Vec<_> = TRAITS
        .iter()
        .filter_map(|t| {
            let then = (t.of)(&founder, first);
            let mut now: Vec<f32> = living.iter().map(|(p, g)| (t.of)(p, g)).collect();
            now.sort_by(f32::total_cmp);
            let at = |share: f32| now[((now.len() - 1) as f32 * share).round() as usize];
            let median = at(0.5);
            let outside = then < at(0.1) || then > at(0.9);
            (outside && (median - then).abs() >= t.least).then_some((t, then, median))
        })
        .collect();
    let weight = |c: &(&Trait, f32, f32)| (c.2 - c.1).abs() / c.0.least;
    found.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    found
}

fn portrait(ui: &mut egui::Ui, title: &str, genome: &Genome, jointed: bool) {
    ui.vertical(|ui| {
        ui.weak(title);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(200., 90.), egui::Sense::hover());
        let dark = egui::Color32::from_rgb(10, 14, 18);
        ui.painter().rect_filled(rect, 4.0, dark);
        let ph = genome.decode();
        if jointed {
            let mut body = JointedBody::new(genome, 0.0);
            body.swim_in_place(20);
            crate::jointed::draw_portrait(ui.painter(), rect.shrink(6.0), &body, &ph);
        }
    });
}

/// The founder of a family that has died out.
pub fn founder(ui: &mut egui::Ui, family: &Family) {
    if let Some(first) = family.first.as_deref().and_then(Genome::from_bytes) {
        portrait(ui, "Founder", &first, !first.links.is_empty());
    }
}

pub fn draw(ui: &mut egui::Ui, root: u64, family: &Family, members: &Members) {
    let Some(first) = family.first.as_deref().and_then(Genome::from_bytes) else {
        return;
    };
    let mine: Vec<_> = members.iter().filter(|m| m.1.root == root).collect();
    let Some(young) = mine.iter().max_by_key(|m| (m.1.generation, m.1.id)) else {
        return;
    };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        portrait(ui, "Founder", &first, young.4.is_some());
        let title = format!("Alive now, generation {}", young.1.generation);
        portrait(ui, &title, &young.2.0, young.4.is_some());
    });
    if mine.len() < ENOUGH {
        ui.weak(format!(
            "{} alive. Too few to say what changed.",
            mine.len()
        ));
        return;
    }
    let living: Vec<_> = mine.iter().map(|m| (&m.3.0, &m.2.0)).collect();
    let changed = changes(&first, &living);
    if changed.is_empty() {
        ui.weak("No clear change since the founder.");
        return;
    }
    egui::Grid::new(("then_and_now", root))
        .num_columns(4)
        .show(ui, |ui| {
            for (t, then, now) in changed {
                let show = |v: f32| format!("{v:.*}{}", t.digits, t.unit);
                ui.label(t.name);
                ui.weak(show(then));
                ui.weak("now");
                ui.strong(show(now));
                ui.end_row();
            }
        });
    ui.weak("Founder, and the middle of its living family.")
        .on_hover_text("Shown only where the founder differs from at least 8 in 10 of its living relatives. Chance alone can cause that in a small family.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn only_a_change_that_most_relatives_share_is_named() {
        let first = Genome::from_rng(&mut StdRng::seed_from_u64(3));
        let same = first.decode();
        let named = |all: &[Phenotype]| -> Vec<_> {
            let living: Vec<_> = all.iter().map(|p| (p, &first)).collect();
            let found = changes(&first, &living);
            found.into_iter().map(|c| (c.0.name, c.1, c.2)).collect()
        };
        let mut all = vec![same; 10];
        assert!(named(&all).is_empty());
        // One odd relative is no trend, and a hair's breadth is no change.
        all[0].size += 1.0;
        all.iter_mut().for_each(|p| p.metabolism += 0.1);
        assert!(named(&all).is_empty());
        all.iter_mut().for_each(|p| p.thermal_pref += 6.0);
        let found = named(&all);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "Preferred warmth");
        assert!((found[0].2 - found[0].1 - 6.0).abs() < 1e-3);
    }

    #[test]
    fn founders_are_remembered_once_and_through_a_save() {
        let mut app = App::new();
        app.init_resource::<AnalyticsData>()
            .add_systems(Update, remember_founders);
        let mut rng = StdRng::seed_from_u64(5);
        let mut genome = Genome::from_rng(&mut rng);
        genome.list_links();
        let child_genes = Genome::from_rng(&mut rng);
        let mut data = app.world_mut().resource_mut::<AnalyticsData>();
        let founder = data.families.imported();
        let child = data.families.child(founder, 0);
        app.world_mut()
            .spawn((founder, CreatureGenome(genome.clone())));
        app.world_mut().spawn((child, CreatureGenome(child_genes)));
        app.update();
        let families = &app.world().resource::<AnalyticsData>().families;
        let text = ron::to_string(families).unwrap();
        let back: crate::lineage::Families = ron::from_str(&text).unwrap();
        let first = back.active[&founder.root].first.clone().unwrap();
        let first = Genome::from_bytes(&first).unwrap();
        assert_eq!(first.to_bytes(), genome.to_bytes());
        assert_eq!(first.body_links().len(), genome.body_links().len());
    }
}

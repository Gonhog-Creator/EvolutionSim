//! Plants that grow out of colonies of cells.
//!
//! An ocean under this rule starts without plants. Seaweeds descend from single
//! cells that stayed together and held on to rock (Butterfield 2000). So a
//! colony that touches rock and makes more food than it eats can settle there
//! as a spore, with all the energy of its cells. `spore_germination_system`
//! then treats it like the spore of any plant. A colony that eats can become an
//! animal instead, see `microbe_system`.

use crate::components::{
    FoodTextures, Microbe, Plant, PlantSpecies, Position, Spore, SporeDispersal, Velocity,
};
use crate::ledger::{Meter, Pool};
use crate::microbes::{BodyGenes, Cell, LivingMicrobes, Luck, ROOT};
use crate::sim::MICROBE_EVOLUTION_RATE;
use crate::state::{SimLog, SimStats};
use crate::world::{WorldGrid, flags::BIOME_PLANT_ZONE};
use bevy::prelude::*;

/// What a colony would grow into on this tile, if it can live there.
fn plant_for(
    grid: &WorldGrid,
    (x, y): (usize, usize),
    genome: &crate::genome::PlantGenome,
    luck: &mut Luck,
) -> Option<PlantSpecies> {
    let tile = grid.tile(x, y);
    if tile.terrain_flags & BIOME_PLANT_ZONE == 0 || !tile.kind.is_water() {
        return None;
    }
    let kinds = tile.biome.plants();
    let kind = *kinds.get((luck.next() * kinds.len() as f32) as usize)?;
    let living = crate::plants::livelihood(&genome.decode(), grid, x, y);
    (living >= crate::plants::LEAST_LIVELIHOOD).then_some(kind)
}

/// Each attached cell gets the chance per second that founds animals.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn rooting_system(
    mut meter: Meter,
    mut commands: Commands,
    (time, settings): (Res<Time>, Res<crate::config::Settings>),
    (grid, textures): (Res<WorldGrid>, Option<Res<FoodTextures>>),
    rule: Option<ResMut<LivingMicrobes>>,
    closed: Option<Res<crate::sim::ClosedFounders>>,
    (stats, mut log): (Res<SimStats>, ResMut<SimLog>),
    cells: Query<
        (
            Entity,
            &Cell,
            &Position,
            &crate::components::Energy,
            &BodyGenes,
        ),
        With<Microbe>,
    >,
    standing: Query<&Position, Or<(With<Plant>, With<Spore>)>>,
    plants: Query<(), With<Plant>>,
) {
    let Some(mut rule) = rule.filter(|r| r.enabled && r.rooting) else {
        return;
    };
    if closed.is_some() {
        return;
    }
    let (width, height) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let chance = MICROBE_EVOLUTION_RATE * time.delta_secs();
    let spacing = width / grid.width as f32 * crate::plants::PLANT_MIN_SPACING_TILES;
    let mut rooted = Vec::new();
    let mut taken: Option<Vec<Vec2>> = None;
    for (_, cell, pos, _, body) in &cells {
        if cell.colony == 0 || rooted.contains(&cell.colony) || !cell.genes.makes_food() {
            continue;
        }
        let mut luck = Luck::new(rule.seed(), cell.id, cell.age, ROOT);
        if luck.next() >= chance {
            continue;
        }
        let (x, y) = grid.world_to_tile(pos.0, width, height);
        let genome = body.plant(&cell.genes, rule.chemistry);
        let Some(kind) = plant_for(&grid, (x, y), &genome, &mut luck) else {
            continue;
        };
        let members: Vec<_> = cells
            .iter()
            .filter(|c| c.1.colony == cell.colony)
            .map(|c| (c.0, c.3.current))
            .collect();
        let energy: f32 = members.iter().map(|m| m.1).sum();
        let taken = taken.get_or_insert_with(|| standing.iter().map(|p| p.0).collect());
        let full = plants.iter().count() + rooted.len() >= crate::plants::PLANT_POPULATION_CAP;
        if members.len() < 2
            || energy < genome.decode().spore_energy
            || full
            || taken.iter().any(|at| at.distance(pos.0) < spacing)
        {
            continue;
        }
        for (member, energy) in members {
            meter.change(Pool::Microbial, "rooted", energy, 0.);
            commands.entity(member).try_despawn();
        }
        meter.change(Pool::Spores, "rooted", 0., energy);
        taken.push(pos.0);
        rooted.push(cell.colony);
        commands.spawn((
            Spore {
                genome,
                age: 0.,
                energy,
            },
            // It lies where it settled from the start.
            SporeDispersal {
                drift_speed: 0.,
                lifetime: 0.,
            },
            kind,
            *pos,
            Velocity(Vec2::ZERO),
            Sprite {
                image: textures
                    .as_ref()
                    .map(|t| t.spore.clone())
                    .unwrap_or_default(),
                color: Color::srgb(0.9, 0.9, 0.6),
                custom_size: Some(Vec2::splat(2.0)),
                ..default()
            },
            Transform::from_translation(pos.0.extend(0.55)),
            DespawnOnExit(crate::state::AppState::InGame),
        ));
        if rule.rooted == 0 {
            log.push(
                stats.elapsed,
                "EVOLUTION: a colony took root, the first plant",
            );
        }
        rule.rooted += 1;
    }
}

/// Attached cells in all, those that make food, of these those beside rock,
/// and those that could live there as a plant. Then the lone cells that make
/// food, the deepest and mean row of the attached that make food, all cells
/// kept in place by rock, and those of them that make food.
#[cfg(test)]
pub(crate) fn chances(world: &mut World) -> [f32; 9] {
    let mut cells = world.query::<(&Cell, &Position, &BodyGenes)>();
    let settings = world.resource::<crate::config::Settings>();
    let (w, h) = (
        settings.simulation.world_width,
        settings.simulation.world_height,
    );
    let grid = world.resource::<WorldGrid>();
    let mut n = [0.; 9];
    for (cell, pos, body) in cells.iter(world) {
        if cell.moored {
            n[7] += 1.;
            n[8] += f32::from(cell.genes.makes_food());
        }
        if cell.colony == 0 {
            n[4] += f32::from(cell.genes.makes_food());
            continue;
        }
        n[0] += 1.;
        if !cell.genes.makes_food() {
            continue;
        }
        n[1] += 1.;
        let (x, y) = grid.world_to_tile(pos.0, w, h);
        n[5] = n[5].max(y as f32);
        n[6] += y as f32;
        if grid.tile(x, y).terrain_flags & BIOME_PLANT_ZONE != 0 {
            n[2] += 1.;
            let plant = body.plant(&cell.genes, false).decode();
            let living = crate::plants::livelihood(&plant, grid, x, y);
            n[3] += f32::from(living >= crate::plants::LEAST_LIVELIHOOD);
        }
    }
    n[6] /= n[1].max(1.);
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::{PG_PHOTO_EFFICIENCY, PG_SPORE_ENERGY};
    use crate::ledger::Ledger;

    /// Two attached cells in bright water beside rock, a minute later. Gives
    /// the cells left, and energy and genes of each spore.
    fn settle(change: impl Fn(&mut World)) -> (usize, Vec<(f32, Vec<u8>)>) {
        let mut app = crate::microbes::tests::chamber(20, 1);
        app.init_resource::<SimLog>();
        crate::ledger::audit_chamber(&mut app);
        let mut at = Vec2::ZERO;
        {
            let mut grid = app.world_mut().resource_mut::<WorldGrid>();
            let (x, y) = (10, 3);
            let tile = grid.tile_mut(x, y);
            tile.kind = crate::world::TileKind::Water;
            tile.terrain_flags |= BIOME_PLANT_ZONE;
            at += Vec2::new(x as f32 + 0.5 - 10., 10. - y as f32 - 0.5) * 20.;
        }
        let mut rule = LivingMicrobes::new(true);
        (rule.colonies, rule.rooting) = (true, true);
        app.insert_resource(rule);
        let genes = crate::microbes::tests::genes(200, 50, 0, 0);
        for id in [1, 2] {
            let cell = crate::microbes::tests::put(&mut app, id, at, 20., genes);
            app.world_mut().get_mut::<Cell>(cell).unwrap().colony = 7;
        }
        change(app.world_mut());
        // Only taking root happens here, the cells stay as they are.
        let mut step = Schedule::default();
        step.add_systems(rooting_system);
        let world = app.world_mut();
        for _ in 0..3600 {
            for mut cell in world.query::<&mut Cell>().iter_mut(world) {
                cell.age += 1;
            }
            world
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
            step.run(world);
        }
        world.resource::<Ledger>().assert_balanced();
        let cells = world.query::<&Cell>().iter(world).count();
        let mut spores = world.query::<&Spore>();
        let spores = spores
            .iter(world)
            .map(|s| (s.energy, s.genome.bytes.clone()));
        (cells, spores.collect())
    }

    #[test]
    fn a_colony_that_makes_food_beside_rock_becomes_one_spore() {
        let (cells, spores) = settle(|_| {});
        assert_eq!((cells, spores.len()), (0, 1));
        let (energy, genes) = &spores[0];
        assert_eq!(*energy, 40.);
        // The genes its cells carried, with their machinery for light.
        assert_eq!(genes[PG_PHOTO_EFFICIENCY], 200);
        let carried = |id| BodyGenes::first(id).1.bytes[PG_SPORE_ENERGY];
        assert!([carried(1), carried(2)].contains(&genes[PG_SPORE_ENERGY]));
    }

    #[test]
    fn other_cells_stay_cells() {
        let cells = |change: fn(&mut Cell)| {
            settle(move |world| {
                for mut cell in world.query::<&mut Cell>().iter_mut(world) {
                    change(&mut cell);
                }
            })
        };
        assert_eq!(cells(|c| c.colony = 0), (2, vec![]), "alone");
        assert_eq!(cells(|c| c.genes.uptake = 250), (2, vec![]), "eats");
        assert_eq!(cells(|c| c.genes.light = 0), (2, vec![]), "no light");
        let open = settle(|world| {
            let mut grid = world.resource_mut::<WorldGrid>();
            grid.tile_mut(10, 3).terrain_flags &= !BIOME_PLANT_ZONE;
        });
        assert_eq!(open, (2, vec![]), "no rock");
        let off = settle(|world| world.resource_mut::<LivingMicrobes>().rooting = false);
        assert_eq!(off, (2, vec![]), "switched off");
        let shut = settle(|world| world.insert_resource(crate::sim::ClosedFounders));
        assert_eq!(shut, (2, vec![]), "no more founders");
    }
}

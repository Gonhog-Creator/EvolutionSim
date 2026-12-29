//! Hunting where bodies are made of tissue.
//!
//! There are no hit points. An animal's health is the flesh it still has. A
//! bite moves flesh from the prey to the hunter, and prey that fits through the
//! mouth goes down whole. Shape decides both: the head sets how wide a mouth
//! can be and the trunk how wide the prey is. Sources and limits are in
//! `docs/research/hunting.md`. Older worlds keep the systems in `sim`.
use bevy::prelude::*;

use crate::analytics::AnalyticsData;
use crate::budget::{Budget, tissue};
use crate::components::*;
use crate::config::Settings;
use crate::creature_ai::NeuralActions;
use crate::genome::{BodyPlan, FoodType, SpeciesId};
use crate::jointed::JointedBody;
use crate::ledger::{
    Meter,
    Pool::{Animal, Nutrient, Tissue},
};
use crate::lineage::Lineage;
use crate::spatial::SpatialHash;
use crate::state::{SimStats, SystemTimings};
use crate::world::WorldGrid;

/// Share of its flesh whose loss kills an animal. An assumption.
pub const LETHAL: f32 = 0.5;
/// Share of its own energy that a body spends on one lunge. A pike's costs
/// 18.6 J/kg (Harper & Blake 1991) and small fish hold about 4 kJ/g.
const LUNGE: f32 = 18.6 / 4.0e6;
/// How far a lunge carries, in body lengths. Pike of 0.38 m strike from 0.087
/// to 0.439 m away, and this is the middle.
const REACH: f32 = 0.7;
/// Volume of half a ball, in cubes of its width: the most one bite can hold.
const BITE: f32 = std::f32::consts::PI / 12.0;
/// How hard the brain has to want a strike.
const RESOLVE: f32 = 0.3;

/// An animal without a jaw closes its mouth over what touches its rim. As a
/// share of the width of its head. An assumption.
const TOUCH: f32 = 0.5;

/// Whether this body can only swallow, and has nothing to bite with.
pub(crate) fn jawless(plan: &BodyPlan) -> bool {
    plan.jaw_size <= 0.05
}

/// Went down whole, so nothing is left to sink.
#[derive(Component)]
pub struct Swallowed;

/// Size and layout of an animal's flesh, in world units.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Build {
    length: f32,
    head: f32,
    /// Width of the thickest part of the trunk.
    girth: f32,
    volume: f32,
}

impl Build {
    fn new(size: f32, growth: &JuvenileState, jointed: Option<&JointedBody>) -> Self {
        // Young animals are smaller by this much in every direction.
        let scale = growth.mature_factor();
        let [length, head, girth, volume] = jointed.map_or_else(
            // An animal without links is as thick as a body of average shape.
            || {
                let unit = 0.6 * (8.0 * size).clamp(4.0, 24.0);
                let [length, width] = [2.6 * unit, 0.3 * unit];
                let round = std::f32::consts::FRAC_PI_4 * width * width;
                [length, width, width, round * length]
            },
            JointedBody::build,
        );
        Self {
            length: length * scale,
            head: head * scale,
            girth: girth * scale,
            volume: volume * scale.powi(3),
        }
    }
}

type Party = (
    &'static Position,
    &'static CreaturePhenotype,
    &'static CreatureBodyPlan,
    &'static JuvenileState,
    &'static NeuralActions,
    &'static SpeciesId,
    &'static mut Energy,
    &'static mut Health,
    &'static mut AttackState,
    &'static DietaryLock,
    &'static Lineage,
    Option<&'static JointedBody>,
);

/// Let every animal that wants to strike, and is ready to, do so.
#[allow(clippy::too_many_arguments)]
pub fn hunting_system(
    (mut meter, budget, living): (Meter, Budget, Option<Res<crate::microbes::LivingMicrobes>>),
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    spatial: Res<SpatialHash>,
    mut grid: ResMut<WorldGrid>,
    (mut stats, mut analytics): (ResMut<SimStats>, ResMut<AnalyticsData>),
    mut timings: ResMut<SystemTimings>,
    mut animals: Query<Party, With<Creature>>,
    mut ready: Local<Vec<Entity>>,
    mut nearby: Local<Vec<Entity>>,
    names: Query<Entity, With<Creature>>,
) {
    if !budget.real() {
        return;
    }
    let swallow = living.is_some_and(|l| l.swallow);
    let begun = std::time::Instant::now();
    ready.clear();
    for name in &names {
        let Ok((_, body, _, _, actions, _, energy, health, mut state, ..)) = animals.get_mut(name)
        else {
            continue;
        };
        state.cooldown_elapsed += time.delta_secs();
        if actions.attack >= RESOLVE
            && state.cooldown_elapsed >= body.0.attack_speed
            && health.current > 0.0
            && energy.current > 0.0
            && energy.current < energy.max * 2.0
        {
            ready.push(name);
        }
    }
    // The hash knows where the middle of a body is. Its end may be nearer.
    let longest = if ready.is_empty() {
        0.0
    } else {
        let lengths = animals.iter().map(|a| a.11.map_or(0.0, |j| j.length()));
        lengths.fold(0.0, f32::max)
    };
    for &hunter in ready.iter() {
        let Some((prey, build, target)) =
            nearest_prey(hunter, (longest, swallow), &animals, &spatial, &mut nearby)
        else {
            continue;
        };
        let Ok([hunter, victim]) = animals.get_many_mut([hunter, prey]) else {
            continue;
        };
        let (_, body, plan, growth, _, _, mut energy, _, mut state, lock, line, _) = hunter;
        let (place, prey_body, _, prey_growth, _, _, mut reserve, mut health, ..) = victim;
        let gentle = swallow && jawless(&plan.0);
        if !gentle {
            let before = energy.current;
            energy.current -= LUNGE * tissue(body.0.size, growth);
            meter.change(Animal, "attack", before, energy.current);
        }

        let eats_flesh = body.0.food_mask & FoodType::Meat.mask() != 0;
        let [_, kept] = budget.bite(lock.efficiency(FoodType::Meat, !eats_flesh), true);
        // As much as the animal can still take in.
        let room = (energy.max * 2.0 - energy.current).max(0.0) / kept;
        let gape = plan.0.mouth_size * build.head;
        let size = prey_body.0.size;
        let flesh = budget.body(size, prey_growth, &health);
        let whole = flesh + reserve.current.max(0.0);
        let fits = target.girth <= gape && whole <= room;
        if gentle && !fits {
            continue;
        }
        state.cooldown_elapsed = 0.0;
        let taken = if fits {
            meter.change(Tissue, "swallowed", flesh, 0.0);
            meter.change(Animal, "swallowed", reserve.current, 0.0);
            reserve.current = 0.0;
            health.current = 0.0;
            commands.entity(prey).insert(Swallowed);
            whole
        } else {
            // The jaw decides how deep the half ball goes.
            let share = BITE * gape.powi(3) * plan.0.jaw_size / target.volume;
            let torn = (share * tissue(size, prey_growth)).min(room);
            let lost = torn / (LETHAL * tissue(size, prey_growth));
            health.current = (health.current - lost * health.max).max(0.0);
            let left = budget.body(size, prey_growth, &health);
            meter.change(Tissue, "bitten", flesh, left);
            flesh - left
        };
        let gained = taken * kept;
        meter.meal(crate::ledger::Pool::Meat, &energy, taken, gained);
        energy.current = (energy.current + gained).min(energy.max * 2.0);
        stats.meat_eaten += gained;
        analytics.families.meal(line.root, gained, 0.0, gained);
        // What is not absorbed feeds the water, as after any other meal.
        let sim = &settings.simulation;
        let (x, y) = grid.world_to_tile(place.0, sim.world_width, sim.world_height);
        let wet = grid.tile(x, y).kind.is_water();
        if wet && !grid.leave_edible(&mut meter, (x, y), "hunter waste", taken - gained) {
            let tile = grid.tile_mut(x, y);
            let before = tile.nutrients;
            let raw = before + (taken - gained) * 0.006;
            tile.nutrients = raw.min(1.0);
            meter.credit(Nutrient, "hunter waste", before, raw, tile.nutrients);
        }
    }
    timings.record("hunting", begun.elapsed());
}

/// The living animal whose skin is nearest to this hunter's mouth, if a lunge
/// reaches it. Animals leave their own kind alone unless they starve.
fn nearest_prey(
    hunter: Entity,
    (longest, swallow): (f32, bool),
    animals: &Query<Party, With<Creature>>,
    spatial: &SpatialHash,
    nearby: &mut Vec<Entity>,
) -> Option<(Entity, Build, Build)> {
    let (pos, body, plan, growth, _, kind, energy, health, .., jointed) =
        animals.get(hunter).ok()?;
    // Something bigger may have been faster this very tick.
    if health.current <= 0.0 {
        return None;
    }
    let build = Build::new(body.0.size, growth, jointed);
    let mouth = pos.0 + jointed.map_or(Vec2::ZERO, JointedBody::mouth);
    let starving = energy.current < energy.max * 0.3;
    // Without a jaw it waits for touch, and only for what fits.
    let (mut reach, gape) = if swallow && jawless(&plan.0) {
        (TOUCH * build.head, plan.0.mouth_size * build.head)
    } else {
        (REACH * build.length, f32::MAX)
    };
    spatial.query_reach_to_vec(mouth, reach + longest, nearby);
    let mut best = None;
    for &other in nearby.iter() {
        if other == hunter {
            continue;
        }
        let Ok((pos, body, _, growth, _, other_kind, _, health, .., jointed)) = animals.get(other)
        else {
            continue;
        };
        if health.current <= 0.0
            || (kind.0 == other_kind.0 && !starving)
            || pos.0.distance_squared(mouth) > (reach + longest).powi(2)
        {
            continue;
        }
        let away = jointed.map_or_else(
            || (pos.0.distance(mouth) - 4.0 * body.0.size).max(0.0),
            |j| j.link_distances(mouth - pos.0).fold(f32::MAX, f32::min),
        );
        let target = Build::new(body.0.size, growth, jointed);
        if away < reach && target.girth <= gape {
            reach = away;
            best = Some((other, target));
        }
    }
    best.map(|(other, target)| (other, build, target))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::budget::{ADULT_TISSUE, FLESH_ABSORBED, RealEnergy};
    use crate::genome::{Genome, Link};
    use crate::ledger::{Ledger, audit_chamber};
    use rand::{SeedableRng, rngs::StdRng};

    /// How often animals could eat each other right now: animals, those whose
    /// brain wants to strike, those with a living one in reach of a lunge, those
    /// where that one would go down whole, and those where all of it holds.
    /// Cells in reach come last. Kinship is ignored.
    pub fn chances(world: &mut World) -> [f64; 6] {
        let mut cells = world.query_filtered::<&Position, With<crate::microbes::Cell>>();
        let cells: Vec<Vec2> = cells.iter(world).map(|p| p.0).collect();
        let mut animals = world.query_filtered::<Party, With<Creature>>();
        let all: Vec<_> = animals
            .iter(world)
            .map(|a| {
                let me = (a.0.0, a.1.0.size, a.2.0.mouth_size, *a.3, a.4.attack);
                (me, a.11.cloned())
            })
            .collect();
        let mut sum = [0.0; 6];
        for (i, (me, jointed)) in all.iter().enumerate() {
            let build = Build::new(me.1, &me.3, jointed.as_ref());
            let mouth = me.0 + jointed.as_ref().map_or(Vec2::ZERO, JointedBody::mouth);
            let reach = REACH * build.length;
            let wants = me.4 >= RESOLVE;
            let (mut near, mut fits) = (false, false);
            for (j, (other, body)) in all.iter().enumerate() {
                let Some(body) = body.as_ref().filter(|_| i != j) else {
                    continue;
                };
                let away = body
                    .link_distances(mouth - other.0)
                    .fold(f32::MAX, f32::min);
                if away < reach {
                    near = true;
                    fits |= Build::new(other.1, &other.3, Some(body)).girth <= me.2 * build.head;
                }
            }
            let food = cells.iter().filter(|c| c.distance(mouth) < reach + 1.5);
            let count = food.count() as f64;
            for (sum, add) in sum.iter_mut().zip([
                1.0,
                f64::from(u8::from(wants)),
                f64::from(u8::from(near)),
                f64::from(u8::from(fits)),
                f64::from(u8::from(fits && wants)),
                count,
            ]) {
                *sum += add;
            }
        }
        sum
    }

    /// A control ocean: nobody strikes, and nothing else changes.
    pub fn keep_the_peace(app: &mut App) {
        fn calm(mut animals: Query<&mut NeuralActions, With<Creature>>) {
            for mut actions in &mut animals {
                actions.attack = 0.0;
            }
        }
        app.add_systems(
            FixedUpdate,
            calm.after(crate::creature_ai::motor_system)
                .before(crate::sim::attack_system)
                .in_set(crate::sim::OceanPhase::Animals),
        );
    }

    fn adult() -> JuvenileState {
        JuvenileState {
            elapsed: 10.0,
            period: 10.0,
        }
    }

    /// Trunk of equal links, `length` and `width` each.
    fn genome(count: usize, length: f64, width: f64) -> Genome {
        let mut genome = Genome::from_rng(&mut StdRng::seed_from_u64(3));
        let link = Link {
            length,
            width,
            fin: 0.0,
            limb: None,
            ..genome.body_links()[0]
        };
        genome.links = vec![link.encode(); count];
        genome
    }

    /// A hunter at the origin and prey right in front of its mouth.
    fn chamber(sizes: [f32; 2]) -> (App, [Entity; 2]) {
        let mut app = App::new();
        app.insert_resource(RealEnergy::new(true))
            .insert_resource(WorldGrid::new(120, 120))
            .insert_resource(Time::<()>::default())
            .insert_resource(SpatialHash::new(100.0))
            .init_resource::<Settings>()
            .init_resource::<SimStats>()
            .init_resource::<crate::state::SimLog>()
            .init_resource::<crate::analytics::AnalyticsData>()
            .init_resource::<SystemTimings>()
            .add_systems(
                Update,
                (
                    crate::sim::health_regen_system,
                    hunting_system,
                    crate::sim::death_system,
                )
                    .chain(),
            );
        audit_chamber(&mut app);
        let ids = [0, 1].map(|i| {
            let genome = genome(3, 1.0, 1.0);
            let mut rng = StdRng::seed_from_u64(3);
            let kind = Some(SpeciesId(i as u64));
            let mut animal = CreatureBundle::new(Vec2::ZERO, genome.clone(), &mut rng, kind, 30.0);
            animal.phenotype.0.size = sizes[i];
            animal.phenotype.0.attack_speed = 0.5;
            animal.phenotype.0.regeneration = 0.0;
            animal.phenotype.0.food_mask = FoodType::Meat.mask();
            animal.body_plan.0.mouth_size = 1.0;
            animal.body_plan.0.jaw_size = 1.0;
            animal.juvenile = adult();
            animal.dietary_lock.dominant_type = None;
            let mut data = app.world_mut().resource_mut::<AnalyticsData>();
            animal.lineage = data.families.imported();
            animal.neural_actions.attack = if i == 0 { 1.0 } else { 0.0 };
            let mut body = JointedBody::new(&genome, 0.0);
            body.unit = 4.8 * sizes[i];
            animal.position.0 = Vec2::X * body.length() * i as f32;
            let at = animal.position.0;
            let id = app.world_mut().spawn((animal, body)).id();
            app.world_mut().resource_mut::<SpatialHash>().insert(id, at);
            id
        });
        (app, ids)
    }

    fn step(app: &mut App) {
        let tick = std::time::Duration::from_micros(16_667);
        app.world_mut().resource_mut::<Time>().advance_by(tick);
        app.update();
        app.world().resource::<Ledger>().assert_balanced();
    }

    fn energy(app: &App, id: Entity) -> f32 {
        app.world().get::<Energy>(id).unwrap().current
    }

    #[test]
    fn small_prey_goes_down_whole() {
        let (mut app, [hunter, prey]) = chamber([2.0, 0.5]);
        step(&mut app);
        assert!(app.world().get_entity(prey).is_err(), "no carcass is left");
        let eaten = ADULT_TISSUE * 0.5_f32.powf(0.75) + 30.0;
        let gained = energy(&app, hunter) - 30.0;
        assert!((gained - eaten * FLESH_ABSORBED).abs() < 1e-3, "{gained}");
        let family = &app.world().resource::<AnalyticsData>().families.active[&1];
        assert!((family.prey - f64::from(eaten * FLESH_ABSORBED)).abs() < 1e-3);
        assert_eq!((family.hunted(), family.carrion), (1.0, 0.0));
        let stats = app.world().resource::<SimStats>();
        assert_eq!((stats.deaths, stats.combat_deaths), (1, 1));
    }

    /// Without a jaw, only touch and size count, and only under the rule.
    #[test]
    fn a_mouth_without_a_jaw_swallows_what_touches_it_and_fits() {
        // Size of the prey, whether the rule is on, and how far off it lies.
        for (prey_size, rule, gap, eaten) in [
            (0.5, true, 0.0, true),
            (2.5, true, 0.0, false),
            (0.5, true, 4.0, false),
            // Without the rule the same strike is a lunge, which reaches it.
            (0.5, false, 4.0, true),
        ] {
            let (mut app, [hunter, prey]) = chamber([2.0, prey_size]);
            let mut living = crate::microbes::LivingMicrobes::new(true);
            living.swallow = rule;
            app.insert_resource(living);
            app.world_mut()
                .get_mut::<CreatureBodyPlan>(hunter)
                .unwrap()
                .0
                .jaw_size = 0.0;
            // The prey lies ahead, with its tail towards the mouth.
            let ends = [hunter, prey].map(|id| app.world().get::<JointedBody>(id).unwrap());
            let at = ends[0].mouth() + Vec2::X * (0.5 * ends[1].length() + gap);
            app.world_mut().get_mut::<Position>(prey).unwrap().0 = at;
            app.world_mut()
                .resource_mut::<SpatialHash>()
                .insert(prey, at);
            let health = |app: &App| app.world().get::<Health>(prey).map(|h| h.current);
            let before = health(&app);
            step(&mut app);
            let case = format!("{prey_size} {rule} {gap}");
            assert_eq!(app.world().get_entity(prey).is_err(), eaten, "{case}");
            // What stays alive has all its flesh, and nothing was spent on it.
            if !eaten && rule {
                assert_eq!(health(&app), before, "{case}");
                assert_eq!(energy(&app, hunter), 30.0, "{case}");
            }
        }
    }

    /// Only the rule lets a brain act through a mouth that has no jaw.
    #[test]
    fn a_brain_without_a_jaw_strikes_only_under_the_rule() {
        for (rule, jaw, expected) in [(false, 0.0, 0.0), (true, 0.0, 0.8), (true, 0.5, 0.5)] {
            let (mut app, [hunter, _]) = chamber([1.0, 1.0]);
            let mut living = crate::microbes::LivingMicrobes::new(true);
            living.swallow = rule;
            app.insert_resource(living);
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(16));
            let mut animal = app.world_mut().entity_mut(hunter);
            let mut plan = animal.get_mut::<CreatureBodyPlan>().unwrap();
            (plan.0.mouth_size, plan.0.jaw_size) = (0.8, jaw);
            let mut outputs = crate::creature_ai::NeuralOutputs::default();
            outputs.values[crate::creature_ai::motor::ATTACK] = 1.0;
            animal.insert(outputs);
            use bevy::ecs::system::RunSystemOnce;
            app.world_mut()
                .run_system_once(crate::creature_ai::motor_system)
                .unwrap();
            let will = app.world().get::<NeuralActions>(hunter).unwrap().attack;
            assert_eq!(will, expected, "{rule} {jaw}");
        }
    }

    /// Nothing is created or lost between two animals of the same width.
    #[test]
    fn big_prey_loses_flesh_bite_by_bite() {
        let (mut app, [hunter, prey]) = chamber([1.0, 1.0]);
        let mut plan = app.world_mut().get_mut::<CreatureBodyPlan>(hunter);
        plan.as_mut().unwrap().0.mouth_size = 0.9;
        step(&mut app);
        let health = *app.world().get::<Health>(prey).unwrap();
        let share = 1.0 - health.current / health.max;
        let bite = LETHAL * share;
        let body = app.world().get::<JointedBody>(hunter);
        let build = Build::new(1.0, &adult(), body);
        let expected = BITE * (0.9 * build.head).powi(3) / build.volume;
        assert!((bite - expected).abs() < 1e-4, "{bite} {expected}");
        let gained = energy(&app, hunter) - 30.0;
        assert!((gained - bite * ADULT_TISSUE * FLESH_ABSORBED).abs() < 1e-3);
        // The hunter now waits for its next strike.
        step(&mut app);
        assert_eq!(
            app.world().get::<Health>(prey).unwrap().current,
            health.current
        );
        for _ in 0..1200 {
            step(&mut app);
        }
        let dead = app.world().entity(prey);
        assert!(!dead.contains::<Creature>());
        // What kills is the loss of half the flesh. The rest is a carcass.
        let left = dead.get::<FoodBud>().unwrap().remaining;
        assert!((left - 30.0 - ADULT_TISSUE * (1.0 - LETHAL)).abs() < 1e-3);
    }

    #[test]
    fn a_full_hunter_and_a_family_keep_the_peace() {
        for full in [true, false] {
            let (mut app, [hunter, prey]) = chamber([2.0, 0.5]);
            let world = app.world_mut();
            if full {
                let mut energy = world.get_mut::<Energy>(hunter).unwrap();
                energy.current = energy.max * 2.0;
            } else {
                *world.get_mut::<SpeciesId>(prey).unwrap() = SpeciesId(0);
                world.get_mut::<Energy>(hunter).unwrap().current = 60.0;
            }
            let before = energy(&app, hunter);
            step(&mut app);
            assert!(app.world().get::<Creature>(prey).is_some());
            assert_eq!(energy(&app, hunter), before);
        }
    }

    #[test]
    fn a_wound_closes_at_the_price_of_growth() {
        let (mut app, [_, prey]) = chamber([0.5, 1.0]);
        let world = app.world_mut();
        world
            .get_mut::<CreaturePhenotype>(prey)
            .unwrap()
            .0
            .regeneration = 3.0;
        let mut health = world.get_mut::<Health>(prey).unwrap();
        health.current = health.max * 0.9;
        world.get_mut::<Energy>(prey).unwrap().current = 90.0;
        world.get_mut::<NeuralActions>(prey).unwrap().attack = 0.0;
        for actions in world.query::<&mut NeuralActions>().iter_mut(world) {
            actions.into_inner().attack = 0.0;
        }
        for _ in 0..3000 {
            step(&mut app);
        }
        let health = app.world().get::<Health>(prey).unwrap();
        assert_eq!(health.current, health.max);
        let paid = 90.0 - energy(&app, prey);
        assert!(
            (paid - 0.1 * LETHAL * ADULT_TISSUE * 1.25).abs() < 1e-2,
            "{paid}"
        );
    }

    /// The same weight of flesh, drawn out or bunched up.
    #[test]
    fn shape_decides_what_fits_through_a_mouth() {
        let [eel, ball] = [genome(12, 1.0, 0.6), genome(2, 0.6, 1.6)].map(|g| {
            let body = JointedBody::new(&g, 0.0);
            Build::new(1.0, &adult(), Some(&body))
        });
        assert!((eel.volume / ball.volume - 1.0).abs() < 1e-3);
        assert!(eel.girth * 2.0 < ball.girth && eel.length > ball.length * 3.0);
    }

    /// Can a hunt pay? Random adult pairs, a prey that never flees and a hunter
    /// that never misses.
    #[test]
    #[ignore = "measurement"]
    fn hunt_survey() {
        let animal = |i: u64| {
            let genome = Genome::from_rng(&mut StdRng::seed_from_u64(i));
            let body = JointedBody::new(&genome, 0.0);
            let look = genome.decode();
            let build = Build::new(look.size, &adult(), Some(&body));
            (look, genome.build_body_plan(), build)
        };
        println!("hunt,size_ratio,pairs,fits,seconds,gain,upkeep,pays,nibbling_pays");
        let mut groups = std::collections::BTreeMap::<usize, Vec<[f32; 6]>>::new();
        for i in 0..40_000 {
            let ((hunter, plan, mouth), (prey, _, target)) = (animal(2 * i), animal(2 * i + 1));
            if hunter.food_mask & FoodType::Meat.mask() == 0 {
                continue;
            }
            let ratio = hunter.size / prey.size;
            let gape = plan.mouth_size * mouth.head;
            let flesh = ADULT_TISSUE * prey.size.powf(0.75);
            let fits = target.girth <= gape;
            let bite = BITE * gape.powi(3) * plan.jaw_size / target.volume;
            let healing = prey.regeneration / prey.max_health * LETHAL * hunter.attack_speed;
            let [strikes, eaten] = if fits {
                [1.0, flesh]
            } else {
                [(LETHAL / (bite - healing).max(0.0)).ceil(), flesh * LETHAL]
            };
            let seconds = strikes * hunter.attack_speed;
            let upkeep = 0.275 * hunter.size.powf(0.75);
            let cost = upkeep * seconds + strikes * LUNGE * ADULT_TISSUE * hunter.size.powf(0.75);
            let group = [0.5, 1.0, 2.0, 4.0].iter().filter(|r| ratio >= **r).count();
            let gain = eaten * FLESH_ABSORBED;
            let nibble = bite * flesh * FLESH_ABSORBED / hunter.attack_speed;
            groups.entry(group).or_default().push([
                f32::from(u8::from(fits)),
                seconds,
                gain,
                cost,
                f32::from(u8::from(gain > cost)),
                f32::from(u8::from(nibble > upkeep)),
            ]);
        }
        for (group, pairs) in groups {
            let middle = |k: usize| {
                let mut all: Vec<f32> = pairs.iter().map(|p| p[k]).collect();
                all.sort_by(f32::total_cmp);
                all[all.len() / 2]
            };
            let share = |k: usize| pairs.iter().map(|p| p[k]).sum::<f32>() / pairs.len() as f32;
            let name = ["under 0.5", "0.5 to 1", "1 to 2", "2 to 4", "over 4"][group];
            println!(
                "hunt,{name},{},{:.3},{:.0},{:.1},{:.1},{:.3},{:.3}",
                pairs.len(),
                share(0),
                middle(1),
                middle(2),
                middle(3),
                share(4),
                share(5)
            );
        }
    }
}

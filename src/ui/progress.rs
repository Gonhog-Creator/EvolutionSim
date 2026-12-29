//! Tells the player what the ocean has just achieved, when a wall can be paid
//! for, and what opening a water did to it. It reads the ocean and never
//! changes it.
use super::{notifications::Toasts, walls::WallTool};
use crate::{
    analytics::AnalyticsData,
    passages::{Opened, conditions},
    state::AppState,
    world::{DAY_LENGTH, WorldGrid},
};
use bevy::prelude::*;

/// Real seconds between two looks.
const LOOK: f32 = 0.5;
/// Simulated seconds that no two looks lie apart, at any speed. A larger step is
/// another ocean or another save, whose past is no news.
const LEAP: f32 = 60.;

#[derive(Default)]
struct Seen {
    /// Simulated time of the last look. None before the first one.
    at: Option<f32>,
    goals: Vec<String>,
    affordable: bool,
    crashes: u64,
    /// Remembered families that have died out.
    lost: Vec<u64>,
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, announce.run_if(in_state(AppState::InGame)));
}

/// What to say after one look, and the state for the next one.
fn news(seen: &mut Seen, analytics: &AnalyticsData, cheapest: Option<u64>) -> Vec<String> {
    let (found, journal) = (&analytics.discoveries, &analytics.journal);
    let now = journal.latest.map_or(0., |s| s.seconds);
    let quiet = seen.at.is_none_or(|at| !(0.0..LEAP).contains(&(now - at)));
    let done = found.goals(journal).into_iter().filter(|g| g.done);
    let mut say = Vec::new();
    let mut goals = Vec::new();
    for goal in done {
        if !seen.goals.contains(&goal.text) {
            let plural = if goal.points == 1 { "" } else { "s" };
            say.push(format!("+{} point{plural}   {}", goal.points, goal.text));
        }
        goals.push(goal.text);
    }
    let left = found.left(journal);
    let affordable = cheapest.is_some_and(|price| left >= price);
    if affordable && !seen.affordable {
        say.push(format!(
            "{left} points are enough to open a dark water. Press B to choose a wall."
        ));
    }
    let crashes = journal.latest.map_or(0, |s| s.crashes);
    if crashes > seen.crashes {
        say.push("No creatures remain. New ones can still arise from microbes.".into());
    }
    let families = &analytics.families;
    for (id, family) in &families.lost {
        if !seen.lost.contains(id) {
            say.push(family.obituary(*id));
        }
    }
    *seen = Seen {
        at: Some(now),
        goals,
        affordable,
        crashes,
        lost: families.lost.iter().map(|f| f.0).collect(),
    };
    if quiet { Vec::new() } else { say }
}

fn announce(
    time: Res<Time<Real>>,
    (analytics, grid, tool): (Res<AnalyticsData>, Res<WorldGrid>, Res<WallTool>),
    (mut opened, mut gone): (ResMut<Opened>, ResMut<crate::falls::Gone>),
    mut toasts: ResMut<Toasts>,
    (mut seen, mut wait): (Local<Seen>, Local<f32>),
) {
    *wait -= time.delta_secs();
    if *wait > 0. {
        return;
    }
    *wait = LOOK;
    let clock = time.elapsed_secs();
    let price = tool.thinnest.map(|t| analytics.discoveries.price(t));
    let before = seen.at;
    for text in news(&mut seen, &analytics, price) {
        toasts.success(clock, text);
    }
    let now = seen.at.unwrap_or(0.);
    if before.is_some_and(|at| !(0.0..LEAP).contains(&(now - at))) {
        opened.0.clear();
    }
    for eaten in gone.0.drain(..) {
        let (eaten, rest) = (eaten * 100., 100. - eaten * 100.);
        toasts.info(
            clock,
            format!("Nothing is left of the food fall. Animals ate {eaten:.0}% of it, and {rest:.0}% rotted into food for the water."),
        );
    }
    opened.0.retain(|water| {
        let due = now - water.at >= DAY_LENGTH;
        if due {
            let ([warm, air], [warm_now, air_now]) =
                (water.before, conditions(&grid, &water.tiles));
            toasts.info(
                clock,
                format!(
                    "The {}, a day after its wall broke: oxygen went from {air:.1} to {air_now:.1} mg/L and warmth from {warm:.0} to {warm_now:.0} °C.",
                    water.biome.name()
                ),
            );
        }
        !due
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Snapshot;

    fn at(analytics: &mut AnalyticsData, seconds: f32) {
        let latest = analytics
            .journal
            .latest
            .get_or_insert_with(Snapshot::default);
        latest.seconds = seconds;
    }

    #[test]
    fn each_success_is_told_once_and_never_after_loading() {
        let mut a = AnalyticsData::default();
        let mut seen = Seen::default();
        at(&mut a, 1.);
        a.discoveries.steady = 15.;
        assert!(news(&mut seen, &a, Some(16)).is_empty());
        // Enough points for a wall, told once.
        (a.discoveries.steady, _) = (16., at(&mut a, 2.));
        let said = news(&mut seen, &a, Some(16));
        assert!(
            said.len() == 1 && said[0].starts_with("16 points"),
            "{said:?}"
        );
        at(&mut a, 3.);
        assert!(news(&mut seen, &a, Some(16)).is_empty());
        // A goal.
        a.journal.cell_step(crate::journal::CellStep::Meal, 1);
        at(&mut a, 4.);
        let said = news(&mut seen, &a, Some(100));
        assert_eq!(said, ["+3 points   A cell swallowed another"]);
        // The end of a pinned family.
        let pinned = a.families.imported();
        a.families.toggle(pinned.root);
        a.families.death(pinned, 4.);
        at(&mut a, 5.);
        let said = news(&mut seen, &a, Some(100));
        assert!(said.len() == 1 && said[0].contains("died out"), "{said:?}");
        // The same ocean earlier or much later is another save.
        for (step, seconds) in [
            (crate::journal::CellStep::Gas, 1.),
            (crate::journal::CellStep::Light, 900.),
        ] {
            a.journal.cell_step(step, 1);
            at(&mut a, seconds);
            assert!(news(&mut seen, &a, Some(1)).is_empty(), "{seconds}");
        }
    }
}

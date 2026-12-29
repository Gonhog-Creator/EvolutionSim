//! What happened while nobody touched the game. It reads the ocean and never
//! changes it, and nothing here is saved.
use crate::{
    analytics::AnalyticsData,
    creature_inspect::{FollowSelected, SelectedCreature, SelectedFood},
    lineage::{Families, Lineage, name},
    state::AppState,
    world::DAY_LENGTH,
};
use bevy::{
    input::{keyboard::KeyboardInput, mouse::MouseButtonInput, mouse::MouseWheel},
    prelude::*,
    window::CursorMoved,
};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

/// Real seconds without input before the ocean is remembered, and before the
/// player counts as away.
const STILL: f32 = 10.;
const AWAY: f32 = 120.;
/// Lines about successes.
const MOST: usize = 3;

/// The ocean when the player left it.
#[derive(Clone)]
struct Left {
    seconds: f32,
    animals: usize,
    points: u64,
    goals: Vec<String>,
    /// The pinned family, or the largest, and its living members.
    family: Option<(u64, u64)>,
    /// Families numbered above this one began later.
    newest: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    text: String,
    /// A family to go and see.
    family: Option<u64>,
}

#[derive(Resource, Default)]
pub struct Recap {
    idle: f32,
    left: Option<Left>,
    lines: Vec<Line>,
    title: String,
}

impl Recap {
    /// Tell what happened since the player left, if that is long enough ago.
    pub fn come_back(&mut self, analytics: &AnalyticsData) {
        if let Some(left) = self.left.take()
            && let Some((title, lines)) = story(&left, analytics)
        {
            (self.title, self.lines) = (title, lines);
        }
        self.idle = 0.;
    }

    pub fn leave(&mut self, analytics: &AnalyticsData) {
        self.left = Some(Left::now(analytics));
    }
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Recap>()
        .add_systems(OnEnter(AppState::InGame), |mut recap: ResMut<Recap>| {
            *recap = default();
        })
        .add_systems(Update, watch.run_if(in_state(AppState::InGame)))
        .add_systems(
            EguiPrimaryContextPass,
            show.run_if(in_state(AppState::InGame)),
        );
}

fn largest(families: &Families) -> Option<(u64, u64)> {
    let living = families.active.iter().map(|(id, f)| (*id, f.living));
    living.filter(|f| f.1 > 0).max_by_key(|f| f.1)
}

impl Left {
    fn now(analytics: &AnalyticsData) -> Self {
        let (found, journal) = (&analytics.discoveries, &analytics.journal);
        let families = &analytics.families;
        let pinned = families.pinned.and_then(|id| {
            let family = families.active.get(&id)?;
            (family.living > 0).then_some((id, family.living))
        });
        let done = found.goals(journal).into_iter().filter(|g| g.done);
        Self {
            seconds: journal.latest.map_or(0., |s| s.seconds),
            animals: journal.latest.map_or(0, |s| s.population),
            points: found.points(journal),
            goals: done.map(|g| g.text).collect(),
            family: pinned.or_else(|| largest(families)),
            newest: families.active.keys().last().copied().unwrap_or(0),
        }
    }
}

/// The title and up to seven lines, the player's own family first. None if less
/// than a day passed, or if another ocean was loaded.
fn story(left: &Left, analytics: &AnalyticsData) -> Option<(String, Vec<Line>)> {
    let now = Left::now(analytics);
    let days = (now.seconds - left.seconds) / DAY_LENGTH;
    if days < 1. || now.points < left.points {
        return None;
    }
    let mut lines = Vec::new();
    let mut say = |text: String, family| lines.push(Line { text, family });
    let families = &analytics.families;
    if let Some((id, before)) = left.family {
        match families.active.get(&id).map_or(0, |f| f.living) {
            0 => match families.lost.iter().find(|f| f.0 == id) {
                Some((_, family)) => {
                    say(family.obituary(id), None);
                    if let Some((kin, family)) = families.kin(id, family) {
                        let text = format!(
                            "Its line of cells lives on in the {} family, {} living.",
                            name(kin),
                            family.living
                        );
                        say(text, Some(kin));
                    }
                }
                None => say(
                    format!("The {} family died out. It had {before} living.", name(id)),
                    None,
                ),
            },
            living => say(
                format!(
                    "The {} family went from {before} to {living} living.",
                    name(id)
                ),
                Some(id),
            ),
        }
    }
    if let Some((id, living)) = largest(families)
        && left.family.is_none_or(|f| f.0 != id)
    {
        let new = if id > left.newest { ", a new one," } else { "" };
        say(
            format!(
                "The {} family{new} is the largest now with {living} living.",
                name(id)
            ),
            Some(id),
        );
    }
    say(
        format!("Creatures: {} then, {} now.", left.animals, now.animals),
        None,
    );
    let new: Vec<_> = now
        .goals
        .iter()
        .filter(|g| !left.goals.contains(g))
        .collect();
    for goal in new.iter().rev().take(MOST) {
        say(format!("Achieved: {goal}."), None);
    }
    if new.len() > MOST {
        say(
            format!("And {} more, in the Journal.", new.len() - MOST),
            None,
        );
    }
    let earned = now.points - left.points;
    if earned > 0 {
        let points = if earned == 1 { "point" } else { "points" };
        say(format!("{earned} {points} earned."), None);
    }
    Some((format!("{days:.0} days went by"), lines))
}

#[allow(clippy::type_complexity)]
fn watch(
    time: Res<Time<Real>>,
    analytics: Res<AnalyticsData>,
    mut recap: ResMut<Recap>,
    (mut moved, mut keys, mut clicks, mut wheel): (
        MessageReader<CursorMoved>,
        MessageReader<KeyboardInput>,
        MessageReader<MouseButtonInput>,
        MessageReader<MouseWheel>,
    ),
) {
    let input = [
        moved.read().count(),
        keys.read().count(),
        clicks.read().count(),
        wheel.read().count(),
    ];
    if input.iter().sum::<usize>() > 0 {
        if recap.idle >= AWAY {
            recap.come_back(&analytics);
        } else if recap.idle > 0. {
            (recap.idle, recap.left) = (0., None);
        }
        return;
    }
    recap.idle += time.delta_secs();
    if recap.idle >= STILL && recap.left.is_none() {
        recap.leave(&analytics);
    }
}

fn show(
    mut contexts: EguiContexts,
    mut recap: ResMut<Recap>,
    animals: Query<(Entity, &Lineage)>,
    selected: Option<ResMut<SelectedCreature>>,
    food: Option<ResMut<SelectedFood>>,
    follow: Option<ResMut<FollowSelected>>,
) {
    if recap.lines.is_empty() {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let (mut open, mut see) = (true, None);
    egui::Window::new("While you were away")
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0., 0.))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(360.);
            ui.strong(&recap.title);
            ui.add_space(6.);
            for line in &recap.lines {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&line.text);
                    if let Some(id) = line.family
                        && ui.small_button("See it").clicked()
                    {
                        see = Some(id);
                    }
                });
            }
        });
    if let Some(root) = see {
        let mine = animals.iter().filter(|a| a.1.root == root);
        if let Some((animal, _)) = mine.max_by_key(|a| (a.1.generation, a.1.id)) {
            if let Some(mut selected) = selected {
                selected.0 = Some(animal);
            }
            if let Some(mut food) = food {
                food.0 = None;
            }
            if let Some(mut follow) = follow {
                follow.0 = true;
            }
        }
    }
    if !open || see.is_some() {
        recap.lines.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Snapshot;

    fn at(a: &mut AnalyticsData, days: f32, population: usize) {
        let latest = a.journal.latest.get_or_insert_with(Snapshot::default);
        (latest.seconds, latest.population) = (days * DAY_LENGTH, population);
    }

    #[test]
    fn the_story_starts_with_the_players_family_and_tells_what_is_new() {
        let mut a = AnalyticsData::default();
        let mine = a.families.imported();
        let other = a.families.imported();
        a.families.child(other, 0);
        a.families.toggle(mine.root);
        at(&mut a, 1., 3);
        let left = Left::now(&a);
        // A short absence is no story.
        at(&mut a, 1.5, 3);
        assert!(story(&left, &a).is_none());

        a.families.child(mine, 0);
        a.journal.cell_step(crate::journal::CellStep::Meal, 1);
        let new = a.families.imported();
        (0..5).for_each(|_| _ = a.families.child(new, 0));
        at(&mut a, 6., 10);
        let (title, lines) = story(&left, &a).unwrap();
        assert_eq!(title, "5 days went by");
        let text: Vec<_> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            text,
            [
                &format!("The {} family went from 1 to 2 living.", name(mine.root)),
                &format!(
                    "The {} family, a new one, is the largest now with 6 living.",
                    name(new.root)
                ),
                "Creatures: 3 then, 10 now.",
                "Achieved: A cell swallowed another.",
                "3 points earned.",
            ]
        );
        assert_eq!(lines[0].family, Some(mine.root));
        // An earlier save is another story.
        at(&mut a, 0.5, 3);
        assert!(story(&left, &a).is_none());
    }

    #[test]
    fn a_family_that_ended_is_told_without_a_way_to_it() {
        let mut a = AnalyticsData::default();
        let mine = a.families.imported();
        at(&mut a, 0., 1);
        let left = Left::now(&a);
        a.families.death(mine, 5.);
        at(&mut a, 2., 0);
        let (_, lines) = story(&left, &a).unwrap();
        assert_eq!(
            lines[0].text,
            format!("The {} family died out. It had 1 living.", name(mine.root))
        );
        assert_eq!(lines[0].family, None);
    }
}

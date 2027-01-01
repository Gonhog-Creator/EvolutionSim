//! Read-only exports. Use the same starting poses, movement and food accounting
//! as the scored trials, with no draws on the simulation RNG.
use super::*;

fn traits(out: &mut impl Write, minute: u64, d: &Donor) {
    let (bundle, body) = adult(d, Vec2::ZERO, 0., 0.5);
    let p = &bundle.phenotype.0;
    let jaw = bundle.body_plan.0.jaw_size;
    let span = 8. * p.size;
    let reach = (jaw * span).min(span).max(5.);
    let [length, head, width, volume] = body.build();
    let (nodes, edges, latches) = d.brain.metabolic_counts();
    let kind = match &d.brain {
        CreatureBrain::Neat(_) => "neat",
        CreatureBrain::Fixed(_) => "fixed",
    };
    writeln!(out,"{minute},{},{},{},{},{length},{head},{width},{volume},{reach},{},{},{},{},{},{},{},{},{},{kind},{nodes},{edges},{latches}",
        d.line.root,d.line.id,d.line.generation,body.gait.links.len(),p.gape(jaw),body.feeding(),
        p.bite_share(),p.gut_share(),p.metabolism,p.thermal_pref,p.food_mask,
        bundle.energy.max,p.maternal_investment).unwrap();
}

fn packed(values: impl Iterator<Item = f32>) -> String {
    values
        .map(|v| format!("{v:.5}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn frame(out: &mut impl Write, w: &World, e: Entity, cells: &[Entity], tick: u64) {
    let l = w.resource::<Ledger>();
    let actor = w.entity(e);
    let body = actor.get::<JointedBody>().unwrap();
    let line = actor.get::<Lineage>().unwrap();
    let pos = actor.get::<Position>().unwrap().0;
    let reserve = actor.get::<Energy>().unwrap().current;
    let action = actor.get::<NeuralActions>().unwrap().eat;
    if tick != 1 && !tick.is_multiple_of(6) && reserve > 0. {
        return;
    }
    let points = packed(body.joints().iter().flat_map(|p| (pos + *p).to_array()));
    let widths = packed(
        body.gait
            .links
            .iter()
            .map(|l| l.width as f32 * 0.3 * body.unit),
    );
    let source = if cells.is_empty() {
        "plankton"
    } else {
        "cells"
    };
    let plankton = w.resource::<WorldGrid>().plankton.as_ref().unwrap();
    let amounts = packed((0..25).map(|i| {
        if cells.is_empty() {
            let corner = (N - 5) / 2;
            plankton.amount((corner + i / 5) * N + corner + i % 5) * sim::TILE_FORAGE_RATE
        } else {
            w.get::<Energy>(cells[i]).map_or(0., |v| v.current)
        }
    }));
    let credit = |label| {
        l.totals
            .get(&(Pool::Animal, label))
            .copied()
            .unwrap_or_default()
    };
    let paid = credit("microbes")
        + credit("plankton")
        + credit("diet penalty")
        + credit("diet bonus")
        + credit("capacity");
    let work = -credit("muscles");
    let rest = -credit("signal") - credit("metabolism") - credit("fermenting");
    writeln!(
        out,
        "{},{},{source},{tick},{reserve},{action},{paid},{work},{rest},{points},{widths},{amounts}",
        line.root, line.id
    )
    .unwrap();
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn field_guide() {
    let Some(dir) = std::env::var_os("NICHE_SOURCE") else {
        return;
    };
    let mut all = output(
        "traits",
        "minute,root,id,generation,links,length,head,width,volume,reach,gape,pump,bite,gut,metabolism,thermal_pref,food_mask,capacity,investment,brain,nodes,edges,latches",
    );
    let mut shots = output(
        "frames",
        "root,id,source,tick,reserve,action,paid,work,rest,points,widths,amounts",
    );
    let mut app = tank();
    for minute in [50, 60, 70, 80, 90, 100] {
        let donors = read_donors(Path::new(&dir), minute);
        for d in &donors {
            traits(&mut all, minute, d);
        }
        if minute != 70 {
            continue;
        }
        for root in ROOTS {
            // Upper middle ID, independent of behavior and trial scores.
            let group: Vec<_> = donors.iter().filter(|d| d.line.root == root).collect();
            let d = group[group.len() / 2];
            for (cells, p) in [(1.5, 0.), (0., 1.5)] {
                let result = observe(app.world_mut(), d, false, 1, cells, p, |w, e, ids, tick| {
                    frame(&mut shots, w, e, ids, tick)
                });
                assert_eq!(result, meal(app.world_mut(), d, false, 1, cells, p));
            }
        }
    }
    all.flush().unwrap();
    shots.flush().unwrap();
}

#[test]
fn recording_does_not_change_the_meal() {
    let mut app = tank();
    let d = example(629);
    let mut out = Vec::new();
    traits(&mut out, 70, &d);
    for (a, b) in [(1.5, 0.), (0., 1.5)] {
        let observed = observe(app.world_mut(), &d, false, 1, a, b, |w, e, ids, tick| {
            frame(&mut out, w, e, ids, tick)
        });
        assert_eq!(observed, meal(app.world_mut(), &d, false, 1, a, b));
    }
    assert_eq!(out.iter().filter(|&&c| c == b'\n').count(), 85);
}

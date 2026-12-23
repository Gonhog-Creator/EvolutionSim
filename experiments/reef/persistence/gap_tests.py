"""Test the pilot's veto, failed placement, waiting sources and capacity, outside the checkout.

Usage: python experiments/reef/persistence/gap_tests.py SCRATCH
SCRATCH must not exist. The pilot is rebuilt there from d4b24b0 and its probes.
"""
from pathlib import Path
import io
import subprocess
import sys
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
START = "    // ── Founding window scene (ECO-10C) ──\n"
END = "    // ── End founding window scene ──\n"
ANCHOR = "    #[test]\n    fn saturated_nutrient_microbe_does_not_drain_tile() {"

TESTS = '''
    fn pilot_scene(gap: bool) -> App {
        let mut app = founding_scene();
        app.insert_resource(PulseTrial { seed: 42, seconds: 60, gap });
        app
    }

    /// Offer one candidate at `check`, optionally after an ordinary arrival at
    /// `arrival`. Returns whether the supplement proceeded.
    fn supplement(gap: bool, arrival: Option<usize>, check: usize) -> bool {
        let mut app = pilot_scene(gap);
        let mut source = None;
        for tick in 1..=check {
            if arrival == Some(tick) {
                add_ordinary(&mut app, (100, 60));
            }
            if tick == check {
                source = Some(add_candidate(&mut app, (20, 60)));
            }
            advance(&mut app, 1);
        }
        let (ordinary, extra) = founders(&app);
        assert_eq!(ordinary, u64::from(arrival.is_some()), "ordinary founding is never vetoed");
        let consumed = app.world().get::<Microbe>(source.unwrap()).is_none();
        assert_eq!(consumed, extra == 1, "only a successful supplement consumes its source");
        consumed
    }

    #[test]
    fn founding_window_suppresses_inside_and_expires_outside() {
        for arrival in [1800, 1801, 5399, 5400] {
            assert!(!supplement(true, Some(arrival), 5400), "arrival {arrival}");
        }
        for arrival in [None, Some(1), Some(1799)] {
            assert!(supplement(true, arrival, 5400), "arrival {arrival:?}");
        }
    }

    #[test]
    fn founding_window_first_check_uses_available_history() {
        assert!(supplement(true, None, 1800));
        assert!(!supplement(true, Some(1), 1800));
    }

    #[test]
    fn founding_window_is_what_blocks_the_supplement() {
        for arrival in [1800, 5399, 5400] {
            assert!(supplement(false, Some(arrival), 5400), "arrival {arrival}");
        }
    }

    #[test]
    fn founding_window_drops_vetoed_checks_without_queueing() {
        let mut app = pilot_scene(true);
        advance(&mut app, 4999);
        add_ordinary(&mut app, (100, 60)); // tick 5000, window ends after 8600
        advance(&mut app, 400);
        let source = add_candidate(&mut app, (20, 60));
        advance(&mut app, 1); // vetoed check at 5400
        assert_eq!(founders(&app), (1, 0));
        set_nutrients(&mut app, (20, 60), 0.0);
        advance(&mut app, 3200);
        // The window has expired and the candidate qualifies, but no check is due.
        for _ in 8601..=8650 {
            set_nutrients(&mut app, (20, 60), 1.0);
            advance(&mut app, 1);
        }
        assert_eq!(founders(&app), (1, 0));
        assert!(app.world().get::<Microbe>(source).is_some());
        set_nutrients(&mut app, (20, 60), 0.0);
        advance(&mut app, 349);
        assert_eq!(founders(&app), (1, 0));
        set_nutrients(&mut app, (20, 60), 1.0);
        advance(&mut app, 1); // next scheduled check at 9000
        assert_eq!(founders(&app), (1, 1));
        assert!(app.world().get::<Microbe>(source).is_none());
    }

    #[test]
    fn founding_window_ignores_supplemental_arrivals() {
        let mut app = pilot_scene(true);
        advance(&mut app, 1799);
        add_candidate(&mut app, (20, 60));
        advance(&mut app, 1);
        assert_eq!(founders(&app), (0, 1));
        set_nutrients(&mut app, (20, 60), 0.0);
        advance(&mut app, 3599);
        add_candidate(&mut app, (20, 90));
        advance(&mut app, 1);
        assert_eq!(founders(&app), (0, 2));
    }

    #[test]
    fn founding_window_ignores_failed_ordinary_placement() {
        let mut app = pilot_scene(true);
        app.world_mut().resource_mut::<WorldGrid>().tile_mut(100, 60).kind =
            crate::world::TileKind::Stone;
        advance(&mut app, 5398);
        let blocked = add_ordinary(&mut app, (100, 60));
        advance(&mut app, 1); // tick 5399, roll succeeds but placement fails
        assert_eq!(founders(&app), (0, 0));
        assert!(app.world().get::<Microbe>(blocked).is_some());
        add_candidate(&mut app, (20, 60));
        advance(&mut app, 1);
        assert_eq!(founders(&app).1, 1);
    }

    /// Bring one candidate with a large founder genome to the check at 1800.
    /// `west` is the nutrient level of the neighboring tile. Both tiles are
    /// filled just before the check so microbial respawn cannot use them.
    fn supplement_at(mut app: App, pos: Vec2, west: f32) -> (App, Entity) {
        advance(&mut app, 1799);
        set_nutrients(&mut app, (20, 60), 1.0);
        set_nutrients(&mut app, (19, 60), west);
        let source = spawn_microbe(&mut app, pos, MicrobeType::Nutrient, 35.0);
        app.insert_resource(large_founder_rng(false));
        advance(&mut app, 1);
        (app, source)
    }

    fn supplement_in_pocket(closed: bool) -> (App, Entity) {
        let mut app = pilot_scene(true);
        if closed {
            surround(&mut app, (20, 60), crate::world::TileKind::Stone);
        }
        let pos = pocket_pos(&app, (20, 60));
        supplement_at(app, pos, 0.0)
    }

    #[test]
    fn founding_failure_without_space_keeps_source_for_next_check() {
        // Without walls the same candidate and genome succeed.
        let (open, source) = supplement_in_pocket(false);
        assert_eq!(founders(&open), (0, 1));
        assert!(open.world().get::<Microbe>(source).is_none());

        let (mut app, source) = supplement_in_pocket(true);
        assert_source_intact(&app, source, (20, 60), 1.0);

        // Unblocking does not trigger a retry before the next check at 5400.
        // Hold the source still so 3,599 ticks of drift cannot move it.
        surround(&mut app, (20, 60), crate::world::TileKind::Water);
        let pos = pocket_pos(&app, (20, 60));
        set_nutrients(&mut app, (20, 60), 0.0);
        for _ in 1801..=5399 {
            app.world_mut().get_mut::<Position>(source).unwrap().0 = pos;
            advance(&mut app, 1);
        }
        assert_eq!(founders(&app), (0, 0));
        let energy = app.world().get::<Energy>(source).unwrap().current;
        assert!(energy >= 35.0);
        set_nutrients(&mut app, (20, 60), 1.0);
        advance(&mut app, 1);
        assert_eq!(founders(&app), (0, 1));
        assert!(app.world().get::<Microbe>(source).is_none());
        assert!((founder_energy(&mut app) - energy).abs() < 1e-3);
    }

    #[test]
    fn founding_failure_in_stone_keeps_source() {
        // A source inside stone is rejected before its genome is drawn.
        let mut app = pilot_scene(true);
        app.world_mut().resource_mut::<WorldGrid>().tile_mut(20, 60).kind =
            crate::world::TileKind::Stone;
        let pos = scene_pos(&app, (20, 60));
        let (app, source) = supplement_at(app, pos, 0.0);
        assert_source_intact(&app, source, (20, 60), 1.0);
    }

    #[test]
    fn founding_failure_at_poor_fallback_keeps_source() {
        // Stone above leaves only a fallback in the tile to the west. The
        // supplement succeeds there if that tile is rich and fails if it is poor.
        for rich in [true, false] {
            let mut app = pilot_scene(true);
            for x in 18..=22 {
                app.world_mut().resource_mut::<WorldGrid>().tile_mut(x, 59).kind =
                    crate::world::TileKind::Stone;
            }
            let pos = scene_pos(&app, (20, 60)) + Vec2::new(-5.0, 9.9);
            let (app, source) = supplement_at(app, pos, if rich { 0.6 } else { 0.0 });
            if rich {
                assert_eq!(founders(&app), (0, 1));
                assert!(app.world().get::<Microbe>(source).is_none());
            } else {
                assert_source_intact(&app, source, (20, 60), 1.0);
            }
        }
    }

    /// KNOWN GAP: the pilot skips a failed supplement without logging it.
    /// Remove should_panic once failures are reported.
    #[test]
    #[should_panic(expected = "failed supplement left no log entry")]
    fn founding_failure_is_logged() {
        let (app, source) = supplement_in_pocket(true);
        assert_source_intact(&app, source, (20, 60), 1.0);
        assert!(!app.world().resource::<SimLog>().entries.is_empty(),
            "failed supplement left no log entry");
    }

    // The pilot has no arrival queue. A pending arrival is a qualified source
    // waiting for a scheduled check, plus the check clock and veto timestamp.

    fn without_checks() -> App {
        let mut app = pilot_scene(true);
        app.world_mut().resource_mut::<PulseTrial>().seconds = 0;
        app
    }

    /// RNG state after each tick from 1751 to 1800, with a candidate waiting
    /// from 1750 and optionally an ordinary arrival at 1701.
    fn waiting_streams(mut app: App, ordinary: bool) -> (App, Vec<String>) {
        advance(&mut app, 1700);
        if ordinary {
            add_ordinary(&mut app, (100, 60));
        }
        advance(&mut app, 50);
        add_candidate(&mut app, (20, 60));
        let states = (1751..=1800).map(|_| {
            advance(&mut app, 1);
            rng_state(&app)
        }).collect();
        (app, states)
    }

    #[test]
    fn founding_pending_draws_nothing_until_placed() {
        let (placed, with) = waiting_streams(pilot_scene(true), false);
        let (idle, without) = waiting_streams(without_checks(), false);
        assert_eq!((founders(&placed), founders(&idle)), ((0, 1), (0, 0)));
        assert!(with[..49] == without[..49], "waiting changed the RNG stream");
        assert!(with[49] != without[49], "placement must draw a genome");
    }

    #[test]
    fn founding_pending_vetoed_check_draws_nothing() {
        let (vetoed, with) = waiting_streams(pilot_scene(true), true);
        let (idle, without) = waiting_streams(without_checks(), true);
        assert_eq!((founders(&vetoed), founders(&idle)), ((1, 0), (1, 0)));
        assert!(with == without, "vetoed check changed the RNG stream");
    }

    #[test]
    fn founding_pending_in_stone_draws_nothing() {
        let run = |mut app: App| {
            app.world_mut().resource_mut::<WorldGrid>().tile_mut(20, 60).kind =
                crate::world::TileKind::Stone;
            let pos = scene_pos(&app, (20, 60));
            let (app, source) = supplement_at(app, pos, 0.0);
            assert_source_intact(&app, source, (20, 60), 1.0);
            rng_state(&app)
        };
        assert!(run(pilot_scene(true)) == run(without_checks()));
    }

    /// KNOWN GAP: the genome is drawn before its size is tested against the
    /// available space. Remove should_panic if a rejected founder stops drawing.
    #[test]
    #[should_panic(expected = "unplaced founder advanced the RNG")]
    fn founding_pending_without_space_draws_nothing() {
        let run = |mut app: App| {
            surround(&mut app, (20, 60), crate::world::TileKind::Stone);
            let pos = pocket_pos(&app, (20, 60));
            let (app, source) = supplement_at(app, pos, 0.0);
            assert_source_intact(&app, source, (20, 60), 1.0);
            rng_state(&app)
        };
        assert!(run(pilot_scene(true)) == run(without_checks()),
            "unplaced founder advanced the RNG");
    }

    /// Save `app`, restore it into a new pilot and check the source and RNG.
    fn reload(app: &mut App) -> App {
        let mut loaded = pilot_scene(true);
        transfer(app, &mut loaded);
        assert_eq!(only_source(app), only_source(&mut loaded));
        assert_eq!(rng_state(app), rng_state(&loaded));
        loaded
    }

    /// KNOWN GAP: the check clock is system-local and is not saved. Remove
    /// should_panic once it is.
    #[test]
    #[should_panic(expected = "check clock restarted after load")]
    fn founding_pending_check_clock_survives_load() {
        let mut app = pilot_scene(true);
        advance(&mut app, 1799);
        add_candidate(&mut app, (20, 60));
        let mut loaded = reload(&mut app);
        advance(&mut app, 1);
        advance(&mut loaded, 1);
        assert_eq!(founders(&app), (0, 1));
        assert_eq!(founders(&loaded), (0, 1), "check clock restarted after load");
    }

    /// KNOWN GAP: loading into a running pilot keeps the later clock.
    #[test]
    #[should_panic(expected = "check clock not rewound by load")]
    fn founding_pending_check_clock_rewinds_on_quickload() {
        let mut app = pilot_scene(true);
        advance(&mut app, 1700);
        let mut saved = pilot_scene(true);
        transfer(&mut app, &mut saved); // state at tick 1700
        advance(&mut app, 99);
        transfer(&mut saved, &mut app);
        add_candidate(&mut app, (20, 60));
        advance(&mut app, 1); // tick 1701 of the restored world
        assert_eq!(founders(&app), (0, 0), "check clock not rewound by load");
    }

    /// KNOWN GAP: the last ordinary arrival is system-local too. Saving at 3600
    /// keeps the check phase aligned, so only the veto can differ.
    #[test]
    #[should_panic(expected = "veto forgotten after load")]
    fn founding_pending_veto_survives_load() {
        let mut app = pilot_scene(true);
        advance(&mut app, 3599);
        add_ordinary(&mut app, (100, 60));
        advance(&mut app, 1);
        let mut loaded = pilot_scene(true);
        transfer(&mut app, &mut loaded);
        for app in [&mut app, &mut loaded] {
            assert_eq!(founders(app), (1, 0));
            advance(app, 1799);
            add_candidate(app, (20, 60));
            advance(app, 1); // tick 5400
        }
        assert_eq!(founders(&app), (1, 0));
        assert_eq!(founders(&loaded), (1, 0), "veto forgotten after load");
    }

    // The pilot has no lifetime limit on supplemental roots. Its budget is one
    // supplement per scheduled check, and only below the population cap.

    /// Advance with each source held still on a poor tile, so it cannot drift,
    /// clone or trigger microbial respawn.
    fn hold(app: &mut App, tiles: &[(Entity, (usize, usize))], ticks: usize) {
        for &(_, tile) in tiles {
            set_nutrients(app, tile, 0.0);
        }
        for _ in 0..ticks {
            for &(source, tile) in tiles {
                let pos = scene_pos(app, tile);
                app.world_mut().get_mut::<Position>(source).unwrap().0 = pos;
            }
            advance(app, 1);
        }
    }

    #[test]
    fn founding_capacity_is_one_supplement_per_check() {
        let mut app = pilot_scene(true);
        advance(&mut app, 1799);
        let tiles = [(20, 30), (20, 60), (20, 90)];
        let mut waiting = tiles.map(|tile| (add_candidate(&mut app, tile), tile)).to_vec();
        for check in 1..=3u64 {
            advance(&mut app, 1);
            assert_eq!(founders(&app), (0, check));
            waiting.retain(|&(source, _)| app.world().get::<Microbe>(source).is_some());
            assert_eq!(waiting.len() as u64, 3 - check, "one source per supplement");
            for &(source, _) in &waiting {
                assert!(app.world().get::<Energy>(source).unwrap().current >= 35.0);
            }
            // The others are neither queued nor placed before the next check,
            // even with a rich tile on the ticks right after this one.
            advance(&mut app, 10);
            hold(&mut app, &waiting, 3589);
            assert_eq!(founders(&app), (0, check));
            for &(_, tile) in &waiting {
                set_nutrients(&mut app, tile, 1.0);
            }
        }
    }

    #[test]
    fn founding_capacity_at_cap_drops_the_check() {
        let run = |mut app: App, cap| {
            set_cap(&mut app, cap);
            let pos = scene_pos(&app, (20, 60));
            supplement_at(app, pos, 0.0)
        };
        // Control: one free slot admits the same candidate and genome.
        let (mut app, source) = run(pilot_scene(true), 21);
        assert_eq!((founders(&app), animals(&mut app)), ((0, 1), 21));
        assert!(app.world().get::<Microbe>(source).is_none());

        // At or already above the cap, the source is kept and no RNG is drawn.
        for cap in [19, 20] {
            let (mut app, source) = run(pilot_scene(true), cap);
            assert_source_intact(&app, source, (20, 60), 1.0);
            assert_eq!(animals(&mut app), 20);
            assert!(rng_state(&app) == rng_state(&run(without_checks(), cap).0));
        }

        // A slot that opens later is used at the next check, not before.
        let (mut app, source) = run(pilot_scene(true), 20);
        set_cap(&mut app, 21);
        advance(&mut app, 10);
        hold(&mut app, &[(source, (20, 60))], 3589);
        assert_eq!(founders(&app), (0, 0));
        set_nutrients(&mut app, (20, 60), 1.0);
        advance(&mut app, 1);
        assert_eq!((founders(&app), animals(&mut app)), ((0, 1), 21));
        assert!(app.world().get::<Microbe>(source).is_none());
    }

    /// An ordinary roll and a supplemental candidate at the same check, with
    /// the veto off so only capacity decides.
    fn contested_check(cap: usize, blocked: bool) -> (App, Entity) {
        let mut app = pilot_scene(false);
        set_cap(&mut app, cap);
        if blocked {
            app.world_mut().resource_mut::<WorldGrid>().tile_mut(100, 60).kind =
                crate::world::TileKind::Stone;
        }
        advance(&mut app, 1799);
        add_ordinary(&mut app, (100, 60));
        let source = add_candidate(&mut app, (20, 60));
        advance(&mut app, 1);
        (app, source)
    }

    #[test]
    fn founding_capacity_ordinary_arrival_takes_the_last_slot() {
        let (mut app, source) = contested_check(21, false);
        assert_eq!((founders(&app), animals(&mut app)), ((1, 0), 21));
        assert!(app.world().get::<Microbe>(source).is_some());
        let (mut app, source) = contested_check(22, false);
        assert_eq!((founders(&app), animals(&mut app)), ((1, 1), 22));
        assert!(app.world().get::<Microbe>(source).is_none());
    }

    #[test]
    fn founding_capacity_failed_ordinary_arrival_still_reserves_a_slot() {
        // The slot is counted before placement, so a blocked ordinary arrival
        // can leave the last slot empty until the next check.
        let (mut app, source) = contested_check(21, true);
        assert_source_intact(&app, source, (20, 60), 1.0);
        assert_eq!(animals(&mut app), 20);
        let (mut app, _) = contested_check(22, true);
        assert_eq!((founders(&app), animals(&mut app)), ((0, 1), 21));
    }

    #[test]
    fn founding_capacity_counts_births_from_the_same_tick() {
        // The crowd and mother make 21, and her child makes 22.
        for (cap, supplements) in [(22, 0), (23, 1)] {
            let mut app = pilot_scene(true);
            set_cap(&mut app, cap);
            let mother = add_mother(&mut app, 0.0);
            advance(&mut app, 1799);
            assert_eq!(animals(&mut app), 21);
            app.world_mut().get_mut::<Energy>(mother).unwrap().current = 1000.0;
            let source = add_candidate(&mut app, (20, 60));
            advance(&mut app, 1);
            assert!(app.world().get::<Energy>(mother).unwrap().current < 1000.0);
            assert_eq!((founders(&app), animals(&mut app)), ((0, supplements), cap));
            assert_eq!(app.world().get::<Microbe>(source).is_none(), supplements == 1);
        }
    }

'''


def main():
    scratch = Path(sys.argv[1]).resolve()
    trial = scratch / "trial"
    trial.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", "--format=zip", "d4b24b0"], cwd=REPO)
    with zipfile.ZipFile(io.BytesIO(archive)) as z:
        z.extractall(trial)
    for probe in ("local_probe.py", "interval_probe.py", "gap_probe.py"):
        subprocess.run([sys.executable, HERE / probe], cwd=scratch, check=True)

    current = (REPO / "src/sim.rs").read_text(encoding="utf8")
    target = trial / "src/sim.rs"
    pilot = target.read_text(encoding="utf8")
    if (current.count(START), current.count(END), pilot.count(ANCHOR)) != (1, 1, 1):
        raise ValueError("Scene markers or insertion point changed")
    scene = current[current.index(START):current.index(END)]
    target.write_bytes(pilot.replace(ANCHOR, scene + TESTS + ANCHOR).encode())
    return subprocess.run(["cargo", "test", "--locked", "--release", "--lib", "--",
                           "founding_window", "founding_failure", "founding_pending",
                           "founding_capacity"],
                          cwd=trial).returncode


if __name__ == "__main__":
    sys.exit(main())

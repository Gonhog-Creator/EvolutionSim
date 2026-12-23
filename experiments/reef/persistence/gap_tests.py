"""Test the pilot's quiet-minute veto and failed placement, outside the checkout.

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
                           "founding_window", "founding_failure"],
                          cwd=trial).returncode


if __name__ == "__main__":
    sys.exit(main())

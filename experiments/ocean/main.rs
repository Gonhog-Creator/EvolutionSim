//! Headless grazing experiment. Build and run instructions in docs/experiment.md.
mod model;
use model::*;
use std::time::Instant;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "bench <population> <ticks> | run <seed> <days> <population> [closed]";
    let (bench, seed, count, population, recurring) = match args.as_slice() {
        [cmd, n, t] if cmd == "bench" => (true, 42, t, n, false),
        [cmd, s, d, n] if cmd == "run" => (false, s.parse().expect(usage), d, n, true),
        [cmd, s, d, n, mode] if cmd == "run" && mode == "closed" => {
            (false, s.parse().expect(usage), d, n, false)
        }
        _ => panic!("{usage}"),
    };
    let n: usize = population.parse().expect(usage);
    let count: usize = count.parse().expect(usage);
    assert!((1..=1_000_000).contains(&n) && count > 0);
    let ticks = count.checked_mul(if bench { 1 } else { DAY }).expect(usage);
    let refuge =
        std::env::var("OCEAN_REFUGE").map_or(1., |v| v.parse::<f64>().expect("numeric refuge"));
    assert!((0.0..=8.).contains(&refuge));
    let interval = if recurring {
        std::env::var("OCEAN_INTERVAL")
            .map_or(10, |v| {
                v.parse::<usize>().expect("seconds between attempts")
            })
            .checked_mul(HZ)
            .expect("interval overflow")
    } else {
        0
    };
    let mut tank = Ocean::new(seed, n, refuge);
    assert_eq!(tank.animals.len(), n);
    println!(
        "seconds,live,founders,births,deaths,live_families,live_from_initial,peak_generation,eaten,respired,mean_strength,balance_error,initial_lost_second"
    );
    println!("{}", tank.row());
    let start = Instant::now();
    let mut steps = 0u64;
    for tick in 1..=ticks {
        steps += tank.animals.len() as u64;
        tank.advance(interval);
        if !bench && tick.is_multiple_of(DAY) {
            println!("{}", tank.row());
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    if bench {
        println!("{}", tank.row());
    }
    eprintln!(
        "{steps} individual ticks in {elapsed:.3} s, {:.3} ms/tick, {:.1} UPS",
        1000.0 * elapsed / ticks as f64,
        ticks as f64 / elapsed
    );
}

#[test]
fn repeated_run_preserves_accounts_and_pedigrees() {
    let mut first = Ocean::new(42, 16, 8.);
    let mut second = Ocean::new(42, 16, 8.);
    for _ in 0..2 * DAY {
        first.advance(10 * HZ);
        second.advance(10 * HZ);
    }
    assert_eq!(first.row(), second.row());
    assert!(first.counts.births > 0 && first.counts.deaths > 0);
    assert!(first.counts.founders > 16);
    assert!(
        first
            .animals
            .iter()
            .all(|a| (1..=first.counts.founders).contains(&a.root))
    );
}

#[test]
fn newcomers_do_not_hide_that_the_first_families_are_gone() {
    let mut tank = Ocean::new(7, 16, 1.);
    let mut lost = None;
    for second in 0..4 * DAY / HZ {
        for _ in 0..HZ {
            tank.advance(10 * HZ);
        }
        if lost.is_none() && tank.animals.iter().all(|a| a.root > 16) {
            lost = Some(second + 1);
        }
    }
    assert!(!tank.animals.is_empty(), "newcomers keep the tank alive");
    let (seen, recorded) = (lost.unwrap(), tank.initial_lost.unwrap());
    assert!(seen.abs_diff(recorded) <= 1, "{seen} against {recorded}");
}

#[test]
fn inaccessible_biomass_cannot_fund_food_or_birth() {
    let mut tank = Ocean::new(1, 4, 8.);
    let patch = &mut tank.patches[0];
    let meal = harvest(patch, 100., 8.);
    assert!(meal > 0.);
    assert!((patch.photo + patch.chemo - 8.).abs() < 1e-10);
    tank.found(0);
    assert_eq!(tank.counts.founders, 4);
}

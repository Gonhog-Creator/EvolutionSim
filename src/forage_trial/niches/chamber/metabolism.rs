//! Paired digital counterfactual. For a given animal vary the single encoded
//! parameter used by BOTH the gut ceiling and the energy bill.
use super::*;

const VALUES: [u8; 2] = [68, 215];

fn set_rate(d: &mut Donor, code: u8) {
    d.genome[crate::genome::OFF_METABOLISM] = code;
    let g = Genome::from_bytes(&d.genome).unwrap();
    assert!((g.decode().metabolism - (0.5 + 4.5 * f32::from(code) / 255.)).abs() < 0.00001);
}

#[test]
#[ignore = "requires archived 61002 donors"]
fn paired_cost() {
    let Some(dir) = std::env::var_os("NICHE_SOURCE") else {
        return;
    };
    let mut out = output(
        "intervention",
        "minute,root,id,code,dose,source,pose,capacity,net,removed,absorbed,overflow,muscles,signal,upkeep,attempts,ticks,residual",
    );
    let mut app = tank();
    let start = Instant::now();
    for minute in [50, 60, 70, 80, 90, 100] {
        for mut d in read_donors(Path::new(&dir), minute) {
            for code in VALUES {
                set_rate(&mut d, code);
                for dose in [0.375, 1.5, 6.] {
                    for (source, a, b) in [("cells", dose, 0.), ("plankton", 0., dose)] {
                        for pose in 0..8 {
                            let s = meal(app.world_mut(), &d, false, pose, a, b);
                            writeln!(out,"{minute},{},{},{code},{dose},{source},{pose},{},{},{},{},{},{},{},{},{},{},{}",
                                d.line.root,d.line.id,s.capacity,s.net,s.removed,s.absorbed,s.loss,s.muscles,s.signal,s.upkeep,s.attempts,s.ticks,s.peak).unwrap();
                        }
                    }
                }
            }
        }
        out.flush().unwrap();
        println!("minute {minute}, {:?}", start.elapsed());
    }
}

#[test]
fn raising_upkeep_in_empty_water_costs_reserve() {
    let mut d = example(19);
    let mut app = tank();
    let original = d.genome.clone();
    let [a, b] = VALUES.map(|code| {
        set_rate(&mut d, code);
        for (i, v) in original.iter().enumerate() {
            if i != crate::genome::OFF_METABOLISM {
                assert_eq!(*v, d.genome[i]);
            }
        }
        meal(app.world_mut(), &d, true, 0, 0., 0.)
    });
    assert!(b.upkeep > a.upkeep);
    assert!(a.net > b.net);
    assert_eq!(a.capacity, b.capacity);
}

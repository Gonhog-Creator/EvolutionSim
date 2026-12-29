use evolution_sim::analytics::AnalyticsData;
use evolution_sim::genome::{Genome, SpeciesId};

fn register(data: &mut AnalyticsData, genome: &Genome, parent: Option<SpeciesId>) -> SpeciesId {
    data.register_birth(0.0, genome, &genome.decode(), parent)
}

#[test]
fn overlapping_species_respect_parent_liveness_and_stable_fallback() {
    // Representatives are 32 bytes apart. The child is 16 from each,
    // so either would satisfy the current 24-byte split threshold.
    let a = Genome {
        bytes: [64; 128],
        links: Vec::new(),
        cilia: None,
    };
    let b = Genome {
        bytes: [192; 128],
        links: Vec::new(),
        cilia: None,
    };
    let mut child = a.clone();
    child.bytes[..16].copy_from_slice(&b.bytes[..16]);
    assert_eq!(SpeciesId::genome_distance(&a, &child), 16);
    assert_eq!(SpeciesId::genome_distance(&b, &child), 16);
    for order in [[&a, &b], [&b, &a]] {
        let mut data = AnalyticsData::default();
        let mut ids = order.map(|g| register(&mut data, g, None));
        assert_ne!(ids[0], ids[1]);
        ids.sort_by_key(|id| id.0);
        let [low, high] = ids;
        assert_eq!(register(&mut data, &child, Some(high)), high);
        assert_eq!(register(&mut data, &child, None), low);
        data.register_death(1.0, low);
        data.register_death(1.0, low);
        assert_eq!(data.species_population[&low], 0);
        assert_eq!(register(&mut data, &child, None), high);
    }
}

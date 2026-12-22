    // Test-only observer inserted after app.update in the archived reef trial.
    if budget && minute == 1 && times.len() == 60 {
        let world = app.world_mut();
        let mut reserves = [0.0f64; 65];
        let mut members = [0u64; 65];
        for (line, energy) in world
            .query_filtered::<(&crate::lineage::Lineage, &Energy), With<Creature>>()
            .iter(world)
        {
            if line.root <= 64 {
                reserves[line.root as usize] += f64::from(energy.current);
                members[line.root as usize] += 1;
            }
        }
        let costs = world.resource::<ReefCosts>();
        println!("early,seed,root,ticks,founder_energy,births,endowed,charged,promised,overhead,credited,drag,maintenance,reserves,living");
        for (root, rec) in &world.resource::<FamilyAudit>().families {
            let c = &costs.0[root];
            let reserve = reserves[*root as usize];
            assert!(reserve.is_finite());
            assert_eq!(members[*root as usize], rec.living as u64);
            assert_eq!(c.early_ticks, rec.observed_ticks);
            println!("early,{seed},{root},{},{},{},{},{},{},{},{},{},{},{},{}",
                c.early_ticks, rec.founder_energy, rec.births, rec.birth_energy,
                rec.charged, rec.promised, rec.charged - rec.promised, rec.energy_credited, c.drag,
                c.maintenance, reserve, rec.living);
        }
    }

"""Extend the disposable local_probe.py experiment. Apply after local_probe.py."""
from pathlib import Path
p = Path("trial/src/sim.rs")
s = p.read_text(encoding="utf8")


def swap(before, after):
    global s
    if s.count(before) != 1:
        raise ValueError(before)
    s = s.replace(before, after)


swap("struct ClosedFounders;", """struct ClosedFounders;

#[derive(Resource)]
struct PulseTrial { seed: u64, seconds: usize }

// SplitMix64 finalizer. Only rank candidates, never advance the simulation RNG.
fn pulse_rank(value: u64) -> u64 {
    let a = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let b = (a ^ (a >> 27)).wrapping_mul(0x94d049bb133111eb);
    b ^ (b >> 31)
}""")
swap("pub struct MicrobeEnv<'w> {", """pub struct MicrobeEnv<'w> {
    trial: Option<Res<'w, PulseTrial>>,""")
swap('''    let pulse = *tick % 3600 == 1800 && env.closed.is_none()
        && std::env::var("REEF_LOCAL").as_deref() == Ok("1");''', '''    let pulse = env.closed.is_none() && env.trial.as_ref().is_some_and(|t|
        t.seconds > 0 && *tick % (60 * t.seconds) == 1800);''')
swap('''        candidates.sort_by_key(|(e,_,_,_)| e.to_bits());
        if let Some(&(e,p,kind,charge)) = candidates.get((*tick/3600) % candidates.len().max(1)) {''', '''        let key = pulse_rank(env.trial.as_ref().unwrap().seed ^ pulse_rank(*tick as u64));
        if let Some(&(e,p,kind,charge)) = candidates.iter().min_by_key(|(e,_,_,_)|
            (pulse_rank(key ^ e.to_bits()), e.to_bits())) {''')
swap('if std::env::var("REEF_CLOSED").as_deref() == Ok("1") {', '''let seconds = std::env::var("REEF_INTERVAL").unwrap().parse::<usize>().unwrap();
            assert!(matches!(seconds, 0 | 60 | 120));
            app.insert_resource(PulseTrial { seed, seconds });
            if std::env::var("REEF_CLOSED").as_deref() == Ok("1") {''')
p.write_bytes(s.encode())

//! Traint het brein van de deelnemers: `cargo run --release --example leer -- [generaties]`.
//!
//! De methode is de cross-entropy-methode: veel varianten van het netwerk spelen dezelfde
//! wedstrijden, en het gemiddelde van de beste varianten is het vertrekpunt van de volgende
//! generatie. Elke variant speelt met de helft van de deelnemers; de andere helft volgt de
//! vaste regels of het beste netwerk tot nu toe. Het resultaat komt in `src/brein.txt`.

use arena_sim::arena::Arena;
use arena_sim::brain::{Brain, WEIGHTS};
use arena_sim::rng::Rng;
use arena_sim::world::{Outcome, Settings, World};
use std::sync::Arc;

const POPULATION: usize = 192;
const ELITE: usize = 24;
const MATCHES: u64 = 16;
const KILL: f32 = 0.2;
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/brein.txt");
/// Kaartgroottes waarop geoefend wordt.
const SIZES: [(i32, i32); 4] = [(30, 20), (30, 20), (20, 20), (44, 32)];

struct Match {
    world: World,
    /// Per deelnemer de tick waarop die uitviel; wie overbleef, krijgt het maximum.
    fell: Vec<u32>,
}

/// Speelt een wedstrijd waarin de ene helft `a` gebruikt en de andere helft `b`
/// (None is de vaste regels). Geeft ook terug wie bij `a` hoorde.
fn play(seed: u64, a: Option<&Arc<Brain>>, b: Option<&Arc<Brain>>) -> (Match, Vec<bool>) {
    let (w, h) = SIZES[seed as usize % SIZES.len()];
    let arena = Arena::generate(w, h, &mut Rng::new(seed));
    let settings = Settings { tributes: 24, supplies: 40, seed };
    let mut world = World::new(arena, &settings).expect("genoeg land");
    let mut side: Vec<bool> = (0..world.tributes.len()).map(|i| i % 2 == 0).collect();
    Rng::new(seed ^ 0xB01).shuffle(&mut side);
    for (t, &first) in world.tributes.iter_mut().zip(&side) {
        t.mind = if first { a } else { b }.cloned();
    }
    world.begin();
    let mut fell = vec![u32::MAX; world.tributes.len()];
    while world.outcome() == Outcome::Bezig && world.tick < 3000 {
        world.step();
        for (i, t) in world.tributes.iter().enumerate() {
            if !t.alive() && fell[i] == u32::MAX {
                fell[i] = world.tick;
            }
        }
    }
    (Match { world, fell }, side)
}

/// Hoe goed iemand het deed: welk deel van de anderen werd overleefd, met een bonus voor
/// winnen en voor uitschakelen. Zonder die laatste leert het netwerk vooral wegkruipen, en
/// dat levert saaie wedstrijden op.
fn score(m: &Match, i: usize) -> f32 {
    let others = (m.fell.len() - 1) as f32;
    let outlived = m.fell.iter().filter(|&&t| t < m.fell[i]).count() as f32 / others;
    let won = matches!(m.world.outcome(), Outcome::Winnaar(w) if w == i)
        || matches!(m.world.outcome(), Outcome::Duo(x, y) if x == i || y == i);
    outlived + 0.5 * won as u8 as f32 + KILL * m.world.tributes[i].kills as f32
}

fn fitness(candidate: &Arc<Brain>, champion: &Arc<Brain>, seeds: u64) -> f32 {
    let total: f32 = (0..MATCHES)
        .map(|k| {
            let opponent = (k % 2 == 1).then_some(champion);
            let (m, side) = play(seeds + k, Some(candidate), opponent);
            let mine: Vec<usize> = (0..side.len()).filter(|&i| side[i]).collect();
            mine.iter().map(|&i| score(&m, i)).sum::<f32>() / mine.len() as f32
        })
        .sum();
    total / MATCHES as f32
}

fn parallel<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut done: Vec<(usize, T)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|first| {
                let job = &job;
                s.spawn(move || (first..count).step_by(workers).map(|i| (i, job(i))).collect::<Vec<_>>())
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("een wedstrijd liep vast")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, v)| v).collect()
}

fn gauss(rng: &mut Rng) -> f32 {
    let mut unit = || (rng.below(1_000_000) as f32 + 0.5) / 1_000_000.0;
    let (u, v) = (unit(), unit());
    (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
}

/// Vergelijkt het netwerk met de vaste regels op wedstrijden die niet in de training zaten.
fn report(brain: &Arc<Brain>) {
    const N: u64 = 1000;
    let mixed = parallel(N as usize, |k| {
        let (m, side) = play(9_000_000 + k as u64, Some(brain), None);
        let mean = |own: bool| {
            let ids: Vec<usize> = (0..side.len()).filter(|&i| side[i] == own).collect();
            ids.iter().map(|&i| score(&m, i)).sum::<f32>() / ids.len() as f32
        };
        let winner = match m.world.outcome() {
            Outcome::Winnaar(i) | Outcome::Duo(i, _) => Some(side[i]),
            _ => None,
        };
        (mean(true), mean(false), winner)
    });
    let ml = mixed.iter().filter(|r| r.2 == Some(true)).count();
    let rules = mixed.iter().filter(|r| r.2 == Some(false)).count();
    println!("Gemengd, {N} wedstrijden: netwerk wint {ml}, regels winnen {rules}");
    let avg = |f: fn(&(f32, f32, Option<bool>)) -> f32| mixed.iter().map(f).sum::<f32>() / N as f32;
    println!("Gemiddelde score: netwerk {:.3}, regels {:.3}", avg(|r| r.0), avg(|r| r.1));
    for (label, who) in [("alleen regels", None), ("alleen netwerk", Some(brain))] {
        // Alleen de standaardkaart.
        let games = parallel(N as usize, |k| {
            let (m, _) = play(8_000_000 + 4 * k as u64, who, who);
            let early = m.fell.iter().filter(|&&t| t <= 12).count();
            let log = &m.world.log;
            let count = |word: &str| log.iter().filter(|l| l.contains(word)).count();
            (
                m.world.tick,
                early,
                m.world.outcome() == Outcome::GeenWinnaar,
                [count("schakelt"), count("dorst."), count("honger."), count("sluiten van de arena niet"), count("bondje.")],
            )
        });
        let mut ticks: Vec<u32> = games.iter().map(|g| g.0).collect();
        ticks.sort();
        let n = N as f32;
        let sum = |k: usize| games.iter().map(|g| g.3[k]).sum::<usize>() as f32 / n;
        println!(
            "{label}: duur p10 {} mediaan {} p90 {}, doden in 12 uur {:.1}, zonder winnaar {}, per wedstrijd uitgeschakeld {:.1}, dorst {:.1}, honger {:.1}, sluiting {:.1}, bondjes {:.1}",
            ticks[N as usize / 10],
            ticks[N as usize / 2],
            ticks[N as usize * 9 / 10],
            games.iter().map(|g| g.1).sum::<usize>() as f32 / n,
            games.iter().filter(|g| g.2).count(),
            sum(0),
            sum(1),
            sum(2),
            sum(3),
            sum(4),
        );
    }
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "meet" {
        report(&Arc::new(Brain::trained()));
        return;
    }
    let generations: u64 = arg.parse().unwrap_or(150);
    let mut rng = Rng::new(1);
    let mut mean = vec![0.0f32; WEIGHTS];
    let mut spread = vec![0.6f32; WEIGHTS];
    for generation in 0..generations {
        let champion = Arc::new(Brain::new(mean.clone()).expect("eindige gewichten"));
        let population: Vec<Vec<f32>> = (0..POPULATION)
            .map(|_| mean.iter().zip(&spread).map(|(m, s)| m + s * gauss(&mut rng)).collect())
            .collect();
        let seeds = 1000 + generation * MATCHES;
        let scores = parallel(POPULATION, |k| {
            let brain = Arc::new(Brain::new(population[k].clone()).expect("eindige gewichten"));
            fitness(&brain, &champion, seeds)
        });
        let mut order: Vec<usize> = (0..POPULATION).collect();
        order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
        let elite = &order[..ELITE];
        // Wat extra ruis die langzaam uitdooft, zodat de zoektocht niet te vroeg stilvalt.
        let noise = 0.15 * (1.0 - generation as f32 / generations as f32);
        for w in 0..WEIGHTS {
            let m = elite.iter().map(|&k| population[k][w]).sum::<f32>() / ELITE as f32;
            let var = elite.iter().map(|&k| (population[k][w] - m).powi(2)).sum::<f32>() / ELITE as f32;
            mean[w] = m;
            spread[w] = (var + noise * noise).sqrt();
        }
        if generation % 10 == 0 || generation + 1 == generations {
            let best: f32 = elite.iter().map(|&k| scores[k]).sum::<f32>() / ELITE as f32;
            println!("generatie {generation}: elite {best:.3}");
            let brain = Brain::new(mean.clone()).expect("eindige gewichten");
            std::fs::write(FILE, brain.to_text()).expect("brein.txt schrijven");
        }
    }
    report(&Arc::new(Brain::new(mean).expect("eindige gewichten")));
}

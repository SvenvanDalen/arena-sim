//! Nieuw terrein: bergen vooral aan de rand, meren in de laagtes, bos in plukken, op grotere
//! kaarten een rivier met voorden, en in het midden altijd een open vlakte voor de hoorn.
//! Alle begaanbare grond hangt aan elkaar.

use crate::arena::{Arena, Pos, Tile};
use crate::rng::Rng;
use std::collections::VecDeque;

/// Aandeel van de kaart in procenten.
const WATER: usize = 7;
const MOUNTAIN: usize = 9;
const FOREST: usize = 36;

/// Straal van de kring waarop de deelnemers beginnen.
pub fn ring_radius(w: i32, h: i32) -> i32 {
    (w.min(h) / 2 - 1).clamp(4, 6)
}

/// Straal van de open vlakte rond het midden.
pub fn clearing_radius(w: i32, h: i32) -> i32 {
    ring_radius(w, h) + (w.min(h) >= 20) as i32
}

/// Zachte ruis: willekeurige waarden op een grof rooster met vloeiende overgangen.
struct Noise {
    cell: i32,
    cols: i32,
    values: Vec<f32>,
}

impl Noise {
    fn new(w: i32, h: i32, cell: i32, rng: &mut Rng) -> Noise {
        let cols = w / cell + 2;
        let values = (0..cols * (h / cell + 2)).map(|_| rng.below(1000) as f32 / 1000.0).collect();
        Noise { cell, cols, values }
    }

    fn at(&self, p: Pos) -> f32 {
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let (x, y) = (p.x / self.cell, p.y / self.cell);
        let tx = smooth((p.x % self.cell) as f32 / self.cell as f32);
        let ty = smooth((p.y % self.cell) as f32 / self.cell as f32);
        let v = |x: i32, y: i32| self.values[(y * self.cols + x) as usize];
        let top = v(x, y) + (v(x + 1, y) - v(x, y)) * tx;
        let bottom = v(x, y + 1) + (v(x + 1, y + 1) - v(x, y + 1)) * tx;
        top + (bottom - top) * ty
    }
}

/// Ruis in twee korrels: grote vormen met een rafelige rand.
fn field(w: i32, h: i32, cell: i32, rng: &mut Rng) -> impl Fn(Pos) -> f32 {
    let coarse = Noise::new(w, h, cell, rng);
    let fine = Noise::new(w, h, (cell / 2).max(2), rng);
    move |p| coarse.at(p) + 0.45 * fine.at(p)
}

/// Verft de `count` hoogst scorende tegels die nog veld zijn en buiten de vlakte liggen.
fn cover(a: &mut Arena, open: impl Fn(Pos) -> bool, tile: Tile, count: usize, score: impl Fn(Pos) -> f32) {
    let mut free: Vec<(f32, Pos)> =
        a.positions().filter(|&p| a.get(p) == Some(Tile::Veld) && !open(p)).map(|p| (score(p), p)).collect();
    free.sort_by(|x, y| y.0.total_cmp(&x.0));
    for &(_, p) in free.iter().take(count) {
        a.set(p, tile);
    }
}

/// Een kronkelende rivier dwars over de korte kant, ruim naast de vlakte, met twee voorden.
fn river(a: &mut Arena, rng: &mut Rng) {
    let (long, short) = (a.w.max(a.h), a.w.min(a.h));
    let limit = long / 2 - clearing_radius(a.w, a.h) - 2;
    if limit < 3 {
        return;
    }
    let wide = a.w >= a.h;
    let far_side = rng.below(2) == 1;
    let at = |c: i32, s: i32| {
        let c = if far_side { long - 1 - c } else { c };
        if wide { Pos { x: c, y: s } } else { Pos { x: s, y: c } }
    };
    let fords = [short / 5 + rng.below(short as u32 / 5) as i32, short * 3 / 5 + rng.below(short as u32 / 5) as i32];
    let mut c = 2 + rng.below(limit as u32 - 1) as i32;
    for s in 0..short {
        let tile = if fords.contains(&s) { Tile::Veld } else { Tile::Water };
        a.set(at(c, s), tile);
        if rng.below(100) < 40 {
            c = (c + if rng.below(2) == 0 { 1 } else { -1 }).clamp(1, limit);
            a.set(at(c, s), tile);
        }
    }
}

/// Alle begaanbare tegels die vanuit `from` te belopen zijn.
fn reach(a: &Arena, from: Pos) -> Vec<Pos> {
    let mut found = vec![from];
    let mut k = 0;
    while k < found.len() {
        for n in found[k].neighbors() {
            if a.is_passable(n) && !found.contains(&n) {
                found.push(n);
            }
        }
        k += 1;
    }
    found
}

/// Legt paden en voorden aan tot alle begaanbare grond vanaf `center` bereikbaar is.
fn connect(a: &mut Arena, center: Pos) {
    loop {
        let main = reach(a, center);
        if main.len() == a.passable_count() {
            return;
        }
        // Zoek vanaf het hoofdgebied door alles heen naar het dichtstbijzijnde losse stuk.
        let mut from: Vec<(Pos, usize)> = main.iter().map(|&p| (p, usize::MAX)).collect();
        let mut seen: Vec<Pos> = main.clone();
        let mut queue: VecDeque<usize> = (0..from.len()).collect();
        'search: while let Some(k) = queue.pop_front() {
            for n in from[k].0.neighbors() {
                if a.get(n).is_none() || seen.contains(&n) {
                    continue;
                }
                seen.push(n);
                if a.is_passable(n) {
                    let mut back = k;
                    while from[back].1 != usize::MAX {
                        a.set(from[back].0, Tile::Veld);
                        back = from[back].1;
                    }
                    break 'search;
                }
                from.push((n, k));
                queue.push_back(from.len() - 1);
            }
        }
    }
}

impl Arena {
    pub fn generate(w: i32, h: i32, rng: &mut Rng) -> Arena {
        let mut a = Arena::new(w, h);
        let (w, h) = (a.w, a.h);
        let area = (w * h) as usize;
        let center = Pos { x: w / 2, y: h / 2 };
        let open = |p: Pos| p.within(center, clearing_radius(w, h));
        let height = field(w, h, 7, rng);
        let wet = field(w, h, 5, rng);
        // 0 in het midden, ongeveer 1 in de hoeken.
        let edge = |p: Pos| {
            let dx = (p.x - center.x) as f32 / (w as f32 / 2.0);
            let dy = (p.y - center.y) as f32 / (h as f32 / 2.0);
            (dx * dx + dy * dy) / 2.0
        };
        cover(&mut a, open, Tile::Water, area * WATER / 100, |p| -height(p));
        cover(&mut a, open, Tile::Berg, area * MOUNTAIN / 100, |p| height(p) + 0.9 * edge(p));
        cover(&mut a, open, Tile::Bos, area * FOREST / 100, &wet);
        river(&mut a, rng);
        connect(&mut a, center);
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maps() -> impl Iterator<Item = Arena> {
        [(30, 20), (10, 10), (60, 60), (14, 40)]
            .into_iter()
            .flat_map(|(w, h)| (1..=15).map(move |seed| Arena::generate(w, h, &mut Rng::new(seed))))
    }

    #[test]
    fn rond_het_midden_is_het_altijd_open() {
        for a in maps() {
            let c = Pos { x: a.w / 2, y: a.h / 2 };
            let r = clearing_radius(a.w, a.h);
            assert!(a.positions().filter(|p| p.within(c, r)).all(|p| a.get(p) == Some(Tile::Veld)));
        }
    }

    #[test]
    fn alle_begaanbare_grond_hangt_aan_elkaar() {
        for a in maps() {
            assert_eq!(reach(&a, Pos { x: a.w / 2, y: a.h / 2 }).len(), a.passable_count());
        }
    }

    #[test]
    fn elke_gewone_kaart_heeft_bos_water_en_bergen() {
        for seed in 1..=30 {
            let a = Arena::generate(30, 20, &mut Rng::new(seed));
            let share = |t| a.positions().filter(|&p| a.get(p) == Some(t)).count() * 100 / 600;
            assert!((20..=40).contains(&share(Tile::Bos)), "bos {}", share(Tile::Bos));
            assert!((5..=18).contains(&share(Tile::Water)), "water {}", share(Tile::Water));
            assert!((4..=12).contains(&share(Tile::Berg)), "berg {}", share(Tile::Berg));
        }
    }
}

//! De opstelling bij de gong: de hoorn, de kring startplaatsen en waar de spullen liggen.

use crate::arena::{Arena, Pos, Tile};
use crate::rng::Rng;
use crate::terrain::ring_radius;
use crate::tribute::{Item, Weapon};
use crate::world::World;

/// Zo goed mogelijk in het midden, op een plek met zoveel mogelijk open grond eromheen.
pub(crate) fn horn_spot(arena: &Arena) -> Pos {
    let center = Pos { x: arena.w / 2, y: arena.h / 2 };
    let r = ring_radius(arena.w, arena.h);
    let room = |c: Pos| arena.positions().filter(|&p| p.within(c, r) && arena.is_passable(p)).count();
    arena
        .positions()
        .filter(|&p| p.within(center, 6) && arena.is_passable(p))
        .min_by_key(|&p| (usize::MAX - room(p), p.dist2(center)))
        .or_else(|| arena.nearest_passable(center))
        .unwrap_or(center)
}

/// `count` verschillende startplaatsen, gelijkmatig verdeeld over een cirkel rond de hoorn.
/// Waar de cirkel door water of bergen loopt, schuift de plaats zo weinig mogelijk op.
pub(crate) fn pedestals(arena: &Arena, horn: Pos, count: usize) -> Vec<Pos> {
    let r = ring_radius(arena.w, arena.h) as f32;
    let mut free: Vec<Pos> = arena.positions().filter(|&p| arena.is_passable(p)).collect();
    (0..count)
        .filter_map(|i| {
            let angle = std::f32::consts::TAU * (i as f32 / count as f32 - 0.25);
            let (x, y) = (horn.x as f32 + r * angle.cos(), horn.y as f32 + r * angle.sin());
            let cost = |p: Pos| {
                let aside = (p.x as f32 - x).powi(2) + (p.y as f32 - y).powi(2);
                let off_ring = (p.dist2(horn) as f32).sqrt() - r;
                aside + 4.0 * off_ring * off_ring + if p == horn { 1e6 } else { 0.0 }
            };
            let best = (0..free.len()).min_by(|&a, &b| cost(free[a]).total_cmp(&cost(free[b])))?;
            Some(free.swap_remove(best))
        })
        .collect()
}

/// Een zak lootjes: pas als hij leeg is, wordt hij opnieuw gevuld. Zo komt alles voor
/// en krijg je geen reeksen van hetzelfde.
struct Bag<T: Copy + 'static> {
    full: &'static [T],
    left: Vec<T>,
}

impl<T: Copy> Bag<T> {
    fn new(full: &'static [T]) -> Bag<T> {
        Bag { full, left: Vec::new() }
    }

    fn draw(&mut self, rng: &mut Rng) -> T {
        if self.left.is_empty() {
            self.left = self.full.to_vec();
            rng.shuffle(&mut self.left);
        }
        self.left.pop().expect("de zak is net gevuld")
    }
}

use Weapon::{Bijl, Boog, Drietand, Mes, Speer, Zwaard};
const HORN_WEAPONS: &[Weapon] = &[Mes, Mes, Mes, Bijl, Bijl, Speer, Speer, Drietand, Zwaard, Boog, Boog];
/// Ver van de hoorn ligt alleen eenvoudig spul.
const FIELD_WEAPONS: &[Weapon] = &[Mes, Mes, Mes, Bijl, Speer];
const HORN_GOODS: &[Item] = &[Item::Eten, Item::Eten, Item::Water, Item::Water, Item::Medicijn];
/// None staat voor een wapen.
const FIELD_GOODS: &[Option<Item>] = &[
    Some(Item::Eten),
    Some(Item::Eten),
    Some(Item::Eten),
    Some(Item::Water),
    Some(Item::Water),
    Some(Item::Water),
    Some(Item::Medicijn),
    None,
    None,
];

impl World {
    /// Legt de voorraden klaar: de helft plus wat extra wapens bij de hoorn, met het beste
    /// in het midden, en de rest verspreid over de arena.
    pub(crate) fn stock(&mut self, supplies: usize) {
        if supplies == 0 {
            return;
        }
        let extra = self.tributes.len() / 3;
        let near = supplies - supplies / 2;
        let weapons = extra + near * 3 / 10;
        self.stock_horn(weapons, near + extra - weapons);
        self.stock_field(supplies / 2);
    }

    fn stock_horn(&mut self, weapons: usize, goods: usize) {
        let horn = self.horn;
        let r = ring_radius(self.arena.w, self.arena.h);
        let mut spots: Vec<Pos> = self
            .arena
            .positions()
            // Vlak om de hoorn blijft het vrij, zodat hij zichtbaar is (behalve op een heel krappe kaart).
            .filter(|&p| p != horn && (r < 5 || !p.within(horn, 1)))
            .filter(|&p| p.within(horn, r - 2) && self.arena.is_passable(p))
            .collect();
        if spots.is_empty() {
            spots.push(horn);
        }
        self.rng.shuffle(&mut spots);
        spots.sort_by_key(|p| p.dist2(horn));

        let mut bag = Bag::new(HORN_WEAPONS);
        let mut pile: Vec<Weapon> = (0..weapons).map(|_| bag.draw(&mut self.rng)).collect();
        pile.sort_by_key(|w| std::cmp::Reverse(w.rank()));
        let mut bag = Bag::new(HORN_GOODS);
        let mut items: Vec<Item> = pile.into_iter().map(Item::Wapen).collect();
        items.extend((0..goods).map(|_| bag.draw(&mut self.rng)));
        for (k, item) in items.into_iter().enumerate() {
            self.items.push((spots[k % spots.len()], item));
        }
    }

    fn stock_field(&mut self, count: usize) {
        let horn = self.horn;
        let r = ring_radius(self.arena.w, self.arena.h);
        let land: Vec<Pos> = self.arena.positions().filter(|&p| self.arena.is_passable(p)).collect();
        let mut spots: Vec<Pos> = land.iter().copied().filter(|p| !p.within(horn, r + 1)).collect();
        if spots.is_empty() {
            spots = land;
        }
        let mut goods = Bag::new(FIELD_GOODS);
        let mut weapons = Bag::new(FIELD_WEAPONS);
        let mut placed: Vec<Pos> = Vec::new();
        for _ in 0..count {
            // De beste van een paar gokken: het verst van wat er al ligt.
            let tries: Vec<Pos> = (0..8).filter_map(|_| self.rng.pick(&spots)).collect();
            let room = |p: &Pos| placed.iter().map(|q| p.dist2(*q)).min().unwrap_or(i32::MAX);
            let Some(p) = tries.into_iter().max_by_key(room) else { return };
            placed.push(p);
            let wet = p.neighbors().iter().any(|&n| self.arena.get(n) == Some(Tile::Water));
            let wood = self.arena.get(p) == Some(Tile::Bos);
            // Niemand verliest een veldfles naast een meer, en in het bos groeit al eten.
            let item = match goods.draw(&mut self.rng) {
                Some(Item::Water) if wet => Item::Eten,
                Some(Item::Eten) if wood && !wet => Item::Water,
                Some(Item::Eten) if wood => Item::Medicijn,
                Some(item) => item,
                None => Item::Wapen(weapons.draw(&mut self.rng)),
            };
            self.items.push((p, item));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::vol;
    use crate::world::Settings;

    #[test]
    fn deelnemers_staan_in_een_cirkel_om_de_hoorn() {
        for seed in 1..=20 {
            let w = vol(seed);
            assert_eq!(w.horn, Pos { x: 15, y: 10 });
            for t in &w.tributes {
                let d = (t.pos.dist2(w.horn) as f32).sqrt();
                assert!((5.3..=6.7).contains(&d), "afstand {d}");
            }
            let mut seen: Vec<(i32, i32)> = w.tributes.iter().map(|t| (t.pos.x, t.pos.y)).collect();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), 24, "ieder een eigen plek");
        }
    }

    #[test]
    fn de_cirkel_is_gelijkmatig_ook_met_weinig_deelnemers() {
        let a = Arena::new(30, 20);
        let horn = horn_spot(&a);
        let four = pedestals(&a, horn, 4);
        let offsets: Vec<(i32, i32)> = four.iter().map(|p| (p.x - horn.x, p.y - horn.y)).collect();
        assert_eq!(offsets, vec![(0, -6), (6, 0), (0, 6), (-6, 0)]);
    }

    #[test]
    fn hoorn_wijkt_uit_voor_water_in_het_midden() {
        let mut a = Arena::new(30, 20);
        for p in a.positions().filter(|p| p.within(Pos { x: 15, y: 10 }, 2)).collect::<Vec<_>>() {
            a.set(p, Tile::Water);
        }
        let w = World::new(a, &Settings::default()).unwrap();
        assert!(w.arena.is_passable(w.horn));
        assert!(w.tributes.iter().all(|t| w.arena.is_passable(t.pos) && t.pos != w.horn));
    }

    #[test]
    fn beste_wapens_liggen_het_dichtst_bij_de_hoorn() {
        for seed in 1..=10 {
            let w = vol(seed);
            let weapons: Vec<(i32, u8)> = w
                .items
                .iter()
                .filter_map(|&(p, it)| match it {
                    Item::Wapen(x) if p.within(w.horn, 4) => Some((p.dist2(w.horn), x.rank())),
                    _ => None,
                })
                .collect();
            assert!(weapons.len() >= 8);
            assert!(weapons.iter().any(|&(_, rank)| rank == Boog.rank()));
            assert!(weapons.iter().all(|a| weapons.iter().all(|b| a.0 >= b.0 || a.1 >= b.1)));
        }
    }

    #[test]
    fn bij_de_gong_ligt_er_niets_op_de_startplaatsen() {
        let w = vol(4);
        assert!(w.items.iter().all(|(p, _)| !w.pedestals.contains(p) || !p.within(w.horn, 7)));
        let horn_pile = w.items.iter().filter(|(p, _)| p.within(w.horn, 4)).count();
        assert_eq!(horn_pile, 28);
    }

    #[test]
    fn veldvoorraden_liggen_verspreid() {
        let w = vol(6);
        let mut field: Vec<(i32, i32)> =
            w.items.iter().filter(|(p, _)| !p.within(w.horn, 7)).map(|(p, _)| (p.x, p.y)).collect();
        assert_eq!(field.len(), 20);
        field.sort();
        field.dedup();
        assert!(field.len() >= 19);
    }
}

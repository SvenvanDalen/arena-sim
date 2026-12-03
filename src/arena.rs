use crate::rng::Rng;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Veld,
    Bos,
    Water,
    Berg,
}

impl Tile {
    pub fn passable(self) -> bool {
        matches!(self, Tile::Veld | Tile::Bos)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub fn dist(self, o: Pos) -> i32 {
        (self.x - o.x).abs() + (self.y - o.y).abs()
    }

    pub fn neighbors(self) -> [Pos; 4] {
        let Pos { x, y } = self;
        [
            Pos { x: x + 1, y },
            Pos { x: x - 1, y },
            Pos { x, y: y + 1 },
            Pos { x, y: y - 1 },
        ]
    }
}

pub const MIN_SIZE: i32 = 10;
pub const MAX_SIZE: i32 = 60;

#[derive(Clone)]
pub struct Arena {
    pub w: i32,
    pub h: i32,
    tiles: Vec<Tile>,
}

impl Arena {
    pub fn new(w: i32, h: i32) -> Arena {
        let w = w.clamp(MIN_SIZE, MAX_SIZE);
        let h = h.clamp(MIN_SIZE, MAX_SIZE);
        Arena { w, h, tiles: vec![Tile::Veld; (w * h) as usize] }
    }

    fn index(&self, p: Pos) -> Option<usize> {
        (p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h).then(|| (p.y * self.w + p.x) as usize)
    }

    pub fn get(&self, p: Pos) -> Option<Tile> {
        self.index(p).map(|i| self.tiles[i])
    }

    pub fn set(&mut self, p: Pos, t: Tile) {
        if let Some(i) = self.index(p) {
            self.tiles[i] = t;
        }
    }

    pub fn is_passable(&self, p: Pos) -> bool {
        self.get(p).is_some_and(Tile::passable)
    }

    pub fn positions(&self) -> impl Iterator<Item = Pos> {
        let (w, h) = (self.w, self.h);
        (0..h).flat_map(move |y| (0..w).map(move |x| Pos { x, y }))
    }

    pub fn generate(w: i32, h: i32, rng: &mut Rng) -> Arena {
        let mut a = Arena::new(w, h);
        let area = a.w * a.h;
        for (tile, patches, steps) in [
            (Tile::Bos, area / 60, 30),
            (Tile::Water, area / 200, 18),
            (Tile::Berg, area / 220, 14),
        ] {
            for _ in 0..patches.max(1) {
                let mut p = Pos { x: rng.below(a.w as u32) as i32, y: rng.below(a.h as u32) as i32 };
                for _ in 0..steps {
                    a.set(p, tile);
                    let next = p.neighbors()[rng.below(4) as usize];
                    if a.get(next).is_some() {
                        p = next;
                    }
                }
            }
        }
        a
    }

    pub fn nearest_passable(&self, p: Pos) -> Option<Pos> {
        self.positions().filter(|&q| self.is_passable(q)).min_by_key(|&q| p.dist(q))
    }

    pub fn passable_count(&self) -> usize {
        self.tiles.iter().filter(|t| t.passable()).count()
    }

    /// Eerste stap van de kortste route naar een tegel waarvoor `goal` geldt.
    /// None als `from` al voldoet of als zo'n tegel onbereikbaar is.
    pub fn step_toward(&self, from: Pos, goal: impl Fn(Pos) -> bool) -> Option<Pos> {
        if goal(from) {
            return None;
        }
        let mut seen = vec![false; self.tiles.len()];
        seen[self.index(from)?] = true;
        let mut queue: VecDeque<(Pos, Option<Pos>)> = VecDeque::from([(from, None)]);
        while let Some((p, first)) = queue.pop_front() {
            for n in p.neighbors() {
                let Some(i) = self.index(n) else { continue };
                if seen[i] || !self.tiles[i].passable() {
                    continue;
                }
                seen[i] = true;
                let first = first.or(Some(n));
                if goal(n) {
                    return first;
                }
                queue.push_back((n, first));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buiten_de_kaart_doet_niets() {
        let mut a = Arena::new(10, 10);
        a.set(Pos { x: -1, y: 0 }, Tile::Water);
        assert_eq!(a.get(Pos { x: -1, y: 0 }), None);
        assert_eq!(a.passable_count(), 100);
    }

    #[test]
    fn route_gaat_om_water_heen() {
        let mut a = Arena::new(10, 10);
        for y in 0..9 {
            a.set(Pos { x: 5, y }, Tile::Water);
        }
        let goal = Pos { x: 9, y: 0 };
        let mut p = Pos { x: 0, y: 0 };
        for _ in 0..40 {
            if p == goal {
                break;
            }
            p = a.step_toward(p, |q| q == goal).unwrap();
            assert!(a.get(p).unwrap().passable());
        }
        assert_eq!(p, goal);
    }
}

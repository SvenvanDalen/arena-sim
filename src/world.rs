use crate::arena::{Arena, Pos, Tile};
use crate::rng::Rng;
use crate::tribute::{default_names, Item, Tribute, Weapon};

#[derive(Clone, Debug)]
pub struct Settings {
    /// 2..=24
    pub tributes: usize,
    /// 0..=100
    pub supplies: usize,
    pub seed: u64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { tributes: 12, supplies: 30, seed: 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Bezig,
    Winnaar(usize),
    GeenWinnaar,
}

#[derive(Clone)]
pub struct World {
    pub arena: Arena,
    pub tributes: Vec<Tribute>,
    pub items: Vec<(Pos, Item)>,
    pub tick: u32,
    pub log: Vec<String>,
    /// Brandende tegels met het aantal resterende ticks.
    pub fires: Vec<(Pos, u8)>,
    pub(crate) rng: Rng,
}

impl World {
    pub fn new(arena: Arena, s: &Settings) -> Result<World, String> {
        let count = s.tributes.clamp(2, 24);
        let supplies = s.supplies.min(100);
        let mut free: Vec<Pos> = arena.positions().filter(|&p| arena.is_passable(p)).collect();
        if free.len() < count {
            return Err(format!(
                "Te weinig begaanbaar land: {} tegels voor {} deelnemers.",
                free.len(),
                count
            ));
        }
        let land = free.clone();
        let mut rng = Rng::new(s.seed);
        let names = default_names();
        let tributes = (0..count)
            .map(|i| {
                let pos = free.swap_remove(rng.below(free.len() as u32) as usize);
                let mut stat = || 1 + rng.below(10) as u8;
                Tribute {
                    name: names[i].to_string(),
                    strength: stat(),
                    speed: stat(),
                    smarts: stat(),
                    hp: 100,
                    hunger: 0,
                    thirst: 0,
                    weapon: None,
                    ally: None,
                    kills: 0,
                    pos,
                }
            })
            .collect();
        let mut world = World { arena, tributes, items: Vec::new(), tick: 0, log: Vec::new(), fires: Vec::new(), rng };
        for _ in 0..supplies {
            let p = land[world.rng.below(land.len() as u32) as usize];
            let item = world.random_item();
            world.items.push((p, item));
        }
        Ok(world)
    }

    pub(crate) fn random_item(&mut self) -> Item {
        match self.rng.below(10) {
            0..=2 => Item::Eten,
            3..=5 => Item::Water,
            6 => Item::Wapen(Weapon::Mes),
            7 => Item::Wapen(Weapon::Speer),
            8 => Item::Wapen(Weapon::Boog),
            _ => Item::Medicijn,
        }
    }

    pub fn living(&self) -> usize {
        self.tributes.iter().filter(|t| t.alive()).count()
    }

    pub fn outcome(&self) -> Outcome {
        let mut alive = (0..self.tributes.len()).filter(|&i| self.tributes[i].alive());
        match (alive.next(), alive.next()) {
            (None, _) => Outcome::GeenWinnaar,
            (Some(i), None) => Outcome::Winnaar(i),
            _ => Outcome::Bezig,
        }
    }

    pub fn rename(&mut self, i: usize, name: &str) {
        let name = name.trim();
        if let Some(t) = self.tributes.get_mut(i) {
            if !name.is_empty() {
                t.name = name.to_string();
            }
        }
    }

    pub fn paint(&mut self, p: Pos, t: Tile) {
        if self.arena.get(p).is_none() {
            return;
        }
        if t != Tile::Bos {
            self.fires.retain(|(q, _)| *q != p);
        }
        if !t.passable() {
            if self.arena.is_passable(p) && self.arena.passable_count() == 1 {
                return;
            }
            self.arena.set(p, t);
            self.items.retain(|(q, _)| *q != p);
            if let Some(refuge) = self.arena.nearest_passable(p) {
                for tr in self.tributes.iter_mut().filter(|tr| tr.pos == p) {
                    tr.pos = refuge;
                }
            }
        } else {
            self.arena.set(p, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{Arena, Pos, Tile};
    use crate::tribute::{default_names, Item};

    #[test]
    fn start_zet_iedereen_op_begaanbaar_land() {
        let w = World::new(Arena::new(20, 20), &Settings::default()).unwrap();
        assert_eq!(w.living(), 12);
        assert!(w.tributes.iter().all(|t| t.hp == 100 && w.arena.get(t.pos).unwrap().passable()));
    }

    #[test]
    fn te_weinig_land_geeft_fout() {
        let mut a = Arena::new(10, 10);
        for x in 0..10 {
            for y in 0..10 {
                a.set(Pos { x, y }, Tile::Water);
            }
        }
        assert!(World::new(a, &Settings::default()).is_err());
    }

    #[test]
    fn water_tekenen_verplaatst_deelnemer_en_wist_voorraad() {
        let mut w = World::new(Arena::new(20, 20), &Settings::default()).unwrap();
        let p = w.tributes[0].pos;
        w.items.push((p, Item::Eten));
        w.paint(p, Tile::Water);
        assert_ne!(w.tributes[0].pos, p);
        assert!(w.arena.get(w.tributes[0].pos).unwrap().passable());
        assert!(w.items.iter().all(|(q, _)| *q != p));
    }

    #[test]
    fn laatste_begaanbare_tegel_blijft() {
        let s = Settings { tributes: 2, supplies: 0, seed: 1 };
        let mut w = World::new(Arena::new(10, 10), &s).unwrap();
        for p in w.arena.positions().collect::<Vec<_>>() {
            w.paint(p, Tile::Berg);
        }
        assert_eq!(w.arena.passable_count(), 1);
        assert!(w.tributes.iter().all(|t| w.arena.is_passable(t.pos)));
    }

    #[test]
    fn instellingen_worden_begrensd() {
        let s = Settings { tributes: 99, supplies: 999, seed: 1 };
        let w = World::new(Arena::new(30, 20), &s).unwrap();
        assert_eq!((w.tributes.len(), w.items.len()), (24, 100));
    }

    #[test]
    fn lege_naam_wordt_genegeerd() {
        let mut w = World::new(Arena::new(20, 20), &Settings::default()).unwrap();
        let old = w.tributes[0].name.clone();
        w.rename(0, "   ");
        assert_eq!(w.tributes[0].name, old);
    }

    #[test]
    fn standaardnamen_zijn_uniek() {
        let mut n = default_names().to_vec();
        n.sort();
        n.dedup();
        assert_eq!(n.len(), 24);
    }
}

//! Ingrepen van de spelmaker: voorraadpakketten en bosbrand.

use crate::arena::{Pos, Tile};
use crate::world::World;

const DURATION: u8 = 8;
const DAMAGE: i32 = 15;

impl World {
    /// Dropt één willekeurige voorraad. Geeft false op onbegaanbaar terrein.
    pub fn drop_package(&mut self, p: Pos) -> bool {
        if !self.arena.is_passable(p) {
            return false;
        }
        let item = self.random_item();
        self.items.push((p, item));
        self.note("De spelmaker dropt een voorraadpakket.".to_string());
        true
    }

    /// Steekt een bostegel in brand. Geeft false op ander terrein of als het al brandt.
    pub fn start_fire(&mut self, p: Pos) -> bool {
        if self.arena.get(p) != Some(Tile::Bos) || self.burning(p) {
            return false;
        }
        self.fires.push((p, DURATION));
        self.note("De spelmaker start een bosbrand.".to_string());
        true
    }

    pub(crate) fn burning(&self, p: Pos) -> bool {
        self.fires.iter().any(|(q, _)| *q == p)
    }

    /// Zet een stap weg van vuur binnen twee tegels. Geeft false als dat niet nodig of niet mogelijk is.
    pub(crate) fn flee_fire(&mut self, i: usize) -> bool {
        let here = self.tributes[i].pos;
        let nearest = self.fires.iter().map(|(p, _)| *p).filter(|p| here.dist(*p) <= 2).min_by_key(|p| here.dist(*p));
        nearest.is_some_and(|fire| self.flee(i, fire))
    }

    pub(crate) fn fire_damage(&self, p: Pos) -> i32 {
        if self.burning(p) { DAMAGE } else { 0 }
    }

    /// Laat het vuur overslaan en uitbranden. Uitgebrand bos wordt veld.
    pub(crate) fn burn(&mut self) {
        let mut new = Vec::new();
        for k in 0..self.fires.len() {
            for n in self.fires[k].0.neighbors() {
                if self.arena.get(n) == Some(Tile::Bos)
                    && !self.burning(n)
                    && !new.contains(&n)
                    && self.rng.below(100) < 30
                {
                    new.push(n);
                }
            }
        }
        for (p, left) in &mut self.fires {
            *left -= 1;
            if *left == 0 {
                self.arena.set(*p, Tile::Veld);
            }
        }
        self.fires.retain(|(_, left)| *left > 0);
        self.fires.extend(new.into_iter().map(|p| (p, DURATION)));
    }
}

#[cfg(test)]
mod tests {
    use crate::arena::{Pos, Tile};
    use crate::testutil::leeg;

    #[test]
    fn pakket_niet_op_water() {
        let mut w = leeg();
        let p = Pos { x: 3, y: 3 };
        w.paint(p, Tile::Water);
        assert!(!w.drop_package(p));
        assert!(w.items.is_empty());
    }

    #[test]
    fn pakket_op_veld_komt_in_het_logboek() {
        let mut w = leeg();
        let p = Pos { x: 3, y: 3 };
        assert!(w.drop_package(p));
        assert_eq!(w.items.len(), 1);
        assert_eq!(w.items[0].0, p);
        assert!(w.log.last().unwrap().contains("voorraadpakket"));
    }

    #[test]
    fn brand_alleen_in_bos_en_laat_veld_achter() {
        let mut w = leeg();
        let p = Pos { x: 3, y: 3 };
        assert!(!w.start_fire(p));
        w.paint(p, Tile::Bos);
        assert!(w.start_fire(p));
        assert!(!w.start_fire(p), "brandt al");
        assert!(w.log.last().unwrap().contains("bosbrand"));
        for _ in 0..9 {
            w.step();
        }
        assert_eq!(w.arena.get(p), Some(Tile::Veld));
        assert!(w.fires.is_empty());
    }

    #[test]
    fn brand_slaat_over_naar_bos() {
        let mut w = leeg();
        for x in 3..9 {
            w.paint(Pos { x, y: 3 }, Tile::Bos);
        }
        w.start_fire(Pos { x: 3, y: 3 });
        for _ in 0..80 {
            w.step();
        }
        assert!((4..9).any(|x| w.arena.get(Pos { x, y: 3 }) == Some(Tile::Veld)));
    }

    #[test]
    fn deelnemer_vlucht_voor_vuur() {
        let mut w = leeg();
        let p = Pos { x: 5, y: 5 };
        w.paint(p, Tile::Bos);
        w.tributes[0].pos = p;
        w.start_fire(p);
        w.step();
        assert_ne!(w.tributes[0].pos, p);
        assert_eq!(w.tributes[0].hp, 100);
    }

    #[test]
    fn ingesloten_deelnemer_verbrandt() {
        let mut w = leeg();
        let p = Pos { x: 5, y: 5 };
        w.paint(p, Tile::Bos);
        for n in p.neighbors() {
            w.paint(n, Tile::Berg);
        }
        w.tributes[0].pos = p;
        w.tributes[0].hp = 10;
        w.start_fire(p);
        w.step();
        assert!(!w.tributes[0].alive());
        assert!(w.log.iter().any(|l| l.contains("bosbrand") && l.contains(&w.tributes[0].name)));
    }

    #[test]
    fn overschilderen_dooft_het_vuur() {
        let mut w = leeg();
        let p = Pos { x: 3, y: 3 };
        w.paint(p, Tile::Bos);
        w.start_fire(p);
        w.paint(p, Tile::Water);
        assert!(w.fires.is_empty());
        for _ in 0..9 {
            w.step();
        }
        assert_eq!(w.arena.get(p), Some(Tile::Water));
    }
}

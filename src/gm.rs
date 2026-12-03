//! Ingrepen van de spelmaker: pakketten, brand, weer, beesten en het feestmaal.

use crate::arena::{Pos, Tile};
use crate::tribute::Item;
use crate::world::World;

const DURATION: u8 = 8;
const DAMAGE: i32 = 15;
const FEAST_HOURS: u32 = 12;
const MUTT_HP: i32 = 30;
const MUTT_LIFE: u32 = 36;
const MUTT_BITE: i32 = 10;
/// Zo lang zonder doden vindt de spelmaker het saai.
const BOREDOM: u32 = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Helder,
    Regen,
    Hitte,
    Vorst,
}

impl Weather {
    pub fn name(self) -> &'static str {
        match self {
            Weather::Helder => "helder",
            Weather::Regen => "regen",
            Weather::Hitte => "hitte",
            Weather::Vorst => "vorst",
        }
    }
}

/// Een gemuteerd beest.
#[derive(Clone, Copy, Debug)]
pub struct Mutt {
    pub pos: Pos,
    pub hp: i32,
    pub left: u32,
}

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

    /// Laat een gemuteerd beest los. Geeft false op onbegaanbaar terrein.
    pub fn release_mutt(&mut self, p: Pos) -> bool {
        if !self.arena.is_passable(p) {
            return false;
        }
        self.mutts.push(Mutt { pos: p, hp: MUTT_HP, left: MUTT_LIFE });
        self.note("De spelmaker laat een gemuteerd beest los.".to_string());
        true
    }

    pub fn set_weather(&mut self, weather: Weather) {
        if self.weather != weather {
            self.weather = weather;
            self.note(format!("Het weer slaat om: {}.", weather.name()));
        }
    }

    /// Voor iedereen ligt er iets nodigs bij de hoorn.
    pub fn feast(&mut self) {
        let mut spots: Vec<Pos> = self.arena.positions().filter(|&p| self.arena.is_passable(p)).collect();
        spots.sort_by_key(|&p| (p.dist(self.horn), p.y, p.x));
        spots.truncate(9);
        for i in self.alive_ids() {
            let item = match self.need(i) {
                Item::Eten if self.tributes[i].hunger <= 20 => Item::Medicijn,
                item => item,
            };
            let p = spots[self.rng.below(spots.len() as u32) as usize];
            self.items.push((p, item));
            let t = &self.tributes[i];
            let want = t.bold || t.wounded || t.hunger > 40 || t.weapon.is_none();
            self.tributes[i].bold = want;
            self.tributes[i].asleep = false;
        }
        self.feast_until = self.tick + FEAST_HOURS;
        self.note("De spelmaker kondigt een feestmaal bij de hoorn aan.".to_string());
    }

    pub fn feasting(&self) -> bool {
        self.tick < self.feast_until
    }

    /// De spelmaker grijpt zelf in als het te lang rustig blijft.
    pub(crate) fn direct(&mut self) {
        if self.hour() == 6 {
            let weather = match self.rng.below(10) {
                0..=6 => Weather::Helder,
                7 => Weather::Regen,
                8 => Weather::Hitte,
                _ => Weather::Vorst,
            };
            self.set_weather(weather);
        }
        if self.hour() != 12 || self.living() <= 2 || self.tick < self.last_death + BOREDOM {
            return;
        }
        self.last_death = self.tick;
        let ids = self.alive_ids();
        let target = self.tributes[ids[self.rng.below(ids.len() as u32) as usize]].pos;
        match self.rng.below(3) {
            0 => self.feast(),
            1 => {
                let near = self
                    .arena
                    .positions()
                    .filter(|&p| self.arena.is_passable(p) && p.dist(target) >= 4)
                    .min_by_key(|&p| p.dist(target));
                if let Some(p) = near {
                    self.release_mutt(p);
                }
            }
            _ => {
                let wood = self
                    .arena
                    .positions()
                    .filter(|&p| self.arena.get(p) == Some(Tile::Bos))
                    .min_by_key(|&p| p.dist(target));
                match wood {
                    Some(p) => {
                        self.start_fire(p);
                    }
                    None => self.feast(),
                }
            }
        }
    }

    /// Beesten jagen op de dichtstbijzijnde deelnemer.
    pub(crate) fn prowl(&mut self) {
        for k in 0..self.mutts.len() {
            let here = self.mutts[k].pos;
            let prey = self.alive_ids().into_iter().min_by_key(|&i| here.dist(self.tributes[i].pos));
            let Some(i) = prey else { break };
            let target = self.tributes[i].pos;
            if here.dist(target) > 1 {
                if let Some(next) = self.arena.step_toward(here, |q| q.dist(target) <= 1) {
                    self.mutts[k].pos = next;
                }
            }
            if self.mutts[k].pos.dist(target) <= 1 {
                self.tributes[i].asleep = false;
                let back = self.tributes[i].strength as i32 + self.tributes[i].weapon.map_or(0, |w| w.bonus());
                self.mutts[k].hp -= back;
                let bite = MUTT_BITE + self.rng.below(6) as i32;
                self.hurt(i, bite, "wordt verscheurd door een gemuteerd beest");
            }
            self.mutts[k].left -= 1;
        }
        self.mutts.retain(|m| m.hp > 0 && m.left > 0);
    }

    pub(crate) fn burning(&self, p: Pos) -> bool {
        self.fires.iter().any(|(q, _)| *q == p)
    }

    /// Zet een stap weg van vuur binnen twee tegels. Geeft false als dat niet nodig of niet mogelijk is.
    pub(crate) fn flee_fire(&mut self, i: usize) -> bool {
        let here = self.tributes[i].pos;
        let nearest = self.fires.iter().map(|(p, _)| *p).filter(|p| here.dist(*p) <= 2).min_by_key(|p| here.dist(*p));
        nearest.is_some_and(|fire| {
            self.tributes[i].asleep = false;
            self.flee(i, fire)
        })
    }

    pub(crate) fn fire_damage(&self, p: Pos) -> i32 {
        if self.burning(p) { DAMAGE } else { 0 }
    }

    /// Laat het vuur overslaan en uitbranden. Uitgebrand bos wordt veld.
    pub(crate) fn burn(&mut self) {
        let spread = if self.weather == Weather::Regen { 8 } else { 30 };
        let mut new = Vec::new();
        for k in 0..self.fires.len() {
            for n in self.fires[k].0.neighbors() {
                if self.arena.get(n) == Some(Tile::Bos)
                    && !self.burning(n)
                    && !new.contains(&n)
                    && self.rng.below(100) < spread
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
    use super::*;
    use crate::testutil::{leeg, vol};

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

    #[test]
    fn beest_jaagt_en_bijt() {
        let mut w = leeg();
        let p = w.tributes[0].pos;
        assert!(w.release_mutt(Pos { x: p.x + 3, y: p.y }));
        for _ in 0..3 {
            w.step();
        }
        assert!(w.tributes[0].hp < 100);
    }

    #[test]
    fn feestmaal_legt_voor_ieder_iets_bij_de_hoorn() {
        let mut w = vol(2);
        let before = w.items.len();
        w.feast();
        assert_eq!(w.items.len(), before + 24);
        assert!(w.feasting());
        assert!(w.items[before..].iter().all(|(p, _)| p.dist(w.horn) <= 4));
    }
}

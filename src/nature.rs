//! Wat de arena met een lichaam doet: honger, dorst, slaap, kou, wonden, gif en vallen.

use crate::arena::{Pos, Tile};
use crate::gm::Weather;
use crate::tribute::Skill;
use crate::world::World;

/// Vanaf deze tick (dag 31) kost elke tick leven.
pub(crate) const CLOSING: u32 = 720;
/// Vanaf zoveel schade kan een wond gaan ontsteken.
const DEEP_CUT: i32 = 16;
const TRAP_DAMAGE: i32 = 35;

impl World {
    /// Doet schade; wie daaraan bezwijkt, krijgt `cause` in het logboek.
    pub(crate) fn hurt(&mut self, i: usize, damage: i32, cause: &str) {
        if !self.tributes[i].alive() {
            return;
        }
        self.tributes[i].hp -= damage;
        if !self.tributes[i].alive() {
            let text = format!("{} {cause}.", self.tributes[i].name);
            self.die(i, text);
        }
    }

    /// Kanonschot: noteert de dood en laat de uitrusting achter.
    pub(crate) fn die(&mut self, i: usize, text: String) {
        self.note(format!("{text} Er klinkt een kanonschot."));
        self.fallen.push(i);
        self.last_death = self.tick;
        let t = &mut self.tributes[i];
        t.hp = t.hp.min(0);
        t.asleep = false;
        t.bond = None;
        let (pos, weapon, lover) = (t.pos, t.weapon.take(), t.lover.take());
        if let Some(w) = weapon {
            self.items.push((pos, crate::tribute::Item::Wapen(w)));
        }
        if let Some(l) = lover {
            self.tributes[l].lover = None;
            if self.tributes[l].alive() {
                self.tributes[l].strength = (self.tributes[l].strength + 2).min(10);
                let text = format!("{} zweert wraak.", self.tributes[l].name);
                self.note(text);
            }
        }
    }

    /// 's Avonds verschijnen de gevallenen van de dag in de lucht.
    pub(crate) fn evening(&mut self) {
        if self.hour() == 21 {
            self.sky = std::mem::take(&mut self.fallen);
            if !self.sky.is_empty() {
                let faces: Vec<String> = self
                    .sky
                    .iter()
                    .map(|&i| format!("{} (district {})", self.tributes[i].name, self.tributes[i].district))
                    .collect();
                self.note(format!("In de lucht verschijnen: {}.", faces.join(", ")));
            }
        } else if self.hour() == 23 {
            self.sky.clear();
        }
    }

    /// Gaat liggen, blijft liggen of wordt wakker. Geeft true als de beurt aan slaap opgaat.
    pub(crate) fn sleep(&mut self, i: usize) -> bool {
        let night = self.night();
        let feast = self.feasting() && self.tributes[i].bold;
        let t = &mut self.tributes[i];
        let urgent = t.thirst >= 80 || t.hunger >= 90 || feast;
        t.asleep = !urgent && if t.asleep { t.fatigue > 0 && (night || t.fatigue > 12) } else { night && t.fatigue >= 14 };
        if t.asleep {
            t.fatigue = (t.fatigue - 4).max(0);
            t.hp = (t.hp + 1).min(100);
        } else {
            t.fatigue = (t.fatigue + 1).min(40);
        }
        t.asleep
    }

    /// Uit het zicht: slapend in een boom, of gecamoufleerd in het bos.
    pub(crate) fn hidden(&self, i: usize) -> bool {
        let t = &self.tributes[i];
        if self.arena.get(t.pos) != Some(Tile::Bos) {
            return false;
        }
        (t.skill == Skill::Klimmen && t.asleep) || (t.skill == Skill::Camouflage && !(self.tick as usize + i).is_multiple_of(3))
    }

    /// Soms zet iemand die dat kan een val.
    pub(crate) fn set_trap(&mut self, i: usize) {
        let t = &self.tributes[i];
        let (p, skill) = (t.pos, t.skill);
        let own = self.traps.iter().filter(|(_, o)| *o == i).count();
        if skill != Skill::Vallen || own >= 3 || p == self.horn || self.traps.iter().any(|(q, _)| *q == p) {
            return;
        }
        // Slim neergelegd: vooral waar anderen komen drinken of dekking zoeken.
        let chance = if p.neighbors().iter().any(|&n| self.arena.get(n) == Some(Tile::Water)) {
            18
        } else if self.arena.get(p) == Some(Tile::Bos) {
            6
        } else {
            2
        };
        if self.rng.below(100) < chance {
            self.traps.push((p, i));
            let text = format!("{} zet een val.", self.tributes[i].name);
            self.note(text);
        }
    }

    pub(crate) fn spring_trap(&mut self, i: usize) {
        let p: Pos = self.tributes[i].pos;
        let found = self.traps.iter().position(|&(q, o)| q == p && o != i && !self.allied(i, o));
        let Some(k) = found else { return };
        let (_, owner) = self.traps.remove(k);
        let text = format!("{} trapt in een val van {}.", self.tributes[i].name, self.tributes[owner].name);
        self.note(text);
        self.tributes[i].wounded = true;
        self.hurt(i, TRAP_DAMAGE, "overleeft de val niet");
        if !self.tributes[i].alive() {
            self.tributes[owner].kills += 1;
        }
    }

    /// Een klap die diep genoeg is, kan gaan ontsteken.
    pub(crate) fn maybe_wound(&mut self, i: usize, damage: i32) {
        if damage >= DEEP_CUT && self.tributes[i].alive() && self.rng.below(100) < 30 {
            self.tributes[i].wounded = true;
        }
    }

    /// Eten uit het bos of uit het water, met kans op giftige bessen.
    fn forage(&mut self, i: usize) {
        let p = self.tributes[i].pos;
        let skill = self.tributes[i].skill;
        let wood = self.arena.get(p) == Some(Tile::Bos);
        let fish = skill == Skill::Vissen && p.neighbors().iter().any(|&n| self.arena.get(n) == Some(Tile::Water));
        let chance = match skill {
            Skill::Planten if wood => 35,
            _ if wood => 20,
            _ if fish => 30,
            _ => return,
        };
        if self.rng.below(100) >= chance {
            return;
        }
        let careless = wood && skill != Skill::Planten && self.tributes[i].hunger > 70;
        if careless && self.rng.below(100) < 3 {
            let text = format!("{} eet giftige bessen.", self.tributes[i].name);
            self.note(text);
            self.hurt(i, 45, "bezwijkt aan het gif");
        } else {
            let t = &mut self.tributes[i];
            t.hunger = (t.hunger - 40).max(0);
        }
    }

    /// Schade van de omgeving na een uur.
    pub(crate) fn suffer(&mut self, i: usize) {
        self.forage(i);
        let hour = self.tick;
        let t = &self.tributes[i];
        if t.wounded {
            let cure = if t.skill == Skill::Genezen { 10 } else { 1 };
            if self.rng.below(100) < cure {
                self.tributes[i].wounded = false;
            } else if hour.is_multiple_of(2) {
                self.hurt(i, 1, "sterft aan een ontstoken wond");
            }
        }
        let t = &self.tributes[i];
        let open = self.arena.get(t.pos) == Some(Tile::Veld);
        let freezing = self.weather == Weather::Vorst && (self.night() || open);
        let chilly = self.night() && open && !t.asleep && hour.is_multiple_of(4);
        if freezing && hour.is_multiple_of(2) || chilly {
            self.hurt(i, 1, "bevriest in de nacht");
        }
        self.hurt(i, self.fire_damage(self.tributes[i].pos), "komt om in de bosbrand");
        if self.tributes[i].thirst >= 100 {
            self.hurt(i, 3, "bezwijkt van de dorst");
        }
        if self.tributes[i].hunger >= 100 {
            self.hurt(i, 3, "bezwijkt van de honger");
        }
        if self.tick >= CLOSING {
            self.hurt(i, 1 + (self.tick - CLOSING) as i32 / 48, "overleeft het sluiten van de arena niet");
        }
    }

    /// Honger en dorst van één uur, afhankelijk van het weer.
    pub(crate) fn metabolise(&mut self, i: usize) {
        let weather = self.weather;
        let asleep = self.tributes[i].asleep;
        let t = &mut self.tributes[i];
        t.hunger = (t.hunger + 1).min(100);
        t.thirst = match weather {
            Weather::Regen => (t.thirst - 3).max(0),
            Weather::Hitte => (t.thirst + 3).min(100),
            _ if asleep => (t.thirst + 1).min(100),
            _ => (t.thirst + 2).min(100),
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::arena::Tile;
    use crate::gm::Weather;
    use crate::testutil::leeg;
    use crate::tribute::Skill;

    #[test]
    fn dood_geeft_een_kanonschot_en_s_avonds_een_portret() {
        let mut w = leeg();
        w.tributes[0].hp = 1;
        w.tributes[0].thirst = 100;
        w.step();
        assert!(w.log.iter().any(|l| l.contains("kanonschot")));
        while w.hour() != 21 {
            w.tick += 1;
        }
        w.evening();
        assert_eq!(w.sky, vec![0]);
        assert!(w.log.last().unwrap().contains("In de lucht"));
    }

    #[test]
    fn vermoeid_slaapt_s_nachts_en_herstelt() {
        let mut w = leeg();
        w.tick = 14;
        assert!(w.night());
        w.tributes[0].fatigue = 20;
        w.tributes[0].hp = 50;
        w.step();
        assert!(w.tributes[0].asleep);
        assert_eq!(w.tributes[0].hp, 51);
    }

    #[test]
    fn regen_lest_de_dorst() {
        let mut w = leeg();
        w.weather = Weather::Regen;
        w.tributes[0].thirst = 50;
        w.step();
        assert_eq!(w.tributes[0].thirst, 47);
    }

    #[test]
    fn val_verwondt_een_vreemde() {
        let mut w = leeg();
        w.traps.push((w.tributes[0].pos, 1));
        w.spring_trap(0);
        assert_eq!(w.tributes[0].hp, 65);
        assert!(w.tributes[0].wounded && w.traps.is_empty());
    }

    #[test]
    fn klimmer_slaapt_ongezien_in_een_boom() {
        let mut w = leeg();
        let p = w.tributes[0].pos;
        w.paint(p, Tile::Bos);
        w.tributes[0].skill = Skill::Klimmen;
        w.tributes[0].asleep = true;
        assert!(w.hidden(0));
    }
}

//! Bondjes, verraad, geliefden en sponsors.

use crate::tribute::{career_district, Item};
use crate::world::{World, CAREERS};

const MAX_BOND: usize = 4;

impl World {
    fn bond_size(&self, bond: u32) -> usize {
        self.tributes.iter().filter(|t| t.alive() && t.bond == Some(bond)).count()
    }

    /// Probeert `i` en `j` in één bondje te krijgen. Geeft true als dat lukt.
    pub(crate) fn try_bond(&mut self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.tributes[i], &self.tributes[j]);
        let mut chance = a.smarts as u32 * 2;
        if a.district == b.district {
            chance *= 3;
        }
        let (bond, newcomer) = match (a.bond, b.bond) {
            (None, None) => (None, None),
            (Some(g), None) => (Some(g), Some(j)),
            (None, Some(g)) => (Some(g), Some(i)),
            _ => return false,
        };
        // Een vol bondje, of beroeps die geen buitenstaanders willen.
        if let (Some(g), Some(n)) = (bond, newcomer) {
            if self.bond_size(g) >= MAX_BOND || (g == CAREERS && !career_district(self.tributes[n].district)) {
                return false;
            }
        }
        // Een bondje met alle overlevenden zou meteen weer breken.
        if bond.map_or(2, |g| self.bond_size(g) + 1) >= self.living() {
            return false;
        }
        if self.rng.below(100) >= chance {
            return false;
        }
        let bond = bond.unwrap_or_else(|| {
            self.next_bond += 1;
            self.next_bond
        });
        self.tributes[i].bond = Some(bond);
        self.tributes[j].bond = Some(bond);
        let text = format!("{} en {} sluiten een bondje.", self.tributes[i].name, self.tributes[j].name);
        self.note(text);
        true
    }

    /// Als alleen nog één bondje over is, moet het breken. Geliefden doen dat niet.
    pub(crate) fn break_last_alliance(&mut self) {
        let alive = self.alive_ids();
        let Some(&first) = alive.first() else { return };
        if alive.len() < 2 || !alive.iter().all(|&j| j == first || self.allied(first, j)) {
            return;
        }
        for &i in &alive {
            self.tributes[i].bond = None;
        }
        self.note("Het laatste bondje breekt.".to_string());
    }

    /// Eén uur samenzijn: soms ontstaat liefde, soms verraad.
    pub(crate) fn mingle(&mut self, i: usize) {
        if self.tributes[i].bond.is_none() {
            return;
        }
        let near: Vec<usize> = self
            .alive_ids()
            .into_iter()
            .filter(|&j| j != i && self.allied(i, j) && self.tributes[i].pos.dist(self.tributes[j].pos) <= 1)
            .collect();
        for j in near {
            let (a, b) = (&self.tributes[i], &self.tributes[j]);
            if a.lover.is_none() && b.lover.is_none() && a.district == b.district && a.female != b.female {
                if self.rng.below(100) < 2 {
                    self.fall_in_love(i, j);
                }
            } else if a.lover != Some(j) && self.living() <= 8 && self.rng.below(1000) < 8 {
                self.betray(i, j);
                return;
            }
        }
    }

    pub(crate) fn fall_in_love(&mut self, i: usize, j: usize) {
        self.tributes[i].lover = Some(j);
        self.tributes[j].lover = Some(i);
        for k in [i, j] {
            self.tributes[k].popularity = (self.tributes[k].popularity + 3).min(10);
        }
        let text = format!(
            "{} en {} worden verliefd. Het publiek smult ervan.",
            self.tributes[i].name, self.tributes[j].name
        );
        self.note(text);
    }

    pub(crate) fn betray(&mut self, i: usize, j: usize) {
        self.tributes[i].bond = None;
        let text = format!("{} verraadt {}!", self.tributes[i].name, self.tributes[j].name);
        self.note(text);
        self.strike(i, j);
    }

    /// Wat deze deelnemer nu het hardst nodig heeft.
    pub(crate) fn need(&mut self, i: usize) -> Item {
        let t = &self.tributes[i];
        if t.wounded || t.hp < 60 {
            Item::Medicijn
        } else if t.thirst > 50 {
            Item::Water
        } else if t.hunger > 50 {
            Item::Eten
        } else if t.weapon.is_none() {
            Item::Wapen(self.random_weapon())
        } else {
            Item::Eten
        }
    }

    /// Een parachute met precies wat nodig is. Geeft false als de deelnemer er niet meer is.
    pub fn sponsor(&mut self, i: usize) -> bool {
        if !self.tributes.get(i).is_some_and(|t| t.alive()) {
            return false;
        }
        let item = self.need(i);
        let text = format!("Een parachute van een sponsor brengt {} {}.", self.tributes[i].name, item.name());
        self.note(text);
        self.take(i, item);
        true
    }

    /// Eens per dag beslissen de sponsors; wie indruk maakt, krijgt meer.
    pub(crate) fn sponsors(&mut self) {
        for i in self.alive_ids() {
            let t = &self.tributes[i];
            let needy = t.wounded || t.hp < 60 || t.thirst > 50 || t.hunger > 50;
            let appeal = t.popularity as u32 + t.score as u32 + 2 * t.kills;
            if needy && self.rng.below(100) < appeal {
                self.sponsor(i);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testutil::{leeg, vol};
    use crate::world::Outcome;

    #[test]
    fn laatste_bondje_breekt() {
        let mut w = leeg();
        w.tributes[0].bond = Some(5);
        w.tributes[1].bond = Some(5);
        w.step();
        assert!(!w.allied(0, 1));
        assert!(w.log.iter().any(|l| l.contains("breekt")));
    }

    #[test]
    fn na_de_laatste_breuk_komt_er_geen_nieuw_bondje() {
        let mut w = leeg();
        w.tributes[0].smarts = 10;
        w.tributes[1].smarts = 10;
        assert!((0..100).all(|_| !w.try_bond(0, 1)));
    }

    #[test]
    fn geliefden_winnen_samen() {
        let mut w = leeg();
        w.fall_in_love(0, 1);
        assert_eq!(w.outcome(), Outcome::Duo(0, 1));
    }

    #[test]
    fn verraad_doet_pijn_en_verbreekt_de_band() {
        let mut w = vol(1);
        w.tributes[2].pos = w.tributes[0].pos;
        w.betray(0, 2);
        assert!(!w.allied(0, 2));
        assert!(w.tributes[2].hp < 100);
    }

    #[test]
    fn sponsor_geeft_wat_nodig_is() {
        let mut w = leeg();
        w.tributes[0].thirst = 80;
        assert!(w.sponsor(0));
        assert_eq!(w.tributes[0].thirst, 0);
        w.tributes[1].hp = 0;
        assert!(!w.sponsor(1));
    }
}

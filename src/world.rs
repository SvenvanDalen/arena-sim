use crate::arena::{Arena, Pos, Tile};
use crate::gm::{Mutt, Weather};
use crate::rng::Rng;
use crate::tribute::{career_district, default_names, Item, Skill, Tribute, Weapon};

/// De wedstrijd begint om acht uur 's ochtends.
const START_HOUR: u32 = 8;
/// Nummer van het bondje van de beroeps.
pub(crate) const CAREERS: u32 = 0;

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
        Settings { tributes: 24, supplies: 40, seed: 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Bezig,
    Winnaar(usize),
    /// De twee geliefden winnen samen.
    Duo(usize, usize),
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
    /// Plek van de hoorn.
    pub horn: Pos,
    pub weather: Weather,
    pub mutts: Vec<Mutt>,
    /// Vallen met degene die ze zette.
    pub traps: Vec<(Pos, usize)>,
    /// Gevallenen die nu in de lucht te zien zijn.
    pub sky: Vec<usize>,
    pub(crate) fallen: Vec<usize>,
    pub(crate) last_death: u32,
    pub(crate) feast_until: u32,
    pub(crate) next_bond: u32,
    pub(crate) rng: Rng,
}

impl World {
    pub fn new(arena: Arena, s: &Settings) -> Result<World, String> {
        let count = s.tributes.clamp(2, 24);
        let supplies = s.supplies.min(100);
        let mut land: Vec<Pos> = arena.positions().filter(|&p| arena.is_passable(p)).collect();
        if land.len() < count {
            return Err(format!(
                "Te weinig begaanbaar land: {} tegels voor {} deelnemers.",
                land.len(),
                count
            ));
        }
        let center = Pos { x: arena.w / 2, y: arena.h / 2 };
        let horn = arena.nearest_passable(center).unwrap_or(center);
        let mut rng = Rng::new(s.seed);

        // Startplaatsen: een kring rond de hoorn, aangevuld als daar te weinig land is.
        let mut spots = land.clone();
        spots.sort_by_key(|&p| ((p.dist(horn) - 5).abs(), p.y, p.x));
        spots.truncate((count * 2).max(count));
        let names = default_names();
        let tributes = (0..count)
            .map(|i| {
                let pos = spots.swap_remove(rng.below(spots.len() as u32) as usize);
                let district = (i / 2) as u8 + 1;
                let age = 12 + rng.below(7) as u8;
                let career = career_district(district);
                let mut stat = |bonus: i32| (1 + rng.below(10) as i32 + bonus).clamp(1, 10) as u8;
                let strength = stat(if career { 2 } else { 0 } + if age < 14 { -2 } else { 0 });
                let speed = stat(0);
                let smarts = stat(0);
                Tribute {
                    name: names[i].to_string(),
                    district,
                    female: i % 2 == 0,
                    age,
                    skill: Skill::of_district(district),
                    score: 0,
                    popularity: 0,
                    strength,
                    speed,
                    smarts,
                    hp: 100,
                    hunger: 0,
                    thirst: 0,
                    fatigue: 0,
                    asleep: false,
                    wounded: false,
                    weapon: None,
                    bond: (count >= 8 && career).then_some(CAREERS),
                    lover: None,
                    bold: career || rng.below(100) < 30,
                    kills: 0,
                    pos,
                }
            })
            .collect();
        let mut world = World {
            arena,
            tributes,
            items: Vec::new(),
            tick: 0,
            log: Vec::new(),
            fires: Vec::new(),
            horn,
            weather: Weather::Helder,
            mutts: Vec::new(),
            traps: Vec::new(),
            sky: Vec::new(),
            fallen: Vec::new(),
            last_death: 0,
            feast_until: 0,
            next_bond: CAREERS + 1,
            rng,
        };
        // De helft van de voorraden en wat extra wapens liggen bij de hoorn.
        land.sort_by_key(|&p| (p.dist(horn), p.y, p.x));
        let pile = land.len().min(13);
        for k in 0..supplies {
            let from = if k % 2 == 0 { pile } else { land.len() };
            let p = land[world.rng.below(from as u32) as usize];
            let item = world.random_item();
            world.items.push((p, item));
        }
        if supplies > 0 {
            for _ in 0..count / 3 {
                let p = land[world.rng.below(pile as u32) as usize];
                let weapon = world.random_weapon();
                world.items.push((p, Item::Wapen(weapon)));
            }
        }
        Ok(world)
    }

    /// Loting, training en interviews. Eén keer aanroepen, vlak voor de eerste tick.
    pub fn begin(&mut self) {
        for i in 0..self.tributes.len() {
            let volunteer = self.rng.below(100) < if career_district(self.tributes[i].district) { 35 } else { 3 };
            let luck = self.rng.below(4) as i32;
            let charm = 1 + self.rng.below(10) as u8;
            let t = &mut self.tributes[i];
            let average = (t.strength as i32 + t.speed as i32 + t.smarts as i32) / 3;
            t.score = (average + luck + (t.skill == Skill::Vechten) as i32).clamp(1, 12) as u8;
            t.popularity = charm;
            let how = if volunteer { "meldt zich vrijwillig" } else { "wordt geloot" };
            let text = format!(
                "{} ({} jaar) {how} voor district {}. Training: {}, interview: {}.",
                t.name, t.age, t.district, t.score, t.popularity
            );
            self.note(text);
        }
        self.note("De gong klinkt. Laat het spel beginnen!".to_string());
    }

    pub(crate) fn random_weapon(&mut self) -> Weapon {
        match self.rng.below(12) {
            0..=3 => Weapon::Mes,
            4..=5 => Weapon::Bijl,
            6..=7 => Weapon::Speer,
            8 => Weapon::Drietand,
            9 => Weapon::Zwaard,
            _ => Weapon::Boog,
        }
    }

    pub(crate) fn random_item(&mut self) -> Item {
        match self.rng.below(10) {
            0..=2 => Item::Eten,
            3..=5 => Item::Water,
            6..=8 => Item::Wapen(self.random_weapon()),
            _ => Item::Medicijn,
        }
    }

    /// Uur van de dag, 0..24.
    pub fn hour(&self) -> u32 {
        (self.tick + START_HOUR) % 24
    }

    pub fn day(&self) -> u32 {
        (self.tick + START_HOUR) / 24 + 1
    }

    pub fn night(&self) -> bool {
        !(6..21).contains(&self.hour())
    }

    pub fn living(&self) -> usize {
        self.tributes.iter().filter(|t| t.alive()).count()
    }

    pub(crate) fn alive_ids(&self) -> Vec<usize> {
        (0..self.tributes.len()).filter(|&i| self.tributes[i].alive()).collect()
    }

    pub fn outcome(&self) -> Outcome {
        match self.alive_ids()[..] {
            [] => Outcome::GeenWinnaar,
            [i] => Outcome::Winnaar(i),
            [i, j] if self.tributes[i].lover == Some(j) => Outcome::Duo(i, j),
            _ => Outcome::Bezig,
        }
    }

    pub fn allied(&self, i: usize, j: usize) -> bool {
        self.tributes[i].bond.is_some() && self.tributes[i].bond == self.tributes[j].bond
    }

    pub fn rename(&mut self, i: usize, name: &str) {
        let name = name.trim();
        if let Some(t) = self.tributes.get_mut(i) {
            if !name.is_empty() {
                t.name = name.to_string();
            }
        }
    }

    pub(crate) fn note(&mut self, text: String) {
        let day = self.day();
        self.log.push(format!("Dag {day}: {text}"));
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
            self.traps.retain(|(q, _)| *q != p);
            if let Some(refuge) = self.arena.nearest_passable(p) {
                for tr in self.tributes.iter_mut().filter(|tr| tr.pos == p) {
                    tr.pos = refuge;
                }
                for m in self.mutts.iter_mut().filter(|m| m.pos == p) {
                    m.pos = refuge;
                }
                if self.horn == p {
                    self.horn = refuge;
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
    use crate::testutil::vol;

    #[test]
    fn start_zet_iedereen_op_begaanbaar_land() {
        let w = World::new(Arena::new(20, 20), &Settings::default()).unwrap();
        assert_eq!(w.living(), 24);
        assert!(w.tributes.iter().all(|t| t.hp == 100 && w.arena.is_passable(t.pos)));
        assert!(w.tributes.iter().all(|t| t.pos.dist(w.horn) <= 8), "kring rond de hoorn");
    }

    #[test]
    fn elk_district_levert_een_meisje_en_een_jongen() {
        let w = vol(3);
        for d in 1..=12 {
            let pair: Vec<_> = w.tributes.iter().filter(|t| t.district == d).collect();
            assert_eq!(pair.len(), 2);
            assert_ne!(pair[0].female, pair[1].female);
        }
        assert!(w.tributes.iter().all(|t| (12..=18).contains(&t.age)));
    }

    #[test]
    fn beroeps_beginnen_samen() {
        let w = vol(1);
        assert!(w.allied(0, 2) && w.allied(0, 6));
        assert!(!w.allied(0, 4));
    }

    #[test]
    fn loting_en_training_komen_in_het_logboek() {
        let mut w = vol(1);
        w.begin();
        assert!(w.tributes.iter().all(|t| (1..=12).contains(&t.score) && (1..=10).contains(&t.popularity)));
        assert_eq!(w.log.len(), 25);
    }

    #[test]
    fn te_weinig_land_geeft_fout() {
        let mut a = Arena::new(10, 10);
        for p in a.positions().collect::<Vec<_>>() {
            a.set(p, Tile::Water);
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
        assert!(w.arena.is_passable(w.tributes[0].pos));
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
        assert_eq!((w.tributes.len(), w.items.len()), (24, 108));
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

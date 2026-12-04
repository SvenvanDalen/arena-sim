use crate::arena::{Arena, Pos, Tile};
use crate::brain::Brain;
use crate::gm::{Mutt, Weather};
use crate::layout::{horn_spot, pedestals};
use crate::rng::Rng;
use crate::tribute::{career_district, default_names, Item, Skill, Tribute, Weapon};
use std::sync::Arc;

/// De wedstrijd begint om acht uur 's ochtends.
const START_HOUR: u32 = 8;
/// Nummer van het bondje van de beroeps.
pub(crate) const CAREERS: u32 = 0;

/// Kracht, snelheid en slimheid. Leeftijd en afkomst tellen mee, en niemand is in alles hopeloos.
fn roll_stats(rng: &mut Rng, age: u8, skill: Skill, career: bool) -> [u8; 3] {
    let young = (age < 14) as i32;
    let grown = (age >= 17) as i32;
    let bonus = [
        2 * career as i32 - 2 * young + grown + (skill == Skill::Klimmen) as i32,
        young,
        grown + (skill == Skill::Vallen) as i32,
    ];
    let mut stats = bonus.map(|b| (rng.stat() + b).clamp(1, 10));
    while stats.iter().sum::<i32>() < 11 {
        let weakest = (0..3).min_by_key(|&k| stats[k]).expect("drie eigenschappen");
        stats[weakest] += 1;
    }
    stats.map(|v| v as u8)
}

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
    /// De startplaatsen in de kring rond de hoorn.
    pub pedestals: Vec<Pos>,
    pub weather: Weather,
    /// Richting waarin de wind waait, als index in `Pos::neighbors`.
    pub wind: usize,
    /// Laatste ingreep uit verveling, zodat de spelmaker niet in herhaling valt.
    pub(crate) last_event: Option<u32>,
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
        let land = arena.passable_count();
        if land < count {
            return Err(format!("Te weinig begaanbaar land: {land} tegels voor {count} deelnemers."));
        }
        let horn = horn_spot(&arena);
        // Een andere reeks dan die van het terrein, ook al is de seed dezelfde.
        let mut rng = Rng::new(s.seed ^ 0x5EED_CA5E);
        let ring = pedestals(&arena, horn, count);
        let mut spots = ring.clone();
        rng.shuffle(&mut spots);
        let names = default_names();
        let tributes = (0..count)
            .map(|i| {
                let pos = spots[i];
                let district = (i / 2) as u8 + 1;
                let age = 12 + rng.below(7) as u8;
                let career = career_district(district);
                let skill = Skill::of_district(district);
                let [strength, speed, smarts] = roll_stats(&mut rng, age, skill, career);
                Tribute {
                    name: names[i].to_string(),
                    district,
                    female: i % 2 == 0,
                    age,
                    skill,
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
                    heading: rng.below(4) as u8,
                    mind: None,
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
            pedestals: ring,
            weather: Weather::Helder,
            wind: 0,
            last_event: None,
            mutts: Vec::new(),
            traps: Vec::new(),
            sky: Vec::new(),
            fallen: Vec::new(),
            last_death: 0,
            feast_until: 0,
            next_bond: CAREERS + 1,
            rng,
        };
        world.wind = world.rng.below(4) as usize;
        world.stock(supplies);
        Ok(world)
    }

    /// Loting, training en interviews. Eén keer aanroepen, vlak voor de eerste tick.
    pub fn begin(&mut self) {
        for i in 0..self.tributes.len() {
            let volunteer = self.rng.below(100) < if career_district(self.tributes[i].district) { 35 } else { 3 };
            let luck = self.rng.below(4) as i32;
            let roll = self.rng.stat();
            let t = &mut self.tributes[i];
            let average = (t.strength as i32 + t.speed as i32 + t.smarts as i32) / 3;
            t.score = (average + luck + (t.skill == Skill::Vechten) as i32).clamp(1, 12) as u8;
            // Het publiek valt voor de jongsten en voor wie in de training uitblinkt.
            t.popularity = (roll + (t.age <= 13) as i32 + (t.score >= 9) as i32).clamp(1, 10) as u8;
            let how = if volunteer { "meldt zich vrijwillig" } else { "wordt geloot" };
            let text = format!(
                "{} ({} jaar) {how} voor district {}. Training: {}, interview: {}.",
                t.name, t.age, t.district, t.score, t.popularity
            );
            self.note(text);
        }
        self.note("De gong klinkt. Laat het spel beginnen!".to_string());
    }

    /// Laat alle deelnemers met dit brein denken in plaats van volgens de vaste regels.
    pub fn use_brain(&mut self, brain: Arc<Brain>) {
        for t in &mut self.tributes {
            t.mind = Some(brain.clone());
        }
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
            self.pedestals.retain(|q| *q != p);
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
    fn niemand_is_in_alles_hopeloos() {
        for seed in 1..=40 {
            let w = vol(seed);
            assert!(w.tributes.iter().all(|t| t.strength as u32 + t.speed as u32 + t.smarts as u32 >= 11));
        }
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

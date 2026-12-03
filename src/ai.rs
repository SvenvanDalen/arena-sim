use crate::arena::{Pos, Tile};
use crate::tribute::{Item, Weapon};
use crate::world::{Outcome, World};

/// Vanaf deze tick (dag 31) kost elke tick leven.
const CLOSING: u32 = 720;

impl World {
    /// Eén tick: een uur in de arena. Doet niets als de wedstrijd voorbij is.
    pub fn step(&mut self) {
        if self.outcome() != Outcome::Bezig {
            return;
        }
        self.break_last_alliance();
        if self.tick == CLOSING {
            self.note("De arena sluit zich.".to_string());
        }
        // Willekeurige volgorde, zodat niemand structureel eerst mag slaan.
        let mut order: Vec<usize> = (0..self.tributes.len()).collect();
        for k in (1..order.len()).rev() {
            order.swap(k, self.rng.below(k as u32 + 1) as usize);
        }
        for i in order {
            if !self.tributes[i].alive() {
                continue;
            }
            let t = &mut self.tributes[i];
            t.hunger = (t.hunger + 1).min(100);
            t.thirst = (t.thirst + 2).min(100);
            if !self.flee_fire(i) && !self.encounter(i) {
                self.travel(i);
            }
            self.use_surroundings(i);
        }
        // Schade van de omgeving treft iedereen tegelijk.
        for i in 0..self.tributes.len() {
            if self.tributes[i].alive() {
                self.suffer(i);
            }
        }
        self.burn();
        self.tick += 1;
    }

    fn break_last_alliance(&mut self) {
        if self.living() != 2 {
            return;
        }
        let alive: Vec<usize> = (0..self.tributes.len()).filter(|&i| self.tributes[i].alive()).collect();
        let (a, b) = (alive[0], alive[1]);
        if self.tributes[a].ally == Some(b) {
            self.tributes[a].ally = None;
            self.tributes[b].ally = None;
            let text = format!("Het bondje van {} en {} breekt.", self.tributes[a].name, self.tributes[b].name);
            self.note(text);
        }
    }

    /// Reageert op een deelnemer binnen bereik. Geeft true als dat de beurt kostte.
    fn encounter(&mut self, i: usize) -> bool {
        let me = &self.tributes[i];
        let range = if me.weapon == Some(Weapon::Boog) { 3 } else { 1 };
        let target = (0..self.tributes.len())
            .filter(|&j| j != i && me.ally != Some(j) && self.tributes[j].alive())
            .filter(|&j| me.pos.dist(self.tributes[j].pos) <= range)
            .min_by_key(|&j| me.pos.dist(self.tributes[j].pos));
        let Some(j) = target else { return false };

        if me.hp < 30 && self.flee(i, self.tributes[j].pos) {
            return true;
        }
        let me = &self.tributes[i];
        let both_free = me.ally.is_none() && self.tributes[j].ally.is_none();
        let smarts = me.smarts as u32;
        if both_free && self.living() > 2 && self.rng.below(100) < smarts * 3 {
            self.tributes[i].ally = Some(j);
            self.tributes[j].ally = Some(i);
            let text = format!("{} en {} sluiten een bondje.", self.tributes[i].name, self.tributes[j].name);
            self.note(text);
            return true;
        }
        let me = &self.tributes[i];
        let weapon = me.weapon;
        let damage = me.strength as i32 + weapon.map_or(0, Weapon::bonus) + self.rng.below(10) as i32;
        self.tributes[j].hp -= damage;
        if !self.tributes[j].alive() {
            self.tributes[i].kills += 1;
            let with = weapon.map_or("blote handen".to_string(), |w| format!("een {}", w.name()));
            let text = format!("{} schakelt {} uit met {with}.", self.tributes[i].name, self.tributes[j].name);
            self.note(text);
            self.release_ally(j);
        }
        true
    }

    /// Zet een stap weg van `threat`. Geeft false als dat niet kan.
    pub(crate) fn flee(&mut self, i: usize, threat: Pos) -> bool {
        let here = self.tributes[i].pos;
        let away = here
            .neighbors()
            .into_iter()
            .filter(|&n| self.arena.is_passable(n) && !self.burning(n) && n.dist(threat) > here.dist(threat))
            .max_by_key(|&n| n.dist(threat));
        if let Some(n) = away {
            self.tributes[i].pos = n;
        }
        away.is_some()
    }

    pub(crate) fn release_ally(&mut self, dead: usize) {
        if let Some(a) = self.tributes[dead].ally.take() {
            self.tributes[a].ally = None;
        }
    }

    pub(crate) fn note(&mut self, text: String) {
        let day = self.tick / 24 + 1;
        self.log.push(format!("Dag {day}: {text}"));
    }

    fn travel(&mut self, i: usize) {
        self.walk(i);
        if self.rng.below(100) < self.tributes[i].speed as u32 * 5 {
            self.use_surroundings(i);
            self.walk(i);
        }
    }

    fn near_water(&self, p: Pos) -> bool {
        p.neighbors().iter().any(|&n| self.arena.get(n) == Some(Tile::Water))
    }

    fn wants(&self, i: usize, item: Item) -> bool {
        let t = &self.tributes[i];
        match item {
            Item::Wapen(w) => t.weapon.is_none_or(|own| w.rank() > own.rank()),
            Item::Medicijn => t.hp < 100,
            Item::Eten => t.hunger > 20,
            Item::Water => t.thirst > 20,
        }
    }

    fn walk(&mut self, i: usize) {
        let me = self.tributes[i].clone();
        let has = |p: Pos, f: &dyn Fn(Item) -> bool| self.items.iter().any(|&(q, it)| q == p && f(it));
        let sight = 3 + me.smarts as i32 / 2;
        let water = |p: Pos| self.near_water(p) || has(p, &|it| it == Item::Water);
        let food = |p: Pos| self.arena.get(p) == Some(Tile::Bos) || has(p, &|it| it == Item::Eten);
        let loot = |p: Pos| me.pos.dist(p) <= sight && has(p, &|it| self.wants(i, it));

        // Some(None) betekent: blijven staan, het doel is al bereikt.
        let seek = |goal: &dyn Fn(Pos) -> bool| {
            if goal(me.pos) {
                Some(None)
            } else {
                self.arena.step_toward(me.pos, goal).map(Some)
            }
        };
        let mut plan = None;
        if me.thirst > 60 {
            plan = seek(&water);
        }
        if plan.is_none() && me.hunger > 60 {
            plan = seek(&food);
        }
        // Zodra de arena zich sluit, zoekt iedereen de strijd op; anders sterft vaak iedereen tegelijk.
        if plan.is_none() && self.tick >= CLOSING {
            let foes: Vec<Pos> = (0..self.tributes.len())
                .filter(|&j| j != i && me.ally != Some(j) && self.tributes[j].alive())
                .map(|j| self.tributes[j].pos)
                .collect();
            plan = seek(&|p| foes.iter().any(|&q| p.dist(q) <= 1));
        }
        if plan.is_none() && self.items.iter().any(|&(q, it)| me.pos.dist(q) <= sight && self.wants(i, it)) {
            plan = seek(&loot);
        }
        let next = match plan {
            Some(step) => step,
            None => {
                let n = me.pos.neighbors()[self.rng.below(4) as usize];
                self.arena.is_passable(n).then_some(n)
            }
        };
        if let Some(n) = next {
            self.tributes[i].pos = n;
        }
    }

    /// Voorraden oprapen en drinken op de huidige plek.
    fn use_surroundings(&mut self, i: usize) {
        let p = self.tributes[i].pos;
        let mut k = 0;
        while k < self.items.len() {
            let (q, item) = self.items[k];
            if q != p || !self.wants(i, item) {
                k += 1;
                continue;
            }
            self.items.remove(k);
            let t = &mut self.tributes[i];
            match item {
                Item::Eten => t.hunger = 0,
                Item::Water => t.thirst = 0,
                Item::Medicijn => t.hp = (t.hp + 40).min(100),
                Item::Wapen(w) => {
                    t.weapon = Some(w);
                    let name = t.name.clone();
                    self.note(format!("{name} vindt een {}.", w.name()));
                }
            }
        }
        if self.near_water(p) {
            self.tributes[i].thirst = 0;
        }
    }

    fn suffer(&mut self, i: usize) {
        if self.arena.get(self.tributes[i].pos) == Some(Tile::Bos) && self.rng.below(100) < 20 {
            let t = &mut self.tributes[i];
            t.hunger = (t.hunger - 40).max(0);
        }
        let closing = if self.tick >= CLOSING { 1 + (self.tick - CLOSING) as i32 / 48 } else { 0 };
        let fire = self.fire_damage(self.tributes[i].pos);
        let t = &mut self.tributes[i];
        let (thirsty, starving) = (t.thirst >= 100, t.hunger >= 100);
        t.hp -= 3 * (thirsty as i32 + starving as i32) + closing + fire;
        if !t.alive() {
            let cause = if fire > 0 {
                "komt om in de bosbrand"
            } else if thirsty {
                "bezwijkt van de dorst"
            } else if starving {
                "bezwijkt van de honger"
            } else {
                "overleeft het sluiten van de arena niet"
            };
            let text = format!("{} {cause}.", t.name);
            self.note(text);
            self.release_ally(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::arena::{Arena, Pos, Tile};
    use crate::rng::Rng;
    use crate::testutil::{leeg, vol};
    use crate::tribute::{Item, Weapon};
    use crate::world::{Outcome, Settings, World};

    #[test]
    fn gescheiden_deelnemers_toch_een_einde() {
        let mut a = Arena::new(20, 20);
        for y in 0..20 {
            a.set(Pos { x: 10, y }, Tile::Berg);
        }
        let mut w = World::new(a, &Settings::default()).unwrap();
        for _ in 0..2000 {
            w.step();
        }
        assert_ne!(w.outcome(), Outcome::Bezig);
    }

    #[test]
    fn tegelijk_sterven_geen_winnaar() {
        let mut w = leeg();
        for t in &mut w.tributes {
            t.hp = 1;
            t.thirst = 100;
        }
        w.step();
        assert_eq!(w.outcome(), Outcome::GeenWinnaar);
    }

    #[test]
    fn laatste_bondje_breekt() {
        let mut w = leeg();
        w.tributes[0].ally = Some(1);
        w.tributes[1].ally = Some(0);
        w.step();
        assert!(w.tributes.iter().all(|t| t.ally.is_none()));
    }

    #[test]
    fn laatste_twee_naast_elkaar_krijgen_een_winnaar() {
        let mut w = leeg();
        w.tributes[0].pos = Pos { x: 5, y: 5 };
        w.tributes[1].pos = Pos { x: 6, y: 5 };
        w.tributes[0].ally = Some(1);
        w.tributes[1].ally = Some(0);
        for _ in 0..2000 {
            w.step();
        }
        assert!(w.tributes.iter().all(|t| t.ally.is_none()));
        assert_ne!(w.outcome(), Outcome::Bezig);
    }

    #[test]
    fn bondgenoten_vallen_elkaar_niet_aan() {
        let s = Settings { tributes: 3, supplies: 0, seed: 1 };
        let mut w = World::new(Arena::new(20, 20), &s).unwrap();
        w.tributes[0].pos = Pos { x: 2, y: 2 };
        w.tributes[1].pos = Pos { x: 3, y: 2 };
        w.tributes[2].pos = Pos { x: 18, y: 18 };
        w.tributes[0].ally = Some(1);
        w.tributes[1].ally = Some(0);
        w.step();
        assert!(w.tributes.iter().all(|t| t.hp == 100));
    }

    #[test]
    fn na_het_einde_gebeurt_er_niets() {
        let mut w = leeg();
        w.tributes[1].hp = 0;
        w.step();
        assert_eq!((w.tick, w.outcome()), (0, Outcome::Winnaar(0)));
    }

    #[test]
    fn zelfde_seed_zelfde_verloop() {
        let run = || {
            let mut w = vol(5);
            for _ in 0..500 {
                w.step();
            }
            w.log.clone()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn wedstrijd_duurt_enkele_minuten() {
        // Bij 4 ticks per seconde: tussen ~1 en ~8 minuten.
        let mut lengths: Vec<u32> = (1..=20)
            .map(|s| {
                let mut w = vol(s);
                while w.outcome() == Outcome::Bezig && w.tick < 3000 {
                    w.step();
                }
                w.tick
            })
            .collect();
        lengths.sort();
        assert!(lengths[10] >= 240 && lengths[19] <= 1920, "{lengths:?}");
    }

    #[test]
    fn grote_kaart_levert_meestal_een_winnaar_op() {
        for (tributes, supplies) in [(24, 100), (2, 30)] {
            let zonder = (1..=40)
                .filter(|&seed| {
                    let arena = Arena::generate(60, 60, &mut Rng::new(seed));
                    let mut w = World::new(arena, &Settings { tributes, supplies, seed }).unwrap();
                    while w.outcome() == Outcome::Bezig && w.tick < 3000 {
                        w.step();
                    }
                    w.outcome() == Outcome::GeenWinnaar
                })
                .count();
            assert!(zonder <= 6, "{zonder} van 40 zonder winnaar bij {tributes} deelnemers");
        }
    }

    #[test]
    fn honger_en_dorst_lopen_op() {
        let mut w = leeg();
        w.step();
        assert_eq!((w.tributes[0].hunger, w.tributes[0].thirst), (1, 2));
    }

    #[test]
    fn drinkt_naast_water() {
        let mut w = leeg();
        w.tributes[0].thirst = 90;
        let p = w.tributes[0].pos;
        w.paint(Pos { x: p.x + 1, y: p.y }, Tile::Water);
        w.step();
        assert_eq!(w.tributes[0].thirst, 0);
    }

    #[test]
    fn verdorsten_wordt_gelogd() {
        let mut w = leeg();
        w.tributes[0].thirst = 100;
        w.tributes[0].hp = 2;
        w.step();
        assert!(!w.tributes[0].alive());
        assert!(w.log.iter().any(|l| l.starts_with("Dag 1:") && l.contains(&w.tributes[0].name) && l.contains("dorst")));
    }

    #[test]
    fn pakt_alleen_een_beter_wapen() {
        let mut w = leeg();
        // Ingesloten, zodat de deelnemer op de eigen tegel blijft.
        let p = w.tributes[0].pos;
        for n in p.neighbors() {
            w.paint(n, Tile::Berg);
        }
        w.tributes[0].weapon = Some(Weapon::Speer);
        w.items.push((p, Item::Wapen(Weapon::Mes)));
        w.step();
        assert_eq!(w.tributes[0].weapon, Some(Weapon::Speer));
        w.items.push((p, Item::Wapen(Weapon::Boog)));
        w.step();
        assert_eq!(w.tributes[0].weapon, Some(Weapon::Boog));
    }
}

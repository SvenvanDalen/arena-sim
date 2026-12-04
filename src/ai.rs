use crate::arena::{Pos, Tile};
use crate::mind::Reaction;
use crate::nature::CLOSING;
use crate::tribute::{Item, Skill, Weapon};
use crate::world::{Outcome, World};

/// Zoveel uren duurt de strijd om de hoorn.
pub(crate) const BLOODBATH: u32 = 8;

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
        self.direct();
        // Willekeurige volgorde, zodat niemand structureel eerst mag slaan.
        let mut order: Vec<usize> = (0..self.tributes.len()).collect();
        self.rng.shuffle(&mut order);
        for i in order {
            // Geliefden die als laatsten over zijn, vechten niet meer.
            if !self.tributes[i].alive() || self.outcome() != Outcome::Bezig {
                continue;
            }
            self.metabolise(i);
            if !self.flee_fire(i) && !self.sleep(i) {
                if !self.encounter(i) {
                    self.travel(i);
                }
                if self.tributes[i].alive() {
                    self.use_surroundings(i);
                    self.set_trap(i);
                    self.mingle(i);
                }
            }
        }
        self.prowl();
        // Schade van de omgeving treft iedereen tegelijk.
        for i in 0..self.tributes.len() {
            if self.tributes[i].alive() {
                self.suffer(i);
            }
        }
        self.burn();
        self.evening();
        if self.hour() == 14 {
            self.sponsors();
        }
        self.tick += 1;
        if let Outcome::Duo(i, j) = self.outcome() {
            let text = format!(
                "{} en {} weigeren elkaar te doden en dreigen met giftige bessen. Beiden worden uitgeroepen tot winnaar.",
                self.tributes[i].name, self.tributes[j].name
            );
            self.note(text);
        }
    }

    /// Reageert op een deelnemer binnen bereik. Geeft true als dat de beurt kostte.
    fn encounter(&mut self, i: usize) -> bool {
        let me = &self.tributes[i];
        let range = me.weapon.map_or(1, Weapon::range);
        let target = (0..self.tributes.len())
            .filter(|&j| j != i && self.tributes[j].alive() && !self.allied(i, j) && me.lover != Some(j))
            .filter(|&j| me.pos.dist(self.tributes[j].pos) <= range && !self.hidden(j))
            .min_by_key(|&j| me.pos.dist(self.tributes[j].pos));
        let Some(j) = target else { return false };

        if let Some(reaction) = self.choose_reaction(i, j) {
            return self.react(i, j, reaction);
        }
        let me = &self.tributes[i];
        if me.hp < 30 && self.flee(i, self.tributes[j].pos) {
            return true;
        }
        let frenzy = self.tick < BLOODBATH;
        if !frenzy && self.try_bond(i, j) {
            return true;
        }
        // Wie niet durft, slaat niet elke kans: jong, ongewapend en zonder haast.
        let me = &self.tributes[i];
        let timid = me.weapon.is_none() && me.strength < self.tributes[j].strength && self.tick < CLOSING;
        if timid && self.rng.below(100) < 50 {
            let threat = self.tributes[j].pos;
            return self.flee(i, threat);
        }
        self.strike(i, j);
        true
    }

    /// Voert de keuze van een brein uit. Geeft true als dat de beurt kostte.
    fn react(&mut self, i: usize, j: usize, reaction: Reaction) -> bool {
        match reaction {
            Reaction::Aanvallen => self.strike(i, j),
            // In het nauw gedreven slaat ook een vluchter terug.
            Reaction::Vluchten => {
                let threat = self.tributes[j].pos;
                if !self.flee(i, threat) {
                    self.strike(i, j);
                }
            }
            Reaction::Bondje => return self.try_bond(i, j),
            Reaction::Negeren => return false,
        }
        true
    }

    /// `i` slaat `j`.
    pub(crate) fn strike(&mut self, i: usize, j: usize) {
        let me = &self.tributes[i];
        let weapon = me.weapon;
        let mut damage = me.strength as i32 + weapon.map_or(0, Weapon::bonus) + self.rng.below(10) as i32;
        if me.skill == Skill::Vechten {
            damage += 3;
        }
        // In de razernij bij de hoorn komen klappen harder aan.
        if self.tick < BLOODBATH {
            damage = damage * 13 / 10;
        }
        // Een slaper is weerloos, tenzij iemand van het bondje de wacht houdt.
        let guarded = (0..self.tributes.len()).any(|k| {
            k != j && self.allied(j, k) && self.tributes[k].alive() && !self.tributes[k].asleep
        });
        if self.tributes[j].asleep && !guarded {
            damage *= 2;
        }
        self.tributes[j].asleep = false;
        self.tributes[j].hp -= damage;
        if !self.tributes[j].alive() {
            self.tributes[i].kills += 1;
            let with = weapon.map_or("blote handen".to_string(), |w| format!("een {}", w.name()));
            let text = format!("{} schakelt {} uit met {with}.", self.tributes[i].name, self.tributes[j].name);
            self.die(j, text);
        } else {
            self.maybe_wound(j, damage);
        }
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
            self.spring_trap(i);
        }
        away.is_some()
    }

    fn travel(&mut self, i: usize) {
        self.walk(i);
        if self.tributes[i].alive() && self.rng.below(100) < self.tributes[i].speed as u32 * 5 {
            self.use_surroundings(i);
            self.walk(i);
        }
    }

    pub(crate) fn near_water(&self, p: Pos) -> bool {
        p.neighbors().iter().any(|&n| self.arena.get(n) == Some(Tile::Water))
    }

    pub(crate) fn wants(&self, i: usize, item: Item) -> bool {
        let t = &self.tributes[i];
        match item {
            Item::Wapen(w) => t.weapon.is_none_or(|own| w.rank() > own.rank()),
            Item::Medicijn => t.hp < 100 || t.wounded,
            Item::Eten => t.hunger > 20,
            Item::Water => t.thirst > 20,
        }
    }

    fn walk(&mut self, i: usize) {
        if !self.tributes[i].alive() || self.think_and_walk(i) {
            return;
        }
        let me = self.tributes[i].clone();
        let has = |p: Pos, f: &dyn Fn(Item) -> bool| self.items.iter().any(|&(q, it)| q == p && f(it));
        let sight = self.sight(i);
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
                .filter(|&j| j != i && !self.allied(i, j) && self.tributes[j].alive())
                .map(|j| self.tributes[j].pos)
                .collect();
            plan = seek(&|p| foes.iter().any(|&q| p.dist(q) <= 1));
        }
        // Begin en feestmaal: de durvers rennen naar de hoorn, de rest maakt zich uit de voeten.
        let rush = (self.tick < BLOODBATH || self.feasting()) && me.bold;
        if plan.is_none() && rush && me.pos.dist(self.horn) > 1 {
            plan = seek(&|p| p.dist(self.horn) <= 1);
        }
        if plan.is_none() && self.items.iter().any(|&(q, it)| me.pos.dist(q) <= sight && self.wants(i, it)) {
            plan = seek(&loot);
        }
        // Wie in een bondje zit, blijft in de buurt van de anderen.
        if plan.is_none() {
            let mate = (0..self.tributes.len())
                .find(|&j| j != i && self.allied(i, j) && self.tributes[j].alive())
                .map(|j| self.tributes[j].pos);
            if let Some(q) = mate.filter(|q| me.pos.dist(*q) > 2) {
                plan = seek(&|p| p.dist(q) <= 1);
            }
        }
        if plan.is_none() && self.tick < BLOODBATH && !me.bold && self.flee(i, self.horn) {
            return;
        }
        let next = match plan {
            Some(step) => step,
            None => self.wander(i),
        };
        if let Some(n) = next {
            self.tributes[i].pos = n;
            self.spring_trap(i);
        }
    }

    /// Zwerven: meestal rechtdoor, soms een andere kant op, en omdraaien als de weg ophoudt.
    pub(crate) fn wander(&mut self, i: usize) -> Option<Pos> {
        let here = self.tributes[i].pos;
        if self.rng.below(100) < 20 {
            self.tributes[i].heading = self.rng.below(4) as u8;
        }
        let ahead = here.neighbors()[self.tributes[i].heading as usize];
        if self.arena.is_passable(ahead) && !self.burning(ahead) {
            return Some(ahead);
        }
        self.tributes[i].heading = self.rng.below(4) as u8;
        None
    }

    /// Neemt `item` in gebruik.
    pub(crate) fn take(&mut self, i: usize, item: Item) {
        let t = &mut self.tributes[i];
        match item {
            Item::Eten => t.hunger = 0,
            Item::Water => t.thirst = 0,
            Item::Medicijn => {
                t.hp = (t.hp + 40).min(100);
                t.wounded = false;
            }
            Item::Wapen(w) => {
                t.weapon = Some(w);
                let name = t.name.clone();
                self.note(format!("{name} heeft nu een {}.", w.name()));
            }
        }
    }

    /// Voorraden oprapen en drinken op de huidige plek.
    fn use_surroundings(&mut self, i: usize) {
        if !self.tributes[i].alive() {
            return;
        }
        let p = self.tributes[i].pos;
        let mut k = 0;
        while k < self.items.len() {
            let (q, item) = self.items[k];
            if q != p || !self.wants(i, item) {
                k += 1;
                continue;
            }
            self.items.remove(k);
            self.take(i, item);
        }
        if self.near_water(p) {
            self.tributes[i].thirst = 0;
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

    fn play(w: &mut World) {
        w.begin();
        while w.outcome() == Outcome::Bezig && w.tick < 3000 {
            w.step();
        }
    }

    #[test]
    fn gescheiden_deelnemers_toch_een_einde() {
        let mut a = Arena::new(20, 20);
        for y in 0..20 {
            a.set(Pos { x: 10, y }, Tile::Berg);
        }
        let mut w = World::new(a, &Settings::default()).unwrap();
        play(&mut w);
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
    fn zelfde_seed_zelfde_wedstrijd() {
        let (mut a, mut b) = (vol(5), vol(5));
        play(&mut a);
        play(&mut b);
        assert_eq!(a.log, b.log);
    }

    #[test]
    fn het_bloedbad_eist_slachtoffers_maar_niet_iedereen() {
        let total: usize = (1..=20)
            .map(|s| {
                let mut w = vol(s);
                for _ in 0..12 {
                    w.step();
                }
                24 - w.living()
            })
            .sum();
        assert!((40..=240).contains(&total), "gemiddeld {} doden in de eerste 12 uur", total as f32 / 20.0);
    }

    #[test]
    fn wedstrijd_duurt_enkele_minuten() {
        // Bij 4 ticks per seconde: tussen ~1 en ~8 minuten.
        let mut lengths: Vec<u32> = (1..=20)
            .map(|s| {
                let mut w = vol(s);
                play(&mut w);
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
                    play(&mut w);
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

    #[test]
    fn slaper_krijgt_dubbele_schade() {
        let mut a = leeg();
        let mut b = leeg();
        b.tributes[1].asleep = true;
        a.strike(0, 1);
        b.strike(0, 1);
        assert_eq!(100 - b.tributes[1].hp, 2 * (100 - a.tributes[1].hp));
    }
}

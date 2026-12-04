//! Deelnemers met een brein: waarnemen, kiezen en uitvoeren. Het netwerk kiest wát iemand
//! doet; de route erheen, slapen en vluchten voor vuur gaan zoals bij de andere deelnemers.
//! In het bloedbad en als de arena zich sluit, handelt iedereen volgens de vaste regels.

use crate::ai::BLOODBATH;
use crate::arena::{Pos, Tile};
use crate::brain::{Brain, INPUTS, OUTPUTS};
use crate::nature::CLOSING;
use crate::tribute::{Item, Weapon};
use crate::world::World;
use std::sync::Arc;

/// Waar iemand naartoe wil. De volgorde is die van de uitgangen van het netwerk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Goal {
    Water,
    Voedsel,
    Spullen,
    Hoorn,
    Jagen,
    Mijden,
    Bondgenoot,
    Zwerven,
    Wachten,
}

const GOALS: [Goal; 9] = [
    Goal::Water,
    Goal::Voedsel,
    Goal::Spullen,
    Goal::Hoorn,
    Goal::Jagen,
    Goal::Mijden,
    Goal::Bondgenoot,
    Goal::Zwerven,
    Goal::Wachten,
];

/// Wat iemand doet met een tegenstander binnen bereik.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reaction {
    Aanvallen,
    Vluchten,
    Bondje,
    Negeren,
}

const REACTIONS: [Reaction; 4] = [Reaction::Aanvallen, Reaction::Vluchten, Reaction::Bondje, Reaction::Negeren];
const _: () = assert!(GOALS.len() + REACTIONS.len() == OUTPUTS);

/// Wat een deelnemer van de omgeving ziet.
struct Senses {
    input: [f32; INPUTS],
    foe: Option<usize>,
    mate: Option<Pos>,
    loot: bool,
}

impl World {
    pub(crate) fn sight(&self, i: usize) -> i32 {
        (3 + self.tributes[i].smarts as i32 / 2) / if self.night() { 2 } else { 1 }
    }

    /// `target` is de tegenstander waarop gereageerd wordt; anders telt de dichtstbijzijnde in zicht.
    fn sense(&self, i: usize, target: Option<usize>) -> Senses {
        let me = &self.tributes[i];
        let sight = self.sight(i);
        let seen: Vec<usize> = (0..self.tributes.len())
            .filter(|&j| j != i && self.tributes[j].alive() && !self.allied(i, j) && me.lover != Some(j))
            .filter(|&j| me.pos.dist(self.tributes[j].pos) <= sight && !self.hidden(j))
            .collect();
        let foe = target.or_else(|| seen.iter().copied().min_by_key(|&j| me.pos.dist(self.tributes[j].pos)));
        let mate = (0..self.tributes.len())
            .find(|&j| j != i && self.allied(i, j) && self.tributes[j].alive())
            .map(|j| self.tributes[j].pos);

        let close = |d: Option<i32>| d.map_or(0.0, |d| 1.0 / (1.0 + d as f32));
        let (mut water, mut food, mut loot) = (None::<i32>, None::<i32>, None::<i32>);
        let nearer = |best: &mut Option<i32>, d: i32| *best = Some(best.map_or(d, |b| b.min(d)));
        for dy in -sight..=sight {
            let reach = sight - dy.abs();
            for dx in -reach..=reach {
                let p = Pos { x: me.pos.x + dx, y: me.pos.y + dy };
                if !self.arena.is_passable(p) {
                    continue;
                }
                if self.near_water(p) {
                    nearer(&mut water, dx.abs() + dy.abs());
                }
                if self.arena.get(p) == Some(Tile::Bos) {
                    nearer(&mut food, dx.abs() + dy.abs());
                }
            }
        }
        for &(p, item) in &self.items {
            let d = me.pos.dist(p);
            if d > sight || !self.wants(i, item) {
                continue;
            }
            nearer(&mut loot, d);
            match item {
                Item::Water => nearer(&mut water, d),
                Item::Eten => nearer(&mut food, d),
                _ => {}
            }
        }

        let power = |j: usize| {
            let t = &self.tributes[j];
            t.strength as i32 + t.weapon.map_or(0, Weapon::bonus)
        };
        let them = foe.map(|j| &self.tributes[j]);
        let flag = |b: bool| b as u8 as f32;
        let input = [
            me.hp as f32 / 100.0,
            me.hunger as f32 / 100.0,
            me.thirst as f32 / 100.0,
            flag(me.wounded),
            me.weapon.map_or(0.0, |w| w.rank() as f32 / 6.0),
            me.strength as f32 / 10.0,
            me.speed as f32 / 10.0,
            me.smarts as f32 / 10.0,
            flag(me.bold),
            flag(me.weapon.is_some_and(|w| w.range() > 1)),
            self.tick.min(CLOSING) as f32 / CLOSING as f32,
            flag(self.night()),
            self.living() as f32 / self.tributes.len() as f32,
            close(them.map(|t| me.pos.dist(t.pos))),
            foe.map_or(0.0, |j| (power(j) - power(i)) as f32 / 20.0),
            them.map_or(0.0, |t| t.hp as f32 / 100.0),
            seen.len().min(5) as f32 / 5.0,
            flag(mate.is_some()),
            close(water),
            close(food),
            close(loot),
            close(Some(me.pos.dist(self.horn) / 4)),
            flag(self.feasting()),
            flag(them.is_some_and(|t| t.asleep)),
            flag(self.arena.get(me.pos) == Some(Tile::Bos)),
            flag(mate.is_some_and(|q| me.pos.dist(q) <= 2)),
        ];
        Senses { input, foe, mate, loot: loot.is_some() }
    }

    /// Het brein van `i`, als dat nu aan zet is. In de chaos van het bloedbad en als de arena
    /// zich sluit, gelden voor iedereen de vaste regels.
    fn brain_of(&self, i: usize) -> Option<&Arc<Brain>> {
        self.tributes[i].mind.as_ref().filter(|_| (BLOODBATH..CLOSING).contains(&self.tick))
    }

    /// Hoe `i` op `j` reageert volgens het brein. None als de vaste regels gelden.
    pub(crate) fn choose_reaction(&self, i: usize, j: usize) -> Option<Reaction> {
        let out = self.brain_of(i)?.think(&self.sense(i, Some(j)).input);
        best(&REACTIONS, &out[GOALS.len()..], |_| true)
    }

    /// Eén stap volgens het brein. Geeft false als de vaste regels gelden.
    pub(crate) fn think_and_walk(&mut self, i: usize) -> bool {
        let Some(brain) = self.brain_of(i).cloned() else { return false };
        let senses = self.sense(i, None);
        let out = brain.think(&senses.input);
        let here = self.tributes[i].pos;
        let goal = best(&GOALS, &out[..GOALS.len()], |g| match g {
            Goal::Spullen => senses.loot,
            Goal::Hoorn => here.dist(self.horn) > 1,
            Goal::Jagen | Goal::Mijden => senses.foe.is_some(),
            Goal::Bondgenoot => senses.mate.is_some_and(|q| here.dist(q) > 2),
            _ => true,
        });
        if let Some(goal) = goal {
            self.pursue(i, goal, senses.foe.map(|j| self.tributes[j].pos), senses.mate);
        }
        true
    }

    pub(crate) fn pursue(&mut self, i: usize, goal: Goal, foe: Option<Pos>, mate: Option<Pos>) {
        let here = self.tributes[i].pos;
        let sight = self.sight(i);
        let item_at = |p: Pos, f: &dyn Fn(Item) -> bool| self.items.iter().any(|&(q, it)| q == p && f(it));
        let towards = |done: &dyn Fn(Pos) -> bool| {
            if done(here) {
                Some(None)
            } else {
                self.arena.step_toward(here, done).map(Some)
            }
        };
        let next_to = |q: Option<Pos>| q.and_then(|q| towards(&|p| p.dist(q) <= 1));
        let plan = match goal {
            Goal::Water => towards(&|p| self.near_water(p) || item_at(p, &|it| it == Item::Water)),
            Goal::Voedsel => towards(&|p| self.arena.get(p) == Some(Tile::Bos) || item_at(p, &|it| it == Item::Eten)),
            Goal::Spullen => towards(&|p| here.dist(p) <= sight && item_at(p, &|it| self.wants(i, it))),
            Goal::Hoorn => next_to(Some(self.horn)),
            Goal::Jagen => next_to(foe),
            Goal::Bondgenoot => next_to(mate),
            Goal::Mijden => {
                if foe.is_some_and(|q| self.flee(i, q)) {
                    return;
                }
                None
            }
            Goal::Zwerven => None,
            Goal::Wachten => Some(None),
        };
        // Wat onbereikbaar is, wordt zwerven.
        let next = match plan {
            Some(step) => step,
            None => self.wander(i),
        };
        if let Some(n) = next {
            self.tributes[i].pos = n;
            self.spring_trap(i);
        }
    }
}

/// De toegestane keuze met de hoogste voorkeur.
fn best<T: Copy>(choices: &[T], scores: &[f32], allowed: impl Fn(T) -> bool) -> Option<T> {
    choices
        .iter()
        .zip(scores)
        .filter(|(&c, _)| allowed(c))
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(&c, _)| c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::WEIGHTS;
    use crate::testutil::{leeg, vol};
    use crate::world::Outcome;

    /// Een brein dat altijd het liefst uitgang `k` kiest.
    fn koppig(k: usize) -> Arc<Brain> {
        let mut weights = vec![0.0; WEIGHTS];
        weights[WEIGHTS - (OUTPUTS - k) * 17 + 16] = 1.0;
        Arc::new(Brain::new(weights).unwrap())
    }

    #[test]
    fn brein_dat_wil_wachten_blijft_staan() {
        let mut w = leeg();
        w.tributes[0].mind = Some(koppig(Goal::Wachten as usize));
        w.tick = BLOODBATH;
        let p = w.tributes[0].pos;
        for _ in 0..5 {
            w.step();
        }
        assert_eq!(w.tributes[0].pos, p);
    }

    #[test]
    fn brein_dat_de_hoorn_wil_loopt_erheen() {
        let mut w = leeg();
        w.tributes[0].mind = Some(koppig(Goal::Hoorn as usize));
        w.tick = BLOODBATH;
        let before = w.tributes[0].pos.dist(w.horn);
        w.step();
        assert!(w.tributes[0].pos.dist(w.horn) < before);
    }

    #[test]
    fn brein_bepaalt_de_reactie() {
        let mut w = leeg();
        w.tributes[1].pos = Pos { x: w.tributes[0].pos.x + 1, y: w.tributes[0].pos.y };
        for (k, reaction) in REACTIONS.into_iter().enumerate() {
            w.tributes[0].mind = Some(koppig(GOALS.len() + k));
            w.tick = BLOODBATH;
            assert_eq!(w.choose_reaction(0, 1), Some(reaction));
        }
    }

    #[test]
    fn in_bloedbad_en_bij_sluiten_gelden_de_vaste_regels() {
        let mut w = leeg();
        w.tributes[0].mind = Some(koppig(Goal::Wachten as usize));
        for tick in [0, BLOODBATH - 1, CLOSING] {
            w.tick = tick;
            assert_eq!(w.choose_reaction(0, 1), None);
            assert!(!w.think_and_walk(0));
        }
    }

    #[test]
    fn getraind_brein_wint_vaker_dan_de_vaste_regels() {
        let brain = Arc::new(Brain::trained());
        let (mut learned, mut rules) = (0, 0);
        for seed in 0..40 {
            let mut w = vol(seed);
            // Om en om een brein, per seed gespiegeld, zodat geen van beide kanten bevoordeeld is.
            for (i, t) in w.tributes.iter_mut().enumerate() {
                t.mind = (i as u64 % 2 == seed % 2).then(|| brain.clone());
            }
            w.begin();
            while w.outcome() == Outcome::Bezig && w.tick < 3000 {
                w.step();
            }
            if let Outcome::Winnaar(i) | Outcome::Duo(i, _) = w.outcome() {
                if w.tributes[i].mind.is_some() {
                    learned += 1;
                } else {
                    rules += 1;
                }
            }
        }
        assert!(learned > rules, "netwerk {learned}, regels {rules}");
    }

    #[test]
    fn getraind_brein_speelt_herhaalbaar_tot_het_einde() {
        let play = || {
            let mut w = vol(5);
            w.use_brain(Arc::new(Brain::trained()));
            w.begin();
            while w.outcome() == Outcome::Bezig && w.tick < 3000 {
                w.step();
            }
            w
        };
        let (a, b) = (play(), play());
        assert_ne!(a.outcome(), Outcome::Bezig);
        assert_eq!(a.log, b.log);
    }
}

use crate::arena::{Pos, Tile};
use crate::tribute::Item;
use crate::world::World;

impl World {
    /// Eén tick: een uur in de arena.
    pub fn step(&mut self) {
        for i in 0..self.tributes.len() {
            if !self.tributes[i].alive() {
                continue;
            }
            let t = &mut self.tributes[i];
            t.hunger = (t.hunger + 1).min(100);
            t.thirst = (t.thirst + 2).min(100);
            self.travel(i);
            self.use_surroundings(i);
            self.suffer(i);
        }
        self.tick += 1;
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
        let t = &mut self.tributes[i];
        let (thirsty, starving) = (t.thirst >= 100, t.hunger >= 100);
        t.hp -= 3 * (thirsty as i32 + starving as i32);
        if t.hp <= 0 {
            let name = t.name.clone();
            let cause = if thirsty { "de dorst" } else { "de honger" };
            self.note(format!("{name} bezwijkt van {cause}."));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::arena::{Pos, Tile};
    use crate::testutil::leeg;
    use crate::tribute::{Item, Weapon};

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

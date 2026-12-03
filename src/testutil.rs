use crate::arena::{Arena, Pos};
use crate::rng::Rng;
use crate::tribute::Skill;
use crate::world::{Settings, World};

/// Lege 20x20-arena met twee deelnemers ver uit elkaar, zonder voorraden, bondjes of bijzonderheden.
pub fn leeg() -> World {
    let s = Settings { tributes: 2, supplies: 0, seed: 1 };
    let mut w = World::new(Arena::new(20, 20), &s).unwrap();
    w.tributes[0].pos = Pos { x: 1, y: 18 };
    w.tributes[1].pos = Pos { x: 18, y: 1 };
    for (i, t) in w.tributes.iter_mut().enumerate() {
        t.district = 9 + i as u8;
        t.skill = Skill::Vissen;
        t.strength = 5;
        t.bold = false;
    }
    w
}

/// Gegenereerde 30x20-arena met standaardinstellingen.
pub fn vol(seed: u64) -> World {
    let arena = Arena::generate(30, 20, &mut Rng::new(seed));
    World::new(arena, &Settings { seed, ..Settings::default() }).unwrap()
}

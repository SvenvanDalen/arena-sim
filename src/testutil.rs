use crate::arena::{Arena, Pos};
use crate::rng::Rng;
use crate::world::{Settings, World};

/// Lege 20x20-arena met twee deelnemers ver uit elkaar en zonder voorraden.
pub fn leeg() -> World {
    let s = Settings { tributes: 2, supplies: 0, seed: 1 };
    let mut w = World::new(Arena::new(20, 20), &s).unwrap();
    w.tributes[0].pos = Pos { x: 1, y: 18 };
    w.tributes[1].pos = Pos { x: 18, y: 1 };
    w
}

/// Gegenereerde 30x20-arena met standaardinstellingen.
pub fn vol(seed: u64) -> World {
    let arena = Arena::generate(30, 20, &mut Rng::new(seed));
    World::new(arena, &Settings { seed, ..Settings::default() }).unwrap()
}

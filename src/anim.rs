//! Beweging tussen twee ticks en korte gevechtseffecten. Zonder tekenwerk.

use arena_sim::tribute::Tribute;
use arena_sim::world::World;

/// Vanaf zoveel verlies in één beeld is het een klap; honger en dorst blijven daaronder.
const HIT: i32 = 8;
/// Hoe lang een klap zichtbaar blijft, in seconden.
pub const HIT_SECONDS: f32 = 0.6;

/// Wat er van één deelnemer op het scherm te zien is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// Plek in tegels.
    pub x: f32,
    pub y: f32,
    pub walking: bool,
    pub left: bool,
    /// Schade van de laatste klap en hoeveel seconden die nog zichtbaar is.
    pub hit: Option<(i32, f32)>,
}

#[derive(Default)]
pub struct Anim {
    tracks: Vec<Track>,
    tick: u32,
}

struct Track {
    figure: Figure,
    from: (f32, f32),
    to: (f32, f32),
    progress: f32,
    hp: i32,
}

impl Track {
    fn new(t: &Tribute) -> Track {
        let to = (t.pos.x as f32, t.pos.y as f32);
        let figure = Figure { x: to.0, y: to.1, walking: false, left: false, hit: None };
        Track { figure, from: to, to, progress: 1.0, hp: t.hp }
    }

    fn update(&mut self, t: &Tribute, seconds: f32, tick_seconds: f32) {
        let to = (t.pos.x as f32, t.pos.y as f32);
        if to != self.to {
            self.from = (self.figure.x, self.figure.y);
            if to.0 != self.from.0 {
                self.figure.left = to.0 < self.from.0;
            }
            self.to = to;
            self.progress = 0.0;
        }
        self.progress = (self.progress + seconds / tick_seconds).min(1.0);
        self.figure.x = self.from.0 + (self.to.0 - self.from.0) * self.progress;
        self.figure.y = self.from.1 + (self.to.1 - self.from.1) * self.progress;
        self.figure.walking = self.progress < 1.0;

        self.figure.hit = self.figure.hit.map(|(n, left)| (n, left - seconds)).filter(|&(_, left)| left > 0.0);
        let lost = self.hp - t.hp;
        if lost >= HIT {
            self.figure.hit = Some((lost, HIT_SECONDS));
        }
        self.hp = t.hp;
    }
}

impl Anim {
    /// Werkt bij naar de stand van `world`, `seconds` na de vorige keer.
    pub fn update(&mut self, world: &World, seconds: f32, tick_seconds: f32) {
        // In de opzet (tick 0) en na opnieuw beginnen is er niets om tussen te schuiven.
        if world.tick == 0 || world.tick < self.tick || self.tracks.len() != world.tributes.len() {
            self.tracks = world.tributes.iter().map(Track::new).collect();
        } else {
            for (track, t) in self.tracks.iter_mut().zip(&world.tributes) {
                track.update(t, seconds, tick_seconds);
            }
        }
        self.tick = world.tick;
    }

    pub fn figure(&self, i: usize) -> Option<Figure> {
        self.tracks.get(i).map(|t| t.figure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{Arena, Pos};
    use arena_sim::rng::Rng;
    use arena_sim::world::Settings;

    fn world() -> World {
        let mut w = World::new(Arena::generate(30, 20, &mut Rng::new(1)), &Settings::default()).unwrap();
        w.tributes[0].pos = Pos { x: 5, y: 5 };
        w
    }

    fn running() -> (World, Anim) {
        let mut w = world();
        w.tick = 1;
        let mut a = Anim::default();
        a.update(&w, 0.0, 0.25);
        (w, a)
    }

    #[test]
    fn begint_op_de_eigen_tegel() {
        let (_, a) = running();
        let f = a.figure(0).unwrap();
        assert_eq!((f.x, f.y, f.walking, f.hit), (5.0, 5.0, false, None));
    }

    #[test]
    fn loopt_in_een_tick_naar_de_nieuwe_tegel() {
        let (mut w, mut a) = running();
        w.tributes[0].pos = Pos { x: 4, y: 5 };
        w.tick = 2;
        a.update(&w, 0.125, 0.25);
        let f = a.figure(0).unwrap();
        assert!((f.x - 4.5).abs() < 1e-5 && f.walking && f.left, "{f:?}");
        a.update(&w, 0.125, 0.25);
        let f = a.figure(0).unwrap();
        assert!((f.x - 4.0).abs() < 1e-5 && !f.walking && f.left, "{f:?}");
        w.tributes[0].pos = Pos { x: 5, y: 5 };
        w.tick = 3;
        a.update(&w, 0.25, 0.25);
        assert!(!a.figure(0).unwrap().left);
    }

    #[test]
    fn klap_is_even_zichtbaar_maar_honger_niet() {
        let (mut w, mut a) = running();
        w.tributes[0].hp -= 6;
        w.tick = 2;
        a.update(&w, 0.1, 0.25);
        assert_eq!(a.figure(0).unwrap().hit, None);
        w.tributes[0].hp -= 20;
        w.tick = 3;
        a.update(&w, 0.1, 0.25);
        assert_eq!(a.figure(0).unwrap().hit, Some((20, HIT_SECONDS)));
        a.update(&w, 0.2, 0.25);
        assert!(a.figure(0).unwrap().hit.is_some_and(|(n, left)| n == 20 && left < HIT_SECONDS));
        a.update(&w, 1.0, 0.25);
        assert_eq!(a.figure(0).unwrap().hit, None);
    }

    #[test]
    fn terug_naar_de_opzet_springt_zonder_effecten() {
        let (mut w, mut a) = running();
        w.tributes[0].hp = 40;
        w.tick = 9;
        a.update(&w, 0.1, 0.25);
        let fresh = world();
        a.update(&fresh, 0.01, 0.25);
        let f = a.figure(0).unwrap();
        assert_eq!((f.x, f.y, f.walking, f.hit), (5.0, 5.0, false, None));
        let mut moved = world();
        moved.tributes[0].pos = Pos { x: 9, y: 9 };
        a.update(&moved, 0.01, 0.25);
        assert_eq!((a.figure(0).unwrap().x, a.figure(0).unwrap().y), (9.0, 9.0), "opzet schuift niet");
    }
}

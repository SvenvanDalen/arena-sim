//! Toestand van het scherm: opzetfase, lopende wedstrijd en bediening. Zonder tekenwerk.

use arena_sim::arena::{Arena, Pos, Tile};
use arena_sim::brain::Brain;
use arena_sim::gm::Weather;
use arena_sim::rng::Rng;
use arena_sim::tribute::default_names;
use arena_sim::world::{Settings, World};
use std::sync::Arc;

/// Ticks per seconde bij snelheid 1×.
const TICKS_PER_SECOND: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Tegel(Tile),
    Pakket,
    Brand,
    Beest,
    Sponsor,
}

pub struct App {
    pub settings: Settings,
    pub width: i32,
    pub height: i32,
    pub tool: Tool,
    /// Deelnemers denken met het getrainde netwerk in plaats van met de vaste regels.
    pub learning: bool,
    pub paused: bool,
    pub speed: u32,
    pub error: Option<String>,
    preview: World,
    /// Seed waarmee het terrein van de opzet is gemaakt.
    map_seed: u64,
    running: Option<World>,
    pending: f32,
}

fn generate(width: i32, height: i32, seed: u64) -> Arena {
    Arena::generate(width, height, &mut Rng::new(seed))
}

impl App {
    pub fn new() -> App {
        let settings = Settings::default();
        let (width, height) = (30, 20);
        let preview = World::new(generate(width, height, settings.seed), &settings)
            .expect("de standaardkaart heeft genoeg land");
        App {
            map_seed: settings.seed,
            settings,
            width,
            height,
            tool: Tool::Tegel(Tile::Bos),
            learning: false,
            paused: false,
            speed: 1,
            error: None,
            preview,
            running: None,
            pending: 0.0,
        }
    }

    pub fn world(&self) -> &World {
        self.running.as_ref().unwrap_or(&self.preview)
    }

    pub fn preview_mut(&mut self) -> &mut World {
        &mut self.preview
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Bouwt de opzet opnieuw na gewijzigde instellingen. De getekende kaart blijft bij gelijke
    /// afmetingen en seed; anders komt er nieuw terrein.
    pub fn rebuild(&mut self) {
        let same_size = (self.preview.arena.w, self.preview.arena.h) == (self.width, self.height);
        let arena = if same_size && self.settings.seed == self.map_seed {
            self.preview.arena.clone()
        } else {
            generate(self.width, self.height, self.settings.seed)
        };
        self.build(arena);
    }

    pub fn new_map(&mut self) {
        self.settings.seed = self.settings.seed.wrapping_add(1);
        self.build(generate(self.width, self.height, self.settings.seed));
    }

    fn build(&mut self, arena: Arena) {
        match World::new(arena, &self.settings) {
            Ok(mut world) => {
                for (new, old) in world.tributes.iter_mut().zip(&self.preview.tributes) {
                    new.name = old.name.clone();
                    new.age = old.age;
                    new.strength = old.strength;
                    new.speed = old.speed;
                    new.smarts = old.smarts;
                }
                self.preview = world;
                self.map_seed = self.settings.seed;
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn start(&mut self) {
        if self.error.is_some() {
            return;
        }
        let names = default_names();
        for (i, t) in self.preview.tributes.iter_mut().enumerate() {
            let name = t.name.trim();
            t.name = if name.is_empty() { names[i].to_string() } else { name.to_string() };
        }
        let mut world = self.preview.clone();
        if self.learning {
            world.use_brain(Arc::new(Brain::trained()));
        }
        world.begin();
        self.running = Some(world);
        self.paused = false;
        self.speed = 1;
        self.pending = 0.0;
    }

    /// Terug naar de opzet van vóór de wedstrijd.
    pub fn reset(&mut self) {
        self.running = None;
        if !matches!(self.tool, Tool::Tegel(_)) {
            self.tool = Tool::Tegel(Tile::Bos);
        }
    }

    /// Gebruikt het gekozen gereedschap op `p`. `pressed` is true op het moment van klikken.
    pub fn apply(&mut self, p: Pos, pressed: bool) {
        let tool = self.tool;
        match (tool, self.running.as_mut()) {
            (Tool::Tegel(t), Some(world)) => world.paint(p, t),
            (Tool::Tegel(t), None) => {
                self.preview.paint(p, t);
                // Ook als er nu pas te weinig land is, anders komen deelnemers op elkaar te staan.
                if self.error.is_some() || self.preview.arena.passable_count() < self.preview.tributes.len() {
                    self.rebuild();
                }
            }
            (Tool::Pakket, Some(world)) if pressed => {
                world.drop_package(p);
            }
            (Tool::Brand, Some(world)) if pressed => {
                world.start_fire(p);
            }
            (Tool::Beest, Some(world)) if pressed => {
                world.release_mutt(p);
            }
            (Tool::Sponsor, Some(world)) if pressed => {
                if let Some(i) = world.tributes.iter().position(|t| t.alive() && t.pos == p) {
                    world.sponsor(i);
                }
            }
            _ => {}
        }
    }

    pub fn sponsor(&mut self, i: usize) {
        if let Some(world) = self.running.as_mut() {
            world.sponsor(i);
        }
    }

    pub fn feast(&mut self) {
        if let Some(world) = self.running.as_mut() {
            world.feast();
        }
    }

    pub fn set_weather(&mut self, weather: Weather) {
        if let Some(world) = self.running.as_mut() {
            world.set_weather(weather);
        }
    }

    /// Duur van één tick in seconden bij de gekozen snelheid.
    pub fn tick_seconds(&self) -> f32 {
        1.0 / (TICKS_PER_SECOND * self.speed as f32)
    }

    pub fn update(&mut self, seconds: f32) {
        let Some(world) = self.running.as_mut() else { return };
        if self.paused {
            return;
        }
        // Na een hapering niet in één keer een hele reeks ticks inhalen.
        self.pending += seconds.min(0.25) * TICKS_PER_SECOND * self.speed as f32;
        while self.pending >= 1.0 {
            self.pending -= 1.0;
            world.step();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{Pos, Tile};

    fn water_overal(app: &mut App) {
        let all: Vec<Pos> = app.world().arena.positions().collect();
        app.tool = Tool::Tegel(Tile::Water);
        for p in all {
            app.apply(p, true);
        }
    }

    #[test]
    fn opnieuw_opbouwen_houdt_namen_en_getekende_kaart() {
        let mut app = App::new();
        let p = Pos { x: 4, y: 4 };
        app.tool = Tool::Tegel(Tile::Berg);
        app.apply(p, true);
        app.preview_mut().tributes[0].name = "Ada".into();
        app.preview_mut().tributes[0].strength = 10;
        app.settings.tributes = 6;
        app.rebuild();
        assert_eq!(app.world().tributes.len(), 6);
        assert_eq!(app.world().tributes[0].name, "Ada");
        assert_eq!(app.world().tributes[0].strength, 10);
        assert_eq!(app.world().arena.get(p), Some(Tile::Berg));
    }

    #[test]
    fn andere_afmetingen_geven_een_nieuwe_kaart() {
        let mut app = App::new();
        app.preview_mut().tributes[0].name = "Ada".into();
        app.width = 44;
        app.height = 33;
        app.rebuild();
        assert_eq!((app.world().arena.w, app.world().arena.h), (44, 33));
        assert_eq!(app.world().tributes[0].name, "Ada");
    }

    #[test]
    fn andere_seed_geeft_nieuw_terrein() {
        let mut app = App::new();
        app.settings.seed = 7;
        app.rebuild();
        let expected = generate(30, 20, 7);
        assert!(expected.positions().all(|p| app.world().arena.get(p) == expected.get(p)));
    }

    #[test]
    fn te_weinig_land_blokkeert_start_tot_er_weer_land_is() {
        let mut app = App::new();
        water_overal(&mut app);
        assert!(app.error.as_deref().is_some_and(|e| e.contains("Te weinig")));
        app.start();
        assert!(!app.is_running());
        app.tool = Tool::Tegel(Tile::Veld);
        for x in 0..app.settings.tributes as i32 {
            app.apply(Pos { x, y: 0 }, true);
        }
        assert_eq!(app.error, None);
        app.start();
        assert!(app.is_running());
    }

    #[test]
    fn start_vult_lege_naam_en_opnieuw_gaat_terug() {
        let mut app = App::new();
        app.preview_mut().tributes[0].name = "   ".into();
        app.start();
        assert_eq!(app.world().tributes[0].name, "Sanne");
        for _ in 0..40 {
            app.update(0.25);
        }
        assert!(app.world().tick > 0);
        app.reset();
        assert!(!app.is_running());
        assert_eq!(app.world().tick, 0);
        assert!(app.world().log.is_empty());
    }

    #[test]
    fn spelmaker_stuurt_sponsorgift_beest_en_weer() {
        let mut app = App::new();
        app.feast();
        assert!(app.world().log.is_empty(), "niets in de opzet");
        app.start();
        let p = app.world().tributes[0].pos;
        for tool in [Tool::Sponsor, Tool::Beest] {
            app.tool = tool;
            app.apply(p, true);
        }
        assert!(app.world().log.iter().any(|l| l.contains("parachute")));
        assert_eq!(app.world().mutts.len(), 1);
        app.set_weather(Weather::Vorst);
        assert_eq!(app.world().weather, Weather::Vorst);
        app.reset();
        assert_eq!(app.tool, Tool::Tegel(Tile::Bos));
    }

    #[test]
    fn machine_learning_geeft_alle_deelnemers_een_brein() {
        let mut app = App::new();
        app.start();
        assert!(app.world().tributes.iter().all(|t| t.mind.is_none()));
        app.reset();
        app.learning = true;
        app.start();
        assert!(app.world().tributes.iter().all(|t| t.mind.is_some()));
        app.reset();
        assert!(app.world().tributes.iter().all(|t| t.mind.is_none()), "de opzet blijft zonder brein");
    }

    #[test]
    fn snelheid_en_pauze() {
        let mut app = App::new();
        app.update(0.25);
        assert_eq!(app.world().tick, 0, "opzetfase loopt niet");
        app.start();
        for _ in 0..4 {
            app.update(0.25);
        }
        assert_eq!(app.world().tick, 4);
        app.paused = true;
        app.update(0.25);
        assert_eq!(app.world().tick, 4);
        app.paused = false;
        app.speed = 16;
        app.update(0.25);
        assert_eq!(app.world().tick, 20);
    }

    #[test]
    fn tickduur_volgt_de_snelheid() {
        let mut app = App::new();
        assert_eq!(app.tick_seconds(), 0.25);
        app.speed = 16;
        assert_eq!(app.tick_seconds(), 0.015625);
    }

    #[test]
    fn pakket_alleen_tijdens_de_wedstrijd_en_per_klik() {
        let mut app = App::new();
        let p = Pos { x: 4, y: 4 };
        app.tool = Tool::Tegel(Tile::Veld);
        app.apply(p, true);
        let before = app.world().items.len();
        app.tool = Tool::Pakket;
        app.apply(p, true);
        assert_eq!(app.world().items.len(), before);
        app.start();
        app.tool = Tool::Pakket;
        app.apply(p, true);
        app.apply(p, false);
        assert_eq!(app.world().items.len(), before + 1);
    }
}

//! Tekent de arena in pixelart.

use crate::anim::{Anim, Figure, HIT_SECONDS};
use crate::sprites::{self, SIZE};
use arena_sim::arena::{Pos, Tile};
use arena_sim::gm::Weather;
use arena_sim::tribute::{Item, Tribute, Weapon};
use arena_sim::world::{Outcome, World};
use macroquad::prelude::*;

/// Plaats en tegelgrootte van de kaart binnen het vlak links van het paneel.
#[derive(Clone, Copy)]
pub struct View {
    x: f32,
    y: f32,
    size: f32,
}

impl View {
    pub fn fit(world: &World, width: f32, height: f32) -> View {
        const MARGIN: f32 = 12.0;
        let (w, h) = (world.arena.w as f32, world.arena.h as f32);
        let size = ((width - 2.0 * MARGIN) / w).min((height - 2.0 * MARGIN) / h).max(1.0);
        // Hele pixels, anders ontstaan er naden en ongelijke pixels.
        let size = size.floor();
        View { x: ((width - w * size) / 2.0).round(), y: ((height - h * size) / 2.0).round(), size }
    }

    pub fn tile_at(&self, world: &World, x: f32, y: f32) -> Option<Pos> {
        let p = Pos {
            x: ((x - self.x) / self.size).floor() as i32,
            y: ((y - self.y) / self.size).floor() as i32,
        };
        world.arena.get(p).map(|_| p)
    }

    fn corner(&self, p: Pos) -> (f32, f32) {
        (self.x + p.x as f32 * self.size, self.y + p.y as f32 * self.size)
    }

    /// Linkerbovenhoek op een tussenpositie, op hele schermpixels.
    fn between(&self, f: Figure) -> Vec2 {
        vec2((self.x + f.x * self.size).round(), (self.y + f.y * self.size).round())
    }
}

pub fn tile_color(t: Tile) -> Color {
    match t {
        Tile::Veld => Color::from_rgba(150, 178, 92, 255),
        Tile::Bos => Color::from_rgba(52, 104, 62, 255),
        Tile::Water => Color::from_rgba(62, 124, 190, 255),
        Tile::Berg => Color::from_rgba(122, 114, 106, 255),
    }
}

/// Vaste kleur per deelnemer, verspreid over de kleurencirkel.
pub fn tribute_color(i: usize) -> (u8, u8, u8) {
    let hue = (i as f32 * 0.618_034).fract() * 6.0;
    let x = 1.0 - (hue % 2.0 - 1.0).abs();
    let (r, g, b) = match hue as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let pastel = |c: f32| (110.0 + 145.0 * c) as u8;
    (pastel(r), pastel(g), pastel(b))
}

/// Alle sprites in één textuur.
pub struct Renderer {
    atlas: Texture2D,
}

impl Renderer {
    pub fn new() -> Renderer {
        let (w, h, bytes) = sprites::atlas(&sprites::all(tribute_color));
        let atlas = Texture2D::from_rgba8(w as u16, h as u16, &bytes);
        atlas.set_filter(FilterMode::Nearest);
        Renderer { atlas }
    }

    fn sprite(&self, i: usize, x: f32, y: f32, size: f32, tint: Color, flip: bool) {
        let (cx, cy) = sprites::cell(i);
        draw_texture_ex(
            &self.atlas,
            x,
            y,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(size, size)),
                source: Some(Rect::new(cx as f32, cy as f32, SIZE as f32, SIZE as f32)),
                flip_x: flip,
                ..Default::default()
            },
        );
    }

    pub fn draw(&self, world: &World, anim: &Anim, view: View, width: f32) {
        let s = view.size;
        let time = get_time();
        self.terrain(world, view, time);

        let (hx, hy) = view.corner(world.horn);
        self.sprite(sprites::HOORN, hx - s * 0.4, hy - s * 0.6, (s * 1.8).round(), WHITE, false);

        for &(p, _) in &world.traps {
            let (x, y) = view.corner(p);
            self.sprite(sprites::VAL, x, y, s, WHITE, false);
        }

        for &(p, item) in &world.items {
            let (x, y) = view.corner(p);
            draw_ellipse(x + s * 0.5, y + s * 0.82, s * 0.28, s * 0.09, 0.0, SHADOW);
            self.sprite(item_sprite(item), x, y, s, WHITE, false);
        }

        for t in world.tributes.iter().filter(|t| !t.alive()) {
            let (x, y) = view.corner(t.pos);
            self.sprite(sprites::GRAF, x, y, s, WHITE, false);
        }

        for &(p, _) in &world.fires {
            self.fire(view, p, time);
        }

        let mut living: Vec<(usize, &Tribute, Figure)> = world
            .tributes
            .iter()
            .enumerate()
            .filter(|(_, t)| t.alive())
            .filter_map(|(i, t)| anim.figure(i).map(|f| (i, t, f)))
            .collect();
        // Wie lager staat, staat vooraan.
        living.sort_by(|a, b| a.2.y.total_cmp(&b.2.y));

        let half = vec2(s / 2.0, s * 0.7);
        for &(i, t, f) in &living {
            // Eén lijn naar de volgende uit het bondje, en een roze lijn tussen geliefden.
            let next = living.iter().filter(|o| o.0 > i && world.allied(i, o.0)).min_by_key(|o| o.0);
            let lover = living.iter().find(|o| o.0 > i && t.lover == Some(o.0));
            for (other, color) in [(next, Color::new(1.0, 1.0, 1.0, 0.4)), (lover, Color::new(1.0, 0.4, 0.65, 0.9))] {
                if let Some(&(_, _, g)) = other {
                    let (a, b) = (view.between(f) + half, view.between(g) + half);
                    draw_line(a.x, a.y, b.x, b.y, 2.0, color);
                }
            }
        }
        for &(i, t, f) in &living {
            self.tribute(view, i, t, f, time);
        }

        for m in &world.mutts {
            let (x, y) = view.corner(m.pos);
            let size = (s * 1.3).round();
            draw_ellipse(x + s * 0.5, y + s * 0.9, s * 0.42, s * 0.12, 0.0, SHADOW);
            let frame = (time * 6.0) as usize % sprites::BEEST_N;
            self.sprite(sprites::BEEST + frame, x + (s - size) / 2.0, y + s - size, size, WHITE, false);
        }

        sky(world, view, time);

        // Schade zweeft omhoog, ook boven wie net gevallen is.
        for i in 0..world.tributes.len() {
            if let Some((f, (lost, left))) = anim.figure(i).and_then(|f| f.hit.map(|hit| (f, hit))) {
                let rise = (1.0 - left / HIT_SECONDS) * s * 0.6;
                let at = view.between(f) + vec2(s / 2.0, -s * 0.35 - rise);
                outlined(at, s * 0.7, &format!("-{lost}"), Color::from_rgba(255, 90, 70, 255));
            }
        }

        self.portraits(world, width);

        match world.outcome() {
            Outcome::Bezig => {}
            Outcome::Duo(i, j) => banner(
                &format!("Winnaars: {} en {}", world.tributes[i].name, world.tributes[j].name),
                width,
            ),
            Outcome::Winnaar(i) => banner(&format!("Winnaar: {}", world.tributes[i].name), width),
            Outcome::GeenWinnaar => banner("Geen winnaar", width),
        }
    }

    /// De gevallenen van de dag, boven in beeld.
    fn portraits(&self, world: &World, width: f32) {
        if world.sky.is_empty() {
            return;
        }
        let per_row = ((width - 40.0) / 84.0).max(1.0) as usize;
        for (row, group) in world.sky.chunks(per_row).enumerate() {
            let left = (width - group.len() as f32 * 84.0) / 2.0;
            let top = 8.0 + row as f32 * 92.0;
            for (k, &i) in group.iter().enumerate() {
                let x = (left + k as f32 * 84.0).round();
                draw_rectangle(x + 3.0, top, 78.0, 86.0, Color::new(0.02, 0.03, 0.1, 0.8));
                let ghost = Color::new(0.75, 0.88, 1.0, 0.9);
                self.sprite(sprites::POP + (i % sprites::POPPEN) * 2, x + 18.0, top + 2.0, 48.0, ghost, false);
                let t = &world.tributes[i];
                outlined(vec2(x + 42.0, top + 60.0), 18.0, &t.name, WHITE);
                outlined(vec2(x + 42.0, top + 76.0), 16.0, &format!("district {}", t.district), SKYBLUE);
            }
        }
    }

    fn terrain(&self, world: &World, view: View, time: f64) {
        let s = view.size;
        for p in world.arena.positions() {
            let Some(tile) = world.arena.get(p) else { continue };
            let (x, y) = view.corner(p);
            let hash = (p.x.wrapping_mul(73) ^ p.y.wrapping_mul(151) ^ (p.x * p.y).wrapping_mul(31)).unsigned_abs() as usize;
            let sprite = match tile {
                Tile::Veld => sprites::GRAS + [0, 1, 2, 0, 1, 2, 0, 3][hash % 8],
                Tile::Bos => sprites::BOS + hash % sprites::BOS_N,
                Tile::Berg => sprites::BERG + hash % sprites::BERG_N,
                Tile::Water => sprites::WATER + ((time * 1.6) as usize + (p.x + p.y) as usize / 3) % sprites::WATER_N,
            };
            self.sprite(sprite, x, y, s, WHITE, false);
            if tile == Tile::Water {
                // Volgorde van de oevers: boven, rechts, onder, links.
                for (side, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                    let next = world.arena.get(Pos { x: p.x + dx, y: p.y + dy });
                    if next.is_some_and(|t| t != Tile::Water) {
                        self.sprite(sprites::OEVER + side, x, y, s, WHITE, false);
                    }
                }
            }
        }
    }

    fn fire(&self, view: View, p: Pos, time: f64) {
        let s = view.size;
        let (x, y) = view.corner(p);
        let phase = (p.x * 3 + p.y * 7) as f64;
        let glow = ((time * 9.0 + phase).sin() * 0.5 + 0.5) as f32;
        draw_rectangle(x, y, s, s, Color::new(0.9, 0.3 + 0.2 * glow, 0.05, 0.4));
        let frame = (time * 7.0 + phase) as usize % sprites::VLAM_N;
        self.sprite(sprites::VLAM + frame, x, y, s, WHITE, false);
        let rise = (time * 0.7 + phase * 0.13).fract() as f32;
        let fade = Color::new(1.0, 1.0, 1.0, 1.0 - rise);
        let drift = (rise * 6.0).sin() * s * 0.12;
        self.sprite(sprites::ROOK, x + drift, y - s * (0.3 + 0.9 * rise), s * (0.7 + 0.5 * rise), fade, false);
    }

    fn tribute(&self, view: View, i: usize, t: &Tribute, f: Figure, time: f64) {
        let s = view.size;
        let at = view.between(f);
        let size = (s * 1.15).round();
        let (x, y) = (at.x + (s - size) / 2.0, at.y + s - size);
        draw_ellipse(at.x + s * 0.5, at.y + s * 0.95, s * 0.36, s * 0.11, 0.0, SHADOW);

        let frame = if f.walking { (time * 8.0) as usize % 2 } else { 0 };
        let flash = f.hit.is_some_and(|(_, left)| left > HIT_SECONDS - 0.25);
        let mut tint = if flash { Color::new(1.0, 0.35, 0.3, 1.0) } else { WHITE };
        if t.asleep {
            tint.a = 0.65;
        }
        self.sprite(sprites::POP + (i % sprites::POPPEN) * 2 + frame, x, y, size, tint, f.left);
        if let Some(w) = t.weapon {
            let held = size * 0.7;
            let hand = if f.left { x - held * 0.3 } else { x + size - held * 0.7 };
            self.sprite(item_sprite(Item::Wapen(w)), hand, y + size * 0.3, held, WHITE, f.left);
        }

        let (bar_x, bar_w, bar_h) = (at.x + s * 0.12, s * 0.76, (s * 0.12).max(2.0));
        let health = t.hp.clamp(0, 100) as f32 / 100.0;
        draw_rectangle(bar_x - 1.0, y - bar_h - 1.0, bar_w + 2.0, bar_h + 2.0, Color::new(0.0, 0.0, 0.0, 0.75));
        let bar = if health > 0.3 { GREEN } else { RED };
        draw_rectangle(bar_x, y - bar_h, bar_w * health, bar_h, bar);

        if t.wounded {
            draw_circle(bar_x + bar_w + bar_h, y - bar_h / 2.0, bar_h.max(3.0), Color::from_rgba(150, 70, 190, 255));
        }
        if t.asleep {
            let bob = (time * 2.0 + i as f64).sin() as f32 * s * 0.08;
            outlined(vec2(at.x + s * 0.85, y - s * 0.25 + bob), s * 0.6, "z", SKYBLUE);
        }

        if s >= 20.0 {
            name_tag(vec2(at.x + s / 2.0, at.y + s * 1.2), s * 0.6, &t.name);
        }
    }
}

const SHADOW: Color = Color::new(0.0, 0.0, 0.0, 0.3);

fn item_sprite(item: Item) -> usize {
    match item {
        Item::Eten => sprites::APPEL,
        Item::Water => sprites::FLES,
        Item::Medicijn => sprites::MEDICIJN,
        Item::Wapen(Weapon::Mes) => sprites::MES,
        Item::Wapen(Weapon::Speer) => sprites::SPEER,
        Item::Wapen(Weapon::Boog) => sprites::BOOG,
        Item::Wapen(Weapon::Bijl) => sprites::BIJL,
        Item::Wapen(Weapon::Drietand) => sprites::DRIETAND,
        Item::Wapen(Weapon::Zwaard) => sprites::ZWAARD,
    }
}

/// Nacht en weer als een waas over de kaart.
fn sky(world: &World, view: View, time: f64) {
    let (w, h) = (world.arena.w as f32 * view.size, world.arena.h as f32 * view.size);
    let wash = |c: Color| draw_rectangle(view.x, view.y, w, h, c);
    if world.night() {
        wash(Color::new(0.03, 0.05, 0.2, 0.42));
    }
    match world.weather {
        Weather::Helder => {}
        Weather::Hitte => wash(Color::new(1.0, 0.55, 0.1, 0.14)),
        Weather::Vorst => wash(Color::new(0.85, 0.93, 1.0, 0.22)),
        Weather::Regen => {
            wash(Color::new(0.2, 0.3, 0.45, 0.2));
            for k in 0..140 {
                let x = view.x + (k as f32 * 0.618_034).fract() * w;
                let fall = (time * 1.4 + k as f64 * 0.377).fract() as f32;
                let y = view.y + fall * (h - 10.0);
                draw_line(x, y, x - 3.0, y + 9.0, 1.0, Color::new(0.75, 0.85, 1.0, 0.55));
            }
        }
    }
}

/// Gecentreerde tekst met een donkere rand, leesbaar op elke ondergrond.
fn outlined(c: Vec2, size: f32, text: &str, color: Color) {
    let size = size.max(11.0) as u16;
    let m = measure_text(text, None, size, 1.0);
    let (x, y) = ((c.x - m.width / 2.0).round(), (c.y + m.offset_y / 2.0).round());
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        draw_text(text, x + dx, y + dy, size as f32, BLACK);
    }
    draw_text(text, x, y, size as f32, color);
}

/// Naam op een donker plaatje: bij kleine letters leesbaarder dan een rand.
fn name_tag(c: Vec2, size: f32, name: &str) {
    let size = size.max(16.0) as u16;
    let m = measure_text(name, None, size, 1.0);
    let (x, y) = ((c.x - m.width / 2.0).round(), (c.y + m.offset_y / 2.0).round());
    let h = f32::from(size) * 0.8;
    draw_rectangle(x - 3.0, y - h * 0.82, m.width + 6.0, h, Color::new(0.0, 0.0, 0.0, 0.55));
    draw_text(name, x, y, f32::from(size), WHITE);
}

fn banner(text: &str, width: f32) {
    let size = 48;
    let m = measure_text(text, None, size, 1.0);
    let (x, y) = ((width - m.width) / 2.0, screen_height() / 2.0);
    draw_rectangle(x - 24.0, y - 50.0, m.width + 48.0, 76.0, Color::new(0.0, 0.0, 0.0, 0.75));
    draw_text(text, x, y, size as f32, GOLD);
}

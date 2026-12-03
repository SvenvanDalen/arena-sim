//! Tekent de arena met eenvoudige vormen.

use arena_sim::arena::{Pos, Tile};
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
        View { x: (width - w * size) / 2.0, y: (height - h * size) / 2.0, size }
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

    fn center(&self, p: Pos) -> Vec2 {
        let (x, y) = self.corner(p);
        vec2(x + self.size / 2.0, y + self.size / 2.0)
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

pub fn draw(world: &World, view: View, width: f32) {
    let s = view.size;
    for p in world.arena.positions() {
        let Some(tile) = world.arena.get(p) else { continue };
        let (x, y) = view.corner(p);
        draw_rectangle(x, y, s + 0.5, s + 0.5, tile_color(tile));
        let c = view.center(p);
        match tile {
            Tile::Bos => draw_triangle(
                vec2(c.x, c.y - s * 0.32),
                vec2(c.x - s * 0.28, c.y + s * 0.28),
                vec2(c.x + s * 0.28, c.y + s * 0.28),
                Color::from_rgba(34, 78, 44, 255),
            ),
            Tile::Berg => draw_triangle(
                vec2(c.x, c.y - s * 0.38),
                vec2(c.x - s * 0.42, c.y + s * 0.34),
                vec2(c.x + s * 0.42, c.y + s * 0.34),
                Color::from_rgba(170, 162, 154, 255),
            ),
            Tile::Water => draw_line(c.x - s * 0.25, c.y, c.x + s * 0.25, c.y, 1.0, Color::from_rgba(140, 190, 235, 255)),
            Tile::Veld => {}
        }
    }

    for &(p, item) in &world.items {
        draw_item(view.center(p), s, item);
    }

    for &(p, _) in &world.fires {
        let (x, y) = view.corner(p);
        let flicker = ((get_time() * 9.0 + (p.x * 3 + p.y * 7) as f64).sin() * 0.5 + 0.5) as f32;
        draw_rectangle(x, y, s, s, Color::new(0.95, 0.25 + 0.3 * flicker, 0.05, 0.85));
        let c = view.center(p);
        draw_circle(c.x, c.y, s * (0.15 + 0.1 * flicker), YELLOW);
    }

    for (i, t) in world.tributes.iter().enumerate().filter(|(_, t)| t.alive()) {
        if let Some(other) = t.ally.filter(|&a| a > i) {
            let (a, b) = (view.center(t.pos), view.center(world.tributes[other].pos));
            draw_line(a.x, a.y, b.x, b.y, 2.0, Color::new(1.0, 1.0, 1.0, 0.45));
        }
    }
    for (i, t) in world.tributes.iter().enumerate().filter(|(_, t)| t.alive()) {
        draw_tribute(view.center(t.pos), s, i, t);
    }

    match world.outcome() {
        Outcome::Bezig => {}
        Outcome::Winnaar(i) => banner(&format!("Winnaar: {}", world.tributes[i].name), width),
        Outcome::GeenWinnaar => banner("Geen winnaar", width),
    }
}

fn draw_item(c: Vec2, s: f32, item: Item) {
    let r = s * 0.2;
    match item {
        Item::Eten => draw_circle(c.x, c.y, r, ORANGE),
        Item::Water => draw_circle(c.x, c.y, r, SKYBLUE),
        Item::Medicijn => {
            draw_rectangle(c.x - r, c.y - r, 2.0 * r, 2.0 * r, WHITE);
            draw_rectangle(c.x - r * 0.25, c.y - r * 0.75, r * 0.5, r * 1.5, RED);
            draw_rectangle(c.x - r * 0.75, c.y - r * 0.25, r * 1.5, r * 0.5, RED);
        }
        Item::Wapen(w) => {
            draw_rectangle(c.x - r, c.y - r, 2.0 * r, 2.0 * r, DARKGRAY);
            letter(c, s * 0.5, weapon_letter(w), WHITE);
        }
    }
}

fn weapon_letter(w: Weapon) -> &'static str {
    match w {
        Weapon::Mes => "m",
        Weapon::Speer => "s",
        Weapon::Boog => "b",
    }
}

fn draw_tribute(c: Vec2, s: f32, i: usize, t: &Tribute) {
    let (r, g, b) = tribute_color(i);
    let radius = s * 0.44;
    draw_circle(c.x, c.y, radius, Color::from_rgba(r, g, b, 255));
    draw_circle_lines(c.x, c.y, radius, 1.5, if t.weapon.is_some() { WHITE } else { BLACK });
    let initial: String = t.name.chars().take(1).collect();
    letter(c, s * 0.8, &initial, BLACK);
    let health = t.hp.clamp(0, 100) as f32 / 100.0;
    draw_rectangle(c.x - radius, c.y - s * 0.62, 2.0 * radius, s * 0.12, Color::new(0.0, 0.0, 0.0, 0.6));
    let bar = if health > 0.3 { GREEN } else { RED };
    draw_rectangle(c.x - radius, c.y - s * 0.62, 2.0 * radius * health, s * 0.12, bar);
}

fn letter(c: Vec2, size: f32, text: &str, color: Color) {
    let size = size.max(8.0) as u16;
    let m = measure_text(text, None, size, 1.0);
    draw_text(text, c.x - m.width / 2.0, c.y + m.offset_y / 2.0, size as f32, color);
}

fn banner(text: &str, width: f32) {
    let size = 48;
    let m = measure_text(text, None, size, 1.0);
    let (x, y) = ((width - m.width) / 2.0, screen_height() / 2.0);
    draw_rectangle(x - 24.0, y - 50.0, m.width + 48.0, 76.0, Color::new(0.0, 0.0, 0.0, 0.75));
    draw_text(text, x, y, size as f32, GOLD);
}

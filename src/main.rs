mod anim;
mod app;
mod render;
mod sprites;
mod ui;

use anim::Anim;
use app::App;
use arena_sim::arena::Pos;
use macroquad::prelude::*;
use render::{Renderer, View};

fn window_conf() -> Conf {
    Conf {
        window_title: "Arena-sim".to_string(),
        window_width: 1200,
        window_height: 760,
        ..Default::default()
    }
}

/// Alle tegels op de lijn van `from` naar `to`, zodat snel slepen geen gaten laat.
fn line(from: Pos, to: Pos) -> impl Iterator<Item = Pos> {
    let steps = (to.x - from.x).abs().max((to.y - from.y).abs()).max(1);
    (0..=steps).map(move |k| {
        let part = k as f32 / steps as f32;
        Pos {
            x: from.x + ((to.x - from.x) as f32 * part).round() as i32,
            y: from.y + ((to.y - from.y) as f32 * part).round() as i32,
        }
    })
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = App::new();
    let renderer = Renderer::new();
    let mut anim = Anim::default();
    let mut brush: Option<Pos> = None;
    loop {
        let mut map_width = screen_width();
        let mut over_panel = false;
        let mut typing = false;
        egui_macroquad::ui(|ctx| {
            map_width = ui::panel(&mut app, ctx);
            over_panel = ctx.is_pointer_over_area() || ctx.wants_pointer_input();
            typing = ctx.wants_keyboard_input();
        });

        if !typing && app.is_running() && is_key_pressed(KeyCode::Space) {
            app.paused = !app.paused;
        }

        let view = View::fit(app.world(), map_width, screen_height());
        let (x, y) = mouse_position();
        let target = (!over_panel && x < map_width).then(|| view.tile_at(app.world(), x, y)).flatten();
        if is_mouse_button_pressed(MouseButton::Left) {
            if let Some(p) = target {
                app.apply(p, true);
                brush = Some(p);
            }
        } else if is_mouse_button_down(MouseButton::Left) {
            // Slepen telt alleen als de klik op de kaart begon.
            if let (Some(from), Some(to)) = (brush, target) {
                for p in line(from, to) {
                    app.apply(p, false);
                }
                brush = Some(to);
            }
        } else {
            brush = None;
        }

        app.update(get_frame_time());
        anim.update(app.world(), get_frame_time(), app.tick_seconds());

        clear_background(Color::from_rgba(24, 26, 30, 255));
        renderer.draw(app.world(), &anim, view, map_width);
        egui_macroquad::draw();
        next_frame().await;
    }
}

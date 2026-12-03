//! Het paneel rechts: opzet, bediening, deelnemers en logboek.

use crate::app::{App, Tool};
use crate::render::{tile_color, tribute_color};
use arena_sim::arena::{Tile, MAX_SIZE, MIN_SIZE};
use arena_sim::world::{Outcome, World};
use egui_macroquad::egui::{self, Color32, RichText};

const PANEL_WIDTH: f32 = 360.0;

/// Tekent het paneel en geeft de linkerrand ervan terug, in schermpunten.
pub fn panel(app: &mut App, ctx: &egui::Context) -> f32 {
    egui::SidePanel::right("paneel")
        .exact_width(PANEL_WIDTH)
        .resizable(false)
        .show(ctx, |ui| {
            if app.is_running() {
                match_panel(app, ui);
            } else {
                setup_panel(app, ui);
            }
        })
        .response
        .rect
        .left()
}

fn setup_panel(app: &mut App, ui: &mut egui::Ui) {
    ui.heading("Opzet");
    let mut changed = false;
    egui::Grid::new("instellingen").num_columns(2).show(ui, |ui| {
        ui.label("Breedte");
        changed |= ui.add(egui::Slider::new(&mut app.width, MIN_SIZE..=MAX_SIZE)).changed();
        ui.end_row();
        ui.label("Hoogte");
        changed |= ui.add(egui::Slider::new(&mut app.height, MIN_SIZE..=MAX_SIZE)).changed();
        ui.end_row();
        ui.label("Deelnemers");
        changed |= ui.add(egui::Slider::new(&mut app.settings.tributes, 2..=24)).changed();
        ui.end_row();
        ui.label("Voorraden");
        changed |= ui.add(egui::Slider::new(&mut app.settings.supplies, 0..=100)).changed();
        ui.end_row();
        ui.label("Seed");
        changed |= ui.add(egui::DragValue::new(&mut app.settings.seed)).changed();
        ui.end_row();
    });
    if changed {
        app.rebuild();
    }
    if let Some(error) = &app.error {
        ui.colored_label(Color32::LIGHT_RED, error);
    }
    ui.horizontal(|ui| {
        if ui.button("Nieuwe kaart").clicked() {
            app.new_map();
        }
        if ui.add_enabled(app.error.is_none(), egui::Button::new(RichText::new("Start").strong())).clicked() {
            app.start();
        }
    });
    ui.separator();
    ui.label("Teken op de kaart:");
    tools(app, ui, false);
    ui.separator();
    ui.label("Deelnemers (kracht, snelheid, slimheid)");
    egui::ScrollArea::vertical().id_salt("opzetlijst").auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("deelnemers").num_columns(5).striped(true).show(ui, |ui| {
            for (i, t) in app.preview_mut().tributes.iter_mut().enumerate() {
                dot(ui, i);
                ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(120.0).char_limit(16));
                for stat in [&mut t.strength, &mut t.speed, &mut t.smarts] {
                    ui.add(egui::DragValue::new(stat).range(1..=10));
                }
                ui.end_row();
            }
        });
    });
}

fn match_panel(app: &mut App, ui: &mut egui::Ui) {
    let world = app.world();
    ui.heading(format!("Dag {}, uur {}", world.tick / 24 + 1, world.tick % 24));
    match world.outcome() {
        Outcome::Bezig => ui.label(format!("{} van {} nog in leven", world.living(), world.tributes.len())),
        Outcome::Winnaar(i) => ui.heading(RichText::new(format!("Winnaar: {}", world.tributes[i].name)).color(Color32::GOLD)),
        Outcome::GeenWinnaar => ui.heading(RichText::new("Geen winnaar").color(Color32::GOLD)),
    };
    ui.horizontal(|ui| {
        if ui.button(if app.paused { "Verder" } else { "Pauze" }).clicked() {
            app.paused = !app.paused;
        }
        for speed in [1, 4, 16] {
            ui.selectable_value(&mut app.speed, speed, format!("{speed}×"));
        }
        if ui.button("Opnieuw").clicked() {
            app.reset();
        }
    });
    if !app.is_running() {
        return;
    }
    ui.separator();
    ui.label("Spelmaker:");
    tools(app, ui, true);
    ui.separator();
    let world = app.world();
    let height = ui.available_height() * 0.5;
    tribute_list(ui, world, height);
    ui.separator();
    ui.label("Logboek");
    egui::ScrollArea::vertical().id_salt("logboek").auto_shrink([false, false]).show(ui, |ui| {
        for line in world.log.iter().rev().take(200) {
            ui.label(line);
        }
    });
}

fn tribute_list(ui: &mut egui::Ui, world: &World, height: f32) {
    egui::ScrollArea::vertical().id_salt("standen").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("standlijst").num_columns(5).striped(true).show(ui, |ui| {
            for heading in ["", "Naam", "Leven", "Wapen", "Uit"] {
                ui.label(RichText::new(heading).weak());
            }
            ui.end_row();
            for (i, t) in world.tributes.iter().enumerate() {
                dot(ui, i);
                if t.alive() {
                    ui.label(&t.name);
                    ui.label(t.hp.to_string());
                } else {
                    ui.label(RichText::new(&t.name).strikethrough().weak());
                    ui.label(RichText::new("uit").weak());
                }
                ui.label(t.weapon.map_or("-", |w| w.name()));
                ui.label(t.kills.to_string());
                ui.end_row();
            }
        });
    });
}

fn tools(app: &mut App, ui: &mut egui::Ui, gamemaker: bool) {
    ui.horizontal_wrapped(|ui| {
        for (tile, label) in [(Tile::Veld, "Veld"), (Tile::Bos, "Bos"), (Tile::Water, "Water"), (Tile::Berg, "Berg")] {
            let c = tile_color(tile);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            let byte = |v: f32| (v * 255.0) as u8;
            ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(byte(c.r), byte(c.g), byte(c.b)));
            ui.selectable_value(&mut app.tool, Tool::Tegel(tile), label);
        }
        if gamemaker {
            ui.selectable_value(&mut app.tool, Tool::Pakket, "Pakket");
            ui.selectable_value(&mut app.tool, Tool::Brand, "Brand");
        }
    });
}

fn dot(ui: &mut egui::Ui, i: usize) {
    let (r, g, b) = tribute_color(i);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 6.0, Color32::from_rgb(r, g, b));
}

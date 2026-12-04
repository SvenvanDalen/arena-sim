//! Het paneel rechts: opzet, bediening, deelnemers en logboek.

use crate::app::{App, Tool};
use crate::render::{tile_color, tribute_color};
use arena_sim::arena::{Tile, MAX_SIZE, MIN_SIZE};
use arena_sim::gm::Weather;
use arena_sim::tribute::Tribute;
use arena_sim::world::{Outcome, World};
use egui_macroquad::egui::{self, Color32, RichText};

const PANEL_WIDTH: f32 = 430.0;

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
        ui.label("Slimheid");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut app.learning, false, "Vaste regels");
            ui.selectable_value(&mut app.learning, true, "Machine learning")
                .on_hover_text("Een neuraal netwerk dat door duizenden wedstrijden te spelen heeft geleerd wat het moet doen");
        });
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
        egui::Grid::new("deelnemers").num_columns(6).striped(true).show(ui, |ui| {
            for (i, t) in app.preview_mut().tributes.iter_mut().enumerate() {
                dot(ui, i);
                ui.label(format!("D{}", t.district)).on_hover_text(profile(t));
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
    ui.heading(format!("Dag {}, {:02}:00", world.day(), world.hour()));
    let moment = if world.night() { "nacht" } else { "dag" };
    let feast = if world.feasting() { ", feestmaal bij de hoorn" } else { "" };
    ui.label(format!("Het is {moment}, weer: {}{feast}", world.weather.name()));
    if world.tributes.iter().any(|t| t.mind.is_some()) {
        ui.label("De deelnemers denken met machine learning.");
    }
    match world.outcome() {
        Outcome::Bezig => ui.label(format!("{} van {} nog in leven", world.living(), world.tributes.len())),
        Outcome::Winnaar(i) => ui.heading(RichText::new(format!("Winnaar: {}", world.tributes[i].name)).color(Color32::GOLD)),
        Outcome::Duo(i, j) => ui.heading(
            RichText::new(format!("Winnaars: {} en {}", world.tributes[i].name, world.tributes[j].name))
                .color(Color32::GOLD),
        ),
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
    ui.horizontal_wrapped(|ui| {
        if ui.button("Feestmaal").clicked() {
            app.feast();
        }
        ui.label("Weer:");
        for weather in [Weather::Helder, Weather::Regen, Weather::Hitte, Weather::Vorst] {
            if ui.selectable_label(app.world().weather == weather, weather.name()).clicked() {
                app.set_weather(weather);
            }
        }
    });
    ui.separator();
    let height = ui.available_height() * 0.55;
    if let Some(i) = tribute_list(ui, app.world(), height) {
        app.sponsor(i);
    }
    ui.separator();
    let world = app.world();
    ui.label("Logboek");
    egui::ScrollArea::vertical().id_salt("logboek").auto_shrink([false, false]).show(ui, |ui| {
        for line in world.log.iter().rev().take(200) {
            ui.label(line);
        }
    });
}

/// Wie iemand is, voor de zweeftekst.
fn profile(t: &Tribute) -> String {
    let sex = if t.female { "meisje" } else { "jongen" };
    format!("District {}, {sex} van {} jaar\nVaardigheid: {}", t.district, t.age, t.skill.name())
}

fn details(world: &World, i: usize) -> String {
    let t = &world.tributes[i];
    let mut text = format!(
        "{}\nKracht {}, snelheid {}, slimheid {}\nTraining {}, interview {}\nHonger {}, dorst {}, vermoeidheid {}",
        profile(t), t.strength, t.speed, t.smarts, t.score, t.popularity, t.hunger, t.thirst, t.fatigue
    );
    let mates: Vec<&str> = (0..world.tributes.len())
        .filter(|&j| j != i && world.allied(i, j) && world.tributes[j].alive())
        .map(|j| world.tributes[j].name.as_str())
        .collect();
    if !mates.is_empty() {
        text += &format!("\nBondje met {}", mates.join(", "));
    }
    if let Some(l) = t.lover {
        text += &format!("\nVerliefd op {}", world.tributes[l].name);
    }
    text
}

fn condition(t: &Tribute) -> String {
    let marks = [(t.asleep, "slaapt"), (t.wounded, "gewond"), (t.lover.is_some(), "verliefd")];
    marks.iter().filter(|(on, _)| *on).map(|(_, word)| *word).collect::<Vec<_>>().join(", ")
}

/// Geeft de deelnemer terug voor wie op de sponsorknop is geklikt.
fn tribute_list(ui: &mut egui::Ui, world: &World, height: f32) -> Option<usize> {
    let mut gift = None;
    egui::ScrollArea::vertical().id_salt("standen").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("standlijst").num_columns(8).striped(true).show(ui, |ui| {
            for heading in ["", "D", "Naam", "Leven", "Wapen", "Uit", "Sponsor", "Toestand"] {
                ui.label(RichText::new(heading).weak());
            }
            ui.end_row();
            for (i, t) in world.tributes.iter().enumerate() {
                dot(ui, i);
                ui.label(t.district.to_string());
                if t.alive() {
                    ui.label(&t.name).on_hover_text(details(world, i));
                    ui.label(t.hp.to_string());
                } else {
                    ui.label(RichText::new(&t.name).strikethrough().weak()).on_hover_text(profile(t));
                    ui.label(RichText::new("uit").weak());
                }
                ui.label(t.weapon.map_or("-", |w| w.name()));
                ui.label(t.kills.to_string());
                if ui.add_enabled(t.alive(), egui::Button::new("geef").small()).clicked() {
                    gift = Some(i);
                }
                ui.label(if t.alive() { condition(t) } else { String::new() });
                ui.end_row();
            }
        });
    });
    gift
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
            ui.selectable_value(&mut app.tool, Tool::Beest, "Beest");
            ui.selectable_value(&mut app.tool, Tool::Sponsor, "Sponsorgift");
        }
    });
}

fn dot(ui: &mut egui::Ui, i: usize) {
    let (r, g, b) = tribute_color(i);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 6.0, Color32::from_rgb(r, g, b));
}

# Arena-sim

Een eenvoudige arena-simulator in Rust: teken een arena, zet deelnemers neer en kijk wie er overblijft. Af en toe grijp je in als spelmaker.

## Starten

Nodig: [Rust](https://rustup.rs) op Windows.

```
cargo run --release
```

## In de browser

Elke push naar `main` test, bouwt de WebAssembly-versie en publiceert die met GitHub Pages (`.github/workflows/pages.yml`).

Zelf bouwen (nodig: Python en `rustup target add wasm32-unknown-unknown`):

```
python web/bouw.py
python -m http.server --directory dist
```

Open daarna <http://localhost:8000>.

## Bediening

### Opzet (voor de start)

| Wat | Hoe |
|---|---|
| Kaartgrootte, deelnemers, voorraden, seed | Schuifregelaars en het seedveld rechts. Een andere grootte of seed geeft nieuw terrein (getekende tegels verdwijnen); bij andere deelnemers of voorraden blijft de kaart. |
| Andere kaart | **Nieuwe kaart** |
| Tekenen | Kies **Veld**, **Bos**, **Water** of **Berg** en klik of sleep op de kaart |
| Deelnemers aanpassen | Naam typen; kracht, snelheid en slimheid (1 t/m 10) verslepen |
| Beginnen | **Start** |

### Tijdens de wedstrijd

| Wat | Hoe |
|---|---|
| Pauze en verder | **Pauze** / **Verder** of de spatiebalk |
| Snelheid | **1×**, **4×**, **16×** (1× is 4 uur arenatijd per seconde) |
| Voorraadpakket droppen | Kies **Pakket** en klik op begaanbaar land |
| Bosbrand starten | Kies **Brand** en klik op bos |
| Arena verbouwen | Teken gewoon verder met de tegelknoppen |
| Terug naar de opzet | **Opnieuw** |

## Op de kaart

Alles is pixelart, in de code getekend (`src/sprites.rs`).

- Deelnemers zijn poppetjes met een eigen kleur tuniek, een levensbalk en (bij een ruim genoeg getekende kaart) hun naam. Wie gewapend is, houdt het wapen vast.
- Een klap kleurt het poppetje even rood en toont de schade. Wie valt, laat een grafsteen achter.
- Een lijn tussen twee deelnemers is een bondje.
- Appel: eten. Fles: water. EHBO-koffer: medicijn. Mes, speer en boog liggen er als zichzelf.

Bij dezelfde seed, instellingen en ingrepen op dezelfde momenten verloopt een wedstrijd hetzelfde.

## Ontwikkelen

```
cargo test
cargo build --release
```

De simulatie zit in de bibliotheek (`src/lib.rs` en de modules daaronder) en weet niets van het scherm. `src/app.rs`, `src/ui.rs`, `src/render.rs` en `src/main.rs` vormen de desktop-app.

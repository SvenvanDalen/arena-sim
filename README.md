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
| Deelnemers aanpassen | Naam typen; kracht, snelheid en slimheid (1 t/m 10) verslepen. Houd de muis op het district voor leeftijd en vaardigheid |
| Slimheid | **Vaste regels** of **Machine learning** (zie hieronder) |
| Beginnen | **Start** |

### Tijdens de wedstrijd

| Wat | Hoe |
|---|---|
| Pauze en verder | **Pauze** / **Verder** of de spatiebalk |
| Snelheid | **1×**, **4×**, **16×** (1× is 4 uur arenatijd per seconde) |
| Voorraadpakket droppen | Kies **Pakket** en klik op begaanbaar land |
| Bosbrand starten | Kies **Brand** en klik op bos |
| Gemuteerd beest loslaten | Kies **Beest** en klik op begaanbaar land |
| Sponsorgift sturen | **geef** achter een naam, of kies **Sponsorgift** en klik op een deelnemer |
| Feestmaal bij de hoorn | **Feestmaal** |
| Weer veranderen | **helder**, **regen**, **hitte** of **vorst** |
| Details van een deelnemer | Houd de muis op de naam in de lijst |
| Arena verbouwen | Teken gewoon verder met de tegelknoppen |
| Terug naar de opzet | **Opnieuw** |

## Het spel

- Twaalf districten leveren elk een meisje en een jongen van 12 t/m 18 (bij 24 deelnemers). Voor de gong zijn er de loting, vrijwilligers, trainingscijfers en interviews.
- Iedereen start op gelijke afstanden in een kring om de hoorn des overvloeds; wie waar staat, wordt geloot. De eerste uren zijn het bloedbad.
- Deelnemers eten, drinken, slapen en lopen wonden, infecties, vergiftiging en kou op. Ze zetten vallen, verschuilen zich en gebruiken de vaardigheid van hun district.
- Bondjes, de beroepsgroep, verraad en wraak. Twee geliefden uit hetzelfde district kunnen samen winnen.
- Sponsors sturen parachutes aan wie indruk maakt. Bij verveling grijpt de spelmaker in.
- Elke dode krijgt een kanonschot (in het logboek); 's avonds verschijnen de gevallenen in de lucht.
- Na dertig dagen sluit de arena, zodat elke wedstrijd eindigt.

Namen en personages uit de boeken zitten er niet in.

## Machine learning

Kies bij **Slimheid** voor **Machine learning** en iedere deelnemer denkt met een klein neuraal netwerk (`src/brain.rs`). Het ziet onder meer honger, dorst, wonden, wapens en wat er binnen zicht is, en kiest zelf waar het heen gaat (water, eten, spullen, de hoorn, jagen, mijden, de bondgenoot, zwerven of wachten) en wat het met een tegenstander doet (aanvallen, vluchten, een bondje voorstellen of negeren). Het bloedbad, de laatste fase na dertig dagen, de route erheen, slapen en vluchten voor vuur gaan volgens de vaste regels.

Niemand heeft het netwerk verteld wat slim is: het is geleerd door honderdduizenden wedstrijden te spelen. Op 1000 nieuwe wedstrijden met half netwerk en half vaste regels won het netwerk er 661 en de regels 338. Met alleen netwerken duurt een wedstrijd langer: de mediaan is ongeveer 26 dagen tegen 12 met de regels.

Opnieuw trainen (duurt op 16 kernen ongeveer een kwartier en overschrijft `src/brein.txt`), of alleen meten:

```
cargo run --release --example leer -- 150
cargo run --release --example leer -- meet
```

## Wat er gegenereerd wordt

- **Terrein** (`src/terrain.rs`): een open vlakte in het midden, bergen vooral aan de rand, meren, bos in plukken en op grotere kaarten een rivier met voorden. Alle begaanbare grond hangt aan elkaar.
- **Voorraden** (`src/layout.rs`): de beste wapens het dichtst bij de hoorn; verder weg alleen eenvoudig spul, verspreid over de arena.
- **Deelnemers**: middelmaat komt vaker voor dan uitersten, leeftijd en district tellen mee, en niemand is in alles hopeloos.
- **Weer**: houdt vaak een paar dagen aan; hitte slaat niet in één nacht om in vorst. Bosbrand volgt de wind.
- **Ingrepen bij verveling**: gericht op wie zich het verst afzondert, nooit twee keer dezelfde achter elkaar; beesten en vuur komen van de buitenkant.

## Op de kaart

Alles is pixelart, in de code getekend (`src/sprites.rs`).

- Deelnemers zijn poppetjes met een eigen kleur tuniek, een levensbalk en (bij een ruim genoeg getekende kaart) hun naam. Wie gewapend is, houdt het wapen vast.
- Een klap kleurt het poppetje even rood en toont de schade. Wie valt, laat een grafsteen achter.
- Een witte lijn tussen deelnemers is een bondje, een roze lijn een stel geliefden.
- Een paarse stip: gewond. Een z: slaapt.
- Appel: eten. Fles: water. EHBO-koffer: medicijn. Mes, bijl, speer, drietand, zwaard en boog liggen er als zichzelf.
- De gouden hoorn staat in het midden; verder zie je vallen, beesten, regen, vorst, hitte en de nacht.

Bij dezelfde seed, instellingen en ingrepen op dezelfde momenten verloopt een wedstrijd hetzelfde.

## Ontwikkelen

```
cargo test
cargo build --release
```

De simulatie zit in de bibliotheek (`src/lib.rs` en de modules daaronder) en weet niets van het scherm. `src/app.rs`, `src/ui.rs`, `src/render.rs` en `src/main.rs` vormen de desktop-app.

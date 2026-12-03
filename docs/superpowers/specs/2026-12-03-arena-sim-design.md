# Arena-sim: ontwerp

Status: goedgekeurd in gesprek (2026-12-03).

## Doel
Een eenvoudige simulator in Hunger Games-stijl, voor het plezier (vibe coding). Vooral toekijken hoe het verhaal zich ontvouwt, af en toe ingrijpen.

## Wel
- Arena als tegelkaart (veld, bos, water, berg), met de muis te tekenen.
- Instelbaar: kaartgrootte, aantal deelnemers, hoeveelheid voorraden.
- Deelnemers met naam, kracht, snelheid en slimheid. Ze zoeken eten en water, pakken wapens, sluiten bondjes, vluchten of vechten.
- Live meekijken met pauze en versnellen, plus een logboek in het Nederlands. De laatste overlevende wint.
- Ingrijpen als spelmaker: voorraadpakket droppen, bosbrand starten.

## Niet
Geen multiplayer, geen opslaan van wedstrijden, geen 3D, geen merknamen of personages uit de boeken.

## Aanpakken
| Aanpak | Afweging |
|---|---|
| **Rust + macroquad + egui (gekozen)** | Panelen en knoppen zijn eenvoudig, kan later naar WebAssembly |
| Go + Ebitengine | Eenvoudigere taal, maar knoppen en panelen kosten meer werk |
| Terminalversie | Arena's tekenen is daar onhandig |

## Keuzes voor de bouwer
- Simulatielogica los van het tekenen, deterministisch bij een gegeven seed, met unittests.
- Eerst de desktopversie voor Windows. WebAssembly en GitHub Pages komen later.
- Beeld met eenvoudige vormen en kleuren, zonder externe plaatjes.
- Balans (honger, dorst, schade) zo dat een wedstrijd op normale snelheid enkele minuten duurt.

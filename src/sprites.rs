//! Pixelart in code: elke sprite is 16×16, samen in één atlas. Zonder tekenwerk.

/// Breedte en hoogte van een sprite in pixels.
pub const SIZE: usize = 16;

pub const GRAS: usize = 0;
pub const GRAS_N: usize = 4;
pub const BOS: usize = 4;
pub const BOS_N: usize = 2;
pub const BERG: usize = 6;
pub const BERG_N: usize = 2;
pub const WATER: usize = 8;
pub const WATER_N: usize = 2;
/// Oeverranden in de volgorde boven, rechts, onder, links.
pub const OEVER: usize = 10;
pub const APPEL: usize = 14;
pub const FLES: usize = 15;
pub const MEDICIJN: usize = 16;
pub const MES: usize = 17;
pub const SPEER: usize = 18;
pub const BOOG: usize = 19;
pub const GRAF: usize = 20;
pub const VLAM: usize = 21;
pub const VLAM_N: usize = 2;
pub const ROOK: usize = 23;
pub const BIJL: usize = 24;
pub const DRIETAND: usize = 25;
pub const ZWAARD: usize = 26;
pub const HOORN: usize = 27;
pub const BEEST: usize = 28;
pub const BEEST_N: usize = 2;
pub const VAL: usize = 30;
/// Eerste deelnemersprite; per deelnemer twee loopbeelden.
pub const POP: usize = 31;
pub const POPPEN: usize = 24;
pub const COUNT: usize = POP + 2 * POPPEN;

const COLUMNS: usize = 8;
/// Atlasvak: de sprite met rondom één pixel herhaalde rand, tegen doorlekken.
const CELL: usize = SIZE + 2;

pub type Rgba = [u8; 4];

/// Zet tekenrijen om naar RGBA-bytes. Een punt is doorzichtig.
pub fn rgba(rows: &[&str], palette: &[(char, Rgba)]) -> Vec<u8> {
    rows.iter()
        .flat_map(|row| row.chars())
        .flat_map(|c| match c {
            '.' => [0; 4],
            _ => palette.iter().find(|(k, _)| *k == c).unwrap_or_else(|| panic!("onbekend teken {c:?}")).1,
        })
        .collect()
}

/// Deelnemer `i` in loopbeeld `frame` (0 of 1), met een tuniek in `color`.
pub fn tribute(i: usize, frame: usize, color: (u8, u8, u8)) -> Vec<u8> {
    let mut rows = POPPETJE.to_vec();
    match i / HAAR.len() % 3 {
        // Lang haar.
        1 => rows[5..9].copy_from_slice(&LANG_HAAR),
        // Hoofdband in de tuniekkleur.
        2 => rows[3] = "...oTTTTTTTTo...",
        _ => {}
    }
    rows.extend_from_slice(&BENEN[frame % 2]);
    let (r, g, b) = color;
    let dark = |c: u8| (c as u16 * 2 / 3) as u8;
    let hair = HAAR[i % HAAR.len()];
    let skin = HUID[(i / 2) % HUID.len()];
    rgba(
        &rows,
        &[
            ('o', INKT),
            ('h', hair),
            ('s', skin),
            ('e', INKT),
            ('T', [r, g, b, 255]),
            ('t', [dark(r), dark(g), dark(b), 255]),
            ('b', [92, 64, 40, 255]),
            ('p', [70, 74, 96, 255]),
            ('B', [74, 50, 34, 255]),
        ],
    )
}

/// Alle sprites op volgorde van de constanten hierboven.
pub fn all(color: impl Fn(usize) -> (u8, u8, u8)) -> Vec<Vec<u8>> {
    let mut sprites: Vec<Vec<u8>> = (0..GRAS_N).map(grass).collect();
    sprites.extend((0..BOS_N).map(|v| over(grass(v + 1), &rgba(&BOMEN[v], LAND))));
    sprites.extend((0..BERG_N).map(|v| over(grass(v + 2), &rgba(&BERGEN[v], LAND))));
    sprites.extend((0..WATER_N).map(water));
    sprites.extend((0..4).map(shore));
    for art in [&APPEL_ART, &FLES_ART, &MEDICIJN_ART, &MES_ART, &SPEER_ART, &BOOG_ART, &GRAF_ART] {
        sprites.push(rgba(art, DINGEN));
    }
    sprites.extend(VLAMMEN.iter().map(|art| rgba(art, DINGEN)));
    sprites.push(rgba(&ROOK_ART, DINGEN));
    for art in [&BIJL_ART, &DRIETAND_ART, &ZWAARD_ART, &HOORN_ART, &BEEST_ART[0], &BEEST_ART[1], &VAL_ART] {
        sprites.push(rgba(art, DINGEN));
    }
    for i in 0..POPPEN {
        sprites.extend((0..2).map(|frame| tribute(i, frame, color(i))));
    }
    debug_assert_eq!(sprites.len(), COUNT);
    sprites
}

/// Linkerbovenhoek van sprite `i` in de atlas, binnen de herhaalde rand.
pub fn cell(i: usize) -> (usize, usize) {
    (i % COLUMNS * CELL + 1, i / COLUMNS * CELL + 1)
}

/// Eén afbeelding met alle sprites: breedte, hoogte en RGBA-bytes.
pub fn atlas(sprites: &[Vec<u8>]) -> (usize, usize, Vec<u8>) {
    let (w, h) = (COLUMNS * CELL, sprites.len().div_ceil(COLUMNS) * CELL);
    let mut bytes = vec![0; w * h * 4];
    for (i, sprite) in sprites.iter().enumerate() {
        let (cx, cy) = cell(i);
        for y in 0..CELL {
            for x in 0..CELL {
                let from = (y.clamp(1, SIZE) - 1) * SIZE + x.clamp(1, SIZE) - 1;
                let to = (cy - 1 + y) * w + cx - 1 + x;
                bytes[to * 4..to * 4 + 4].copy_from_slice(&sprite[from * 4..from * 4 + 4]);
            }
        }
    }
    (w, h, bytes)
}

/// Legt `top` over `base`; doorzichtige pixels van `top` laten `base` zien.
fn over(mut base: Vec<u8>, top: &[u8]) -> Vec<u8> {
    for (b, t) in base.chunks_mut(4).zip(top.chunks(4)) {
        if t[3] > 0 {
            b.copy_from_slice(t);
        }
    }
    base
}

fn paint(pixel: impl Fn(usize, usize) -> Rgba) -> Vec<u8> {
    (0..SIZE * SIZE).flat_map(|k| pixel(k % SIZE, k / SIZE)).collect()
}

/// Vaste ruis per pixel.
fn noise(x: usize, y: usize, seed: usize) -> u32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    n ^= (seed as u32).wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^ (n >> 16)
}

/// Gras met spikkels en sprietjes; variant 3 heeft bloemetjes.
fn grass(variant: usize) -> Vec<u8> {
    paint(|x, y| {
        let blade = |x: usize, y: usize| noise(x, y, variant).is_multiple_of(23);
        if variant == 3 && noise(x, y, 77).is_multiple_of(61) {
            [238, 222, 120, 255]
        } else if blade(x, y) || blade(x, y + 1) {
            [112, 148, 66, 255]
        } else if noise(x, y, variant + 10).is_multiple_of(7) {
            [164, 192, 102, 255]
        } else {
            [143, 174, 86, 255]
        }
    })
}

/// Water met golfjes die per beeld verschuiven.
fn water(frame: usize) -> Vec<u8> {
    paint(|x, y| {
        let wave = |row: usize, start: usize| y == row && (x + SIZE - start - frame * 3) % SIZE < 4;
        if wave(3, 1) || wave(11, 9) {
            [152, 202, 240, 255]
        } else if wave(4, 3) || wave(12, 11) || noise(x, y, 5).is_multiple_of(19) {
            [52, 108, 174, 255]
        } else {
            [66, 128, 196, 255]
        }
    })
}

/// Zandrand met schuim langs één kant van een watertegel.
fn shore(side: usize) -> Vec<u8> {
    paint(|x, y| {
        let (depth, along) = match side {
            0 => (y, x),
            1 => (SIZE - 1 - x, y),
            2 => (SIZE - 1 - y, x),
            _ => (x, y),
        };
        let bump = (noise(along / 2, side, 3) % 2) as usize;
        if depth < 1 + bump {
            [206, 188, 128, 255]
        } else if depth == 1 + bump {
            [196, 228, 246, 255]
        } else {
            [0; 4]
        }
    })
}

const INKT: Rgba = [30, 24, 28, 255];

const HAAR: [Rgba; 5] =
    [[72, 46, 30, 255], [226, 188, 92, 255], [170, 74, 40, 255], [34, 30, 36, 255], [150, 146, 150, 255]];

const HUID: [Rgba; 3] = [[246, 204, 164, 255], [206, 148, 104, 255], [132, 90, 62, 255]];

/// Hoofd en lijf; de benen komen uit `BENEN`.
const POPPETJE: [&str; 13] = [
    "................",
    ".....oooooo.....",
    "....ohhhhhho....",
    "...ohhhhhhhho...",
    "...ohhsssshho...",
    "...ohsessesho...",
    "...osssssssso...",
    "....oossssoo....",
    "...oTTTTTTTTo...",
    "..oTtTTTTTTtTo..",
    "..ostTTTTTTtso..",
    "..oo.tbbbbt.oo..",
    "....oTTTTTTo....",
];

const LANG_HAAR: [&str; 4] = [
    "..ohhsessesshho.",
    "..ohhsssssshho..",
    "..ohhoossssoohho",
    "..ohoTTTTTTTToho",
];

const BENEN: [[&str; 3]; 2] = [
    ["....oppooppo....", "....oBBooBBo....", "....oooooooo...."],
    ["...oppo..oppo...", "..oBBo....oBBo..", "..oooo....oooo.."],
];

const LAND: &[(char, Rgba)] = &[
    ('o', [24, 52, 34, 255]),
    ('g', [52, 108, 60, 255]),
    ('G', [78, 138, 70, 255]),
    ('d', [38, 82, 50, 255]),
    ('k', [104, 72, 44, 255]),
    ('v', [96, 122, 62, 255]),
    ('r', [66, 60, 60, 255]),
    ('m', [126, 116, 108, 255]),
    ('M', [158, 148, 138, 255]),
    ('w', [240, 244, 250, 255]),
];

const BOMEN: [[&str; 16]; BOS_N] = [
    [
        ".......oo.......",
        "......oGGo......",
        ".....oGGggo.....",
        "....oGGgggdo....",
        ".....oGgggo.....",
        "....oGGggggo....",
        "...oGGggggddo...",
        "..oGgggggggddo..",
        "...ooGgggddoo...",
        "..oGGggggggddo..",
        ".oGGgggggggdddo.",
        ".oggggggggddddo.",
        "..ooooodddoooo..",
        "......okko......",
        ".....vokkovv....",
        "....vvvvvvvvv...",
    ],
    [
        "................",
        ".....oooooo.....",
        "...ooGGGGggoo...",
        "..oGGGGgggggdo..",
        ".oGGGgggggggddo.",
        ".oGGgggGggggddo.",
        ".oGggggggGggddo.",
        ".ogggggggggdddo.",
        "..odgggggggddo..",
        "...oddggddddo...",
        "....oookkooo....",
        "......okko......",
        "......okko......",
        ".....okkkko.....",
        "....vvvvvvvv....",
        "................",
    ],
];

const BERGEN: [[&str; 16]; BERG_N] = [
    [
        "................",
        ".......rr.......",
        "......rwwr......",
        ".....rwwwwr.....",
        ".....rwwwmr.....",
        "....rwMwmwmr....",
        "....rMMMmmmr....",
        "...rMMMMmmmmr...",
        "...rMMMrmmmmr...",
        "..rMMMMmrmmmmr..",
        "..rMMrMmmmmmmr..",
        ".rMMMMmmmmrmmmr.",
        ".rMMMmmmmmmrmmr.",
        "rMMMmmmmmmmmmmmr",
        "rrrrrrrrrrrrrrrr",
        "..vvvvvvvvvvvv..",
    ],
    [
        "................",
        "................",
        "....rr..........",
        "...rwwr.........",
        "..rwwwmr...rr...",
        "..rMwmmr..rwwr..",
        ".rMMMmmmrrwwmmr.",
        ".rMMMmmmrMMwmmr.",
        "rMMMrmmrMMMmmmmr",
        "rMMMMmmrMMMmmmmr",
        "rMMMmmrMMrmmmmmr",
        "rMMmmmrMMMmmrmmr",
        "rMmmmrMMMmmmmmmr",
        "rrrrrrrrrrrrrrrr",
        ".vvvvvvvvvvvvvv.",
        "................",
    ],
];

const DINGEN: &[(char, Rgba)] = &[
    ('o', INKT),
    ('r', [214, 58, 48, 255]),
    ('R', [248, 120, 96, 255]),
    ('g', [84, 150, 64, 255]),
    ('k', [112, 76, 46, 255]),
    ('K', [152, 108, 66, 255]),
    ('b', [74, 144, 222, 255]),
    ('B', [168, 214, 250, 255]),
    ('w', [244, 244, 240, 255]),
    ('z', [200, 208, 216, 255]),
    ('Z', [132, 142, 156, 255]),
    ('y', [255, 232, 112, 255]),
    ('f', [248, 148, 36, 255]),
    ('F', [218, 72, 24, 255]),
    ('q', [78, 74, 78, 170]),
    ('Q', [126, 122, 124, 140]),
];

const APPEL_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "........k.gg....",
    ".......kkgg.....",
    ".....ooko.oo....",
    "....orrrorrro...",
    "...orRRrrrrrro..",
    "...orRrrrrrrro..",
    "...orrrrrrrrro..",
    "...orrrrrrrrro..",
    "....orrrrrrro...",
    ".....orrorro....",
    "......oo.oo.....",
    "................",
    "................",
];

const FLES_ART: [&str; 16] = [
    "................",
    "................",
    "......oooo......",
    "......oKKo......",
    "......oooo......",
    ".....oBbbbo.....",
    "....oBbbbbbo....",
    "....oBbbbbbo....",
    "....owwwwwwo....",
    "....owwwwwwo....",
    "....oBbbbbbo....",
    "....oBbbbbbo....",
    "....obbbbbbo....",
    ".....oooooo.....",
    "................",
    "................",
];

const MEDICIJN_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "......oooo......",
    "......o..o......",
    "...oooooooooo...",
    "..owwwwwwwwwwo..",
    "..owwwwrrwwwwo..",
    "..owwwwrrwwwwo..",
    "..owwrrrrrrwwo..",
    "..owwrrrrrrwwo..",
    "..owwwwrrwwwwo..",
    "..ozzzzrrzzzzo..",
    "...oooooooooo...",
    "................",
    "................",
];

const MES_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "...........oo...",
    "..........owzo..",
    ".........owzZo..",
    "........owzZo...",
    ".......owzZo....",
    "....oo.ozZo.....",
    "....okozZo......",
    ".....okoo.......",
    "....oKkko.......",
    "...oKko.oo......",
    "...okko.........",
    "....oo..........",
    "................",
];

const SPEER_ART: [&str; 16] = [
    "............ooo.",
    "...........owwzo",
    "...........owzZo",
    "..........okzZo.",
    ".........okKoo..",
    "........okKo....",
    ".......okKo.....",
    "......okKo......",
    ".....okKo.......",
    "....okKo........",
    "...okKo.........",
    "..okKo..........",
    ".okKo...........",
    "okKo............",
    "oko.............",
    ".o..............",
];

const BOOG_ART: [&str; 16] = [
    "................",
    "....ooo.........",
    "....oKkoo.......",
    ".....zoKko......",
    ".....z..oKko....",
    ".....z...oKko...",
    ".....z....oKo...",
    ".owkkzkkkkkkKzzo",
    ".....z....oKo...",
    ".....z...oKko...",
    ".....z..oKko....",
    ".....zoKko......",
    "....oKkoo.......",
    "....ooo.........",
    "................",
    "................",
];

const GRAF_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "......oooo......",
    ".....ozzzZo.....",
    "....ozzoozZo....",
    "....ozooooZo....",
    "....ozzoozZo....",
    "....ozzoozZo....",
    "....ozzzzzZo....",
    "....ozzzzzZo....",
    "...oZZZZZZZZo...",
    "..gooooooooooog.",
    "...gg.gggg.gg...",
    "................",
    "................",
];

const VLAMMEN: [[&str; 16]; VLAM_N] = [
    [
        "................",
        ".......F........",
        ".......FF.......",
        "......FfF.......",
        "...F..FffF..F...",
        "...FF.FffF.FF...",
        "..FfF.FfyfFFfF..",
        "..FffFfyyfFffF..",
        ".FffffyyyffffF..",
        ".FffyfyyyyfyffF.",
        ".FfyyfyyyyyyffF.",
        ".FfyyyywwyyyyfF.",
        ".FffyywwwwyyffF.",
        "..FffyywwyyffF..",
        "...FFffffffFF...",
        ".....FFFFFF.....",
    ],
    [
        "................",
        "................",
        "........F.......",
        "..F....FF.......",
        "..FF...FfF...F..",
        "..FfF.FffF..FF..",
        "..FffFffyfF.FfF.",
        ".FfffffyyfFFffF.",
        ".FffyffyyyfffyF.",
        ".FfyyyfyyyyfyyF.",
        ".FfyyyyywyyyyfF.",
        ".FfyyywwwwyyyfF.",
        ".FffywwwwwwyffF.",
        "..FffyywwyyffF..",
        "...FFffffffFF...",
        ".....FFFFFF.....",
    ],
];

const ROOK_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "......qqq.......",
    "....qqQQQqq.....",
    "...qQQQQQQQq....",
    "...qQQQQQQQqqq..",
    "..qqQQQQQQQQQQq.",
    "..qQQQQQQQQQQQq.",
    "...qQQQQQQQQQq..",
    "....qqQQqqQQq...",
    "......qq..qq....",
    "................",
    "................",
    "................",
    "................",
];

const BIJL_ART: [&str; 16] = [
    "................",
    "........ooo.....",
    ".......ozzwo....",
    "......ozzzzwo...",
    "......ozzzzzo...",
    ".......oZzkzzo..",
    "........okKZZo..",
    ".......okKooo...",
    "......okKo......",
    ".....okKo.......",
    "....okKo........",
    "...okKo.........",
    "..okKo..........",
    "..oko...........",
    "...o............",
    "................",
];

const DRIETAND_ART: [&str; 16] = [
    "..........o...o.",
    ".........oyo.oyo",
    ".........oyooyfo",
    "......o..oyoyfo.",
    ".....oyooyfyfo..",
    "......oyyyyfo...",
    ".......ooyfyo...",
    ".......okKoofo..",
    "......okKo..o...",
    ".....okKo.......",
    "....okKo........",
    "...okKo.........",
    "..okKo..........",
    ".okKo...........",
    ".oko............",
    "..o.............",
];

const ZWAARD_ART: [&str; 16] = [
    ".............ooo",
    "............owzo",
    "...........owzZo",
    "..........owzZo.",
    ".........owzZo..",
    "........owzZo...",
    ".......owzZo....",
    "..oo..owzZo.....",
    "..oyoowzZo......",
    "...oyyzZo.......",
    "....oyyo........",
    "....okyyo.......",
    "...okkooyo......",
    "..oyko..oo......",
    "..oyyo..........",
    "...oo...........",
];

const HOORN_ART: [&str; 16] = [
    "................",
    "..ooo...........",
    "..oyyo..........",
    "...oyfo.........",
    "...oyyfoooo.....",
    "....oyyyyyyoo...",
    "....oyfyyyyyyo..",
    ".....oyfyyyoooo.",
    ".....oyyfyokkkko",
    "......oyyfokrgko",
    ".......oyyokgrko",
    "........ooyokkko",
    "..........ooooo.",
    "...orro.ogo.orro",
    "....oo...o...oo.",
    "................",
];

const BEEST_ART: [[&str; 16]; BEEST_N] = [
    [
        "................",
        "................",
        "................",
        "..........o...o.",
        ".........oZo.oZo",
        ".........oZZoZZo",
        "..o......oZrZrZo",
        ".oZo.oooooZZZZZo",
        ".oZooZZZZZZowowo",
        "..oZZZZZZZZZooo.",
        "...oZZZZZZZZo...",
        "...oZqZZZZqZo...",
        "...oZo.ooo.oZo..",
        "..oZo.......oZo.",
        "..oo.........oo.",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "..........o...o.",
        ".........oZo.oZo",
        "..o......oZZoZZo",
        ".oZo.....oZrZrZo",
        ".oZo.oooooZZZZZo",
        "..oooZZZZZZooooo",
        "...oZZZZZZZZowo.",
        "...oZZZZZZZZooo.",
        "...oZqZZZZqZo...",
        "....oZo..oZo....",
        "....oZo..oZo....",
        "....oo...oo.....",
        "................",
    ],
];

const VAL_ART: [&str; 16] = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "...o..o..o..o...",
    "..ozo.ozo.ozo...",
    "..oZZoZZZoZZZo..",
    "...okkkkkkkkko..",
    "....ooooooooo...",
    "................",
    "................",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn color(i: usize) -> (u8, u8, u8) {
        (200, i as u8, 10)
    }

    fn alphas(sprite: &[u8]) -> Vec<u8> {
        sprite.chunks(4).map(|p| p[3]).collect()
    }

    #[test]
    fn tekens_worden_pixels() {
        assert_eq!(rgba(&["a."], &[('a', [1, 2, 3, 255])]), vec![1, 2, 3, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn alle_sprites_zijn_zestien_bij_zestien() {
        let sprites = all(color);
        assert_eq!(sprites.len(), COUNT);
        assert!(sprites.iter().all(|s| s.len() == SIZE * SIZE * 4));
    }

    #[test]
    fn tegels_zijn_dekkend_en_de_rest_is_uitgesneden() {
        let sprites = all(color);
        for (i, sprite) in sprites.iter().enumerate().take(WATER + WATER_N).skip(GRAS) {
            assert!(alphas(sprite).iter().all(|&a| a == 255), "tegel {i}");
        }
        for (i, sprite) in sprites.iter().enumerate().skip(OEVER) {
            let a = alphas(sprite);
            assert!(a.contains(&0) && a.iter().any(|&a| a > 0), "sprite {i}");
        }
    }

    #[test]
    fn varianten_verschillen() {
        let sprites = all(color);
        for (first, n) in [(GRAS, GRAS_N), (BOS, BOS_N), (BERG, BERG_N), (WATER, WATER_N), (OEVER, 4), (VLAM, VLAM_N), (BEEST, BEEST_N)] {
            for a in first..first + n {
                for b in a + 1..first + n {
                    assert_ne!(sprites[a], sprites[b], "{a} en {b}");
                }
            }
        }
    }

    #[test]
    fn poppetje_draagt_zijn_kleur_en_loopt() {
        let pop = tribute(3, 0, (12, 200, 99));
        assert!(pop.chunks(4).any(|p| p == [12, 200, 99, 255]));
        assert_ne!(pop, tribute(3, 1, (12, 200, 99)));
        assert_ne!(pop, tribute(4, 0, (12, 200, 99)), "ander uiterlijk bij dezelfde kleur");
    }

    #[test]
    fn atlas_bevat_elke_sprite_met_herhaalde_rand() {
        let sprites = all(color);
        let (w, h, bytes) = atlas(&sprites);
        assert_eq!(sprites.len(), COUNT);
        assert_eq!(bytes.len(), w * h * 4);
        let at = |x: usize, y: usize| &bytes[(y * w + x) * 4..(y * w + x) * 4 + 4];
        for (i, sprite) in sprites.iter().enumerate() {
            let (cx, cy) = cell(i);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    assert_eq!(at(cx + x, cy + y), &sprite[(y * SIZE + x) * 4..(y * SIZE + x) * 4 + 4]);
                }
            }
            assert_eq!(at(cx - 1, cy - 1), &sprite[0..4]);
            assert_eq!(at(cx + SIZE, cy + SIZE), &sprite[sprite.len() - 4..]);
        }
    }
}

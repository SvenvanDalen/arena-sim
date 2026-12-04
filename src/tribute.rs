use crate::arena::Pos;
use crate::brain::Brain;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Mes,
    Bijl,
    Speer,
    Drietand,
    Zwaard,
    Boog,
}

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Mes => "mes",
            Weapon::Bijl => "bijl",
            Weapon::Speer => "speer",
            Weapon::Drietand => "drietand",
            Weapon::Zwaard => "zwaard",
            Weapon::Boog => "boog",
        }
    }

    pub fn bonus(self) -> i32 {
        match self {
            Weapon::Mes => 8,
            Weapon::Bijl => 11,
            Weapon::Speer => 12,
            Weapon::Drietand => 13,
            Weapon::Zwaard => 14,
            Weapon::Boog => 10,
        }
    }

    /// Volgorde van beter; de boog wint door het bereik.
    pub fn rank(self) -> u8 {
        match self {
            Weapon::Mes => 1,
            Weapon::Bijl => 2,
            Weapon::Speer => 3,
            Weapon::Drietand => 4,
            Weapon::Zwaard => 5,
            Weapon::Boog => 6,
        }
    }

    pub fn range(self) -> i32 {
        match self {
            Weapon::Boog => 3,
            Weapon::Speer | Weapon::Drietand => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Eten,
    Water,
    Wapen(Weapon),
    Medicijn,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Eten => "eten",
            Item::Water => "water",
            Item::Wapen(w) => w.name(),
            Item::Medicijn => "medicijn",
        }
    }
}

/// Wat een deelnemer van huis uit kan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Vechten,
    Vallen,
    Vissen,
    Camouflage,
    Genezen,
    Klimmen,
    Planten,
}

impl Skill {
    pub fn name(self) -> &'static str {
        match self {
            Skill::Vechten => "vechten",
            Skill::Vallen => "vallen zetten",
            Skill::Vissen => "vissen",
            Skill::Camouflage => "camouflage",
            Skill::Genezen => "genezen",
            Skill::Klimmen => "klimmen",
            Skill::Planten => "planten",
        }
    }

    pub fn of_district(district: u8) -> Skill {
        match district {
            1 | 2 => Skill::Vechten,
            3 => Skill::Vallen,
            4 => Skill::Vissen,
            5 | 10 => Skill::Camouflage,
            6 | 8 => Skill::Genezen,
            7 | 11 => Skill::Klimmen,
            _ => Skill::Planten,
        }
    }
}

/// Districten die vanaf het begin samenspannen.
pub fn career_district(district: u8) -> bool {
    matches!(district, 1 | 2 | 4)
}

#[derive(Clone, Debug)]
pub struct Tribute {
    pub name: String,
    /// 1 tot en met 12.
    pub district: u8,
    pub female: bool,
    pub age: u8,
    pub skill: Skill,
    /// Trainingsscore 1..=12; 0 zolang de wedstrijd niet is begonnen.
    pub score: u8,
    /// Indruk uit het interview, 1..=10; 0 zolang de wedstrijd niet is begonnen.
    pub popularity: u8,
    /// Eigenschappen lopen van 1 tot en met 10.
    pub strength: u8,
    pub speed: u8,
    pub smarts: u8,
    pub hp: i32,
    pub hunger: i32,
    pub thirst: i32,
    pub fatigue: i32,
    pub asleep: bool,
    /// Ontstoken wond.
    pub wounded: bool,
    pub weapon: Option<Weapon>,
    /// Nummer van het bondje.
    pub bond: Option<u32>,
    pub lover: Option<usize>,
    /// Rent bij het begin of een feestmaal op de hoorn af.
    pub bold: bool,
    pub kills: u32,
    /// Looprichting bij het zwerven, als index in `Pos::neighbors`.
    pub heading: u8,
    /// Met een brein beslist het neurale netwerk; zonder gelden de vaste regels.
    pub mind: Option<Arc<Brain>>,
    pub pos: Pos,
}

impl Tribute {
    pub fn alive(&self) -> bool {
        self.hp > 0
    }
}

pub fn default_names() -> [&'static str; 24] {
    [
        "Sanne", "Daan", "Noor", "Bram", "Lotte", "Sem", "Fenna", "Joris", "Mila", "Teun", "Roos", "Koen",
        "Iris", "Thijs", "Evi", "Ruben", "Puck", "Lars", "Jade", "Mats", "Wies", "Stijn", "Liv", "Guus",
    ]
}

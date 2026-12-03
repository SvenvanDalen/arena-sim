use crate::arena::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Mes,
    Speer,
    Boog,
}

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Mes => "mes",
            Weapon::Speer => "speer",
            Weapon::Boog => "boog",
        }
    }

    pub fn bonus(self) -> i32 {
        match self {
            Weapon::Mes => 8,
            Weapon::Speer => 12,
            Weapon::Boog => 10,
        }
    }

    /// Volgorde van beter: mes < speer < boog.
    pub fn rank(self) -> u8 {
        match self {
            Weapon::Mes => 1,
            Weapon::Speer => 2,
            Weapon::Boog => 3,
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

#[derive(Clone, Debug)]
pub struct Tribute {
    pub name: String,
    /// Eigenschappen lopen van 1 tot en met 10.
    pub strength: u8,
    pub speed: u8,
    pub smarts: u8,
    pub hp: i32,
    pub hunger: i32,
    pub thirst: i32,
    pub weapon: Option<Weapon>,
    pub ally: Option<usize>,
    pub kills: u32,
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

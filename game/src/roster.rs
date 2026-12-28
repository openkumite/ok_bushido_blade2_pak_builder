//! Which of the disc's motions and files the game uses. The builder includes this file to keep only those.
//! The motions were picked by measuring the converted clips: the disc's own move tables are not decoded.

pub struct Fighter {
    pub name: &'static str,
    pub outfit: &'static str,
    /// The converter's name of the model.
    pub file: &'static str,
    pub portrait: Option<u8>,
}
const fn fighter(file: &'static str, name: &'static str, outfit: &'static str, portrait: i8) -> Fighter {
    Fighter { name, outfit, file, portrait: if portrait < 0 { None } else { Some(portrait as u8) } }
}

/// Characters the select screen does not show have a description for a name.
pub const FIGHTERS: [Fighter; 37] = [
    fighter("M100", "KANNUKI", "OWN CLOTHES", 0),
    fighter("M000", "KANNUKI", "NINJA OUTFIT", 0),
    fighter("M101", "TATSUMI", "OWN CLOTHES", 1),
    fighter("M001", "TATSUMI", "NINJA OUTFIT", 1),
    fighter("M102", "MIKADO", "OWN CLOTHES", 2),
    fighter("M002", "MIKADO", "NINJA OUTFIT", 2),
    fighter("M103", "UTSUSEMI", "NARUKAGAMI", 3),
    fighter("M104", "RED SHADOW", "NARUKAGAMI", 9),
    fighter("M105", "HOKKYOKU TSUBAME", "NARUKAGAMI", 16),
    fighter("M106", "SAZANKA", "NARUKAGAMI", 17),
    fighter("M107", "SUMINAGASHI", "NARUKAGAMI", 11),
    fighter("M108", "NIGHTSTALKER", "NARUKAGAMI", 10),
    fighter("M109", "MATSUMUSHI", "NARUKAGAMI", 8),
    fighter("M200", "GENGORO", "OWN CLOTHES", 4),
    fighter("M003", "GENGORO", "NINJA OUTFIT", 4),
    fighter("M201", "KAUN", "OWN CLOTHES", 5),
    fighter("M004", "KAUN", "NINJA OUTFIT", 5),
    fighter("M202", "JO", "OWN CLOTHES", 6),
    fighter("M005", "JO", "NINJA OUTFIT", 6),
    fighter("M203", "HONGOU", "SHAINTO", 14),
    fighter("M204", "SCHUVALTZ KATZE", "SHAINTO", 15),
    fighter("M205", "HIGHWAYMAN", "SHAINTO", 19),
    fighter("M206", "CHIHIRO", "SHAINTO", 7),
    fighter("M207", "UTAMARU", "SHAINTO", 18),
    fighter("M208", "TONY UMEDA", "SHAINTO", 13),
    fighter("M209", "ISOHACHI", "SHAINTO", 12),
    fighter("M110", "LORD", "WHITE ROBE", -1),
    fighter("M210", "LORD", "RED AND BLACK ROBE", -1),
    fighter("M111", "GREY NINJA", "NARUKAGAMI", -1),
    fighter("M211", "GREY NINJA", "RED MASK", -1),
    fighter("M302", "MASKED NINJA", "", -1),
    fighter("M303", "SWORDSMAN", "WHITE AND RED", -1),
    fighter("M305", "RETAINER", "BLUE ROBE", -1),
    fighter("M301", "NOBLE", "PURPLE AND GREEN ROBE", -1),
    fighter("M306", "NOBLE", "WHITE AND RED ROBE", -1),
    fighter("M300", "PRIEST", "WHITE ROBE", -1),
    fighter("M304", "OLD WOMAN", "", -1),
];

pub struct Strike {
    /// The clip's number in the weapon's motion set.
    pub clip: u8,
    /// The frame of the clip, at 30 a second, at which the blade is fully extended, and the clip's length.
    pub hit: u16,
    pub frames: u16,
    /// How far the tip is from the body then, and how far the clip has moved the body then and at its end, in metres.
    pub reach: f32,
    pub travel: [f32; 2],
}
const fn cut(clip: u8, hit: u16, frames: u16, reach: f32, before: f32, all: f32) -> Strike {
    Strike { clip, hit, frames, reach, travel: [before, all] }
}

/// A way to hold a weapon: clip numbers in its motion set.
pub struct Stance {
    /// The first of four: back, forward, left, right.
    pub step: u8,
    pub parry: u8,
    pub idle: u8,
    pub repelled: u8,
    /// The first of four, as above.
    pub walk: u8,
    /// Quick, heavy.
    pub strikes: [Strike; 2],
}
const fn stance([step, parry, idle, repelled, walk]: [u8; 5], strikes: [Strike; 2]) -> Stance {
    Stance { step, parry, idle, repelled, walk, strikes }
}

pub struct Weapon {
    pub name: &'static str,
    pub file: &'static str,
    /// The motion set.
    pub set: &'static str,
    pub stances: [Stance; 3],
}

/// The clips from each stance to the next, the same in every set.
pub const SHIFT: [u8; 3] = [2, 4, 1];

pub const WEAPONS: [Weapon; 6] = [
    Weapon {
        name: "KATANA",
        file: "weapons/katana.glb",
        set: "U123",
        stances: [
            stance([20, 24, 28, 30, 37], [cut(41, 10, 27, 1.59, 0.30, 0.43), cut(56, 10, 29, 1.79, 1.27, 1.37)]),
            stance([63, 68, 77, 85, 92], [cut(79, 12, 29, 1.50, 0.22, 0.26), cut(96, 9, 25, 1.58, 1.18, 1.47)]),
            stance([102, 107, 114, 123, 131], [cut(117, 10, 24, 1.62, 0.0, 0.0), cut(136, 10, 35, 1.44, 1.24, 1.87)]),
        ],
    },
    Weapon {
        name: "BROADSWORD",
        file: "weapons/broadsword.glb",
        set: "S123",
        stances: [
            stance([56, 60, 69, 82, 89], [cut(71, 11, 27, 1.42, 0.32, 0.44), cut(94, 10, 23, 1.53, 1.10, 1.18)]),
            stance([97, 101, 110, 119, 126], [cut(112, 12, 27, 1.45, 0.22, 0.27), cut(130, 9, 25, 1.54, 1.18, 1.47)]),
            stance([134, 138, 145, 154, 162], [cut(148, 10, 25, 1.56, 0.0, 0.0), cut(167, 10, 36, 1.40, 1.24, 1.87)]),
        ],
    },
    Weapon {
        name: "NODACHI",
        file: "weapons/nodachi.glb",
        set: "T123",
        stances: [
            stance([8, 12, 19, 30, 37], [cut(28, 14, 33, 1.82, 0.27, 0.37), cut(21, 9, 35, 1.53, 0.89, 1.85)]),
            stance([45, 49, 56, 69, 76], [cut(64, 13, 33, 1.74, 0.35, 0.19), cut(81, 12, 31, 1.74, 1.08, 1.04)]),
            stance([84, 88, 95, 105, 114], [cut(97, 11, 33, 1.56, 0.69, 0.79), cut(98, 9, 26, 1.69, 1.02, 1.67)]),
        ],
    },
    Weapon {
        name: "LONG SWORD",
        file: "weapons/long_sword.glb",
        set: "K123",
        stances: [
            stance([8, 12, 19, 30, 37], [cut(21, 11, 35, 1.54, 0.40, 0.80), cut(41, 11, 30, 1.72, 0.94, 0.74)]),
            stance([45, 49, 56, 69, 76], [cut(64, 13, 33, 1.69, 0.35, 0.19), cut(81, 12, 31, 1.69, 1.08, 1.04)]),
            stance([84, 88, 95, 105, 113], [cut(100, 11, 28, 1.73, 1.10, 0.04), cut(117, 10, 24, 1.73, 1.31, 2.14)]),
        ],
    },
    Weapon {
        name: "NAGINATA",
        file: "weapons/naginata.glb",
        set: "N123",
        stances: [
            stance([8, 12, 21, 34, 44], [cut(22, 12, 33, 2.10, 0.54, 1.19), cut(48, 11, 25, 2.06, 1.38, 2.08)]),
            stance([52, 56, 61, 75, 85], [cut(81, 15, 30, 2.04, 0.21, 1.02), cut(90, 15, 33, 1.98, 1.30, 2.28)]),
            stance([93, 97, 105, 120, 131], [cut(109, 11, 24, 2.56, 0.42, 0.0), cut(135, 12, 36, 2.06, 0.95, 1.68)]),
        ],
    },
    Weapon {
        name: "YARI",
        file: "weapons/yari.glb",
        set: "Y123",
        stances: [
            stance([8, 12, 21, 34, 43], [cut(24, 10, 16, 2.37, 0.06, 0.0), cut(13, 8, 26, 2.71, 0.94, 0.99)]),
            stance([49, 53, 64, 79, 88], [cut(67, 10, 17, 2.18, 0.18, 0.0), cut(80, 14, 25, 2.27, 0.83, 1.20)]),
            stance([97, 101, 112, 129, 138], [cut(124, 10, 37, 1.78, 0.25, 0.37), cut(122, 17, 36, 2.02, 0.86, 1.56)]),
        ],
    },
];

/// The set every fighter shares, and its clips.
pub const COMMON: &str = "COMMON";
pub const WOUND: u8 = 27;
pub const WIN: u8 = 117;
/// Falls to the ground: the clip and how far it moves the body.
pub const DEATHS: [(u8, f32); 3] = [(30, 1.02), (36, 1.12), (34, 0.81)];

pub struct Arena {
    pub name: &'static str,
    /// The middle of the largest flat round ground without obstacles, and its radius, in metres.
    pub ground: [f32; 3],
    pub radius: f32,
}
const fn arena(name: &'static str, x: f32, y: f32, z: f32, radius: f32) -> Arena {
    Arena { name, ground: [x, y, z], radius }
}
/// In the disc's order: number n is `arenas/Sn.glb`.
pub const ARENAS: [Arena; 32] = [
    arena("MAIN TATARA SHRINE", -3.88, 0.0, 0.12, 7.5),
    arena("MEIKYOKAN DOJO", -0.62, 0.0, -0.12, 8.0),
    arena("SHAINTO HQ", 0.12, 0.0, -0.12, 8.0),
    arena("TATARA SHRINE", 4.62, 0.0, -1.62, 7.5),
    arena("OMINARIDAI BUS STOP", 1.88, 0.0, 7.12, 6.8),
    arena("LOST BRIDGE", 0.12, -6.0, -2.62, 4.0),
    arena("TATARA SHRINE PATH", 3.12, -2.0, -0.12, 4.8),
    arena("BAMBOO THICKET", 10.62, 0.0, 4.38, 3.3),
    arena("OUTSIDE THE MEIKYOKAN", -2.62, 0.0, -8.12, 8.0),
    arena("FUTURE DUMP SITE", -0.12, 0.0, 4.12, 8.0),
    arena("SNAKE CLIFF", 9.62, -2.0, 0.12, 7.3),
    arena("KIMIGAURA COAST", 7.88, 0.0, -0.38, 7.1),
    arena("ORANGE TREE FIELDS", -6.12, 2.0, -5.88, 3.8),
    arena("CASTLE ROOFTOP", 0.38, 0.0, -2.88, 3.6),
    arena("UNDER THE LOST BRIDGE", -2.38, 0.1, -0.88, 8.0),
    arena("TERRACED FIELDS", 3.12, 2.0, 8.62, 4.8),
    arena("UNDER RAILWAY", 4.38, -2.0, -8.62, 5.5),
    arena("WATER TOWER DAM", -0.12, 0.0, -0.38, 7.5),
    arena("LUMBERYARD", -0.12, 0.0, 1.62, 3.3),
    arena("LIGHTHOUSE", 0.38, 0.0, -1.62, 7.3),
    arena("KABUKI STAGE", -2.62, 0.0, 0.12, 5.7),
    arena("ABANDONED SHIP", -0.12, 0.1, -0.12, 5.8),
    arena("FERRY DOCK", -0.12, 0.0, -1.38, 5.5),
    arena("SHAINTO GATE", -10.88, 0.0, 3.12, 4.6),
    arena("PURPLE CAVERN", -1.38, 0.0, 6.62, 4.8),
    arena("ABANDONED STATION", -4.88, 0.0, -8.62, 6.8),
    arena("RAILWAY", -14.88, 0.1, 0.12, 4.8),
    arena("ABANDONED TUNNEL", -10.88, 0.0, 0.88, 4.8),
    arena("ABANDONED SHIPYARD", 0.88, 0.0, 2.12, 4.8),
    arena("BUILDING ROOFTOP", -2.62, 0.0, 2.62, 8.0),
    arena("BUILDING PARKING LOT", -2.62, 0.1, -9.12, 7.0),
    arena("SHAINTO CEMETERY", -6.88, 0.0, 4.38, 5.2),
];

pub const MENU_MUSIC: &str = "ost/BB2_M1_00.flac";
/// The disc does not say which track belongs to which arena: they take turns.
pub const MUSIC: [&str; 8] = [
    "ost/BB2_M1_01.flac",
    "ost/BB2_M1_02.flac",
    "ost/BB2_M1_03.flac",
    "ost/BB2_M1_04.flac",
    "ost/BB2_M2_00.flac",
    "ost/BB2_M2_01.flac",
    "ost/BB2_M2_02.flac",
    "ost/BB2_M2_04.flac",
];

/// Chosen by their length and spectrum: what the game plays them for is not decoded.
pub const SWING: [&str; 2] = ["sfx/DATA8_WEP0000_0_05.wav", "sfx/DATA8_WEP0000_0_11.wav"];
pub const HIT: &str = "sfx/DATA8_WEP0000_0_09.wav";
pub const KILL: &str = "sfx/DATA8_WEP0000_0_07.wav";
pub const PARRY: &str = "sfx/DATA8_WEP0000_0_12.wav";
pub const SELECT: &str = "sfx/SYSTEM_0_02.wav";

pub const TITLE: &str = "images/screens/TITLE.png";

pub fn model(fighter: usize) -> String {
    format!("fighters/{}.glb", FIGHTERS[fighter].file)
}
pub fn portrait(number: u8) -> String {
    format!("images/portraits/portrait_{number:02}.png")
}
pub fn place(arena: usize) -> String {
    format!("arenas/S{arena:02}.glb")
}
pub fn motions(set: &str) -> String {
    format!("motions/{set}.glb")
}

/// Whether the game uses the clip of this name, such as "U123_028_KAMAE".
pub fn uses(name: &str) -> bool {
    let mut parts = name.split('_');
    let (Some(set), Some(Ok(n))) = (parts.next(), parts.next().map(str::parse::<u8>)) else { return false };
    if set == COMMON {
        return n == WOUND || n == WIN || DEATHS.iter().any(|d| d.0 == n);
    }
    let four = |first: u8| (first..first + 4).contains(&n);
    WEAPONS.iter().filter(|w| w.set == set).any(|w| {
        SHIFT.contains(&n)
            || w.stances.iter().any(|s| {
                [s.parry, s.idle, s.repelled, s.strikes[0].clip, s.strikes[1].clip].contains(&n)
                    || four(s.step)
                    || four(s.walk)
            })
    })
}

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

/// An arena's light: the program's table at 0x80094e48. Colors are 0xRRGGBB, and 128 leaves a texture as it is.
pub struct Air {
    /// The lamp's color and the light from everywhere, for the fighters and for the arena.
    pub fighters: [u32; 2],
    pub arena: [u32; 2],
    /// The lamp's turn and rise, 4096 a circle.
    pub lamp: [i16; 2],
    pub sky: u32,
}
const fn air(fighters: [u32; 2], arena: [u32; 2], lamp: [i16; 2], sky: u32) -> Air {
    Air { fighters, arena, lamp, sky }
}
impl Air {
    pub fn color(c: u32) -> [f32; 3] {
        [c >> 16, c >> 8, c].map(|v| (v & 255) as f32 / 128.)
    }
    /// Towards the lamp, in the converter's axes: the matrix of 0x8004a1fc, with y and z the other way round.
    pub fn toward(&self) -> [f32; 3] {
        let [turn, rise] = self.lamp.map(|a| f32::from(a) * std::f32::consts::TAU / 4096.);
        [-turn.sin() * rise.cos(), -rise.sin(), turn.cos() * rise.cos()]
    }
}
/// In the order of `ARENAS`.
#[rustfmt::skip]
pub const AIRS: [Air; 32] = [
    air([0x98a7b5, 0x5f5d71], [0x9a84a3, 0x302846], [3234, 3743], 0x000000),
    air([0xdeded6, 0x1e1e14], [0x9ea9b7, 0x2b3049], [3072, 3338], 0x000008),
    air([0x7fa9dc, 0x36394e], [0xb7a2e3, 0x1f2e46], [0, 3632], 0x000000),
    air([0xdedeca, 0x262f32], [0xcf96ac, 0x1f2730], [3072, 3338], 0x000810),
    air([0xeacd98, 0x18253b], [0x9cafcc, 0x243e64], [416, 3630], 0x000018),
    air([0xebe8b3, 0x26274a], [0x8fb4d9, 0x1b2946], [522, 3386], 0x000010),
    air([0xb1d8f2, 0x3b3c25], [0x70b2de, 0x3b4b5c], [2896, 3456], 0x000000),
    air([0x8fc9ee, 0x312f26], [0x95bcd5, 0x2f261d], [416, 3328], 0x000008),
    air([0xd2ddec, 0x353446], [0x8995d0, 0x1a2e46], [1540, 3456], 0x000000),
    air([0xe2e1b5, 0x272730], [0x000151, 0x797894], [898, 3657], 0x101000),
    air([0xe3e3c4, 0x173146], [0x4f729b, 0x576cad], [3780, 3456], 0x000000),
    air([0xe1cca5, 0x282638], [0xb5b4d4, 0x283649], [713, 3686], 0x000810),
    air([0x87c8e7, 0x3c2a1b], [0x4b9ef1, 0x566f90], [508, 3598], 0x080800),
    air([0x8bb53a, 0x37426b], [0x76a7cf, 0x404b65], [674, 3264], 0x000010),
    air([0xc8d99c, 0x233149], [0x36425c, 0x232c2b], [522, 3386], 0x000018),
    air([0xe5d5c4, 0x1d3145], [0x67aaff, 0x5a6e7b], [2856, 3456], 0x000000),
    air([0xc9bdab, 0x534d44], [0x72c4ff, 0x324a57], [1800, 3456], 0x000000),
    air([0xdbd5b4, 0x2d344c], [0x4f9ce2, 0x1f2837], [2633, 3456], 0x000000),
    air([0xd8d6ca, 0x303046], [0x6ba8db, 0x272b3b], [1472, 3456], 0x080810),
    air([0xa5c8f6, 0x2d404c], [0x60b5de, 0x2d4458], [2608, 3456], 0x000810),
    air([0xc5a4bb, 0x3b2448], [0xc275e4, 0x453a57], [2984, 3832], 0x080808),
    air([0x9fd2f0, 0x443332], [0x5da6dc, 0x3f2a41], [1567, 3456], 0x080810),
    air([0xdac29c, 0x392b24], [0x95c7c5, 0x23333c], [2440, 3456], 0x000008),
    air([0xd7d5ba, 0x2b3360], [0x8eb4d2, 0x20429b], [0, 3663], 0x000000),
    air([0xb9dae6, 0x312847], [0xb9a088, 0x6a3d86], [1852, 3264], 0x000000),
    air([0x98c1e7, 0x212530], [0x9bbdd5, 0x273b4f], [2685, 3456], 0x081010),
    air([0x86dafa, 0x31261b], [0x70d3f2, 0x2d3e4d], [1800, 3456], 0x000008),
    air([0x85cfef, 0x3e3e48], [0x7cbfd7, 0x22384c], [1928, 3264], 0x000008),
    air([0xe9d6c8, 0x323e40], [0x5db2da, 0x3b3131], [1294, 3633], 0x000008),
    air([0xa3c8e7, 0x362f44], [0x71b6d6, 0x355169], [1275, 3761], 0x000000),
    air([0xcbe7ef, 0x352f44], [0x71b6d6, 0x355169], [1296, 3264], 0x000008),
    air([0xffe4d1, 0x18324e], [0x785fd7, 0x372f70], [629, 3608], 0x000010),
];

/// A name of the original's pages: its list in the disc's SEL.BIN, its corner on a screen of 640 x 240, and what it is for.
pub struct Cell {
    pub list: usize,
    pub at: [f32; 2],
    /// Its place in `ARENAS`, or in `FIGHTERS`; an outfit for a second one follows.
    pub id: usize,
}
const fn cell(list: usize, x: u16, y: u16, id: usize) -> Cell {
    Cell { list, at: [x as f32, y as f32], id }
}
/// The select screen's columns.
#[rustfmt::skip]
pub const GRID: [[Cell; 5]; 4] = [
    [cell(0x4e4, 0x66, 0x80, 0), cell(0x4f8, 0x66, 0x90, 4), cell(0x50c, 0x66, 0xa0, 2), cell(0x520, 0x66, 0xb0, 6), cell(0x534, 0x66, 0xc0, 7)],
    [cell(0x548, 0xda, 0x80, 12), cell(0x55c, 0xda, 0x90, 10), cell(0x570, 0xda, 0xa0, 11), cell(0x584, 0xda, 0xb0, 9), cell(0x598, 0xda, 0xc0, 8)],
    [cell(0x5ac, 0x162, 0x80, 13), cell(0x5c8, 0x162, 0x90, 15), cell(0x5dc, 0x162, 0xa0, 17), cell(0x5f0, 0x162, 0xb0, 22), cell(0x604, 0x162, 0xc0, 25)],
    [cell(0x620, 0x1d6, 0x80, 23), cell(0x634, 0x1d6, 0x90, 19), cell(0x648, 0x1d6, 0xa0, 24), cell(0x664, 0x1d6, 0xb0, 21), cell(0x680, 0x1d6, 0xc0, 20)],
];
/// Those the original does not let one choose.
pub const OTHERS: std::ops::Range<usize> = 26..37;
/// The three maps, down the left column and then down the right one.
#[rustfmt::skip]
pub const MAPS: [[Cell; 6]; 3] = [
    [cell(0x9f4, 0x9a, 0x84, 23), cell(0xa10, 0x86, 0x98, 31), cell(0x9d8, 0xa4, 0xac, 22), cell(0x998, 0x164, 0x84, 11), cell(0x97c, 0x17c, 0x98, 10), cell(0x9bc, 0x175, 0xac, 18)],
    [cell(0xabc, 0x89, 0x84, 29), cell(0xae0, 0x7b, 0x98, 30), cell(0xa34, 0x87, 0xac, 9), cell(0xa7c, 0x16e, 0x84, 24), cell(0xa98, 0x156, 0x98, 25), cell(0xa58, 0x163, 0xac, 7)],
    [cell(0xb68, 0x7e, 0x84, 27), cell(0xb44, 0x91, 0x98, 15), cell(0xba8, 0xb1, 0xac, 26), cell(0xb04, 0x163, 0x84, 1), cell(0xb28, 0x16d, 0x98, 13), cell(0xb8c, 0x16b, 0xac, 16)],
];
/// The story's arenas, which the original does not let one choose: more maps of six.
pub const STORY: [usize; 14] = [0, 2, 3, 4, 5, 6, 8, 12, 14, 17, 19, 20, 21, 28];

/// A weapon's name (a row) and picture (a corner) in the sheet, in the order of `WEAPONS`.
pub struct Arms {
    pub word: usize,
    pub picture: [usize; 2],
}
const fn arms(word: usize, u: usize, v: usize) -> Arms {
    Arms { word, picture: [u, v] }
}
pub const ARMS: [Arms; 6] = [
    arms(2, 0x70, 0xb4),
    arms(1, 0x70, 0x68),
    arms(3, 0xa0, 0x68),
    arms(4, 0xd0, 0x68),
    arms(0, 0xd0, 0xb4),
    arms(5, 0xa0, 0xb4),
];

/// A line of the top menu: its row in the sheet of MOD.BIN, and the lists of its picture, its sign and its motto.
pub struct Mode {
    pub word: usize,
    pub picture: usize,
    pub sign: usize,
    pub line: Option<usize>,
}
/// Vs. CPU, Vs., Group Battle and Link, whose motto is about two players only.
pub const MODES: [Mode; 4] = [
    Mode { word: 1, picture: 0xde4, sign: 0x1238, line: Some(0xf44) },
    Mode { word: 3, picture: 0xe3c, sign: 0x128c, line: Some(0xf9c) },
    Mode { word: 4, picture: 0xe68, sign: 0x1254, line: Some(0xfc8) },
    Mode { word: 5, picture: 0xe94, sign: 0x12c4, line: None },
];
/// The pages' pictures, which the builder draws from the disc's sheets (sheets.rs).
pub const PAGES: [&str; 7] = [
    "images/pages/sky.png",
    "images/pages/room.png",
    "images/pages/scroll.png",
    "images/pages/map.png",
    "images/pages/words.png",
    "images/pages/parts.png",
    "images/pages/menu.png",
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

/// What a fighter has besides the weapon. The models are numbers in the disc's `DATA8/WEP0000`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extra {
    /// Flies straight and turns over.
    Thrown(u8),
    /// Comes back.
    Returns(u8),
    /// Falls, and bursts where it lands.
    Bomb(u8),
    /// Hops along the floor.
    Frog(u8),
    /// Of no use whatever.
    Trifle(u8),
    /// Stuns who is near.
    Cry,
    /// Dirt from the floor.
    Dirt,
}
pub fn extra(name: &str) -> Extra {
    match name {
        "KANNUKI" => Extra::Thrown(20),
        "MIKADO" => Extra::Thrown(24),
        "UTSUSEMI" | "MATSUMUSHI" => Extra::Thrown(26),
        "TATSUMI" | "RED SHADOW" => Extra::Thrown(28),
        "SAZANKA" => Extra::Thrown(30),
        "NIGHTSTALKER" | "GREY NINJA" | "MASKED NINJA" => Extra::Thrown(32),
        "GENGORO" => Extra::Thrown(36),
        "KAUN" => Extra::Thrown(38),
        "JO" => Extra::Thrown(40),
        "HONGOU" => Extra::Thrown(42),
        "HIGHWAYMAN" => Extra::Thrown(44),
        "UTAMARU" => Extra::Trifle(46),
        "SUMINAGASHI" => Extra::Bomb(50),
        "TONY UMEDA" => Extra::Returns(52),
        "CHIHIRO" => Extra::Frog(54),
        "ISOHACHI" => Extra::Cry,
        _ => Extra::Dirt,
    }
}
/// The firearm of the two who have one, and its motion set.
pub fn gun(name: &str) -> Option<(u8, &'static str)> {
    match name {
        "HOKKYOKU TSUBAME" => Some((92, "GN")),
        "SCHUVALTZ KATZE" => Some((94, "GS")),
        _ => None,
    }
}
/// The motion set of a fighter, by the model's file, with one of `WEAPONS`: some have a stance of their own with one of
/// them. A 4 in its name is a stance with two swords, a 5 one with the sword sheathed.
pub fn set(file: &str, weapon: usize) -> &'static str {
    match (file, WEAPONS[weapon].set) {
        ("M001" | "M101" | "M103" | "M306", "U123") => "U134",
        ("M109", "U123") => "U124",
        ("M003" | "M200" | "M208", "U123") => "U125",
        ("M004" | "M201", "U123") => "U235",
        ("M104", "S123") => "S234",
        ("M205", "S123") => "S124",
        ("M207", "S123") => "S125",
        (_, set) => set,
    }
}
/// What the other hand has in the stance with two swords, by the model's file: the sword, its scabbard, and the one in
/// the other.
pub fn second(file: &str) -> [u8; 3] {
    match file {
        "M103" | "M109" => [26, 76, 78],
        "M205" => [44, 80, 82],
        _ => [28, 84, 86],
    }
}
/// The scabbard of the katana or the broadsword, and the sword in it.
pub fn sheath(set: &str) -> [u8; 2] {
    if set.starts_with('S') { [64, 68] } else { [56, 60] }
}
pub fn mesh(mesh: u8) -> String {
    format!("weapons/mesh_{mesh:02}.glb")
}
/// The two loudest beginnings among the sounds of the last weapons: the rifle's shot and the pistol's.
pub const SHOTS: [&str; 2] = ["sfx/DATA8_WEP0014_1_01.wav", "sfx/DATA8_WEP0015_1_01.wav"];
/// Who has a voice. What each of its numbers is for is not decoded: 6 to 13 are there for most, and 11 is the longest.
pub const VOICES: [&str; 33] = [
    "M000", "M001", "M002", "M003", "M004", "M005", "M100", "M101", "M102", "M103", "M104", "M105", "M106", "M107",
    "M108", "M109", "M110", "M111", "M200", "M201", "M202", "M203", "M204", "M205", "M206", "M207", "M208", "M209",
    "M210", "M211", "M300", "M301", "M306",
];
/// The nearest number to this one that the fighter has.
pub fn voice(file: &str, number: u32) -> u32 {
    let all: &[u32] = match file {
        "M105" => &[2, 3, 4, 5, 6, 7, 8, 9],
        "M107" => &[1, 4, 5, 6, 7, 8, 9, 10, 11],
        "M110" => &[2, 3, 4, 5, 6, 7, 8, 9],
        "M204" => &[2, 3, 4, 5, 6, 7, 8, 9],
        "M207" => &[2, 4, 5, 6, 7, 8, 9, 10, 11],
        "M209" => &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        "M210" => &[2, 3, 4, 5, 6, 7, 8, 9],
        "M300" => &[1],
        "M301" => &[1, 2, 3, 4, 5, 6, 7],
        "M306" => &[1, 2, 3, 5, 6, 7],
        _ => &[6, 7, 8, 9, 10, 11, 12, 13],
    };
    all.iter().copied().min_by_key(|n| n.abs_diff(number)).unwrap_or(number)
}
pub const WINS: &str = "motions/WIN.glb";
/// The sheet of flares, sparks, smoke and flames.
pub const EFFECTS: &str = "images/effects.png";
/// Whether a match with fighters of other games uses the file.
pub fn shared(path: &str) -> bool {
    let fighter = |f: &Fighter| {
        let extra = match extra(f.name) {
            Extra::Thrown(m) | Extra::Returns(m) | Extra::Bomb(m) | Extra::Frog(m) | Extra::Trifle(m) => Some(m),
            _ => None,
        };
        let meshes = extra.into_iter().chain(gun(f.name).map(|g| g.0)).chain(second(f.file));
        path == format!("fighters/{}.glb", f.file)
            || path.strip_prefix("voices/").is_some_and(|p| p.starts_with(f.file))
            || meshes.into_iter().any(|m| path == mesh(m))
            || gun(f.name).is_some_and(|g| path == motions(g.1))
            || (0..WEAPONS.len()).any(|w| path == motions(set(f.file, w)))
    };
    path == WINS
        || path == EFFECTS
        || path == motions(COMMON)
        || SHOTS.contains(&path)
        || SWING.contains(&path)
        || [HIT, KILL, PARRY].contains(&path)
        || path.starts_with("images/portraits/")
        || MUSIC.contains(&path)
        || ["U", "S"].iter().any(|s| sheath(s).iter().any(|m| path == mesh(*m)))
        || WEAPONS.iter().any(|w| path == w.file)
        || (0..ARENAS.len()).any(|a| path == place(a))
        || FIGHTERS.iter().any(fighter)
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

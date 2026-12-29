//! The pages, with the original's pictures (roster::PAGES) at the original's places on its screen of 640 x 240.
use crate::{
    Duel, Page,
    fight::{Fight, GOAL, Phase},
    party::{self, Party, Phase as Step, Row as Line, Rule, Way},
    roster::{self, ARENAS, ARMS, FIGHTERS, GRID, MAPS, MODES, OTHERS, STORY, WEAPONS},
    view::project,
};
use glam::Vec3;
use kumite_sdk::{Align, Draw, Row, scene::Scene};

type Color = [u8; 4];
const WHITE: Color = [240, 240, 240, 255];
const GREY: Color = [150, 150, 160, 255];
const INK: Color = [40, 34, 28, 255];
const RED: Color = [220, 10, 10, 255];
const GOLD: Color = [255, 200, 90, 255];
const BLACK: Color = [0, 0, 0, 255];
/// Of each player, or of each team.
const SEATS: [Color; 4] = [[90, 140, 255, 255], [255, 80, 70, 255], [110, 220, 110, 255], [240, 200, 70, 255]];

/// Its texture; the pages' are 101 and on, and portrait n is n + 1.
pub const TITLE: u32 = 100;
const SKY: u32 = 101;
const ROOM: u32 = 102;
const SCROLL: u32 = 103;
const MAP: u32 = 104;
const WORDS: u32 = 105;
const PARTS: u32 = 106;
const MENU: u32 = 107;
const WIDTH: f32 = 640.;
const HEIGHT: f32 = 240.;

/// The original's screen, 4 : 3, in the middle of the window, and all the window behind it.
pub struct Canvas {
    touch: bool,
    window: [f32; 2],
    /// Pixels of the window for one of the original's lines, which are twice as high as its points are wide.
    line: f32,
    corner: [f32; 2],
    pub list: Vec<Draw>,
}

impl Canvas {
    pub fn new([w, h]: [f32; 2], touch: bool, page: Page) -> Self {
        // Between the two halves of an on-screen pad.
        let share = if touch && page != Page::Battle { 0.82 } else { 1. };
        let line = (w * 0.75).min(h) / HEIGHT * share;
        // Above that pad in a high window.
        let top = if share < 1. { h * 0.05 } else { h };
        let corner = [(w - WIDTH * line / 1.8) * 0.5, ((h - HEIGHT * line / share) * 0.5).min(top)];
        Self { touch, window: [w, h], line, corner, list: vec![] }
    }
    fn at(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let (a, b) = (self.line / 1.8, self.line);
        [self.corner[0] + x * a, self.corner[1] + y * b, w * a, h * b]
    }
    fn rect(&mut self, at: [f32; 4], color: Color) {
        self.list.push(Draw::Rect { at: self.at(at), round: 0., color });
    }
    /// All of the window.
    fn fill(&mut self, color: Color) {
        let [w, h] = self.window;
        self.list.push(Draw::Rect { at: [0., 0., w, h], round: 0., color });
    }
    fn image(&mut self, texture: u32, at: [f32; 4], from: [f32; 4], tint: Color) {
        self.list.push(Draw::Image { texture, at: self.at(at), from, tint });
    }
    /// A part of one of the pages' pictures.
    fn piece(&mut self, sheet: u32, [u, v, w, h]: [f32; 4], [x, y]: [f32; 2], tint: Color) {
        self.image(sheet, [x, y, w, h], [u / WIDTH, v / HEIGHT, w / WIDTH, h / HEIGHT], tint);
    }
    /// `size` in lines.
    fn text(&mut self, [x, y]: [f32; 2], size: f32, text: &str, color: Color, align: Align) {
        let [x, y, _, size] = self.at([x, y, 0., size]);
        self.words([x, y], size, text, color, align);
    }
    fn words(&mut self, at: [f32; 2], size: f32, text: &str, color: Color, align: Align) {
        let text = text.to_owned();
        self.list.push(Draw::Text { text, at, size, align, row: Row::Middle, mono: true, color });
    }
    /// The same with a dark edge, to be read before any arena.
    fn bright(&mut self, [x, y]: [f32; 2], size: f32, text: &str, color: Color, align: Align) {
        self.text([x + 1.8, y + 0.8], size, text, BLACK, align);
        self.text([x, y], size, text, color, align);
    }
    fn hint(&mut self, keys: &str, touch: &str) {
        let (text, size) = if self.touch { (touch, 7.) } else { (keys, 6.5) };
        self.bright([320., 233.], size, text, [200, 200, 205, 255], Align::Center);
    }
    fn sky(&mut self) {
        let [w, h] = self.window;
        // The clouds are cut, not stretched, in a window of another shape.
        let shape = (w / h) / (4. / 3.);
        let (across, down) = if shape > 1. { (1., 1. / shape) } else { (shape, 1.) };
        let from = [(1. - across) * 0.5, 0., across, down];
        self.list.push(Draw::Image { texture: SKY, at: [0., 0., w, h], from, tint: WHITE });
    }
    /// The dark room, its two halves at the window's sides.
    fn room(&mut self) {
        self.fill(BLACK);
        let [w, h] = self.window;
        let half = w * 0.5;
        let part = half / (h * 4. / 3.);
        for (x, from) in [(0., [0., 0., part, 1.]), (half, [part, 0., -part, 1.])] {
            self.list.push(Draw::Image { texture: ROOM, at: [x, 0., half, h], from, tint: WHITE });
        }
    }
    fn flame(&mut self, at: [f32; 2], tick: u32) {
        let n = (tick / 7 % 4) as f32;
        self.piece(PARTS, [340. + 20. * n, 20., 16., 20.], at, WHITE);
    }
}

/// What a player is called.
fn seat(p: &Party, i: usize) -> String {
    if i >= p.setup.humans {
        "CPU".into()
    } else if p.online() && p.seat == i {
        "YOU".into()
    } else {
        format!("{}P", i + 1)
    }
}
fn color(p: &Party, i: usize) -> Color {
    SEATS[if p.setup.rule == Rule::Teams { i % 2 } else { i }]
}
/// The original's sign for the first, the second and the enemy, or a name in a match of more.
fn mark(c: &mut Canvas, p: &Party, i: usize, [x, y]: [f32; 2]) {
    if p.setup.fighters > 2 {
        return c.text([x + 12., y + 6.], 8., &format!("{}P", i + 1), color(p, i), Align::Center);
    }
    let n = if i >= p.setup.humans { 2. } else { i as f32 };
    c.piece(PARTS, [560. + 26. * n, 0., 25., 12.], [x, y], WHITE);
}

pub fn draw(g: &Duel, scene: Option<&Scene>, size: [f32; 2]) -> Vec<Draw> {
    let mut c = Canvas::new(size, g.touch, g.page);
    match g.page {
        Page::Title => {
            // The picture's own white.
            c.fill([255; 4]);
            c.image(TITLE, [80., 30., 475., 111.4], [0.005, 0.13, 0.985, 0.74], [255; 4]);
            if g.ticks / 32 % 3 != 2 {
                c.text([320., 176.], 12., "PRESS START", INK, Align::Center);
            }
        }
        Page::Menu => menu(&mut c, g),
        Page::Party => match g.party.phase {
            Step::Setup => setup(&mut c, &g.party),
            Step::Waiting => {
                heading(&mut c, &g.party);
                let p = &g.party;
                c.text([320., 90.], 16., &format!("Room {}", p.code()), WHITE, Align::Center);
                let here = format!("{} of {} players are here", p.connected.max(1), p.setup.humans);
                c.text([320., 116.], 9., &here, WHITE, Align::Center);
                c.text([320., 134.], 7., &p.server(), GREY, Align::Center);
                c.hint("ESC: CANCEL", "SELECT: CANCEL");
            }
            _ => choice(&mut c, g),
        },
        Page::Battle => battle(&mut c, g, scene),
    }
    c.list
}

fn menu(c: &mut Canvas, g: &Duel) {
    c.sky();
    c.piece(MENU, [320., 0., 210., 27.], [110., 20.], WHITE);
    for i in 0..MODES.len() {
        let y = 78. + 22. * i as f32;
        let on = i == g.mode;
        if on {
            c.piece(PARTS, [316., 20., 14., 14.], [66., y + 1.], WHITE);
        }
        c.piece(MENU, [0., 14. * i as f32, 220., 14.], [90., y], if on { WHITE } else { GREY });
    }
    let row = g.mode as f32;
    c.piece(MENU, [130. * row, 116., 126., 63.], [400., 74.], WHITE);
    c.piece(MENU, [320., 182. + 14. * row, 120., 14.], [403., 143.], WHITE);
    if MODES[g.mode].line.is_some() {
        c.piece(MENU, [0., 189. + 14. * row, 260., 14.], [190., 184.], WHITE);
    } else {
        c.text([320., 191.], 10., "Up to Four Players Online", WHITE, Align::Center);
    }
    c.hint("UP / DOWN: CHOOSE     ENTER: OK     ESC: BACK", "START: OK     SELECT: BACK");
}

/// A setup's sky, name and sign.
fn heading(c: &mut Canvas, p: &Party) {
    c.sky();
    c.fill([0, 0, 20, 130]);
    let row = if p.online() { 3. } else { 2. };
    c.piece(MENU, [0., 14. * row, 220., 14.], [130., 18.], WHITE);
    c.piece(MENU, [320., 182. + 14. * row, 120., 14.], [390., 18.], WHITE);
}

fn setup(c: &mut Canvas, p: &Party) {
    heading(c, p);
    let s = &p.setup;
    for (i, row) in p.rows().iter().enumerate() {
        let y = 58. + 19. * i as f32;
        let on = i == p.row;
        let tint = if on { WHITE } else { GREY };
        let (name, value) = match row {
            Line::Way => ("Room", if p.way == Way::Host { "Open a new one".to_owned() } else { "Join one".into() }),
            Line::Rule => ("Battle", s.rule.label().to_owned()),
            Line::Fighters => ("Fighters", s.fighters.to_string()),
            Line::Players if p.way == Way::Join => ("Players", format!("{} in the room", s.humans)),
            Line::Players if s.humans < s.fighters => {
                ("Players", format!("{} and {} CPU", s.humans, s.fighters - s.humans))
            }
            Line::Players => ("Players", s.humans.to_string()),
            Line::Code => ("Room code", p.code()),
            Line::Server => ("Server", p.server()),
            Line::Play => (["Select Character", "Open the room", "Join the room"][p.way as usize], String::new()),
        };
        if on {
            c.piece(PARTS, [316., 20., 14., 14.], [112., y - 7.], WHITE);
        }
        c.text([136., y], 9.5, name, tint, Align::Left);
        // Each letter apart: the digit being changed is marked.
        let letters: Vec<_> = value.chars().collect();
        let shown = &letters[letters.len().saturating_sub(28)..];
        for (n, letter) in shown.iter().enumerate() {
            let x = 412. + 9.6 * (n as f32 - (shown.len() - 1) as f32 * 0.5);
            let here = on && p.caret() == Some(n);
            c.text([x, y], 9., &letter.to_string(), if here { GOLD } else { tint }, Align::Center);
            if here {
                c.rect([x - 5., y + 6., 10., 1.], GOLD);
            }
        }
    }
    if p.note.is_empty() {
        let keys = "ARROWS: CHOOSE AND CHANGE     ENTER: OK     ESC: BACK";
        c.hint(keys, "START: OK     SELECT: BACK");
    } else {
        c.text([320., 218.], 8., &p.note, SEATS[1], Align::Center);
    }
}

/// The scroll in the room, for the fighters, the weapons and the place.
fn choice(c: &mut Canvas, g: &Duel) {
    let p = &g.party;
    c.room();
    let head = match p.phase {
        Step::Fighter => 0.,
        Step::Weapon => 1.,
        _ => 2.,
    };
    if head == 2. {
        c.piece(MAP, [0., 0., 512., 128.], [64., 0.], WHITE);
    }
    c.piece(SCROLL, [0., 0., WIDTH, HEIGHT], [0., 0.], WHITE);
    c.piece(PARTS, [0., 20. * head, 272., 18.], [[199., 205., 185.][head as usize], 3.], WHITE);
    match p.phase {
        Step::Fighter => names(c, g),
        Step::Weapon => weapons(c, g),
        _ => return places(c, g),
    }
    let count = p.setup.fighters;
    let choosing = p.choosing();
    for i in 0..count {
        let x = 320. + (i as f32 - (count - 1) as f32 * 0.5) * if count == 2 { 300. } else { 150. };
        let f = &FIGHTERS[p.picks[i].id];
        let tint = if choosing.contains(&i) || p.ready[i] { WHITE } else { GREY };
        if let Some(n) = f.portrait {
            c.image(u32::from(n) + 1, [x - 64., 22., 128., 64.], [0., 0., 1., 1.], tint);
        } else {
            c.rect([x - 64., 22., 128., 64.], [28, 24, 30, 255]);
        }
        c.rect([x - 64., 86., 128., 1.], color(p, i));
        let who = match p.setup.rule {
            Rule::Teams => format!("{} TEAM {}", seat(p, i), i % 2 + 1),
            _ => seat(p, i),
        };
        c.text([x - 62., 92.], 7.5, &who, color(p, i), Align::Left);
        if p.ready[i] && i < p.setup.humans {
            c.flame([x + 46., 87.], g.ticks);
        }
        c.text([x, 101.], 8., f.name, tint, Align::Center);
        if p.phase == Step::Fighter {
            c.text([x, 110.], 6.5, f.outfit, GREY, Align::Center);
        } else {
            let w = &WEAPONS[p.picks[i].weapon];
            c.text([x, 110.], 7., w.name, GOLD, Align::Center);
        }
    }
    if p.phase == Step::Fighter {
        c.hint(
            "ARROWS: CHOOSE     1: OK     2: OTHER CLOTHES     ESC: BACK",
            "QUICK: OK   HEAVY: OTHER CLOTHES   SELECT: BACK",
        );
    } else {
        c.hint("LEFT / RIGHT: CHOOSE     1: OK     ESC: BACK", "QUICK: OK   SELECT: BACK");
    }
}

/// Those whose choice is to be seen on the scroll.
fn shown(p: &Party) -> impl Iterator<Item = usize> {
    0..if p.setup.fighters == 2 { 2 } else { p.setup.humans }
}
/// One of several at the same place, in turn.
fn turn(who: &[usize], tick: u32) -> Option<usize> {
    who.get((tick / 24) as usize % who.len().max(1)).copied()
}

fn names(c: &mut Canvas, g: &Duel) {
    let p = &g.party;
    for (k, n) in GRID.iter().flatten().enumerate() {
        let place = (k / GRID[0].len(), k % GRID[0].len());
        let who: Vec<_> = shown(p).filter(|&i| party::cell(p.picks[i].id) == place).collect();
        let chosen = if who.is_empty() { 0. } else { 96. };
        c.piece(WORDS, [chosen, 12. * k as f32, 96., 12.], n.at, WHITE);
        if let Some(i) = turn(&who, g.ticks) {
            mark(c, p, i, [n.at[0] - 26., n.at[1] - 1.]);
        }
    }
    // Those that the original keeps for its story.
    let who: Vec<_> = shown(p).filter(|&i| OTHERS.contains(&p.picks[i].id)).collect();
    let Some(i) = turn(&who, g.ticks) else {
        return c.text([320., 219.], 7., "OTHERS", GREY, Align::Center);
    };
    let f = &FIGHTERS[p.picks[i].id];
    c.text([320., 219.], 7.5, &format!("< {} >", f.name), color(p, i), Align::Center);
}

fn weapons(c: &mut Canvas, g: &Duel) {
    let p = &g.party;
    for k in 0..ARMS.len() {
        let x = 100. + 80. * k as f32;
        let who: Vec<_> = shown(p).filter(|&i| p.picks[i].weapon == k).collect();
        let tint = if who.is_empty() { [255, 255, 255, 120] } else { [255; 4] };
        c.piece(PARTS, [130. + 60. * k as f32, 60., 48., 76.], [x, 127.], tint);
        if let Some(i) = turn(&who, g.ticks) {
            mark(c, p, i, [x - 8., 190.]);
        }
    }
}

fn places(c: &mut Canvas, g: &Duel) {
    let (map, name) = g.party.spot;
    c.piece(PARTS, [300., 20., 14., 14.], [256., 191.], WHITE);
    c.piece(PARTS, [316., 20., 14., 14.], [370., 191.], WHITE);
    if let Some(names) = MAPS.get(map) {
        c.piece(PARTS, [300. + 80. * map as f32, 0., 80., 12.], [286., 191.], WHITE);
        for (k, n) in names.iter().enumerate() {
            let u = if k == name { 376. } else { 192. };
            let v = 12. * (map * 6 + k) as f32;
            c.piece(WORDS, [u, v, 184., 12.], n.at, WHITE);
        }
    } else {
        let story = map - MAPS.len();
        c.text([320., 197.], 8., &format!("Story {}", story + 1), INK, Align::Center);
        for (k, &id) in STORY.chunks(6).nth(story).unwrap_or_default().iter().enumerate() {
            let at = [[205., 435.][k / 3], 138. + 20. * (k % 3) as f32];
            c.text(at, 8., ARENAS[id].name, if k == name { RED } else { INK }, Align::Center);
        }
    }
    let who = if g.party.online() && g.party.seat != 0 { "THE FIRST PLAYER CHOOSES" } else { "" };
    c.text([320., 219.], 7.5, who, WHITE, Align::Center);
    c.hint("ARROWS: CHOOSE     1: FIGHT     ESC: BACK", "QUICK: FIGHT   SELECT: BACK");
}

/// As in the original nothing covers a duel. Its score is only between two of them.
fn battle(c: &mut Canvas, g: &Duel, scene: Option<&Scene>) {
    let (p, f) = (&g.party, &g.fight);
    let begins = matches!(f.phase, Phase::Ready(_));
    if let Some(scene) = scene
        && (!f.duel() || p.online() && begins)
    {
        for (i, who) in f.players.iter().enumerate().filter(|(_, who)| !who.dead()) {
            if let Some(at) = project(scene, Vec3::new(who.pos.x, 2.1, who.pos.y), c.window) {
                let size = 9. * c.line;
                c.words([at.x + 2., at.y + 2.], size, &seat(p, i), BLACK, Align::Center);
                c.words([at.x, at.y], size, &seat(p, i), color(p, i), Align::Center);
            }
        }
    }
    let score = match f.phase {
        Phase::Over(n) => n > 80,
        Phase::Ready(_) => f.wins.iter().any(|w| *w > 0),
        Phase::Fight => false,
    };
    if g.paused {
        return pause(c);
    }
    if score {
        scores(c, g, f);
    }
    if let Some(w) = f.winner().filter(|_| matches!(f.phase, Phase::Over(80..))) {
        let name = if f.teams { format!("TEAM {}", w + 1) } else { FIGHTERS[p.picks[w].id].name.to_owned() };
        c.bright([320., 72.], 20., &format!("{name} WINS"), WHITE, Align::Center);
        if matches!(f.phase, Phase::Over(150..)) {
            c.hint("ENTER: AGAIN     ESC: CHOOSE FIGHTERS", "START: AGAIN   SELECT: CHOOSE FIGHTERS");
        }
    }
    if p.online() && p.stalled > 30 {
        c.bright([320., 130.], 9., "Waiting for the others", WHITE, Align::Center);
    }
    if p.leaving > 0 {
        c.bright([320., 146.], 9., "Once more to leave the room", WHITE, Align::Center);
    }
}

/// A candle's flame for each duel won.
fn scores(c: &mut Canvas, g: &Duel, f: &Fight) {
    let p = &g.party;
    let count = f.wins.len();
    for (i, wins) in f.wins.iter().enumerate() {
        let x = 320. + (i as f32 - (count - 1) as f32 * 0.5) * if count == 2 { 300. } else { 150. };
        let name = if f.teams { format!("TEAM {}", i + 1) } else { FIGHTERS[p.picks[i].id].name.to_owned() };
        c.bright([x, 14.], 8.5, &name, if f.duel() { WHITE } else { SEATS[i] }, Align::Center);
        for n in 0..GOAL {
            let at = [x - 8. + 22. * (f32::from(n) - f32::from(GOAL - 1) * 0.5), 20.];
            if n < *wins {
                c.flame(at, g.ticks + u32::from(n) * 9);
            } else {
                c.rect([at[0] + 6., at[1] + 16., 4., 2.], GREY);
            }
        }
    }
}

fn pause(c: &mut Canvas) {
    c.fill([0, 0, 0, 160]);
    c.text([320., 44.], 18., "PAUSE", WHITE, Align::Center);
    let touch = [
        "QUICK: WOUNDS, AND TWO WOUNDS KILL",
        "HEAVY: KILLS",
        "STANCE: OTHER CUTS",
        "PARRY: JUST BEFORE THE BLADE ARRIVES",
        "STEP: IN THE HELD DIRECTION",
        "UP / DOWN: AROUND THE OPPONENT",
        "START: GO ON     SELECT: LEAVE",
    ];
    let keys = [
        "1  QUICK CUT: WOUNDS, AND TWO WOUNDS KILL",
        "2  HEAVY CUT: KILLS",
        "3  NEXT STANCE, WITH OTHER CUTS",
        "4  PARRY, JUST BEFORE THE BLADE ARRIVES",
        "L1 / R1 / KEY L  STEP IN THE HELD DIRECTION",
        "UP / DOWN  AROUND THE OPPONENT",
        "ENTER  GO ON            ESC  LEAVE",
    ];
    let (lines, size) = if c.touch { (touch, 6.8) } else { (keys, 8.) };
    for (i, line) in lines.iter().enumerate() {
        c.text([320., 82. + 15. * i as f32], size, line, WHITE, Align::Center);
    }
}

/// The pictures' numbers and files.
pub fn pictures() -> impl Iterator<Item = (u32, &'static str)> {
    (SKY..).zip(roster::PAGES)
}

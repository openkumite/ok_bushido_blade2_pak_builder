//! Local duels with the fighters, weapons, arenas and sounds of the player's own Bushido Blade 2 disc.
mod fight;
mod model;
#[allow(dead_code)]
mod roster;
mod view;

use anyhow::{Context, Result, ensure};
use fight::{DEADLY, Event, Fight, GOAL, Phase};
use kumite_sdk::{self as sdk, Align, Draw, Game, Input, Key, MusicFile, Row, SoundFile, TouchButton, TouchPlace};
use roster::{ARENAS, FIGHTERS, WEAPONS};

const WHITE: [u8; 4] = [240, 240, 240, 255];
const RED: [u8; 4] = [206, 32, 22, 255];
const GOLD: [u8; 4] = [255, 190, 60, 255];
const SHADE: [u8; 4] = [8, 8, 14, 215];
const MODES: [&str; 2] = ["1 PLAYER VS CPU", "2 PLAYERS"];
const STANCES: [&str; 3] = ["FIRST STANCE", "SECOND STANCE", "THIRD STANCE"];
/// Its texture; portrait n is n + 1.
const TITLE: u32 = 100;

fn read(file: &str) -> Result<Vec<u8>> {
    sdk::file(&format!("assets/{file}")).with_context(|| format!("missing {file}"))
}
fn png(bytes: &[u8]) -> Result<image::RgbaImage> {
    Ok(image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.into_rgba8())
}
fn texture(id: u32, file: &str) -> Result<()> {
    let mut im = png(&read(file)?)?;
    // The disc's pure black is see-through, but these pictures are whole: the title's letters are black ink.
    im.pixels_mut().for_each(|p| p.0[3] = 255);
    ensure!(sdk::texture(id, [im.width(), im.height()], true, &im), "cannot show {file}");
    Ok(())
}
/// The on-screen pad: a pad's cross, circle, square, triangle and L1 are bits 0 to 4 here.
fn touch_buttons() -> Vec<TouchButton> {
    [
        (TouchPlace::Left, "QUICK", 4),
        (TouchPlace::Top, "HEAVY", 8),
        (TouchPlace::Bottom, "STANCE", 1),
        (TouchPlace::Right, "PARRY", 2),
        (TouchPlace::TopLeft, "STEP", 16),
        (TouchPlace::BottomRight, "STEP", 16),
    ]
    .map(|(place, label, buttons)| TouchButton { place, label: label.into(), buttons })
    .into()
}
fn play(file: &str, volume: f32) {
    let path = format!("assets/{file}");
    sdk::sound_file(SoundFile { path: &path, volume, speed: 1., voice: None, loop_at: None });
}
fn cycle(i: usize, forward: bool, count: usize) -> usize {
    (i + if forward { 1 } else { count - 1 }) % count
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Title,
    Select,
    Arena,
    Battle,
}

struct Duel {
    view: view::View,
    page: Page,
    /// Index of `MODES`.
    mode: usize,
    /// Fighter and weapon.
    picks: [(usize, usize); 2],
    ready: [bool; 2],
    arena: usize,
    fight: Fight,
    paused: bool,
    ticks: u32,
    track: &'static str,
    /// Played on a screen: the hints name its buttons, not keys.
    touch: bool,
}

impl Duel {
    fn open() -> Result<Self> {
        texture(TITLE, roster::TITLE)?;
        for n in FIGHTERS.iter().filter_map(|f| f.portrait) {
            texture(u32::from(n) + 1, &roster::portrait(n))?;
        }
        sdk::touch_pad(touch_buttons());
        sdk::touch_menu(false);
        Ok(Self {
            view: Default::default(),
            page: Page::Title,
            mode: 0,
            picks: [(2, 0), (17, 0)],
            ready: [false; 2],
            arena: 0,
            fight: Fight::new([0; 2], ARENAS[0].radius, true),
            paused: false,
            ticks: 0,
            track: "",
            touch: sdk::preferences().touch,
        })
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.ready = [false; 2];
        self.paused = false;
        self.fight = Fight::new(self.picks.map(|p| p.1), ARENAS[self.arena].radius, self.mode == 0);
        sdk::share_keyboard(self.mode == 1 && matches!(page, Page::Select | Page::Battle));
        sdk::release_keys();
        sdk::duck(false);
        let track = roster::MUSIC[self.arena % roster::MUSIC.len()];
        self.music(if page == Page::Battle { track } else { roster::MENU_MUSIC });
    }

    /// A pak made without music has no such file.
    fn music(&mut self, track: &'static str) {
        if self.track == track {
            return;
        }
        self.track = track;
        let path = format!("assets/{track}");
        let file = MusicFile { path: &path, gain: 0.4, looped: true, start: 0., loop_at: 0. };
        sdk::music_file(sdk::file_size(&path).map(|_| file));
    }

    /// Select: a player changes their own pick. Against the CPU the first player then picks for it too.
    fn select(&mut self, player: u8, key: Key) {
        let i = if self.mode == 1 { usize::from(player.min(1)) } else { usize::from(self.ready[0]) };
        let (id, weapon) = &mut self.picks[i];
        match key {
            Key::Back if self.ready == [false; 2] => return self.go(Page::Title),
            Key::Back => self.ready = [false; 2],
            _ if self.ready[i] => return,
            Key::Left | Key::Right => *id = cycle(*id, key == Key::Right, FIGHTERS.len()),
            Key::Up | Key::Down => *weapon = cycle(*weapon, key == Key::Down, WEAPONS.len()),
            Key::Start | Key::Button(0..4) => self.ready[i] = true,
            Key::Button(_) => return,
        }
        play(roster::SELECT, 0.5);
        if self.ready == [true; 2] {
            return self.go(Page::Arena);
        }
        for (p, pick) in self.fight.players.iter_mut().zip(self.picks) {
            p.weapon = pick.1;
        }
    }

    fn battle(&mut self, input: &Input) {
        let keys = || input.keys.iter().map(|k| k.1);
        let over = self.fight.winner().is_some();
        if keys().any(|k| k == Key::Back) {
            return self.go(Page::Select);
        }
        if over
            && matches!(self.fight.phase, Phase::Over(150..))
            && keys().any(|k| matches!(k, Key::Start | Key::Button(0..4)))
        {
            return self.go(Page::Battle);
        }
        let pause = !over && keys().any(|k| k == Key::Start);
        if pause || (input.blurred && !self.paused) {
            self.paused = !self.paused;
            sdk::duck(self.paused);
        }
        if self.paused {
            return;
        }
        match self.fight.tick([input.pads[0], input.pads[1]]) {
            Some(Event::Swing(n)) => play(roster::SWING[n], 0.6),
            Some(Event::Wound) => play(roster::HIT, 0.9),
            Some(Event::Kill) => play(roster::KILL, 1.),
            Some(Event::Parry) => play(roster::PARRY, 0.9),
            Some(Event::Go) => play(roster::SELECT, 0.8),
            None => {}
        }
    }

    fn tick(&mut self, input: &Input) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.track.is_empty() {
            self.music(roster::MENU_MUSIC);
        }
        match self.page {
            Page::Battle => return self.battle(input),
            Page::Select => {
                for p in &mut self.fight.players {
                    p.frame = p.frame.wrapping_add(1);
                }
                for &(player, key) in &input.keys {
                    if self.page == Page::Select {
                        self.select(player, key);
                    }
                }
                return;
            }
            _ => {}
        }
        let Some(&(_, key)) = input.keys.first() else { return };
        match (self.page, key) {
            (Page::Title, Key::Back) => sdk::exit(""),
            (Page::Title, Key::Up | Key::Down | Key::Left | Key::Right) => self.mode ^= 1,
            (Page::Title, _) => self.go(Page::Select),
            (_, Key::Back) => self.go(Page::Select),
            (_, Key::Up | Key::Left) => self.arena = cycle(self.arena, false, ARENAS.len()),
            (_, Key::Down | Key::Right) => self.arena = cycle(self.arena, true, ARENAS.len()),
            _ => self.go(Page::Battle),
        }
        play(roster::SELECT, 0.5);
    }

    fn draw(&mut self, size: [f32; 2]) -> Result<()> {
        let aspect = (size[0] / size[1].max(1.)).max(0.2);
        let ids = self.picks.map(|p| p.0);
        match self.page {
            Page::Title | Page::Arena => self.view.tour(self.arena, self.ticks)?,
            page => self.view.fight(&self.fight, self.arena, ids, aspect, page == Page::Select)?,
        }
        let mut c = Canvas::new(size, self.touch);
        match self.page {
            Page::Title => {
                c.rect([-2000., -2000., 5000., 5000.], [0, 0, 0, 110]);
                c.part(TITLE, [240., 90., 480., 226.8], [0., 0.125, 1., 0.755], WHITE);
                for (i, name) in MODES.iter().enumerate() {
                    let y = 400. + 46. * i as f32;
                    c.rect([330., y - 19., 300., 38.], if i == self.mode { RED } else { SHADE });
                    c.text([480., y], 20., name, WHITE, Align::Center);
                }
                c.footer("UP / DOWN: CHOOSE     ENTER: SELECT     ESC: QUIT");
            }
            Page::Select => {
                c.header("CHOOSE YOUR FIGHTER AND WEAPON");
                // Between the two halves of an on-screen pad.
                for (i, x) in [366., 594.].into_iter().enumerate() {
                    let (id, weapon) = self.picks[i];
                    let f = &FIGHTERS[id];
                    let color = if self.ready[i] { GOLD } else { WHITE };
                    c.rect([x - 110., 396., 220., 96.], SHADE);
                    if let Some(n) = f.portrait {
                        c.image(u32::from(n) + 1, [x - 64., 326., 128., 64.], WHITE);
                    }
                    let who = if i == 1 && self.mode == 0 { "CPU".to_owned() } else { format!("PLAYER {}", i + 1) };
                    let who = if self.ready[i] { who + "   READY" } else { who };
                    c.text([x, 411.], 14., &who, color, Align::Center);
                    c.text([x, 433.], 18., &format!("<  {}  >", f.name), color, Align::Center);
                    c.text([x, 454.], 13., f.outfit, WHITE, Align::Center);
                    c.text([x, 476.], 17., WEAPONS[weapon].name, color, Align::Center);
                }
                c.footer("LEFT / RIGHT: FIGHTER     UP / DOWN: WEAPON     ATTACK: READY     ESC: BACK");
            }
            Page::Arena => {
                c.header("CHOOSE THE ARENA");
                c.rect([250., 420., 460., 46.], SHADE);
                c.text([480., 443.], 24., &format!("<  {}  >", ARENAS[self.arena].name), GOLD, Align::Center);
                c.footer("LEFT / RIGHT: ARENA     ENTER: FIGHT     ESC: BACK");
            }
            Page::Battle => self.hud(&mut c),
        }
        sdk::draw(c.list);
        Ok(())
    }

    fn hud(&self, c: &mut Canvas) {
        let f = &self.fight;
        for (i, p) in f.players.iter().enumerate() {
            let (edge, align, way) = if i == 0 { (40., Align::Left, 1.) } else { (920., Align::Right, -1.) };
            c.rect([if i == 0 { 28. } else { 602. }, 20., 330., 66.], SHADE);
            c.text([edge, 36.], 18., FIGHTERS[self.picks[i].0].name, WHITE, align);
            c.text([edge, 56.], 13., &format!("{}  {}", WEAPONS[p.weapon].name, STANCES[p.stance]), WHITE, align);
            let mut marks = |y: f32, count: u8, on: u8, color| {
                for n in 0..count {
                    let x = edge + way * (6. + 20. * f32::from(n)) - 6.;
                    c.rect([x, y, 12., 10.], if n < on { color } else { [70, 70, 80, 255] });
                }
            };
            marks(68., GOAL, f.wins[i], GOLD);
            if p.wounds > 0 {
                let state = if p.dead() { "FALLEN" } else { "WOUNDED" };
                c.text([edge + way * 90., 73.], 13., state, RED, align);
            }
        }
        let dead = f.players.map(|p| p.wounds >= DEADLY);
        let line = match f.phase {
            Phase::Ready(n) if n > 25 => "READY".to_owned(),
            Phase::Ready(_) => "DUEL".to_owned(),
            Phase::Over(0..80) => String::new(),
            Phase::Over(_) if dead == [true; 2] => "BOTH FALL".to_owned(),
            Phase::Over(_) if let Some(w) = f.winner() => format!("{} WINS", FIGHTERS[self.picks[w].0].name),
            _ => String::new(),
        };
        if self.paused {
            c.rect([-2000., -2000., 5000., 5000.], [0, 0, 0, 150]);
            c.text([480., 130.], 44., "PAUSED", WHITE, Align::Center);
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
            let (lines, size) = if self.touch { (touch, 15.) } else { (keys, 18.) };
            for (i, line) in lines.iter().enumerate() {
                c.text([480., 205. + 34. * i as f32], size, line, WHITE, Align::Center);
            }
        } else if !line.is_empty() {
            c.text([482., 182.], 52., &line, [0, 0, 0, 220], Align::Center);
            c.text([480., 180.], 52., &line, RED, Align::Center);
            if f.winner().is_some() {
                c.footer("ENTER: AGAIN     ESC: CHOOSE FIGHTERS");
            }
        }
    }
}

/// A 960 x 540 page in the middle of the window.
struct Canvas {
    touch: bool,
    scale: f32,
    corner: [f32; 2],
    list: Vec<Draw>,
}

impl Canvas {
    fn new([w, h]: [f32; 2], touch: bool) -> Self {
        let scale = (w / 960.).min(h / 540.);
        Self { touch, scale, corner: [(w - 960. * scale) * 0.5, (h - 540. * scale) * 0.5], list: vec![] }
    }
    fn at(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let s = self.scale;
        [self.corner[0] + x * s, self.corner[1] + y * s, w * s, h * s]
    }
    fn rect(&mut self, at: [f32; 4], color: [u8; 4]) {
        self.list.push(Draw::Rect { at: self.at(at), round: 0., color });
    }
    fn image(&mut self, texture: u32, at: [f32; 4], tint: [u8; 4]) {
        self.part(texture, at, [0., 0., 1., 1.], tint);
    }
    fn part(&mut self, texture: u32, at: [f32; 4], from: [f32; 4], tint: [u8; 4]) {
        self.list.push(Draw::Image { texture, at: self.at(at), from, tint });
    }
    fn text(&mut self, [x, y]: [f32; 2], size: f32, text: &str, color: [u8; 4], align: Align) {
        let [x, y, size, _] = self.at([x, y, size, 0.]);
        self.list.push(Draw::Text {
            text: text.to_owned(),
            at: [x, y],
            size,
            align,
            row: Row::Middle,
            mono: true,
            color,
        });
    }
    fn header(&mut self, text: &str) {
        self.rect([-2000., 0., 5000., 52.], SHADE);
        self.text([480., 26.], 24., text, WHITE, Align::Center);
    }
    fn footer(&mut self, text: &str) {
        self.rect([-2000., 502., 5000., 38.], SHADE);
        let text = if self.touch { text.replace("ENTER", "START").replace("ESC", "SELECT") } else { text.to_owned() };
        self.text([480., 521.], if self.touch { 11. } else { 14. }, &text, WHITE, Align::Center);
    }
}

struct App(Option<Duel>);

fn fail<T>(e: anyhow::Error) -> Option<T> {
    sdk::exit(&format!("Bushido Blade 2: {e:#}"));
    None
}

impl Game for App {
    fn new() -> Self {
        Self(Duel::open().map_or_else(fail, Some))
    }
    fn tick(&mut self, input: &Input) {
        if let Some(g) = &mut self.0 {
            g.tick(input);
        }
    }
    fn draw(&mut self, size: [f32; 2]) {
        if let Some(Err(e)) = self.0.as_mut().map(|g| g.draw(size)) {
            self.0 = fail(e);
        }
    }
}
sdk::game!(App);

#[cfg(test)]
mod tests;

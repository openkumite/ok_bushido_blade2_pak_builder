//! Local duels with the fighters, weapons, arenas and sounds of the player's own Bushido Blade 2 disc.
mod fight;
pub mod guest;
pub mod model;
mod party;
#[allow(dead_code)]
pub mod roster;
mod ui;
mod view;

use anyhow::{Context, Result, ensure};
use fight::{Event, Fight, Phase};
use kumite_sdk::{self as sdk, Game, Input, Key, MusicFile, SoundFile, TouchButton, TouchPlace, scene};
use party::{News, Party, Rule, Way};
use roster::{ARENAS, FIGHTERS, MODES};

fn read(file: &str) -> Result<Vec<u8>> {
    sdk::file(&format!("assets/{file}")).with_context(|| format!("missing {file}"))
}
pub fn png(bytes: &[u8]) -> Result<image::RgbaImage> {
    Ok(image::load_from_memory_with_format(bytes, image::ImageFormat::Png)?.into_rgba8())
}
fn texture(id: u32, file: &str, whole: bool) -> Result<()> {
    let mut im = png(&read(file)?)?;
    // The disc's pure black is see-through, but these pictures are whole: the title's letters are black ink.
    if whole {
        im.pixels_mut().for_each(|p| p.0[3] = 255);
    }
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
fn cycle(i: usize, by: isize, count: usize) -> usize {
    (i as isize + by).rem_euclid(count as isize) as usize
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Title,
    Menu,
    /// The setup, the room and the choices.
    Party,
    Battle,
}

struct Duel {
    view: view::View,
    page: Page,
    /// Index of `MODES`.
    mode: usize,
    party: Party,
    fight: Fight,
    paused: bool,
    ticks: u32,
    track: &'static str,
    /// Two on one keyboard.
    shared: bool,
    /// Played on a screen: the hints name its buttons, not keys.
    touch: bool,
}

impl Duel {
    fn open() -> Result<Self> {
        texture(ui::TITLE, roster::TITLE, true)?;
        for n in FIGHTERS.iter().filter_map(|f| f.portrait) {
            texture(u32::from(n) + 1, &roster::portrait(n), true)?;
        }
        for (id, file) in ui::pictures() {
            texture(id, file, false)?;
        }
        sdk::touch_pad(touch_buttons());
        sdk::touch_menu(false);
        Ok(Self {
            view: Default::default(),
            page: Page::Title,
            mode: 0,
            party: Party::new(),
            fight: Fight::new(&[0; 2], false, ARENAS[0].radius, 1, 0),
            paused: false,
            ticks: 0,
            track: "",
            shared: false,
            touch: sdk::preferences().touch,
        })
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.paused = false;
        sdk::release_keys();
        self.party.settle();
        sdk::duck(false);
        let track = roster::MUSIC[self.party.arena() % roster::MUSIC.len()];
        self.music(if page == Page::Battle { track } else { roster::MENU_MUSIC });
        if page != Page::Battle {
            scene::show(None);
        }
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

    fn begin(&mut self) {
        let s = self.party.setup;
        let weapons: Vec<_> = self.party.picks[..s.fighters].iter().map(|p| p.weapon).collect();
        let radius = ARENAS[self.party.arena()].radius;
        self.fight = Fight::new(&weapons, s.rule == Rule::Teams, radius, s.humans, s.seed);
        self.go(Page::Battle);
    }

    fn menu(&mut self, input: &Input) {
        let Some(&(_, key)) = input.keys.first() else { return };
        play(roster::SELECT, 0.5);
        match (self.page, key) {
            (Page::Title, Key::Back) => sdk::exit(""),
            (Page::Title, _) => self.go(Page::Menu),
            (_, Key::Back) => self.go(Page::Title),
            (_, Key::Up | Key::Left) => self.mode = cycle(self.mode, -1, MODES.len()),
            (_, Key::Down | Key::Right) => self.mode = cycle(self.mode, 1, MODES.len()),
            _ => {
                match self.mode {
                    0 => self.party.duel(1),
                    1 => self.party.duel(2),
                    2 => self.party.open(Way::Here),
                    _ => self.party.open(Way::Host),
                }
                self.go(Page::Party);
            }
        }
    }

    fn battle(&mut self, input: &Input) {
        let online = self.party.online();
        if !online && input.keys.iter().any(|k| k.1 == Key::Back) {
            self.party.select();
            return self.go(Page::Party);
        }
        let over = self.fight.winner().is_some() && matches!(self.fight.phase, Phase::Over(150..));
        let state = (self.fight.hash(), over);
        if self.paused {
            if input.keys.iter().any(|k| k.1 == Key::Start) {
                self.paused = false;
                sdk::duck(false);
            }
            return;
        }
        let turn = self.party.turn(input, state);
        if self.party.phase == party::Phase::Setup {
            // The room is gone.
            return self.go(Page::Party);
        }
        let Some(turn) = turn else { return };
        if turn.again {
            self.party.again();
            return self.begin();
        }
        if turn.pause || (input.blurred && !online) {
            self.paused = true;
            return sdk::duck(true);
        }
        match self.fight.tick(&turn.pads) {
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
            Page::Title | Page::Menu => self.menu(input),
            Page::Party => match self.party.tick(input) {
                News::None => {}
                News::Click => play(roster::SELECT, 0.5),
                News::Begin => self.begin(),
                News::Leave => {
                    self.party.close("");
                    self.go(Page::Menu);
                }
            },
            Page::Battle => self.battle(input),
        }
        let choosing = self.page == Page::Party && self.party.phase != party::Phase::Setup;
        let several = !self.party.online() && self.party.setup.humans > 1;
        let shared = several && (choosing || self.page == Page::Battle);
        if shared != self.shared {
            self.shared = shared;
            sdk::share_keyboard(shared);
        }
    }

    fn draw(&mut self, size: [f32; 2]) -> Result<()> {
        let aspect = (size[0] / size[1].max(1.)).max(0.2);
        let scene = if self.page == Page::Battle {
            let ids = self.party.picks.map(|p| p.id);
            Some(self.view.fight(&self.fight, self.party.arena(), &ids, aspect)?)
        } else {
            None
        };
        sdk::draw(ui::draw(self, scene.as_ref(), size));
        Ok(())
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
#[cfg(feature = "game")]
sdk::game!(App);

#[cfg(test)]
mod tests;

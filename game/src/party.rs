//! From the setup to the end of a match, for up to four, on this device or in a room. Only the setup is one's own: the
//! choices and the fight are played from the pads that every computer has got, so all of them see the same.
use crate::{
    cycle,
    roster::{FIGHTERS, GRID, MAPS, OTHERS, STORY, WEAPONS},
};
use kumite_sdk::{self as sdk, Input, Key, Room, button::*};
use serde::{Deserialize, Serialize};

/// What a room carries of a pad: directions, attacks and START, which is the step during a fight.
const CARRIED: u16 = 0x1ff;
pub const STEPS: u16 = SHOULDERS[0] | SHOULDERS[1] | TAG;
const CONFIRM: u16 = START | ATTACKS[0];
const OTHER: u16 = ATTACKS[1];
const SAVE: &str = "multiplayer";
/// Ticks in which a second press of SELECT leaves a match in a room.
const LEAVE: u8 = 150;

/// Fighter and weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub id: usize,
    pub weapon: usize,
}
const PICKS: [Pick; 4] =
    [Pick { id: 2, weapon: 0 }, Pick { id: 17, weapon: 0 }, Pick { id: 4, weapon: 2 }, Pick { id: 13, weapon: 5 }];

/// Where a fighter's name is: its column and row. Those without a place are the row below.
pub fn cell(id: usize) -> (usize, usize) {
    let at = |id: usize| GRID.iter().enumerate().find_map(|(c, g)| Some((c, g.iter().position(|n| n.id == id)?)));
    let first = |id: usize| at(id).or_else(|| at(id.checked_sub(1)?));
    if OTHERS.contains(&id) { ((id - OTHERS.start) % GRID.len(), GRID[0].len()) } else { first(id).unwrap_or((0, 0)) }
}
/// The same character in other clothes.
fn outfit(id: usize) -> usize {
    let same = |other: usize| FIGHTERS.get(other).is_some_and(|f| f.name == FIGHTERS[id].name);
    if OTHERS.contains(&id) {
        id
    } else if same(id + 1) {
        id + 1
    } else if id > 0 && same(id - 1) {
        id - 1
    } else {
        id
    }
}
fn moved(id: usize, across: isize, down: isize) -> usize {
    let (column, row) = cell(id);
    if row == GRID[0].len() && down == 0 {
        return OTHERS.start + cycle(id - OTHERS.start, across, OTHERS.len());
    }
    let (column, row) = (cycle(column, across, GRID.len()), cycle(row, down, GRID[0].len() + 1));
    GRID[column].get(row).map_or(OTHERS.start + column, |n| n.id)
}

/// A place on the maps: which one, and which of its six names.
pub type Spot = (usize, usize);
pub const SHEETS: usize = MAPS.len() + STORY.len().div_ceil(6);
/// The arenas of a map.
pub fn places(map: usize) -> Vec<usize> {
    match MAPS.get(map) {
        Some(m) => m.iter().map(|c| c.id).collect(),
        None => STORY.chunks(6).nth(map - MAPS.len()).unwrap_or_default().to_vec(),
    }
}
fn travel((map, name): Spot, across: isize, down: isize) -> Spot {
    let (column, row) = (name as isize / 3 + across, cycle(name % 3, down, 3));
    let map = cycle(map, column.div_euclid(2), SHEETS);
    let most = places(map).len() - 1;
    let name = column.rem_euclid(2) as usize * 3 + row;
    (map, if name <= most { name } else { row.min(most) })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    Free,
    Teams,
    Duel,
}
impl Rule {
    const ALL: [Self; 3] = [Self::Free, Self::Teams, Self::Duel];
    pub fn label(self) -> &'static str {
        ["Free for all", "2 vs 2", "1 vs 1"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Here,
    Host,
    Join,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Way,
    Rule,
    Fighters,
    Players,
    Code,
    Server,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Setup,
    Waiting,
    Fighter,
    Weapon,
    Stage,
    Battle,
}

/// What the host sends to the others.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub rule: Rule,
    pub fighters: usize,
    pub humans: usize,
    pub seed: u32,
}
impl Setup {
    fn valid(&self) -> bool {
        let fighters = match self.rule {
            Rule::Free => 3..=4,
            Rule::Teams => 4..=4,
            Rule::Duel => 2..=2,
        };
        fighters.contains(&self.fighters) && (1..=self.fighters).contains(&self.humans)
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    code: [u8; 5],
    server: [u8; 17],
    url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum News {
    None,
    /// Something was moved or chosen.
    Click,
    /// Everybody has chosen.
    Begin,
    /// Back to the menu.
    Leave,
}

/// What a tick of the fight gets.
pub struct Turn {
    pub pads: [u16; 4],
    /// After the match: once more.
    pub again: bool,
    pub pause: bool,
}

pub struct Party {
    pub phase: Phase,
    pub row: usize,
    pub way: Way,
    pub setup: Setup,
    pub code: [u8; 5],
    /// The server's address and its port, a digit each, unless a name was typed.
    server: [u8; 17],
    url: String,
    /// The digit being changed.
    pub digit: Option<usize>,
    pub picks: [Pick; 4],
    pub ready: [bool; 4],
    pub spot: Spot,
    /// Without a setup page: against the computer, or two on this device.
    pub plain: bool,
    pub connected: u8,
    pub seat: usize,
    pub note: String,
    last: [u16; 4],
    /// Ticks without the others' pads, and those left for a second press of SELECT.
    pub stalled: u16,
    pub leaving: u8,
    /// Ticks in which the START that began the match does not pause it.
    fresh: u8,
}

/// A pad as a room carries it: in a fight START is the step.
fn carried(pad: u16, fight: bool) -> u16 {
    let pad = if fight { pad & !START | if pad & STEPS != 0 { START } else { 0 } } else { pad };
    pad & CARRIED
}

impl Party {
    pub fn new() -> Self {
        let mut p = Self {
            phase: Phase::Setup,
            row: 0,
            way: Way::Here,
            setup: Setup { rule: Rule::Free, fighters: 4, humans: 1, seed: 0 },
            code: [0; 5],
            server: [1, 2, 7, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 3, 5, 3, 6],
            url: String::new(),
            digit: None,
            picks: PICKS,
            ready: [false; 4],
            spot: (0, 0),
            plain: false,
            connected: 0,
            seat: 0,
            note: String::new(),
            last: [!0; 4],
            stalled: 0,
            leaving: 0,
            fresh: 0,
        };
        if let Some(s) = sdk::saved(SAVE).and_then(|s| serde_json::from_slice::<Saved>(&s).ok())
            && s.code.iter().chain(&s.server).all(|d| *d < 10)
        {
            (p.code, p.server, p.url) = (s.code, s.server, s.url);
        }
        p
    }
    pub fn online(&self) -> bool {
        self.way != Way::Here
    }
    pub fn rows(&self) -> &'static [Row] {
        match self.way {
            Way::Here => &[Row::Rule, Row::Fighters, Row::Players, Row::Play],
            Way::Host => &[Row::Way, Row::Rule, Row::Fighters, Row::Players, Row::Code, Row::Server, Row::Play],
            // The rest is the host's to say.
            Way::Join => &[Row::Way, Row::Players, Row::Code, Row::Server, Row::Play],
        }
    }
    pub fn code(&self) -> String {
        self.code.iter().map(|d| char::from(b'0' + d)).collect()
    }
    /// The address as it is shown, and where in it digit `n` is.
    pub fn server(&self) -> String {
        if !self.url.is_empty() {
            return self.url.clone();
        }
        let digits: Vec<_> = self.server.iter().map(|d| char::from(b'0' + d)).collect();
        let part = |a: usize, b: usize| digits[a..b].iter().collect::<String>();
        format!("{}.{}.{}.{}:{}", part(0, 3), part(3, 6), part(6, 9), part(9, 12), part(12, 17))
    }
    pub fn caret(&self) -> Option<usize> {
        match self.rows()[self.row] {
            Row::Code => self.digit,
            Row::Server if self.url.is_empty() => self.digit.map(|n| n + (n / 3).min(4)),
            _ => None,
        }
    }
    fn address(&self) -> Option<String> {
        if !self.url.is_empty() {
            let named = self.url.contains("://");
            return Some(if named { self.url.clone() } else { format!("ws://{}", self.url) });
        }
        let number = |d: &[u8]| d.iter().fold(0u32, |n, d| n * 10 + u32::from(*d));
        let (host, port) = self.server.split_at(12);
        let host: Vec<_> = host.chunks(3).map(number).collect();
        let port = number(port);
        let good = host.iter().all(|&n| n < 256) && (1..65536).contains(&port);
        good.then(|| format!("ws://{}.{}.{}.{}:{port}", host[0], host[1], host[2], host[3]))
    }
    fn keep(&self) {
        let saved = Saved { code: self.code, server: self.server, url: self.url.clone() };
        if let Ok(data) = serde_json::to_vec(&saved) {
            sdk::save(SAVE, &data);
        }
    }
    /// The setup as a line of the menu asks for it.
    pub fn open(&mut self, way: Way) {
        self.close("");
        self.plain = false;
        self.setup = Setup { rule: Rule::Free, fighters: 4, humans: 1, seed: 0 };
        self.way = way;
        self.row = 0;
        self.renew();
    }
    /// A duel without a setup.
    pub fn duel(&mut self, humans: usize) {
        self.close("");
        self.plain = true;
        self.way = Way::Here;
        self.setup = Setup { rule: Rule::Duel, fighters: 2, humans, seed: sdk::random() as u32 };
        self.select();
    }
    /// Back to the setup, out of a room.
    pub fn close(&mut self, note: &str) {
        if self.online() && self.phase != Phase::Setup {
            sdk::room_leave();
        }
        self.phase = Phase::Setup;
        self.note = note.into();
        self.edit(None);
        self.settle();
    }
    /// Nothing that is held now counts as a press.
    pub fn settle(&mut self) {
        self.last = [!0; 4];
        self.stalled = 0;
        self.leaving = 0;
    }
    fn edit(&mut self, digit: Option<usize>) {
        self.digit = digit;
        sdk::typing(digit.is_some() && self.rows()[self.row] == Row::Server);
    }
    /// The choice of fighters, then of weapons and of the place.
    pub fn select(&mut self) {
        self.phase = Phase::Fighter;
        self.waited();
        // More than one computer's fighter: they come as they like.
        for n in self.setup.humans..self.setup.fighters {
            if !self.picks_for_cpu() {
                self.picks[n] = Pick { id: self.roll(OTHERS.start), weapon: self.roll(WEAPONS.len()) };
            }
        }
    }
    fn roll(&mut self, len: usize) -> usize {
        self.setup.seed = self.setup.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.setup.seed >> 16) as usize % len
    }
    /// In a duel the player chooses for the computer too.
    fn picks_for_cpu(&self) -> bool {
        self.setup.humans == 1 && self.setup.fighters == 2
    }
    fn waited(&mut self) {
        let cpu = self.picks_for_cpu();
        self.ready = std::array::from_fn(|i| i >= self.setup.humans && !(cpu && i == 1));
        self.settle();
    }
    fn change(&mut self, by: isize) {
        let row = self.rows()[self.row];
        let s = &mut self.setup;
        match row {
            Row::Way => {
                self.way = if self.way == Way::Host { Way::Join } else { Way::Host };
                self.renew();
            }
            Row::Rule => {
                let rules = if self.way == Way::Here { 2 } else { 3 };
                s.rule = Rule::ALL[cycle(s.rule as usize, by, rules)];
                s.fighters = if s.rule == Rule::Duel { 2 } else { 4 };
            }
            Row::Fighters if s.rule == Rule::Free => s.fighters = 7 - s.fighters,
            Row::Players => {
                let (least, most) = self.seats();
                let s = &mut self.setup;
                s.humans = least + cycle(s.humans - least, by, most - least + 1);
            }
            _ => {}
        }
        self.fit();
    }
    /// After another way to play: a host's room gets a code.
    fn renew(&mut self) {
        if self.way == Way::Host {
            let mut n = sdk::random();
            for d in &mut self.code {
                (*d, n) = ((n % 10) as u8, n / 10);
            }
        }
        self.fit();
    }
    fn fit(&mut self) {
        let (least, most) = self.seats();
        self.setup.humans = self.setup.humans.clamp(least, most);
    }
    /// The fewest and the most people.
    fn seats(&self) -> (usize, usize) {
        match self.way {
            Way::Here => (1, self.setup.fighters),
            Way::Host => (2, self.setup.fighters),
            Way::Join => (2, 4),
        }
    }
    fn setting(&mut self, pressed: u16, input: &Input) -> News {
        let row = self.rows()[self.row];
        let across = isize::from(pressed & RIGHT != 0) - isize::from(pressed & LEFT != 0);
        let down = isize::from(pressed & DOWN != 0) - isize::from(pressed & UP != 0);
        let back = input.keys.iter().any(|k| k.1 == Key::Back);
        if let Some(n) = self.digit {
            for c in input.text.chars().filter(|_| row == Row::Server) {
                if c == '\u{8}' {
                    self.url.pop();
                } else if c.is_ascii_graphic() && self.url.len() < 100 {
                    self.url.push(c);
                }
            }
            let digits = if row == Row::Code { &mut self.code[..] } else { &mut self.server[..] };
            if down != 0 {
                // Up counts up. A digit takes the place of a typed name.
                digits[n] = cycle(digits[n].into(), -down, 10) as u8;
                if row == Row::Server {
                    self.url.clear();
                }
            }
            let next = cycle(n, across, digits.len());
            let done = back || pressed & CONFIRM != 0 || input.keys.iter().any(|k| k.1 == Key::Start);
            self.edit((!done).then_some(next));
            return News::None;
        }
        if back {
            return News::Leave;
        }
        if down != 0 {
            self.row = cycle(self.row, down, self.rows().len());
        } else if across != 0 {
            self.change(across);
        } else if pressed & CONFIRM != 0 {
            match row {
                Row::Code | Row::Server => self.edit(Some(0)),
                Row::Play => return self.play(),
                _ => self.change(1),
            }
        }
        News::None
    }
    fn play(&mut self) -> News {
        self.note.clear();
        self.setup.seed = sdk::random() as u32;
        self.seat = 0;
        if !self.online() {
            self.select();
            return News::None;
        }
        let Some(address) = self.address() else {
            self.note = "This is no server address".into();
            return News::None;
        };
        self.keep();
        let setup = serde_json::to_string(&self.setup).unwrap_or_default();
        let people = self.setup.humans as u8;
        if sdk::room_open(self.way == Way::Host, &self.code(), Some(&address), people, &setup) {
            self.connected = 0;
            self.phase = Phase::Waiting;
        } else {
            self.note = "The room cannot be opened".into();
        }
        News::None
    }
    /// Whose choice a player's pad changes now.
    fn choice(&self, player: usize) -> usize {
        if player == 0 && self.ready[0] && self.picks_for_cpu() { 1 } else { player }
    }
    /// Who has yet to choose, with a pad.
    pub fn choosing(&self) -> Vec<usize> {
        (0..self.setup.humans).map(|i| self.choice(i)).filter(|&i| !self.ready[i]).collect()
    }
    fn pick(&mut self, pressed: [u16; 4]) -> News {
        for (i, press) in pressed.into_iter().enumerate().take(self.setup.humans) {
            let (across, down) = ways(press);
            let k = self.choice(i);
            if self.ready[k] {
                self.ready[k] = press & OTHER == 0;
                continue;
            }
            let p = &mut self.picks[k];
            if self.phase == Phase::Weapon {
                p.weapon = cycle(p.weapon, if across == 0 { down } else { across }, WEAPONS.len());
            } else if press & OTHER != 0 {
                p.id = outfit(p.id);
            } else if (across, down) != (0, 0) {
                p.id = moved(p.id, across, down);
            }
            self.ready[k] = press & CONFIRM != 0;
        }
        if self.ready.iter().all(|r| *r) {
            self.phase = if self.phase == Phase::Fighter { Phase::Weapon } else { Phase::Stage };
            self.waited();
        }
        News::None
    }
    /// The first player, in a room its host, chooses the place.
    fn place(&mut self, press: u16) -> News {
        let (across, down) = ways(press);
        self.spot = travel(self.spot, across, down);
        if press & CONFIRM == 0 {
            return News::None;
        }
        self.phase = Phase::Battle;
        self.settle();
        self.fresh = 15;
        News::Begin
    }
    pub fn arena(&self) -> usize {
        places(self.spot.0).get(self.spot.1).copied().unwrap_or(0)
    }
    /// The next match with the same choices.
    pub fn again(&mut self) {
        self.roll(1);
        self.settle();
        self.fresh = 15;
    }
    /// The pads all have got, for this tick; `None` while there are none.
    fn shared(&mut self, own: [u16; 4], hash: u32) -> Option<[u16; 4]> {
        if !self.online() || self.phase == Phase::Setup {
            return Some(own);
        }
        match sdk::room() {
            Room::Failed(why) => {
                self.close(&why);
                None
            }
            Room::Waiting { connected } => {
                self.connected = connected;
                None
            }
            Room::Playing { seat, setup } if self.phase == Phase::Waiting => {
                match serde_json::from_str::<Setup>(&setup) {
                    Ok(s) if s.valid() && usize::from(seat) < s.humans => {
                        self.setup = s;
                        self.seat = seat.into();
                        (self.picks, self.spot) = (PICKS, (0, 0));
                        self.select();
                    }
                    _ => self.close("The host's match is not valid"),
                }
                None
            }
            Room::Playing { .. } => {
                let pads = sdk::room_advance(own[0], hash);
                self.stalled = if pads.is_some() { 0 } else { self.stalled.saturating_add(1) };
                pads
            }
        }
    }
    /// The state all must have alike, `fight` being the match's.
    fn hash(&self, fight: Option<u32>) -> u32 {
        let picks = self.picks.iter().zip(&self.ready).fold(self.setup.seed, |h, (p, r)| {
            (h ^ (p.id * 16 + p.weapon * 2 + usize::from(*r)) as u32).wrapping_mul(16777619)
        });
        picks ^ self.phase as u32 ^ (self.spot.0 * 80 + self.spot.1 * 8) as u32 ^ fight.unwrap_or(0)
    }
    /// A tick of the pages before the match.
    pub fn tick(&mut self, input: &Input) -> News {
        let own = input.pads.map(|p| carried(p, false));
        if self.phase != Phase::Setup && input.keys.iter().any(|k| k.1 == Key::Back) {
            match self.phase {
                Phase::Weapon if !self.online() => self.phase = Phase::Fighter,
                Phase::Stage if !self.online() => self.phase = Phase::Weapon,
                _ if self.plain => return News::Leave,
                _ => {
                    self.close("");
                    return News::Click;
                }
            }
            self.waited();
            return News::Click;
        }
        let Some(pads) = self.shared(own, self.hash(None)) else { return News::None };
        let pressed: [u16; 4] = std::array::from_fn(|i| pads[i] & !self.last[i]);
        self.last = pads;
        let news = match self.phase {
            Phase::Setup => self.setting(pressed[0], input),
            Phase::Fighter | Phase::Weapon => self.pick(pressed),
            Phase::Stage => self.place(pressed[0]),
            Phase::Waiting | Phase::Battle => News::None,
        };
        if news == News::None && pressed.iter().any(|p| *p != 0) { News::Click } else { news }
    }
    /// What the fight gets in a tick, or nothing while the others' pads are on their way. In a room nobody can stop it:
    /// SELECT twice leaves. `fight`: its state, and whether the match is over.
    pub fn turn(&mut self, input: &Input, (hash, over): (u32, bool)) -> Option<Turn> {
        self.fresh = self.fresh.saturating_sub(1);
        if self.online() {
            self.leaving = self.leaving.saturating_sub(1);
            if input.keys.iter().any(|k| k.1 == Key::Back) {
                if self.leaving > 0 {
                    self.close("");
                    return None;
                }
                self.leaving = LEAVE;
            }
        }
        let own = if self.online() { input.pads.map(|p| carried(p, !over)) } else { input.pads };
        let mut pads = self.shared(own, self.hash(Some(hash)))?;
        let pressed = (0..4).fold(0, |all, i| all | pads[i] & !self.last[i]);
        self.last = pads;
        if self.online() {
            for p in &mut pads {
                *p = *p & !START | if *p & START != 0 && !over { TAG } else { 0 };
            }
        }
        let start = !self.online() && self.fresh == 0 && input.keys.iter().any(|k| k.1 == Key::Start);
        let again = over && self.fresh == 0 && pressed & CONFIRM != 0;
        Some(Turn { pads, again, pause: !over && start })
    }
}

/// The directions of a press: to the right and down.
fn ways(press: u16) -> (isize, isize) {
    let axis = |plus, minus| isize::from(press & plus != 0) - isize::from(press & minus != 0);
    (axis(RIGHT, LEFT), axis(DOWN, UP))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const WAYS: [(isize, isize); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

    /// All that can be reached from a start.
    fn reached<T: Copy + Ord>(start: T, next: impl Fn(T) -> Vec<T>) -> BTreeSet<T> {
        let (mut met, mut todo) = (BTreeSet::from([start]), vec![start]);
        while let Some(at) = todo.pop() {
            todo.extend(next(at).into_iter().filter(|n| met.insert(*n)));
        }
        met
    }

    #[test]
    fn every_fighter_and_arena_can_be_chosen() {
        let fighters =
            reached(PICKS[0].id, |id| WAYS.iter().map(|w| moved(id, w.0, w.1)).chain([outfit(id)]).collect());
        assert_eq!(fighters, (0..FIGHTERS.len()).collect());
        let spots = reached((0, 0), |s: Spot| WAYS.iter().map(|w| travel(s, w.0, w.1)).collect());
        let arenas: Vec<_> = spots.iter().map(|s| places(s.0)[s.1]).collect();
        assert_eq!(arenas.len(), crate::ARENAS.len(), "each once");
        assert_eq!(arenas.into_iter().collect::<BTreeSet<_>>(), (0..crate::ARENAS.len()).collect());
    }

    #[test]
    fn a_name_belongs_to_its_fighter() {
        for (c, column) in GRID.iter().enumerate() {
            for (r, n) in column.iter().enumerate() {
                assert_eq!(cell(n.id), (c, r));
                assert_eq!(cell(outfit(n.id)), (c, r));
                assert_eq!(outfit(outfit(n.id)), n.id);
            }
        }
    }

    #[test]
    fn a_step_goes_through_a_room_as_start() {
        assert_eq!(carried(TAG | LEFT | START, true), START | LEFT);
        assert_eq!(carried(START | LEFT, true), LEFT);
        assert_eq!(carried(START, false), START);
        let setup = |rule, fighters, humans| Setup { rule, fighters, humans, seed: 0 }.valid();
        assert!(setup(Rule::Teams, 4, 2) && setup(Rule::Duel, 2, 2) && setup(Rule::Free, 3, 3));
        assert!(!setup(Rule::Teams, 3, 2) && !setup(Rule::Duel, 4, 2) && !setup(Rule::Free, 4, 5));
    }
}

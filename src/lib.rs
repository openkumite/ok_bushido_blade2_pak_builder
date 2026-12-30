//! The command line and OpenKumite's WASI builder share this conversion.
use anyhow::{Result, ensure};
use ok_bushido_blade2_converter::{Wanted, pack};
use ok_converter_common::{disc::Disc, io::DiscFile};
use ok_pak_common::builder::{Game, Input, InputKind, Job, NOTE, Out, Pak, PakBuilder, Part, Sources, Vfs};
use std::collections::BTreeSet;

#[path = "../game/src/roster.rs"]
pub mod roster;
mod sheets;
use roster::{ARENAS, FIGHTERS, WEAPONS};

const LOGIC: &[u8] = include_bytes!("../logic/bushido_blade2.wasm");
const MUSIC: &str = "music";

pub const GAME: Game = Game {
    id: "bushido_blade2",
    name: "Bushido Blade 2",
    version: env!("CARGO_PKG_VERSION"),
    data: 3,
    stage: Some("ALPHA"),
    inputs: &[Input {
        id: "bushido_blade2",
        name: "Bushido Blade 2",
        about: "PlayStation, USA (SLUS-00663). Versus CPU, and up to four players on one device or online.",
        choose: "Choose a CUE with its BIN, a CHD, or a ZIP or 7z of the disc. ISO images have no music.",
        required: true,
        kind: InputKind::Image,
        types: &[],
        bytes: 190_000_000,
        optional: &[Part { id: MUSIC, name: "Music", bytes: 169_300_000 }],
    }],
};

/// Every file the game reads.
pub fn files(music: bool) -> BTreeSet<String> {
    let mut list: BTreeSet<String> = (0..FIGHTERS.len()).map(roster::model).collect();
    list.extend((0..ARENAS.len()).map(roster::place));
    list.extend(FIGHTERS.iter().filter_map(|f| f.portrait).map(roster::portrait));
    list.extend(WEAPONS.iter().map(|w| w.set).chain([roster::COMMON]).map(roster::motions));
    let rest = WEAPONS.iter().map(|w| w.file).chain(roster::SWING);
    let rest =
        rest.chain([roster::HIT, roster::KILL, roster::PARRY, roster::SELECT, roster::TITLE]).chain(roster::PAGES);
    let tracks = roster::MUSIC.into_iter().chain([roster::MENU_MUSIC]).filter(|_| music);
    list.extend(rest.chain(tracks).map(str::to_owned));
    list
}

/// What a match with fighters of other games shows and plays, into an empty folder: a part of another pak.
pub fn convert(disc: &Disc, job: &Job, files: &dyn Vfs, music: bool) -> Result<()> {
    let data = disc.data()?;
    let music = music && data.whole_sectors();
    if !music {
        (job.log)(&format!("{NOTE}Building without music."));
    }
    let file = |path: &str| roster::shared(path) && (music || !path.starts_with("ost/"));
    pack(&job.ctx(files), data, &Wanted { clip: &|_| true, file: &file })
}

pub struct BushidoBlade2;

impl PakBuilder for BushidoBlade2 {
    fn games(&self) -> &'static [Game] {
        &[GAME]
    }
    fn logic(&self) -> &'static [u8] {
        LOGIC
    }
    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        ensure!(game == GAME.id, "no game {game}");
        job.go()?;
        let disc = job.disc(from, game)?;
        let data = disc.data()?;
        let wanted = !from.get(game).is_some_and(|s| s.skip.iter().any(|p| p == MUSIC));
        if wanted && !data.whole_sectors() {
            (job.log)(&format!("{NOTE}This image keeps no music. Building without it."));
        }
        let list = files(wanted && data.whole_sectors());
        // The converter writes from several threads; Pak::take then adds the files in a fixed order.
        let made = job.folder(game);
        pack(&job.ctx(&made), data, &Wanted { clip: &roster::uses, file: &|path| list.contains(path) })?;
        for (path, png) in roster::PAGES.iter().zip(sheets::pages(data)?) {
            job.ctx(&made).out.write(path, &png)?;
        }
        for path in &list {
            ensure!(job.ctx(&made).out.exists(path), "the disc has no {path}");
        }
        let pak = Pak::new(&GAME, LOGIC, job, out)?;
        pak.take(&made)?;
        pak.finish()
    }
}

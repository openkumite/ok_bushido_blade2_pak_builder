# Bushido Blade 2 for OpenKumite (alpha)

A plugin for [OpenKumite](https://github.com/openkumite/openkumite) that makes a playable game pak from your own
**Bushido Blade 2 disc for PlayStation, USA (SLUS-00663)**. It runs on your device and contains no game data. Keep the pak
it makes for your own use.

The [converter](https://github.com/openkumite/ok_bushido_blade2_converter) supplies the models, motions, weapons, arenas,
pictures and sounds. The game is a Rust WebAssembly module with rules of its own. It needs no BIOS and no emulator.

## Install and play

[Download `bushido_blade2.builder`](https://github.com/openkumite/ok_bushido_blade2_pak_builder/releases/latest) and add it
in OpenKumite (GAME DATA, PAK BUILDERS, ADD ONE FROM A FILE). Then choose your disc: a CUE with its BIN beside it, a CHD, or
a ZIP or 7z of them. An ISO works too, without music.

Or make the pak from source, with stable Rust and `sh`:

```sh
rustup target add wasm32-wasip1
mkdir -p out
cargo run --locked --release -- bushido_blade2 out/bushido_blade2.pak --bushido_blade2 "/path/to/Bushido Blade 2 (USA).zip"
openkumite out/bushido_blade2.pak
```

The pak is about 190 MB, or 21 MB with `--without bushido_blade2/music`.

## Controls

The pages are the original's: the Top Menu, Select Character, Select Weapon and Select Battle Stage, drawn from your disc.

- **Vs. CPU Mode**: you also choose the computer's fighter and weapon.
- **Vs. Mode**: two on one device.
- **Group Battle Mode**: 2 vs 2, or free for all with three or four, on one device. The computer plays the empty places.
- **Link Mode**: the same or a duel with up to four devices in a room.

On the pages, button 1 confirms and button 2 changes a fighter's clothes. Below the names are the characters of the story,
and after the three maps come the story's arenas.

As in the original nothing covers a duel, neither health bars nor a clock. A wounded fighter has blood on the clothes.
Between duels a candle flame stands for each one won: three win the match.

| Action | Pad button | On the screen | Keyboard, one player | Two players: first | Two players: second |
| --- | --- | --- | --- | --- | --- |
| Move, also around the opponent | Directions | Directions | Arrows | W A S D | Arrows |
| Quick cut: wounds | 1 | QUICK | U | F | ; |
| Heavy cut: kills | 2 | HEAVY | I | G | ' |
| Next stance | 3 | STANCE | J | V | . |
| Parry | 4 | PARRY | K | B | / |
| Step in the held direction, or back | L1 / R1 | STEP | L | H | Backslash |

A wound slows a fighter, and a second one kills. Each weapon has three stances with two cuts each, of different reach and
speed. A parry only works just before the blade arrives; it then opens the attacker to a quick cut. A missed heavy cut
leaves you open. When both blades land at once, both fall and nobody wins. Enter, or START on the screen, pauses and shows
the controls; ESC, or SELECT, goes back.

## Four fighters and rooms

In 2 vs 2, players 1 and 3 fight players 2 and 4. Each fighter faces the nearest opponent. A blade hits opponents, not
partners, and only somebody whom you face can parry you. The last side standing wins the duel. On one device each player
needs a gamepad; two can share a keyboard.

The devices of a room meet through a [matchbox](https://github.com/johanhelsing/matchbox) server, which one computer of the
network runs:

```sh
cargo install matchbox_server
matchbox_server 0.0.0.0:3536
```

One player chooses **Open a new one** under Link Mode, the battle and the number of players. The others choose **Join one**
and enter the same room code. All enter that computer's address under Server: confirm the row, then left and right pick a
digit and up and down change it, or type an address. The host chooses the stage. Without a relay server this works in a
local network and may fail between two homes. Nobody can pause a room; SELECT, or ESC, twice leaves it and ends the match.

## What the alpha covers

37 fighters (the select screen's characters, six of them in two outfits, and others of the story), six weapons and 32
arenas. The original's move tables, hit volumes and AI are not decoded, so the reach, timing, wounds, CPU and camera are this pak's own.
Each arena has the light and the sky color of the disc's own table, for itself and for the fighters.
The motions were chosen by measuring the converted clips, and all fighters share them. A duel stays on the largest flat
ground of its arena, found by measuring too. The sounds were chosen by their length and spectrum, and the disc does not tell
which track belongs to which arena.

Not here: the characters' own moves and motions, thrown weapons and guns, wounds by body part, blade locks, running, jumping
and climbing, the story, Slash Mode, Training, the movie and the voices.

## Development

- `src/` is the shared `PakBuilder`, the command line and the WASI module.
- `game/src/roster.rs` names the motions and files the game uses; the builder includes it to keep only those.
- `src/sheets.rs` draws the pages' pictures from the disc's menu files; `game/src/ui.rs` puts them in their places.
- `game/src/fight.rs` has the rules and the CPU, `party.rs` the choices and the rooms, `view.rs` and `model.rs` the picture.
- `sh check.sh` runs everything. These variables add a conversion of the disc and pictures from the engine:

```sh
BUSHIDO_BLADE2_DISC="/path/to/Bushido Blade 2 (USA).zip" OK_BUSHIDO_BLADE2_PAK="$PWD/out/bushido_blade2.pak" \
    OPENKUMITE="/path/to/openkumite" sh check.sh
```

- `CARGO_ARGS=--locked sh ../ok_pak_common/build_module.sh . out` makes `out/bushido_blade2.builder`. A tag `vX.Y.Z` releases
  it.

[MIT](LICENSE). Unofficial, unaffiliated with Square, Light Weight or Sony. Bushido Blade belongs to its respective owners.

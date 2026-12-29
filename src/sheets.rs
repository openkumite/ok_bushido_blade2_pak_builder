//! The pictures of the original's pages, from the disc's menu files. Such a file is lists of sprites, a sheet of texels for
//! video memory from (640, 0) and two sets of palettes for (0, 480). A list: u16 texture page (0x100: 256 colors), number
//! of sprites, x and y of the palette, u and v; then for each sprite i16 x, y on a screen of 640 x 240, u8 u, v, width,
//! height.
use anyhow::{Context, Result, ensure};
use ok_converter_common::{disc::Iso, io::DiscFile};

const WIDTH: usize = 640;
const HEIGHT: usize = 240;
/// Rows of a sheet: the last ones are 32 bytes shorter.
const ROWS: [(usize, usize); 2] = [(476, 384), (36, 368)];

struct Sheet {
    file: Vec<u8>,
    vram: Vec<u16>,
}

fn half(d: &[u8], at: usize) -> Result<usize> {
    let b = d.get(at..at + 2).with_context(|| format!("menu file ends before {at:#x}"))?;
    Ok(u16::from_le_bytes([b[0], b[1]]).into())
}

#[derive(Clone, Copy)]
struct Sprite {
    x: i32,
    y: i32,
    u: usize,
    v: usize,
    size: [usize; 2],
}
#[derive(Clone)]
struct List {
    page: usize,
    palette: [usize; 2],
    sprites: Vec<Sprite>,
}
impl List {
    fn dyed(mut self, palette: [usize; 2]) -> Self {
        self.palette = palette;
        self
    }
    /// With its corner at (x, y).
    fn at(mut self, x: i32, y: i32) -> Self {
        let left = self.sprites.iter().map(|s| s.x).min().unwrap_or(0);
        let top = self.sprites.iter().map(|s| s.y).min().unwrap_or(0);
        for s in &mut self.sprites {
            (s.x, s.y) = (s.x - left + x, s.y - top + y);
        }
        self
    }
}

impl Sheet {
    fn open(file: Vec<u8>, texels: usize, palettes: usize) -> Result<Self> {
        let mut vram = vec![0; 1024 * 512];
        let mut from = texels;
        let mut y = 0;
        for (rows, width) in ROWS {
            for _ in 0..rows {
                for x in 0..width {
                    // The last row is not whole.
                    vram[y * 1024 + 640 + x] = half(&file, from + x * 2)? as u16;
                }
                (from, y) = (from + width * 2, y + 1);
            }
        }
        for i in 0..640 * 32 {
            vram[(480 + i / 640) * 1024 + i % 640] = half(&file, palettes + i * 2)? as u16;
        }
        Ok(Self { file, vram })
    }
    fn list(&self, at: usize) -> Result<List> {
        let h = |i: usize| half(&self.file, at + i * 2);
        let (page, count) = (h(0)?, h(1)?);
        ensure!((1..=64).contains(&count) && page < 0x200, "no sprites at {at:#x}");
        let mut sprites = Vec::new();
        for i in 0..count {
            let at = at + 12 + i * 8;
            let b = self.file.get(at..at + 8).context("menu file ends in a list")?;
            let place = |i: usize| i32::from(i16::from_le_bytes([b[i], b[i + 1]]));
            sprites.push(Sprite {
                x: place(0),
                y: place(2),
                u: h(4)? + usize::from(b[4]),
                v: h(5)? + usize::from(b[5]),
                size: [b[6].into(), b[7].into()],
            });
        }
        Ok(List { page, palette: [h(2)?, h(3)?], sprites })
    }
    fn texel(&self, l: &List, u: usize, v: usize) -> Option<[u8; 3]> {
        let (x, y) = ((l.page & 15) * 64, (l.page >> 4 & 1) * 256 + v);
        let deep = l.page & 0x100 != 0;
        let (texels, bits) = if deep { (2, 8) } else { (4, 4) };
        let word = *self.vram.get(y * 1024 + (x + u / texels) % 1024)?;
        let index = usize::from(word >> (u % texels * bits)) & ((1 << bits) - 1);
        let c = *self.vram.get(l.palette[1] * 1024 + l.palette[0] + index)?;
        (c != 0).then(|| [c, c >> 5, c >> 10].map(|c| ((c & 31) * 255 / 31) as u8))
    }
}

/// A picture of 640 x 240 points, each twice as high as wide on the screen.
struct Canvas(Vec<u8>);
impl Canvas {
    fn new() -> Self {
        Self(vec![0; WIDTH * HEIGHT * 4])
    }
    fn filled([r, g, b]: [u8; 3]) -> Self {
        Self([r, g, b, 255].repeat(WIDTH * HEIGHT))
    }
    fn put(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            let at = (y as usize * WIDTH + x as usize) * 4;
            self.0[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    fn get(&self, x: i32, y: i32) -> [u8; 3] {
        let at = (y as usize * WIDTH + x as usize) * 4;
        [self.0[at], self.0[at + 1], self.0[at + 2]]
    }
    /// Draws a list, each point where `place` says.
    fn draw(&mut self, sheet: &Sheet, l: &List, place: impl Fn(i32, i32) -> (i32, i32)) {
        for s in &l.sprites {
            for (dy, dx) in (0..s.size[1]).flat_map(|y| (0..s.size[0]).map(move |x| (y, x))) {
                if let Some(c) = sheet.texel(l, s.u + dx, s.v + dy) {
                    let (x, y) = place(s.x + dx as i32, s.y + dy as i32);
                    self.put(x, y, c);
                }
            }
        }
    }
    fn plain(&mut self, sheet: &Sheet, l: &List) {
        self.draw(sheet, l, |x, y| (x, y));
    }
    fn png(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, WIDTH as u32, HEIGHT as u32);
        e.set_color(png::ColorType::Rgba);
        e.write_header()?.write_image_data(&self.0)?;
        Ok(out)
    }
}

/// `roster::PAGES`, in its order.
pub fn pages(disc: &dyn DiscFile) -> Result<Vec<Vec<u8>>> {
    let mut iso = Iso::open(disc)?;
    let mut read = |path: &str| -> Result<Vec<u8>> {
        let found = iso.files.iter().find(|f| f.0 == path).map(|f| (f.1, f.2));
        let (sector, size) = found.with_context(|| format!("the disc has no {path}"))?;
        iso.read_file(sector, size)
    };
    let select = &Sheet::open(read("TIM2D/SEL.BIN")?, 0x49574, 0xa90f4)?;
    let modes = &Sheet::open(read("TIM2D/MOD.BIN")?, 0x40a88, 0x1850)?;
    [sky(modes), room(select), scroll(select), map(select), words(select), parts(select), menu(modes)]
        .into_iter()
        .map(|c| c?.png())
        .collect()
}

/// The moon between clouds.
fn sky(s: &Sheet) -> Result<Canvas> {
    let moon = s.list(0x874)?;
    // The square around the moon has the sky's color.
    let mut out = Canvas::filled(s.texel(&moon, moon.sprites[0].u, moon.sprites[0].v).unwrap_or_default());
    out.plain(s, &moon);
    for at in [0x96c, 0x8a0] {
        let l = s.list(at)?;
        for m in &l.sprites {
            for (dy, dx) in (0..m.size[1]).flat_map(|y| (0..m.size[0]).map(move |x| (y, x))) {
                let (x, y) = (m.x + dx as i32, m.y + dy as i32);
                let inside = (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y);
                if let Some(c) = s.texel(&l, m.u + dx, m.v + dy).filter(|_| inside) {
                    // The clouds' black lets the sky through.
                    let behind = out.get(x, y);
                    out.put(x, y, std::array::from_fn(|i| c[i].max(behind[i])));
                }
            }
        }
    }
    Ok(out)
}

/// The left half of the room; the right one is its mirror image.
fn room(s: &Sheet) -> Result<Canvas> {
    let mut out = Canvas::filled([0; 3]);
    for at in [0xd50, 0xcdc] {
        out.plain(s, &s.list(at)?);
    }
    Ok(out)
}

/// The open scroll that names are written on.
fn scroll(s: &Sheet) -> Result<Canvas> {
    const MIRROR: i32 = WIDTH as i32 - 1;
    const TOP: i32 = 0x7c;
    const BOTTOM: i32 = 0xcf;
    let mut out = Canvas::new();
    let drawing = s.list(0x860)?;
    let paper = {
        let mut c = Canvas::new();
        c.plain(s, &drawing);
        c.get(0x62, 0x80)
    };
    for (y, x) in (TOP + 3..=BOTTOM - 3).flat_map(|y| (0x4c..=MIRROR - 0x4c).map(move |x| (y, x))) {
        out.put(x, y, paper);
    }
    let edge = s.list(0xc18)?;
    let inside = |x: i32| if (0x4c..=MIRROR - 0x4c).contains(&x) { x } else { -1 };
    out.draw(s, &edge, |x, y| (inside(x), y));
    out.draw(s, &edge, |x, y| (inside(x), BOTTOM + TOP - y));
    out.plain(s, &drawing);
    out.draw(s, &drawing, |x, y| (MIRROR - x, y));
    // The rods at both ends.
    let mut rod = s.list(0xbe8)?;
    rod.sprites.push(Sprite { v: rod.sprites[0].v + 4, y: 0x7e, size: [0x18, 1], ..rod.sprites[0] });
    let stick: Vec<_> = (0x7f..0xca).map(|y| Sprite { y, ..rod.sprites[1] }).collect();
    rod.sprites.extend(stick);
    for l in [rod, s.list(0xc04)?] {
        out.plain(s, &l);
        out.draw(s, &l, |x, y| (MIRROR - x, y));
    }
    Ok(out)
}

/// The land of the arenas, 512 x 128.
fn map(s: &Sheet) -> Result<Canvas> {
    let mut out = Canvas::new();
    out.plain(s, &s.list(0x7d4)?);
    Ok(out)
}

/// The names of `roster::GRID` and `roster::MAPS`, 12 points apart, each in ink and then, as the chosen one, in red.
fn words(s: &Sheet) -> Result<Canvas> {
    let mut out = Canvas::new();
    let fighters = crate::roster::GRID.iter().flatten().map(|c| (c.list, 0, [0x10, 0x1f9], 96));
    let arenas = crate::roster::MAPS.iter().flatten().map(|c| (c.list, 192, [0, 0x1fa], 184));
    for (y, (list, x, ink, width)) in fighters.enumerate().chain(arenas.enumerate()).map(|(i, w)| (i as i32 * 12, w)) {
        let mut l = s.list(list)?.dyed(ink);
        // One list counts a sprite more than it has.
        l.sprites.retain(|s| s.size[1] > 1);
        out.plain(s, &l.at(x, y));
        for (y, x) in (y..(y + 12).min(HEIGHT as i32)).flat_map(|y| (x..x + width).map(move |x| (y, x))) {
            if out.0[(y as usize * WIDTH + x as usize) * 4 + 3] > 0 {
                let [r, g, b] = out.get(x, y);
                out.put(x + width, y, [r / 5 + 196, g, b]);
            }
        }
    }
    Ok(out)
}

fn parts(s: &Sheet) -> Result<Canvas> {
    let mut out = Canvas::new();
    let mut put = |l: List, x: i32, y: i32| out.plain(s, &l.at(x, y));
    for (i, at) in [0x6a8, 0x7a0, 0x89c].into_iter().enumerate() {
        put(s.list(at)?, 0, 20 * i as i32);
    }
    for i in 0..3 {
        put(s.list(0x8e0 + i * 0x1c)?, 300 + 80 * i as i32, 0);
        put(s.list(0xdf4 + i * 0x14)?, 560 + 26 * i as i32, 0);
    }
    put(s.list(0xf58)?, 300, 20);
    put(s.list(0xf44)?, 316, 20);
    for i in 0..4 {
        put(s.list(0x170 + i * 0x14)?, 340 + 20 * i as i32, 20);
    }
    let one = |palette, u, v, size| List { page: 0x1a, palette, sprites: vec![Sprite { x: 0, y: 0, u, v, size }] };
    for (i, w) in crate::roster::ARMS.iter().enumerate() {
        put(one([0x20, 0x1f9], 0x80, w.word * 8, [0x76, 8]), 0, 60 + 10 * i as i32);
        put(one([0x30, 0x1f9], w.picture[0], w.picture[1], [48, 76]), 130 + 60 * i as i32, 60);
    }
    Ok(out)
}

/// The top menu's words and pictures, for `roster::MODES`.
fn menu(s: &Sheet) -> Result<Canvas> {
    let mut out = Canvas::new();
    out.plain(s, &s.list(0x1104)?.at(320, 0));
    let names = s.list(0x1158)?;
    for (i, m) in crate::roster::MODES.iter().enumerate() {
        let i = i as i32;
        let name = Sprite { x: 0, y: 14 * i, u: 0, v: 14 * m.word, size: [220, 14] };
        out.plain(s, &List { page: 0x1d, palette: names.palette, sprites: vec![name] });
        out.plain(s, &s.list(m.picture)?.at(130 * i, 116));
        out.plain(s, &s.list(m.sign)?.at(320, 182 + 14 * i));
        if let Some(line) = m.line {
            out.plain(s, &s.list(line)?.at(0, 182 + 14 * i));
        }
    }
    Ok(out)
}

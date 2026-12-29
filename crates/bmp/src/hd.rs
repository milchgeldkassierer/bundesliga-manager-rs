//! Screen-space artwork follows the game's blits, including offscreen pages and cursor backups.
pub(crate) mod charts;
pub(crate) mod crests;
mod event_board;
mod facilities;
pub(crate) mod match_card;
pub(crate) mod office_art;
pub(crate) mod pixel2;
mod scoreboard;
pub(crate) mod review;
pub(crate) mod celebration;
mod medics;
pub(crate) mod wide;
pub(crate) mod typeface;
use crate::{
    display::{DISPLAY_W, DisplayFrame},
    video::{Vga, WIDTH, write_rgb_png},
};
use bmp_formats::{
    font::{FontId, Glyph},
    hires_font,
};
use resvg::{tiny_skia as sk, usvg};
use std::path::{Path, PathBuf};

pub fn index(plane: usize, offset: u16) -> usize {
    (plane & 3) * 65536 + offset as usize
}

pub fn scale(width: u32, height: u32) -> usize {
    width.div_ceil(320).min(height.div_ceil(240)).clamp(3, 12) as usize
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Ink {
    tone: TextTone,
    id: u16,
    phase: u16,
    step: u16,
    next: u8,
    y: u8,
    colour: u8,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum TextTone {
    #[default]
    Palette,
    Midfield,
    Forward,
    Offer,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Cell {
    sheet: u8,
    x: u16,
    y: u8,
    background: u8,
    width: u16,
    height: u8,
    ink: Ink,
    shadow: Ink,
    pub(crate) cursor: u8,
    under_cursor: [u8; 4],
}

impl Cell {
    pub(crate) fn set_text_tone(&mut self, tone: TextTone) {
        self.ink.tone = tone;
    }
    pub(crate) fn offer_bar() -> Self {
        Self {
            sheet: 1,
            background: 8,
            ..Default::default()
        }
    }
    pub fn press_photo(number: u16, x: i16, y: i16, w: i16, h: i16) -> Self {
        Self {
            width: w as u16,
            height: h as u8,
            background: (number - 1000) as u8,
            ..Self::asset(MOD_PHOTO, x as usize, y as usize)
        }
    }
    pub fn with_cursor(mut self, index: usize, block: [u8; 4]) -> Self {
        self.cursor = (index + 1) as u8;
        self.under_cursor = block;
        self
    }

    pub fn asset(sheet: u8, x: usize, y: usize) -> Self {
        Self {
            sheet,
            x: x as u16,
            y: y as u8,
            ..Self::default()
        }
    }

    pub fn meter(x: i16, y: i16, value: i16, youth: bool) -> Self {
        let mut bg = Self::asset(37, x as usize, (y + if youth { 54 } else { 0 }) as usize);
        let dx = x - (5 + (38 * value.clamp(0, 34) + 17) / 34);
        let bottom = if youth { 26 } else { 27 };
        let top = bottom - 4 - (11 * value.clamp(0, 34) + 17) / 34;
        if (0..2).contains(&dx) && (top..bottom).contains(&y) {
            bg.width = (dx + 1) as u16;
            bg.height = (95 + y - top) as u8;
        }
        bg
    }

    pub fn shirt(x: i16, y: i16, sx: i16, sy: i16) -> Self {
        Self {
            width: (sx + 1) as u16,
            height: sy as u8,
            ..Self::asset(46, x as usize, y as usize)
        }
    }

    pub fn stadium(pic: u8, x: i16, y: i16, overlay: Option<(i16, i16)>) -> Self {
        let mut cell = Self::asset(pic, x as usize, y as usize);
        if let Some((sx, sy)) = overlay {
            cell.width = sx as u16 + 1;
            cell.height = sy as u8;
        }
        cell
    }

    pub fn panel(x: i16, y: i16, w: i16, h: i16, background: u8) -> Self {
        Self {
            sheet: 4,
            x: x as u16,
            y: y as u8,
            width: w as u16,
            height: h as u8,
            background,
            ..Default::default()
        }
    }

    pub fn over(mut self, under: Self, old: u8, value: u8, transparent: bool) -> Self {
        // The DOS cobweb covers a disabled icon or a completely empty slot.
        if transparent && self.sheet == 3 && self.y / 24 == 6 && self.x / 33 == 5 {
            return if under.sheet == 3 {
                Self { sheet: 5, ..under }
            } else {
                self
            };
        }
        if transparent && self.sheet == 43 && under.sheet == 50 {
            return Self { sheet: 51, ..under };
        }
        if transparent && self.sheet == 49 {
            return self;
        }
        // The rings of the tactics board (the cursor and the mark of the player picked up)
        // are the sprites in the rows 121..135 of its picture. The rows from 135 are the
        // numbered badges: a badge drawn over another one, as when two players swap their
        // places, replaces it and its ring.
        let ring = transparent && self.sheet == 41 && (121..135).contains(&self.y) && self.x >= 26;
        if ring && under.sheet == 41 && under.height >= 135 {
            return Self {
                height: 148 + (under.height - 135) % 13,
                ..under
            };
        }
        // Keep the number when a highlight ring is placed on a player.
        if ring && under.sheet == 41 && (14..=26).contains(&under.width) {
            return Self {
                width: under.width + 52,
                ..under
            };
        }
        if transparent && self.sheet == 41 && self.y >= 121 && under.sheet == 41 {
            return Self {
                width: self.x + 1,
                height: self.y,
                ink: self.ink,
                ..under
            };
        }
        if self.sheet == 40 && transparent {
            return under;
        }
        if self.sheet == 254 {
            // Preserve the background under the DOS heading's one-pixel offset.
            // Raw VGA backgrounds need a colour snapshot before the classic write.
            return if under.sheet == 0 && under.ink.id == 0 && value != 0 {
                Self {
                    sheet: 1,
                    background: old,
                    ..Default::default()
                }
            } else {
                under
            };
        }
        if self.sheet == 255 {
            // A glyph is expanded once, then carried as a resolved layer on later copies.
            self.sheet = 0;
            if transparent {
                if self.ink.id == 0 {
                    return under;
                }
                self.background = if under.ink.id == 0 && !matches!(under.sheet, 1 | 4) {
                    old
                } else {
                    under.background
                };
                self.shadow = under.ink;
                self.sheet = under.sheet;
                self.x = under.x;
                self.y = under.y;
                self.width = under.width;
                self.height = under.height;
            }
            return self;
        }
        if transparent && value == 0 {
            under
        } else {
            self
        }
    }

    /// A cell of the shaded blue panel, or a plain block that remembers its place on one
    /// (see [`Cell::update`]).
    pub fn on_blue_panel(self) -> bool {
        matches!((self.sheet, self.background), (4, 8)) || (self.sheet == 1 && self.width != 0)
    }

    /// The cell `(dx, dy)` pixels away on the same blue panel, `None` beyond its edge.
    pub fn panel_neighbour(self, dx: i16, dy: i16) -> Option<Self> {
        let (x, y) = (self.x as i16 + dx, self.y as i16 + dy);
        let (w, h) = (self.width as i16, self.height as i16);
        (self.on_blue_panel() && (0..w).contains(&x) && (0..h).contains(&y))
            .then(|| Self::panel(x, y, w, h, 8))
    }

    pub fn update(&mut self, op: impl Fn(u8) -> u8) {
        if op(0) == op(1) {
            let colour = op(0);
            // The blue panel is shaded, so a cell of it must not turn into a plain area for
            // good: the screens wipe a list with the panel's own colour before they draw the
            // next page, and a text field draws its cursor as a block and wipes it the same
            // way. A block of another colour is plain but remembers its place in the panel
            // (`sheet` 1 with a size), and the panel's colour brings the panel back. The
            // panels of other colours are flat and look the same either way.
            *self = match (self.on_blue_panel(), colour) {
                (true, 8) => Self::panel(
                    self.x as i16,
                    self.y as i16,
                    self.width as i16,
                    self.height as i16,
                    8,
                ),
                (true, _) => Self {
                    sheet: 1,
                    background: colour,
                    ink: Ink::default(),
                    shadow: Ink::default(),
                    cursor: 0,
                    under_cursor: [0; 4],
                    ..*self
                },
                (false, _) => Self {
                    sheet: 1,
                    background: colour,
                    ..Default::default()
                },
            };
        } else {
            self.background = op(self.background);
            self.ink.colour = op(self.ink.colour);
            self.shadow.colour = op(self.shadow.colour);
        }
    }
}

pub(crate) const LAMP_SIZES: [(u32, u32); 3] = [(9, 17), (12, 22), (15, 26)];
pub(crate) const BOARD_SIZES: [(u32, u32); 3] = [(18, 8), (25, 11), (32, 14)];

mod press;

/// Width and height of a panel of the inbox (`game::messages`).
pub(crate) const MESSAGE_PANEL: (u16, u8) = (0xba, 0x28);
const WINNER_BASE: u8 = 57;
const KRON: u8 = WINNER_BASE + 5;
const CURSOR: usize = KRON as usize + 1;
pub(crate) const TITLE_SCREEN: u8 = (CURSOR + 1) as u8;
pub(crate) const GRAPHICS_ICON:u8=TITLE_SCREEN+1;
pub(crate) const GRAPHICS_SWITCHES: u8 = GRAPHICS_ICON + 1;
pub(crate) const SWITCH_TEXT: [&str; 7] = ["BMP","HD","4:3","16:9","DE","EN","IT"];
const SHEET_COUNT: usize = GRAPHICS_SWITCHES as usize + 1;
const MOD_PHOTO: u8 = 230;
const MATCH_SCENE: u8 = 231;
// sprite() tags only the cards, foul, goal and clocks on this shared sheet.
// The pitch and stretcher instead use MATCH_SCENE for the dynamic image.
const EVENT_ART: u8 = 8;
pub(crate) const END_SCREEN: u8 = 244;

pub(crate) fn stretcher_cell(x:i16,y:i16,phase:i16)->Cell {
    let mut cell=Cell::asset(MATCH_SCENE,(220-bmp_formats::tore::VIEW_SCREEN_X+x) as usize,(89-5+y) as usize);
    cell.width=phase as u16+1;
    cell
}

pub(crate) fn scene_region(g: &mut crate::gfx::Gfx, screen: crate::gfx::BitmapId, y: i16) {
    use bmp_formats::tore::{VIEW_HEIGHT, VIEW_SCREEN_X, VIEW_WIDTH};
    g.hd_region(
        screen,
        [VIEW_SCREEN_X, y, VIEW_WIDTH as i16, VIEW_HEIGHT as i16],
        |x, y| Cell::asset(MATCH_SCENE, x as usize, y as usize),
    );
}

pub fn sprite(n: u16, width: u16, height: u16) -> Vec<Cell> {
    if (200..=229).contains(&n) && (1..=107).contains(&width) && (1..=106).contains(&height) {
        return (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| Cell {
                    width,
                    height: height as u8,
                    ..Cell::asset(n as u8, x as usize, y as usize)
                })
            })
            .collect();
    }
    if !matches!(n, 0..=21 | 23..=25 | 28 | 31..=43 | 47 | 48 | 50..=54) {
        return Vec::new();
    }
    let sheet = match n {
        0 => office_art::PORTRAITS,
        1 => 49,
        5 => 50,
        4 => office_art::TITLE,
        6 => 41,
        7 => 42,
        39 => KRON,
        41 => 55,
        42 => 56,
        50..=54 => WINNER_BASE + (n - 50) as u8,
        _ => n as u8,
    };
    let portrait_limit = if n == 0 && crate::package::active() {
        1229
    } else {
        office_art::ORIGINAL_WIDTH
    };
    let mut cells = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let keep = match n {
                // The Mod 2026 sheet appends more portraits after the four originals.
                0 => x >= portrait_limit || x % 41 == 40 || y >= 40,
                // Sheet 8 also contains the original pitch and stretcher animation.
                8 => {
                    !((102..142).contains(&y) && (1..163).contains(&x)
                        || (102..115).contains(&y) && (163..176).contains(&x))
                }
                41 | 42 => x >= 48 || y >= 57,
                38 => x >= 155 || y >= 129,
                40 => y >= 90 || x >= 158,
                37 => (52..54).contains(&y) || ((31..52).contains(&y) && x >= 32),
                3 => (y / 24 * 6 + x / 33) >= 46,
                _ => false,
            };
            cells.push(if keep {
                Cell::default()
            } else {
                Cell::asset(sheet, x, y)
            });
        }
    }
    cells
}

#[test]
fn the_blue_panel_cleared_with_its_own_colour_stays_a_panel() {
    let panel = Cell::panel(12, 30, 0x135, 0xb5, 8);
    let mut text = Cell {
        ink: Ink {
            id: 7,
            colour: 1,
            ..Default::default()
        },
        shadow: Ink {
            id: 9,
            ..Default::default()
        },
        ..panel
    };
    text.update(|_| 8);
    assert_eq!(text, panel);
    // A flat panel of another colour becomes a plain area as before.
    let mut flat = Cell::panel(3, 4, 50, 20, 9);
    flat.update(|_| 9);
    assert_eq!(flat.sheet, 1);
    // Another colour is a plain block, e.g. the cursor of a text field; wiping it with the
    // panel's colour brings the panel back.
    let mut block = text;
    block.update(|_| 0xb);
    assert_eq!((block.sheet, block.background, block.ink.id), (1, 0xb, 0));
    block.update(|_| 0x13);
    assert_eq!((block.sheet, block.background), (1, 0x13));
    block.update(|_| 8);
    assert_eq!(block, panel);
    // A wipe finds the rest of the panel from one of its cells, e.g. below a number pad.
    assert_eq!(
        panel.panel_neighbour(5, -3),
        Some(Cell::panel(17, 27, 0x135, 0xb5, 8))
    );
    assert_eq!(panel.panel_neighbour(-13, 0), None);
    assert_eq!(panel.panel_neighbour(0, 0xb5 - 30), None);
    assert_eq!(Cell::asset(22, 5, 6).panel_neighbour(0, 0), None);
    // Outside a panel the panel's colour is a plain area.
    let mut plain = Cell::asset(22, 5, 6);
    plain.update(|_| 0xb);
    plain.update(|_| 8);
    assert_eq!(
        plain,
        Cell {
            sheet: 1,
            background: 8,
            ..Default::default()
        }
    );
    // XOR keeps the cell and changes its colours.
    let mut marked = panel;
    marked.update(|v| v ^ 0x1f);
    assert_eq!((marked.sheet, marked.background), (4, 8 ^ 0x1f));
    assert_eq!((marked.width, marked.height), (panel.width, panel.height));
}

#[test]
fn live_overlay_keeps_pitch_and_stretcher() {
    let sheet = sprite(8, 320, 174);
    for y in 0..102 {
        assert!(sheet[y * 320..y * 320 + 188].iter().all(|c| c.sheet == 0));
    }
    for (x, y) in [
        (1, 102),
        (42, 102),
        (83, 102),
        (124, 102),
        (163, 102),
        (175, 114),
    ] {
        assert_eq!(sheet[y * 320 + x].sheet, 8);
    }
    assert_eq!(sheet[115 * 320 + 163].sheet, 0);
}

#[test]
fn live_event_art_matches_hd_with_classic_menus() {
    use crate::gfx::{Bitmap, Gfx};
    let mut g = Gfx::new();
    let screen = g.screen_open().bitmap;
    g.display_on();
    g.video_screen_on();
    // Black Classic pixels make even partial fallback visible in the comparison.
    let mut pic = Bitmap::new_mem(320, 174);
    pic.art = sprite(8, 320, 174);
    let src = g.alloc(pic);
    let mut frame = DisplayFrame::new();
    let mut view = View::new(std::path::Path::new("."), false);
    view.available = true;
    view.show_midfield(None);
    let scale = 3;
    for (yb, tile_x) in [(0, 20), (113, 261)] {
        g.clear_bitmap(screen, 0);
        scene_region(&mut g, screen, yb + 5);
        for x in [115, 193] {
            g.blit_bitmap(src, 163, 102, screen, x, yb + 108, 13, 13);
        }
        for (sx, width) in [(1, 40), (42, 40), (83, 40), (124, 39)] {
            g.blit_bitmap(src, sx, 102, screen, tile_x, yb + 61, width, 40);
            assert!(g.to_display(&mut frame));
            frame.dac[1] = [63; 3];
            view.modern = true;
            view.last = None;
            let expected = view.render(&frame, scale).to_vec();
            view.modern = false;
            view.last = None;
            assert!(view.shows(&frame));
            for x in [tile_x + 18, 150] {
                let i = (yb + 72) as usize * WIDTH + x as usize;
                frame.art[i] = frame.art[i].with_cursor(2, [0; 4]);
            }
            let mixed = view.render(&frame, scale);
            for (x,y,w,h) in [(tile_x,61,width,40), (115,108,13,13), (193,108,13,13), (69,5,182,96)] {
                let mut visible = false;
                for line in 0..h as usize * scale {
                    let start = (((yb+y) as usize * scale + line) * WIDTH + x as usize) * scale * 3;
                    let range = start..start + w as usize * scale * 3;
                    visible |= expected[range.clone()].iter().any(|&v| v != 0);
                    assert!(mixed[range.clone()] == expected[range], "tile {sx} at {x},{y}, line {line}");
                }
                assert!(visible);
            }
            view.classic_scene = true;
            assert!(!view.shows(&frame));
            view.classic_scene = false;
        }
    }
}

#[test]
fn injury_panel_preserves_hd_scene_and_foul_in_both_rows() {
    use crate::gfx::{Bitmap, Gfx};
    let mut g = Gfx::new();
    let screen = g.screen_open().bitmap;
    g.display_on();
    g.video_screen_on();
    let mut pic = Bitmap::new_mem(320, 174);
    pic.art = sprite(8, 320, 174);
    let src = g.alloc(pic);
    let mut frame = DisplayFrame::new();
    let mut view = View::new(std::path::Path::new("."), false);
    view.available = true;
    view.show_midfield(None);
    let scale = 4;
    for (yb, tile_x) in [(0, 20), (113, 261)] {
        g.clear_bitmap(screen, 0);
        g.blit_bitmap(src, 0, 0, screen, 66, yb+2, 188, 102);
        scene_region(&mut g, screen, yb+5);
        g.blit_bitmap(src, 83, 102, screen, tile_x, yb+61, 40, 40);
        for phase in -1..4 {
            // Most injuries go straight to substitutions without the stretcher.
            if phase >= 0 {
                g.blit_bitmap(src, 163+10*(phase%2), 115+10*(phase/2), screen, 220, yb+89, 10, 10);
                g.hd_region(screen, [220,yb+89,10,10], |x,y| stretcher_cell(x,y,phase));
            }
            assert!(g.to_display(&mut frame));
            frame.dac[1] = [63;3];
            let pixel = |x: i16,y: i16| ((yb+y) as usize * scale * WIDTH + x as usize)*scale*3;
            for modern in [false,true] {
                view.modern = modern;
                view.last = None;
                let rgb = view.render(&frame,scale);
                for (x,y) in [(160,50),(tile_x+20,81),(225,94)] {
                    let i = pixel(x,y);
                    assert_ne!(&rgb[i..i+3], &[0;3], "missing HD tile at {x},{y}");
                }
                if phase >= 0 {
                    let i = pixel(225,94);
                    assert_eq!(&rgb[i..i+3], &medics::pixel(20,20,phase as u8).unwrap());
                }
            }
        }
        view.classic_scene = true;
        view.modern = false;
        assert!(!view.shows(&frame));
        view.classic_scene = false;
    }
}

fn glyphs() -> &'static [Glyph] {
    static GLYPHS: std::sync::OnceLock<Vec<Glyph>> = std::sync::OnceLock::new();
    GLYPHS.get_or_init(|| {
        FontId::ALL
            .into_iter()
            .flat_map(|id| {
                // Another language's letters follow the euro sign; the spare slots are blank.
                let height = [6, 8, 16][id as usize - 1];
                let accents = bmp_formats::font::accent_glyphs(id);
                let extra = (96..typeface::SLOTS).map(move |slot| {
                    let code = bmp_formats::font::ACCENT_CODES.get(slot - 96);
                    let glyph = code.and_then(|c| accents.iter().find(|a| a.0 == c.1));
                    match glyph {
                        Some((_, g)) => hires_font::scale2x(g, height),
                        None => Glyph {
                            width: 2,
                            bits: vec![0; 2 * height],
                        },
                    }
                });
                hires_font::glyphs(id)
                    .into_iter()
                    .chain([hires_font::euro(id)])
                    .chain(extra)
            })
            .collect()
    })
}

// A VGA column can straddle two letters. Save its fractional position so the
// renderer can sample both outlines at monitor resolution without rounding advances.
const ONE: usize = 4096;
/// The slots of one size of the typeface, as the id of a letter counts them.
pub const SLOTS: u16 = typeface::SLOTS as u16;
pub(crate) use typeface::extra_slot;
#[derive(Clone, Copy)]
pub struct Column {
    id: u16,
    next: u8,
    phase: u16,
    step: u16,
}

pub fn layout(chars: &[(u16, u8)]) -> Vec<Column> {
    let mut result = Vec::new();
    let mut rest = chars;
    while !rest.is_empty() {
        // Leading/trailing spaces and multi-space table stops keep their old offsets.
        let mut n = 1;
        if !rest[0].0.is_multiple_of(SLOTS) {
            while n < rest.len() {
                if rest[n].0.is_multiple_of(SLOTS)
                    && (n + 1 == rest.len() || rest[n + 1].0.is_multiple_of(SLOTS))
                {
                    break;
                }
                n += 1;
            }
        }
        let (run, tail) = rest.split_at(n);
        // The run keeps the original's width; inside it every letter gets its own share.
        let outer = run.iter().map(|v| v.1 as usize).sum::<usize>();
        let share = |at: usize| typeface::share(run[at].0 as usize);
        let total = (0..n).map(share).sum::<usize>();
        // A single letter or a very short word is not drawn out; it stands in the middle.
        let size = (run[0].0 / SLOTS) as usize;
        let ink = outer.min((total * typeface::WIDEST[size]).div_ceil(1000));
        let before = (outer - ink) / 2;
        let blank = Column {
            id: run[0].0 / SLOTS * SLOTS,
            next: 0,
            phase: 0,
            step: 0,
        };
        result.extend(std::iter::repeat_n(blank, before));
        let width = ink;
        let (mut at, mut start) = (0, 0);
        for x in 0..width {
            while at + 1 < n && (start + share(at)) * width <= x * total {
                start += share(at);
                at += 1;
            }
            let own = share(at) * width;
            result.push(Column {
                id: run[at].0,
                next: run.get(at + 1).map_or(0, |v| (v.0 % SLOTS) as u8),
                phase: ((x * total - start * width) * ONE / own) as u16,
                step: (total * ONE / own) as u16,
            });
        }
        result.extend(std::iter::repeat_n(blank, outer - before - ink));
        rest = tail;
    }
    result
}

pub fn letters(cols: &[Column], fg: u8, bg: u8, bits: &[u8], heading_shadow: bool) -> Vec<Cell> {
    if heading_shadow {
        return vec![
            Cell {
                sheet: 254,
                ..Default::default()
            };
            bits.len()
        ];
    }
    bits.iter()
        .enumerate()
        .map(|(i, bit)| {
            let col = cols[i % cols.len()];
            let ink = if !col.id.is_multiple_of(SLOTS)
                || col.phase as usize + col.step as usize > ONE
                || *bit != 0
            {
                Ink {
                    id: col.id + 1,
                    phase: col.phase,
                    step: col.step,
                    next: col.next,
                    y: (i / cols.len()) as u8,
                    colour: fg,
                    tone: TextTone::Palette,
                }
            } else {
                Ink::default()
            };
            Cell {
                sheet: 255,
                ink,
                background: bg,
                ..Default::default()
            }
        })
        .collect()
}

#[test]
fn modern_overlays_keep_their_source() {
    let grass = Cell::asset(41, 32, 36);
    let player = Cell::asset(41, 123, 141).over(grass, 0, 0, true);
    let ring = Cell::asset(41, 58, 127).over(player, 0, 0, true);
    assert_eq!((ring.width, ring.height), (124, 154));
    // Two players swap their places: the badge of the other number replaces the ringed one.
    let other = Cell::asset(41, 136, 141).over(ring, 0, 0, true);
    assert_eq!((other.x, other.y), (grass.x, grass.y));
    assert_eq!((other.width, other.height), (137, 141));
    let camp = Cell::asset(50, 137, 19);
    let closed = Cell::asset(43, 5, 17).over(camp, 0, 0, true);
    assert_eq!((closed.sheet, closed.x, closed.y), (51, 137, 19));
}

#[cfg(test)]
#[test]
fn columns_follow_the_letters() {
    // "MIT" and two separate spaces before "1", with the widths of the original.
    let slot = |b: u8| (b - 32) as u16;
    let cols = layout(&[
        (slot(b'M'), 6),
        (slot(b'I'), 4),
        (slot(b'T'), 4),
        (0, 4),
        (0, 4),
        (slot(b'1'), 5),
    ]);
    assert_eq!(cols.len(), 27);
    let columns = |b: u8| cols.iter().filter(|c| c.id == slot(b)).count();
    assert_eq!(columns(b'M') + columns(b'I') + columns(b'T'), 14);
    assert!(cols[14..22].iter().all(|c| c.id == 0));
    assert_eq!((cols[22].id, cols[22].phase), (slot(b'1'), 0));
    assert!(cols.iter().all(|c| (c.phase as usize) < ONE));

    // Over many columns the rounding to whole pixels no longer hides the shares.
    let run = (*b"MIT").map(|b| (slot(b), 1));
    let cols = layout(&run.repeat(40));
    let columns = |b: u8| cols.iter().filter(|c| c.id == slot(b)).count();
    assert_eq!(cols.len(), 120);
    assert!(columns(b'I') < columns(b'T') && columns(b'T') < columns(b'M'));
}

struct Atlas {
    crests: crests::Cache,
    wings: Option<sk::Pixmap>,
    icon_package: usize,
    portrait_mask: u32,
    photo: Option<press::Photo>,
    scale: usize,
    sheets: Vec<Option<sk::Pixmap>>,
    masks: Vec<sk::Pixmap>,
}

/// Blend opposite margins before repeating the stone texture. Keep a single
/// decoded tile across resizes, independent of the VGA palette and Classic.
fn slate() -> &'static sk::Pixmap {
    static TILE: std::sync::OnceLock<sk::Pixmap> = std::sync::OnceLock::new();
    TILE.get_or_init(|| {
        let source = crate::assets::image("slate.webp");
        let (w, h) = (source.width() as usize, source.height() as usize);
        let (dx, dy) = (w / 24, h / 24);
        let (tw, th) = (w - dx, h - dy);
        let mut tile = sk::Pixmap::new(tw as u32, th as u32).unwrap();
        for (i, pixel) in tile
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let (x, y) = (i % tw, i / tw);
            let mix = |a: usize, b: usize, t: usize, n: usize| (a * t + b * (n - t) + n / 2) / n;
            for (c, out) in pixel.iter_mut().enumerate() {
                let row = |r: usize| {
                    let p = |col: usize| source.data()[(r * w + col) * 4 + c] as usize;
                    if x < dx {
                        mix(p(x), p(x + tw), x, dx)
                    } else {
                        p(x)
                    }
                };
                *out = if y < dy {
                    mix(row(y), row(y + th), y, dy)
                } else {
                    row(y)
                } as u8;
            }
        }
        tile
    })
}

fn marble(image: &mut sk::Pixmap) {
    let tile = slate();
    let w = image.width() as f32;
    let h = image.height() as f32;
    let paint = sk::Paint {
        shader: sk::Pattern::new(
            tile.as_ref(),
            sk::SpreadMode::Repeat,
            sk::FilterQuality::Bicubic,
            0.83,
            sk::Transform::from_scale(
                w / (2. * tile.width() as f32),
                h / (2. * tile.height() as f32),
            ),
        ),
        ..Default::default()
    };
    image.fill_rect(
        sk::Rect::from_xywh(0., 0., w, h).unwrap(),
        &paint,
        sk::Transform::identity(),
        None,
    );
}

#[cfg(test)]
#[test]
fn slate_at_4k() {
    let atlas = Atlas::new(9);
    let background = atlas.sheets[22].as_ref().unwrap();
    assert_eq!((background.width(), background.height()), (2880, 2160));
    assert!(background.pixels().iter().all(|p| p.alpha() == 255));
    if let Some(path) = std::env::var_os("BMP_EXPORT_SLATE") {
        background.save_png(path).unwrap();
    }
}

impl Atlas {
    fn new(scale: usize) -> Self {
        let mut sheets: Vec<Option<sk::Pixmap>> = (0..SHEET_COUNT).map(|_| None).collect();
        let transform = sk::Transform::from_scale(scale as f32, scale as f32);
        for (id, svg) in [
            (2, crate::assets::svg("arrows.svg")),
            (21, crate::assets::svg("spinner.svg")),
            (22, crate::assets::svg("background.svg")),
            (23, crate::assets::svg("desk.svg")),
            (24, crate::assets::svg("button.svg")),
            (25, crate::assets::svg("pressed.svg")),
            (33, crate::assets::svg("options.svg")),
            (34, crate::assets::svg("clubs.svg")),
            (35, crate::assets::svg("manager.svg")),
            (37, crate::assets::svg("quit.svg")),
            (CURSOR, crate::assets::svg("cursor.svg")),
            (GRAPHICS_ICON as usize, include_str!("hd/graphics.svg")),
        ] {
            let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("embedded SVG");
            let size = tree.size().to_int_size();
            let mut image =
                sk::Pixmap::new(size.width() * scale as u32, size.height() * scale as u32).unwrap();
            if id == 23 {
                // Continue the office wall through the spaces around the desk and calendar.
                image.draw_pixmap(
                    0,
                    -(41 * scale as i32),
                    sheets[22].as_ref().unwrap().as_ref(),
                    &sk::PixmapPaint::default(),
                    sk::Transform::identity(),
                    None,
                );
            }
            resvg::render(&tree, transform, &mut image.as_mut());
            if id == 22 {
                marble(&mut image);
            }
            if matches!(id, 23 | 24 | 25 | 34 | 35) {
                office_art::stone_frame(&mut image, id, scale);
            }
            if id == 33 {
                sheets[GRAPHICS_SWITCHES as usize] = Some(typeface::switches(&image, scale));
            }
            typeface::labels(&mut image, id, scale);
            if id == 37 {
                facilities::label_tr(
                    &mut image,
                    typeface::both!(text_str!("JUGEND")),
                    [25., 60.5, 35., 7.],
                    0xf4f7ff,
                    scale as u32,
                );
            }
            sheets[id] = Some(image);
        }
        let web = office_art::menu_web(scale);
        let icons = office_art::icons(scale, &web);
        office_art::angry_manager(&icons, sheets[37].as_mut().unwrap(), scale as u32);
        sheets[3] = Some(icons);
        sheets[5] = Some(web);
        sheets[office_art::PORTRAITS as usize] = Some(office_art::portraits(scale));
        sheets[office_art::TITLE as usize] = Some(office_art::title(scale));

        let masks = glyphs()
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let mut mask = sk::Pixmap::new(
                    (typeface::advance(i) * scale * 3) as u32,
                    (g.bits.len() / g.row_bytes() * scale / 2) as u32,
                )
                .unwrap();
                if let Some(path) = typeface::path(i) {
                    mask.fill_path(
                        path,
                        &sk::Paint::default(),
                        sk::FillRule::Winding,
                        sk::Transform::from_scale(3. * scale as f32, scale as f32),
                        None,
                    );
                }
                mask
            })
            .collect();
        Self {
            scale,
            crests: Default::default(),
            wings: None,
            icon_package: bmp_game::mod2026::package_index(),
            portrait_mask: 0b1111,
            photo: None,
            sheets,
            masks,
        }
    }
}

/// A quieter shade of a strong red, yellow or green of the game's palette; blues, greys and
/// colours that are already muted stay. `light` is the palette's brightest channel, so a fade
/// keeps the shade. A `fill` also loses some brightness, text does not.
fn calm(rgb: [u8; 3], light: u32, fill: bool) -> [u8; 3] {
    const RED: [f32; 3] = [1., 0.29, 0.25];
    const DARK_RED: [f32; 3] = [0.88, 0.16, 0.25];
    const YELLOW: [f32; 3] = [1., 0.8, 0.36];
    const GREEN: [f32; 3] = [0.45, 0.9, 0.48];
    const DARK_GREEN: [f32; 3] = [0.42, 0.86, 0.58];
    let [r, g, b] = rgb.map(f32::from);
    let peak = r.max(g);
    if light == 0 || peak == 0. || b >= peak {
        return rgb;
    }
    let saturation = 1. - r.min(g).min(b) / peak;
    let strength = ((saturation - 0.6) / 0.3).clamp(0., 1.);
    let bright = peak / light as f32;
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let shade = if fill && r >= g && bright < 0.5 {
        mix(DARK_RED, YELLOW, g / r)
    } else if r >= g {
        mix(RED, YELLOW, g / r)
    } else if fill && bright < 0.5 {
        DARK_GREEN
    } else {
        mix(GREEN, YELLOW, r / g)
    };
    let dim = if fill { 1. - 0.12 * bright } else { 1. };
    mix([r, g, b], shade.map(|v| v * peak * dim), strength).map(|v| v.round() as u8)
}

#[test]
fn calm_mutes_only_the_strong_colours() {
    // Blues, greys and the muted golds of the headings stay as they are.
    for rgb in [
        [0, 0, 113],
        [48, 65, 195],
        [130, 130, 130],
        [211, 195, 162],
        [0; 3],
    ] {
        assert_eq!(calm(rgb, 243, true), rgb);
        assert_eq!(calm(rgb, 243, false), rgb);
    }
    // The yellow bar turns gold, pure red and green lose their glare.
    let [r, g, b] = calm([243, 243, 0], 243, true);
    assert!(r > g && g > b && b > 50 && r < 230);
    for rgb in [[211, 0, 0], [0, 195, 0]] {
        assert!(calm(rgb, 243, true).into_iter().min().unwrap() > 35);
    }
    // Halfway through a fade the shade is the same at half the brightness.
    let half = calm([120, 120, 0], 120, true);
    let full = calm([240, 240, 0], 240, true);
    assert!((0..3).all(|i| (half[i] as i32 * 2 - full[i] as i32).abs() <= 2));
}

/// The file beside the mod data directory `data` that remembers the view.
pub fn settings_file(data: &Path) -> PathBuf {
    data.with_file_name("Ansicht.ini")
}

/// The view `file` remembers (`true` = HD); `None` before the first choice.
pub fn remembered(file: &Path) -> Option<bool> {
    if let Some(i)=crate::settings::current(){return i.get("Grafik","ansicht").map(|v|v!="Classic");}
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.trim() == "Modern")
}

/// Remembers the view in `file`.
pub fn remember(file: &Path, modern: bool) {
    let name = if modern { "Modern" } else { "Classic" };
    if crate::settings::change(|i|i.set("Grafik","ansicht",name)){return;}
    if let Err(e) = std::fs::write(file, name) {
        eprintln!("{}: {e}", file.display());
    }
}

fn scanline_preview(rgb:&mut [u8],w:usize,s:usize) {
    for (y,row) in rgb.chunks_exact_mut(w*3).enumerate() {
        let coverage=((y%s+1)*2).saturating_sub(s).min(2);
        for c in row {*c=(usize::from(*c)*(255-26*coverage)/255) as u8;}
    }
}

pub struct View {
    pub(crate) available: bool,
    pub(crate) venue: pixel2::Venue,
    pub(crate) options: pixel2::Settings,
    pub(crate) playback: Option<pixel2::Playback>,
    pub(crate) smooth: bool,
    pub(crate) fullscreen:bool,
    pub(crate) scanlines:bool,
    pub(crate) crt:bool,
    pub(crate) classic_scene: bool,
    scene_image: Option<sk::Pixmap>,
    card: Option<match_card::Card>,
    wide: wide::Wide,
    pub modern: bool,
    pub capture: Option<usize>,
    settings: Option<PathBuf>,
    atlas: Option<Atlas>,
    rgb: Vec<u8>,
    last: Option<DisplayFrame>,
}

impl View {
    /// Languages: drops the pictures built so far, whose labels were painted in the
    /// language of that moment; they are built again when they are needed.
    pub(crate) fn forget_labels(&mut self) {
        self.atlas = None;
        self.last = None;
    }

    // Crest cells refer to the same slot numbers in every package. Invalidate
    // the frame comparison, but retain shared artwork, glyphs and portraits.
    pub(crate) fn package_changed(&mut self) {
        self.last = None;
        if let Some(atlas) = &mut self.atlas {
            atlas.portrait_mask = 0b1111;
            for id in [36, 57, 58, 59, 60, 61] {
                atlas.sheets[id] = None;
            }
        }
    }

    pub fn new(data: &Path, enabled: bool) -> Self {
        let capture = std::env::var("BMP_HD_SHOTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .map(|v| v.clamp(3, 12));
        let settings = enabled.then(|| settings_file(data));
        let available = (capture.is_some() || enabled) && crate::assets::available(enabled);
        let modern = crate::package::hd_only()
            || (crate::package::active() && settings.as_deref().and_then(remembered).is_none())
            || capture.is_some()
            || settings
                .as_deref()
                .is_some_and(|path| remembered(path) == Some(true));
        Self {
            available,
            venue: Default::default(),
            options: crate::settings::current().map(|i|pixel2::Settings::parse(&i.section("Pixel-HD"))).unwrap_or_else(||pixel2::Settings::read(data)),
            playback: None,
            smooth: true,
            fullscreen:false,scanlines:false,crt:false,
            classic_scene: false,
            scene_image: None,
            card: None,
            wide: Default::default(),
            modern: modern && available,
            capture,
            settings,
            atlas: None,
            rgb: Vec::new(),
            last: None,
        }
    }

    pub(crate) fn show_midfield(&mut self, kits: Option<[[u8; 3]; 12]>) {
        self.scene_image = Some(pixel2::midfield(self.venue, kits));
    }

    pub(crate) fn scene_visible(&self) -> bool {
        self.available && self.scene_image.is_some()
    }

    pub(crate) fn close_scene(&mut self) {
        self.scene_image = None;
    }

    pub(crate) fn update_scene(&mut self, now: f64) -> bool {
        if let Some(player) = &mut self.playback
            && let Some(image) = player.update(now, self.smooth)
        {
            self.scene_image = Some(image);
            return true;
        }
        false
    }

    /// Whether `frame` is shown in HD: in the HD view every frame, in Classic the title and optional HD scene layer.
    pub fn shows(&self, frame: &DisplayFrame) -> bool {
        self.modern
            || (self.available
                && frame.art[..WIDTH * frame.height / 2]
                    .iter()
                    .any(|cell| cell.sheet == TITLE_SCREEN ||
                        (!self.classic_scene && self.scene_image.is_some() && cell.sheet == MATCH_SCENE)))
    }

    /// Switches between the original look and HD and remembers the choice.
    pub fn toggle(&mut self) {
        if !self.available || crate::package::hd_only() {
            return;
        }
        self.modern = !self.modern;
        self.wide.reset_pointer();
        self.last = None;
        if let Some(path) = &self.settings {
            remember(path, self.modern);
        }
    }

    pub(crate) fn load_graphics(&mut self){
        let Some(path)=&self.settings else{return};
        let s=crate::settings::current().map(|i|i.section("Grafik")).unwrap_or_else(||std::fs::read_to_string(path.with_file_name("Grafik.ini")).unwrap_or_default());
        for line in s.lines() {
            match line {
                "ratio=16:9"=>self.wide.enabled=true,
                "zwischenbilder=0"=>self.smooth=false,
                "vollbild=1"=>self.fullscreen=true,
                "scanlines=1"=>self.scanlines=true,
                "crt=1"=>self.crt=true,
                "stadion=0"=>self.options.individual=false,
                "szenen=BMP" if !crate::package::hd_only()=>self.classic_scene=true,
                _=>{}
            }
        }
    }

    pub(crate) fn save_graphics(&self){
        let Some(path)=&self.settings else{return};
        let content=format!("vollbild={}\nscanlines={}\ncrt={}\nstadion={}\nszenen={}\n",
            self.fullscreen as u8,self.scanlines as u8,self.crt as u8,self.options.individual as u8,
            if self.classic_scene {"BMP"} else {"HD"});
        if crate::settings::change(|i|{
            for (k,v) in content.lines().filter_map(|l|l.split_once('=')){i.set("Grafik",k,v);}
            i.set("Grafik","ratio",if self.wide.enabled{"16:9"}else{"4:3"});
            i.set("Grafik","zwischenbilder",if self.smooth{"1"}else{"0"});
        }){return;}
        if let Err(e)=std::fs::write(path.with_file_name("Grafik.ini"),content){eprintln!("Grafik.ini: {e}");}
    }

    pub(crate) fn carousel_edges(&mut self, codes:[u8;2]) {
        self.wide.neighbours=codes;
    }

    pub fn widescreen(&self) -> bool {
        self.modern && self.wide.enabled
    }

    pub fn toggle_aspect(&mut self) {
        if self.modern && self.available {
            self.wide.enabled = !self.wide.enabled;
            self.wide.reset_pointer();
            self.last = None;
        }
    }

    pub fn mouse(&mut self,x:i32,y:i32) -> (i32,i32,bool) {
        if self.widescreen() { self.wide.mouse(x,y) } else { (x,y,false) }
    }

    pub fn output_width(&self,s:usize) -> usize {
        if self.widescreen() { (wide::WIDE*s+1)/3 } else { WIDTH*s }
    }

    pub fn save(&mut self, frame: &DisplayFrame, dir: &Path, name: &str) -> std::io::Result<()> {
        let s = self.capture.unwrap();
        let dest = dir.join(format!("{name}-hd.png"));
        let w = self.output_width(s);
        let h = frame.height * s / 2;
        if self.shows(frame) {
            let lines=self.scanlines;
            let crt=self.crt;
            let image=self.render(frame,s);
            if !lines && !crt {return write_rgb_png(&dest,w as u32,h as u32,image);}
            let mut rgb=image.to_vec();
            if crt {crate::video::crt_filter(&mut rgb,w);}
            if lines {scanline_preview(&mut rgb,w,s);}
            return write_rgb_png(&dest,w as u32,h as u32,&rgb);
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        let colours = frame.dac.map(|c| c.map(Vga::dac_to_rgb8));
        for y in 0..h {
            for x in 0..w {
                let pixel = frame.pixels[y * 2 / s * DISPLAY_W + x * 2 / s];
                rgb.extend_from_slice(&colours[pixel as usize]);
            }
        }
        if self.crt {crate::video::crt_filter(&mut rgb,w);}
        if self.scanlines {scanline_preview(&mut rgb,w,s);}
        write_rgb_png(&dest, w as u32, h as u32, &rgb)
    }

    pub(crate) fn notice(&mut self, saved: Option<crate::gfx::BitmapId>) {
        self.wide.notice = saved;
    }

    pub(crate) fn prepare_windows(&mut self, frame: &DisplayFrame, g: &crate::gfx::Gfx, ui: &crate::gfx::Ui) {
        if self.widescreen() {
            self.wide.prepare(frame, g, ui);
        }
    }

    pub fn render(&mut self, frame: &DisplayFrame, s: usize) -> &[u8] {
        let wide = self.widescreen();
        if wide && self.wide.backdrop.is_some() {
            self.flat(frame, s);
            self.wide.capture(&self.rgb, s);
        }
        let backdrop = self.wide.backdrop.take();
        let base = backdrop.as_deref().filter(|_|wide).unwrap_or(frame);
        let light = self.flat(base, s);
        if wide {
            return self.wide.compose(&self.rgb,base,s,self.atlas.as_mut().unwrap(),light,self.card.as_mut());
        }
        &self.rgb
    }

    fn flat(&mut self, frame: &DisplayFrame, s: usize) -> u32 {
        if self.atlas.as_ref().is_none_or(|a| a.scale != s) {
            self.atlas = Some(Atlas::new(s));
            self.last = None;
        }
        let card_width = self.output_width(s) as u32;
        let atlas = self.atlas.as_mut().unwrap();
        // A sheet is rasterized once per scale, on first use. Some cells have
        // a second layer (e.g. floodlights) installed with the base image.
        let card = self
            .card
            .as_mut()
            .filter(|_| frame.art[0].sheet == match_card::SHEET)
            .map(|card| card.image(s as u32, card_width));
        let mut needed = [false; SHEET_COUNT];
        for cell in &frame.art[..WIDTH * frame.height / 2] {
            if cell.sheet == office_art::PORTRAITS {
                let slot = u32::from(cell.x) / 41;
                if slot < 30 && atlas.portrait_mask & (1 << slot) == 0 {
                    if let Some(img) = crate::package::portrait(slot + 1) {
                        let sheet = atlas.sheets[office_art::PORTRAITS as usize].as_mut().unwrap();
                        office_art::put_face(sheet, s as u32, slot, &img);
                    }
                    atlas.portrait_mask |= 1 << slot;
                }
            }
            if let Some(flag) = needed.get_mut(cell.sheet as usize) {
                *flag = true;
            }
        }
        // The office icons have localized competition names. Defer rebuilding
        // them until the office is actually shown after selecting a club.
        let package = bmp_game::mod2026::package_index();
        if (needed[3] || needed[5]) && atlas.icon_package != package {
            atlas.sheets[3] = Some(office_art::icons(s, atlas.sheets[5].as_ref().unwrap()));
            atlas.icon_package = package;
        }
        for (id, used) in needed.into_iter().enumerate() {
            if used && atlas.sheets[id].is_none() {
                facilities::install(&mut atlas.sheets, s as u32, id);
            }
        }
        // This full-screen bitmap is only needed during startup. Release it once
        // the title has been replaced, especially at high display scales.
        let title = &mut atlas.sheets[TITLE_SCREEN as usize];
        if title.is_some() && !needed[TITLE_SCREEN as usize] {
            *title = None;
        }
        let colours = frame.dac.map(|c| c.map(Vga::dac_to_rgb8));
        let light = colours[..32].iter().flatten().copied().max().unwrap_or(0) as u32;
        let scene_only = !self.modern && !self.classic_scene && self.scene_image.is_some()
            && frame.art[..WIDTH*frame.height/2].iter().any(|c|c.sheet==MATCH_SCENE);
        let desk = !scene_only && wide::office(frame);
        let previous = self
            .last
            .as_ref()
            .filter(|old| old.height == frame.height && old.dac == frame.dac && wide::office(old) == desk);
        let stride = WIDTH * s * 3;
        self.rgb.resize(stride * frame.height / 2 * s, 0);
        for i in 0..WIDTH * frame.height / 2 {
            let (x, y) = (i % WIDTH, i / WIDTH);
            // Center the desk furniture around row 75. Keep the cursor in screen space.
            let sy = match (desk, x, y) {
                (true, 12..=57 | 183..=228, 50..=98) => y + 4,
                (true, 59..=182, 47..=101) => y + 1,
                (true, 59..=182, 102) => 47,
                _ => y,
            };
            let source = sy * WIDTH + x;
            let mut cell = frame.art[source];
            // Static trim is already centered in desk.svg. Only the dynamic
            // layers (including text drawn over stone) need repositioning.
            if desk && cell.sheet == 23 && sy != y {
                cell.y = (y - 41) as _;
            }
            cell.cursor = frame.art[i].cursor;
            let offset = sy * 2 * DISPLAY_W + x * 2;
            if let Some(old) = previous
                && !matches!(cell.sheet, MATCH_SCENE | EVENT_ART)
                && old.art[source] == frame.art[source]
                && old.art[i].cursor == cell.cursor
                && old.pixels[offset..offset + 2] == frame.pixels[offset..offset + 2]
                && old.pixels[offset + DISPLAY_W..offset + DISPLAY_W + 2]
                    == frame.pixels[offset + DISPLAY_W..offset + DISPLAY_W + 2]
            {
                continue;
            }
            // In mixed mode only opaque pixels of the Classic pointer cover the
            // HD scene. Its transparent margins must not expose the VGA bitmap.
            if scene_only && (!matches!(cell.sheet, MATCH_SCENE | EVENT_ART)
                || (cell.cursor != 0 && crate::gfx::DEFAULT_POINTER[cell.cursor as usize - 1] != 0))
            {
                // Sample the original 2x framebuffer for the surrounding UI.
                for dy in 0..s {
                    let start=(y*s+dy)*stride+x*s*3;
                    for dx in 0..s {
                        let j=start+dx*3;
                        let index=frame.pixels[offset+dy*2/s*DISPLAY_W+dx*2/s];
                        self.rgb[j..j+3].copy_from_slice(&colours[index as usize]);
                    }
                }
                continue;
            }
            if cell.sheet == TITLE_SCREEN {
                atlas.sheets[TITLE_SCREEN as usize].get_or_insert_with(|| {
                    let src = crate::assets::image("title-screen.webp");
                    let (w, h) = (320 * s as u32, 240 * s as u32);
                    let mut image = sk::Pixmap::new(w, h).unwrap();
                    office_art::paint(
                        &mut image,
                        &src,
                        [0, 0, src.width(), src.height()],
                        [0, 0, w, h],
                    );
                    image
                });
            }
            let sheet = match cell.sheet {
                match_card::SHEET => card,
                crests::SHEET => atlas.crests.get(cell.width as usize, s),
                200..=229 | MOD_PHOTO => Some(press::photo(&mut atlas.photo, cell, s as u32)),
                id => atlas
                    .sheets
                    .get(if id == 5 { 3 } else { id as usize })
                    .and_then(Option::as_ref),
            };
            let overlay = if cell.width == 0 {
                None
            } else {
                match cell.sheet {
                    9..=20 => atlas.sheets[40].as_ref(),
                    41 => atlas.sheets[41].as_ref(),
                    37 => atlas.sheets[37].as_ref(),
                    46 => atlas.sheets[32].as_ref(),
                    _ => None,
                }
            };
            let tint = |rgb: [u8; 3]| rgb.map(|v| ((v as u32 * light + 127) / 255) as u8);
            // The text and the date line of the inbox's messages get colours of their own.
            let message = cell.sheet == 4 && (cell.width, cell.height) == MESSAGE_PANEL;
            let layer = |ink: Ink| {
                (ink.id != 0).then(|| {
                    let dark = matches!(cell.background, 0 | 8) && matches!(cell.sheet, 0 | 1 | 4);
                    let col = match ink.colour {
                        4 if cell.sheet == 23 => tint([49, 52, 72]),
                        255 if cell.sheet == 23 => tint([13, 23, 45]),
                        1 if matches!(cell.sheet, 38 | 45 | 46) => tint([224, 236, 255]),
                        3 if cell.sheet == 45 => tint([255, 207, 96]),
                        4 if dark => tint([152, 183, 229]),
                        11 if dark => tint([255, 221, 146]),
                        1 if cell.background == 8 || cell.sheet == 4 => tint([224, 234, 255]),
                        0x18 if message => tint([224, 234, 255]),
                        0x19 if message => tint([255, 207, 96]),
                        4 if cell.background == 6 => tint([188, 204, 238]),
                        19 if matches!(cell.background, 6 | 8 | 0) => tint([255, 193, 78]),
                        c if dark && c != 0 && c != 255 => {
                            let rgb = colours[c as usize];
                            let peak = rgb.into_iter().max().unwrap() as u32;
                            if peak > 0 && peak * 5 < light * 4 {
                                rgb.map(|channel| {
                                    ((channel as u32 * light * 3 / peak + light) / 5) as u8
                                })
                            } else {
                                rgb
                            }
                        }
                        c => colours[c as usize],
                    };
                    (&atlas.masks[ink.id as usize - 1], col, ink)
                })
            };
            // The yellow bar of a selected line: dark text stands out best on its gold.
            let [r, g, b] = colours[cell.background as usize].map(u32::from);
            let selected = light > 0 && r.min(g) * 5 > light * 4 && b * 4 < light;
            let layer = |ink: Ink| {
                layer(ink).map(|(mask, colour, ink)| {
                    let colour = match selected {
                        true => tint([13, 23, 45]),
                        false => match ink.tone {
                            TextTone::Palette => calm(colour, light, false),
                            TextTone::Midfield => tint([196, 184, 145]),
                            TextTone::Forward => tint([255, 203, 110]),
                            TextTone::Offer => tint([255, 255, 255]),
                        },
                    };
                    (mask, colour, ink)
                })
            };
            let ink = layer(cell.ink);
            let shadow = layer(cell.shadow);
            let panel_blue = |py: usize, height: usize| {
                let d = (py * 24 / (height * s).max(1)) as u8;
                tint([29 - d / 2, 54 - d, 109 - d * 2])
            };
            let solid = if cell.background == 8 && cell.sheet <= 1 {
                tint([10, 26, 69])
            } else {
                calm(colours[cell.background as usize], light, true)
            };
            for dy in 0..s {
                let start = (y * s + dy) * stride + x * s * 3;
                let row = &mut self.rgb[start..start + 3 * s];
                for (dx, pixel) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                    let mut rgb = if let Some(sheet) = sheet {
                        let j = (cell.y as usize * s + dy) * sheet.width() as usize
                            + cell.x as usize * s
                            + dx;
                        if let Some(p) = sheet.pixels().get(j) {
                            let col = tint([p.red(), p.green(), p.blue()]);
                            if cell.sheet == crests::SHEET {
                                // The game's full white is DAC 60 (243 in RGB).
                                // Keep SVG colours unmodified outside fades.
                                [p.red(), p.green(), p.blue()]
                                    .map(|v| ((v as u32 * light.min(243) + 121) / 243) as u8)
                            } else if cell.sheet == 36 {
                                // Trophy strip starts 14 rows below the top of the career panel.
                                let mut bg = panel_blue((14 + cell.y as usize) * s + dy, 181);
                                for (v, c) in bg.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                                    *v = ((*v as u32 * (255 - p.alpha() as u32)
                                        + c as u32 * light
                                        + 127)
                                        / 255) as u8;
                                }
                                bg
                            } else if cell.sheet == 5 {
                                // Composite premultiplied silk and spider over the dimmed icon.
                                let web = atlas.sheets[5].as_ref().unwrap();
                                let wx = (1 + cell.x as usize % 33) * s + dx;
                                let wy = (1 + cell.y as usize % 24) * s + dy;
                                let p = web.pixels()[wy * web.width() as usize + wx];
                                let mut rgb = tint([p.red(), p.green(), p.blue()]);
                                for (dst, src) in rgb.iter_mut().zip(col) {
                                    let behind = src as u32 * 3 * (255 - p.alpha() as u32) / (5 * 255);
                                    *dst = dst.saturating_add(behind as u8);
                                }
                                rgb
                            } else {
                                col
                            }
                        } else {
                            solid
                        }
                    } else if cell.sheet == MATCH_SCENE
                        && !self.classic_scene
                        && let Some(img) = &self.scene_image
                    {
                        // Sample at pixel centres to keep the retro edges sharp at odd scales.
                        let sx = cell.x as usize * 4 + (dx * 4 + 2) / s;
                        let sy = cell.y as usize * 4 + (dy * 4 + 2) / s;
                        let p = img.pixels()[sy * img.width() as usize + sx];
                        let pitch=[p.red(),p.green(),p.blue()];
                        tint(if !(1..=4).contains(&cell.width) {pitch} else {
                            medics::pixel(sx as i32-151*4,sy as i32-84*4,cell.width as u8-1).unwrap_or(pitch)
                        })
                    } else if charts::is_chart(cell) {
                        tint(charts::pixel(cell, dx, dy, s))
                    } else if cell.sheet == 4 {
                        let px = cell.x as usize * s + dx;
                        let py = cell.y as usize * s + dy;
                        let right = (cell.width as usize * s).saturating_sub(px + 1);
                        let bottom = (cell.height as usize * s).saturating_sub(py + 1);
                        let edge = px.min(py).min(right).min(bottom);
                        if edge * 3 < s {
                            tint([9, 17, 36])
                        } else if edge < s {
                            if px.min(py) < right.min(bottom) {
                                tint([172, 191, 224])
                            } else {
                                tint([72, 93, 136])
                            }
                        } else if cell.background == 8 {
                            panel_blue(py, cell.height as usize)
                        } else {
                            solid
                        }
                    } else if cell.sheet == 1 || ink.is_some() {
                        solid
                    } else if cell.cursor != 0 {
                        colours[cell.under_cursor[(dy * 2 / s) * 2 + dx * 2 / s] as usize]
                    } else {
                        colours[frame.pixels[offset + dy * 2 / s * DISPLAY_W + dx * 2 / s] as usize]
                    };
                    if let Some(top) = overlay {
                        let j = (cell.height as usize * s + dy) * top.width() as usize
                            + (cell.width as usize - 1) * s
                            + dx;
                        if let Some(p) = top.pixels().get(j) {
                            for (v, c) in rgb.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                                *v = ((*v as u32 * (255 - p.alpha() as u32)
                                    + c as u32 * light
                                    + 127)
                                    / 255) as u8;
                            }
                        }
                    }
                    for (mask, colour, glyph) in [shadow, ink].into_iter().flatten() {
                        let phase =
                            glyph.phase as usize + glyph.step as usize * (2 * dx + 1) / (2 * s);
                        // The rest of the column belongs to the next letter with its own width.
                        let (mask, phase) = if phase >= ONE {
                            let this = glyph.id as usize - 1;
                            let next =
                                this / typeface::SLOTS * typeface::SLOTS + glyph.next as usize;
                            let rest =
                                (phase - ONE) * typeface::share(this) / typeface::share(next);
                            (&atlas.masks[next], rest.min(ONE - 1))
                        } else {
                            (mask, phase)
                        };
                        let w = mask.width() as usize;
                        let line = (glyph.y as usize * s + dy) * w;
                        let mid = (phase * w / ONE).clamp(1, w - 2);
                        let alpha = mask.pixels()[line + mid - 1..=line + mid + 1]
                            .iter()
                            .map(|p| p.alpha() as u32)
                            .sum::<u32>()
                            / 3;
                        for c in 0..3 {
                            rgb[c] =
                                ((rgb[c] as u32 * (255 - alpha) + colour[c] as u32 * alpha + 127)
                                    / 255) as u8;
                        }
                    }
                    if cell.cursor != 0 && !scene_only && !(self.modern && self.wide.enabled) {
                        let k = (cell.cursor - 1) as usize;
                        let cursor = atlas.sheets[CURSOR].as_ref().unwrap();
                        let j = (k / 11 * s + dy) * 11 * s + k % 11 * s + dx;
                        let p = cursor.pixels()[j];
                        for (v, c) in rgb.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                            *v = ((*v as u32 * (255 - p.alpha() as u32) + c as u32 * light + 127)
                                / 255) as u8;
                        }
                    }
                    pixel.copy_from_slice(&rgb);
                }
            }
        }
        if let Some(last) = &mut self.last {
            last.clone_from(frame);
        } else {
            self.last = Some(frame.clone());
        }
        light
    }
}

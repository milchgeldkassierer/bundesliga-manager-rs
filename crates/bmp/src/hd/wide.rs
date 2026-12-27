//! Reflow complete UI blocks. Every horizontal slice uses the same mapping
//! for display and picking. Coordinates before expansion are DOS pixels.
use super::{Atlas, CURSOR, DisplayFrame, WIDTH, office_art};

const BASE: usize = WIDTH * 3;
pub const WIDE: usize = 1280;
const EXTRA: usize = WIDE - BASE;
pub const HEIGHT: usize = 720;

// Each seam inserts a fraction of the available space. The second value is
// the cumulative share in seventy-seconds. Keep lettering and sprites in one piece.
type Seams = &'static [(usize, usize)];
mod pages;
mod windows;
type Bands = &'static [(usize, Seams)];
fn band(rows: Bands, y: usize) -> Seams {
    rows.iter()
        .find(|(last, _)| y <= *last)
        .map_or(CENTER, |r| r.1)
}

const CENTER: Seams = &[(0, 36), (320, 72)];
const TEAMS: Seams = &[
    (17, 30),
    (57, 32),
    (98, 34),
    (138, 36),
    (181, 38),
    (221, 40),
    (262, 42),
    (302, 72),
];
const HEADER: Seams = &[(4, 36), (316, 72)];
const LABEL: Seams = &[(68, 36), (252, 72)];
const MANAGERS: Seams = &[(0, 9), (80, 27), (160, 45), (240, 63), (320, 72)];
const DESK: Seams = &[(58, 36), (183, 72)];
const MENU: Seams = &[(69, 36), (253, 72)];
// Reserve equal outside margins for submenu groups. The middle half
// of the extra width belongs to panel interiors, not the gaps between them.
const SIDEBAR: Seams = CENTER;
const TITLE: Seams = &[(0, 18), (8, 36), (310, 54), (320, 72)];
const STANDINGS: Seams = &[
    (0, 18),
    (7, 24),
    (146, 30),
    (166, 36),
    (208, 42),
    (243, 48),
    (274, 54),
    (320, 72),
];
const MODES: Seams = &[(0, 18), (106, 36), (209, 54), (320, 72)];
const FOOT: Seams = &[(0, 18), (264, 54), (320, 72)];
const PANEL: Seams = &[(0, 18), (2, 36), (314, 54), (320, 72)];
const STATS: Seams = &[(0, 18), (7, 36), (198, 54), (320, 72)];
const BANNER: Seams = &[(2, 36), (318, 72)];
const EVENT: Seams = &[(0, 18), (3, 36), (317, 54), (320, 72)];
const MANAGER: Seams = &[(0, 54), (320, 72)];
// Both columns always receive half the surplus, even if the second
// slot is empty. Insert space around each club and between stat columns.
const BOARD: Seams = &[
    (4, 9),
    (76, 18),
    (84, 27),
    (154, 36),
    (165, 45),
    (237, 54),
    (245, 63),
    (315, 72),
];
const COUNTERS: Seams = &[
    (5, 5),
    (56, 10),
    (60, 14),
    (125, 22),
    (138, 30),
    (154, 36),
    (166, 41),
    (217, 46),
    (221, 50),
    (286, 58),
    (299, 66),
    (315, 72),
];
const MATCH: Seams = &[(12, 18), (64, 36), (255, 54), (308, 72)];

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Layout {
    #[default]
    Center,
    Page(Bands),
    Selection,
    Office,
    Mail,
    Scores,
    Credits,
    Sidebar,
    Table,
    Panel,
    Stats,
    Match {
        scene: Option<usize>,
    },
    Banner,
    Holiday,
    ManagerEvent,
}
pub(super) fn office(frame: &DisplayFrame) -> bool {
    matches!(Layout::detect(frame), Layout::Office | Layout::Mail)
}

impl Layout {
    fn detect(frame: &DisplayFrame) -> Self {
        if frame.height != 480 {
            return Self::Center;
        }
        let art = &frame.art[..WIDTH * 240];
        let sheet = |x: usize, y: usize| art[y * WIDTH + x].sheet;
        // A scene replaces one half of the live board. Inspect both halves,
        // including the intervals when the clock is the only moving element.
        // Upper highlights cover the first twelve rows of the lower boards.
        if sheet(4, 1) == 38 || sheet(4, 135) == 38 {
            let scene = [0, 113]
                .into_iter()
                .find(|&y| (y + 5..y + 103).any(|line| sheet(70, line) == super::MATCH_SCENE));
            return Self::Match { scene };
        }
        if matches!(sheet(0, 0), super::match_card::SHEET | super::END_SCREEN)
            || [(1, 0), (80, 18), (161, 19)].into_iter().all(|(y, color)| {
                [2, 317]
                    .into_iter()
                    .all(|x| frame.pixels[y * 2 * super::DISPLAY_W + x * 2] == color)
            }) && frame.pixels[0] == 11
        {
            return Self::Banner;
        }
        if matches!(sheet(138, 54), 55 | 56) && sheet(180, 105) == sheet(138, 54) {
            return Self::Holiday;
        }
        if sheet(8, 8) == 22
            && sheet(30, 40) == 22
            && sheet(250, 80) == 22
            && sheet(276, 20) == office_art::PORTRAITS
            && sheet(277, 70) != 22
            && sheet(8, 220) == 22
        {
            return Self::ManagerEvent;
        }
        if sheet(245, 48) == 39 && sheet(10, 10) == office_art::TITLE {
            return Self::Credits;
        }
        if sheet(30, 8) == 45 && sheet(290, 228) == 45 {
            return Self::Scores;
        }
        let mail = art[115 * WIDTH + 60];
        if (mail.width, mail.height) == super::MESSAGE_PANEL && sheet(7, 44) == 23 {
            return Self::Mail;
        }
        // Never split an overlaid options window, message or load dialog.
        if sheet(12, 105) == 35
            && sheet(5, 42) == 34
            && !art
                .iter()
                .any(|c| matches!(c.sheet, 33 | 44) || (c.sheet == 4 && c.width > 60))
        {
            return Self::Selection;
        }
        if sheet(7, 44) == 23
            && sheet(310, 44) == 23
            && sheet(10, 10) == office_art::TITLE
            && !art.iter().any(|c| c.sheet == 4 && c.width > 60)
        {
            return Self::Office;
        }
        let exit = matches!(sheet(269, 194), 24 | 25);
        if let Some(rows) = pages::detect(frame, exit) {
            return Self::Page(rows);
        }
        let panel = art[8 * WIDTH + 5];
        if exit
            && panel.sheet == 4
            && (panel.width, panel.height) == (315, 186)
            && (2..188).all(|y| [2, 314].into_iter().all(|x| art[y * WIDTH + x].ink.id == 0))
        {
            return Self::Panel;
        }
        if exit
            && panel.sheet == 4
            && (panel.width, panel.height) == (196, 181)
            && art[8 * WIDTH + 207].width == 109
            && (8..232).all(|y| {
                [7, 198, 203]
                    .into_iter()
                    .all(|x| art[y * WIDTH + x].ink.id == 0)
            })
        {
            return Self::Stats;
        }
        if exit
            && !art
                .iter()
                .any(|c| c.sheet == 4 && c.width > 60 && c.width < 300)
            && (8..=10).any(|y| {
                (5..=9).any(|x| {
                    let c = art[y * WIDTH + x];
                    c.sheet == 4
                        && (307..=310).contains(&c.width)
                        && (179..=182).contains(&c.height)
                })
            })
            && [31, 133, 235].iter().all(|x| {
                (174..185).any(|y| {
                    let c = art[y * WIDTH + x];
                    c.sheet == 4 && c.width < 90
                })
            })
        {
            return Self::Table;
        }
        if (0..240).any(|y| matches!(sheet(267, y), 24 | 25))
            && (0..240).all(|y| sheet(262, y) == 22)
        {
            return Self::Sidebar;
        }
        Self::Center
    }
    fn seams(self, y: usize) -> Seams {
        match (self, y) {
            (Self::Page(rows), _) => band(rows, y),
            (Self::Selection, 41..=87) => TEAMS,
            (Self::Selection, 88..=104) => LABEL,
            (Self::Selection, 105..) => MANAGERS,
            (Self::Office | Self::Mail, 41..=109) => DESK,
            (Self::Mail, 110..) => &[(55, 36), (264, 72)],
            (Self::Office, 110..) => MENU,
            (Self::Sidebar, _) => SIDEBAR,
            (Self::Panel, 2..=189) => PANEL,
            (Self::Panel, 190..) => FOOT,
            (Self::Stats, 8..=234) => STATS,
            (Self::Table, 8..=17) => TITLE,
            (Self::Table, 18..=169) => STANDINGS,
            (Self::Table, 170..=190) => MODES,
            (Self::Table, 191..) => FOOT,
            (
                Self::Match {
                    scene: Some(top), ..
                },
                _,
            ) if (top..top + 127).contains(&y) => {
                if y >= top + 105 {
                    BANNER
                } else {
                    MATCH
                }
            }
            (Self::Match { .. }, 0..=75 | 115..=190) => BOARD,
            (Self::Match { .. }, 76..=113 | 191..=228) => COUNTERS,
            (Self::Banner, _) => BANNER,
            (Self::Holiday, _) => EVENT,
            (Self::ManagerEvent, 0..=104) => MANAGER,
            _ => CENTER,
        }
    }
}

pub(super) fn side_width(scale: u32) -> u32 {
    shift(36, scale as usize) as u32
}

fn shift(share: usize, s: usize) -> usize {
    (EXTRA * share * s + 108) / 216
}
fn forward(x: usize, seams: Seams) -> usize {
    let fraction = seams
        .iter()
        .take_while(|&&(cut, _)| cut <= x)
        .last()
        .map_or(0, |p| p.1);
    x * 3 + shift(fraction, 3)
}
fn inverse(x: usize, seams: Seams) -> (usize, bool) {
    let mut offset = 0;
    for &(cut, share) in seams {
        if x < cut * 3 + offset {
            break;
        }
        offset = shift(share, 3);
        if x < cut * 3 + offset {
            return (cut.min(319), true);
        }
    }
    (((x - offset) / 3).min(319), false)
}

#[derive(Default)]
pub(super) struct Wide {
    pub enabled: bool,
    layout: Layout,
    pointer: Option<(usize, usize)>,
    pub neighbours: [u8; 2],
    header: bool,
    scores: Option<resvg::tiny_skia::Pixmap>,
    pub(super) backdrop: Option<Box<DisplayFrame>>,
    windows: Vec<windows::Window>,
    pub(super) notice: Option<crate::gfx::BitmapId>,
    rgb: Vec<u8>,
}
impl Wide {
    fn seams(&self, y: usize) -> Seams {
        if self.header && y < 41 {
            HEADER
        } else {
            self.layout.seams(y)
        }
    }
    pub fn reset_pointer(&mut self) {
        self.pointer = None;
    }
    pub fn mouse(&mut self, x: i32, y: i32) -> (i32, i32, bool) {
        let px = x.clamp(0, WIDE as i32 - 1) as usize;
        let py = y.clamp(0, HEIGHT as i32 - 1) as usize;
        self.pointer = Some((px, py));
        for win in &self.windows {
            if win.contains(px, py / 3, win.offset()) {
                return (((px - win.offset()) / 3) as i32, (py / 3) as i32, false);
            }
        }
        if self.seams(py / 3) == pages::STADIUM && (15..100).contains(&(py / 3)) {
            let left = 18 + shift(18, 3);
            let span = 426 + shift(23, 3) - shift(18, 3);
            if (left..left + span).contains(&px) {
                return (
                    (6 + (px - left) * 142 / span) as i32,
                    (py / 3) as i32,
                    false,
                );
            }
        }
        let (col, gap) = inverse(px, self.seams(py / 3));
        // The entire crest rail scrolls, including its two extra clubs.
        let gap = gap
            && !(matches!(self.layout, Layout::Page(_))
                && pages::active_gap(self.seams(py / 3), col))
            && !(self.layout == Layout::Selection && (48..86).contains(&(py / 3)))
            && !(self.header && py / 3 < 41);
        // The original rectangle may be wider than its visible overlap
        // with the reflowed list. Never trigger an invisible second button.
        let covered = self
            .windows
            .iter()
            .any(|win| win.contains(col * 3, py / 3, 0));
        (col as i32, (py / 3) as i32, gap || covered)
    }

    pub fn compose(
        &mut self,
        src: &[u8],
        frame: &DisplayFrame,
        s: usize,
        atlas: &mut Atlas,
        light: u32,
        card: Option<&mut super::match_card::Card>,
    ) -> &[u8] {
        self.layout = Layout::detect(frame);
        self.header = frame.height == 480
            && (0..41).all(|y| {
                [0, 4, 316, 319]
                    .into_iter()
                    .all(|x| frame.art[y * WIDTH + x].sheet == office_art::TITLE)
            });
        if self.header && atlas.wings.is_none() {
            atlas.wings = Some(office_art::wings(s));
        }
        let width = (WIDE * s + 1) / 3;
        let sides = card
            .filter(|_| {
                self.layout == Layout::Banner && frame.art[0].sheet == super::match_card::SHEET
            })
            .map(|card| card.sides(s as u32, (width - WIDTH * s) as u32));
        let height = frame.height / 2 * s;
        if self.layout == Layout::Scores
            && self
                .scores
                .as_ref()
                .is_none_or(|p| p.width() as usize != width)
        {
            let goal = crate::assets::image("goal.webp");
            let mut bg = resvg::tiny_skia::Pixmap::new(width as u32, height as u32).unwrap();
            office_art::paint(
                &mut bg,
                &goal,
                [12, 4, goal.width() - 12, goal.height() - 9],
                [0, 0, width as u32, height as u32],
            );
            self.scores = Some(bg);
        }
        self.rgb.resize(width * height * 3, 0);
        let stone = atlas.sheets[22].as_ref().unwrap();
        let stride = WIDTH * s;
        let tile = super::slate();
        let tw = tile.width() as usize;
        let th = tile.height() as usize;
        let mut cursor = None;
        for (i, c) in frame.art[..WIDTH * frame.height / 2].iter().enumerate() {
            if c.cursor != 0 {
                let k = usize::from(c.cursor - 1);
                let x = (i % WIDTH).saturating_sub(k % 11);
                let y = (i / WIDTH).saturating_sub(k / 11);
                let mut pos = (forward(x, self.seams(y)) * s / 3, y * s);
                if let Some((px, py)) = self.pointer {
                    let mapped = inverse(px, self.seams(py / 3)).0;
                    if (mapped.abs_diff(x) <= 1 || self.seams(py / 3) == pages::STADIUM)
                        && (py * frame.height / 2 / HEIGHT).abs_diff(y) <= 1
                    {
                        pos = (px * s / 3, py * height / HEIGHT);
                    }
                }
                if let Some(win) = self.windows.iter().find(|win| win.contains(x * 3, y, 0)) {
                    pos = (x * s + shift(win.anchor, s), y * s);
                    if let Some((px, py)) = self.pointer
                        && (py / 3).abs_diff(y) <= 1
                        && (inverse(px, self.seams(py / 3)).0.abs_diff(x) <= 1
                            || (win.contains(px, py / 3, win.offset())
                                && ((px - win.offset()) / 3).abs_diff(x) <= 1))
                    {
                        pos = (px * s / 3, py * s / 3);
                    }
                }
                cursor = Some(pos);
                break;
            }
        }
        for y in 0..height {
            // The upper scene obscures both club names except for the
            // last few scanlines. Continue the blank LED rows just above
            // the crests instead of showing the clipped letter bottoms.
            let sy = if matches!(self.layout, Layout::Match { scene: Some(0) })
                && (127 * s..130 * s).contains(&y)
            {
                147 * s + (y - 127 * s) % (2 * s)
            } else {
                y
            };
            let row = &src[sy * stride * 3..(sy + 1) * stride * 3];
            let seams = self.seams(y / s);
            let out = &mut self.rgb[y * width * 3..(y + 1) * width * 3];
            if let Some(strips) = sides {
                let left = shift(36, s);
                let from = y * strips.width() as usize;
                let (l, rest) = out.split_at_mut(left * 3);
                let (middle, r) = rest.split_at_mut(row.len());
                middle.copy_from_slice(row);
                for (p, t) in l
                    .chunks_exact_mut(3)
                    .chain(r.chunks_exact_mut(3))
                    .zip(&strips.pixels()[from..])
                {
                    for (dst, v) in p.iter_mut().zip([t.red(), t.green(), t.blue()]) {
                        *dst = ((u32::from(v) * light + 127) / 255) as u8;
                    }
                }
                continue;
            }
            if self.layout == Layout::Credits && y >= 41 * s {
                out.fill(0);
                if y >= 43 * s {
                    let start = shift(36, s) * 3;
                    out[start..start + row.len()].copy_from_slice(row);
                }
                continue;
            }
            if self.layout == Layout::Scores {
                let bg = self.scores.as_ref().unwrap();
                for (p, t) in out.chunks_exact_mut(3).zip(&bg.pixels()[y * width..]) {
                    for (dst, v) in p.iter_mut().zip([t.red(), t.green(), t.blue()]) {
                        *dst = ((v as u32 * light + 127) / 255) as u8;
                    }
                }
                if (10 * s..232 * s).contains(&y) {
                    let a = (35 * s + shift(36, s)) * 3;
                    out[a..a + 750 * s].copy_from_slice(&row[105 * s..855 * s]);
                }
                continue;
            }
            let mut start = 0;
            let mut offset = 0;
            for &(cut, share) in seams {
                // Move the seam inside an inset horizontal rule. Sampling
                // the rule without moving the seam would leave a notch.
                let cells = &frame.art[y / s * WIDTH..][..WIDTH];
                let cut = if matches!(self.layout, Layout::Page(_) | Layout::Panel)
                    && cut < WIDTH
                    && cells[cut].sheet == 4
                    && cells[cut].width >= 150
                {
                    let panel = cells[cut];
                    let rule = |x: usize| {
                        let c = cells[x];
                        c.sheet == 1
                            && c.width == panel.width
                            && c.height == panel.height
                            && c.ink.id == 0
                    };
                    (cut.saturating_sub(3)..=(cut + 3).min(WIDTH - 1))
                        .find(|&x| {
                            // Short colored rank markers are not separators.
                            rule(x)
                                && ((x >= 24 && rule(x - 24)) || (x + 24 < WIDTH && rule(x + 24)))
                        })
                        .unwrap_or(cut)
                } else {
                    cut
                };
                let end = cut * s;
                out[(start + offset) * 3..(end + offset) * 3]
                    .copy_from_slice(&row[start * 3..end * 3]);
                let next = shift(share, s);
                let c = frame.art[y / s * WIDTH + cut.min(319)];
                let bg = cut == 0
                    || cut == WIDTH
                    || c.sheet == 22
                    || (matches!(self.layout, Layout::Office | Layout::Mail) && y / s >= 110)
                    || (self.layout == Layout::Selection && y / s >= 105);
                let gap = &mut out[(end + offset) * 3..(end + next) * 3];
                if self.header && y < 41 * s {
                    let wings = atlas.wings.as_ref().unwrap();
                    let from = y * wings.width() as usize + offset;
                    for (dst, p) in gap.chunks_exact_mut(3).zip(&wings.pixels()[from..]) {
                        for (v, c) in dst.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                            *v = ((u32::from(c) * light + 127) / 255) as u8;
                        }
                    }
                } else if seams == BOARD && c.sheet == 38 && (2..75).contains(&c.y) {
                    // Carry the two-pixel lamp pitch through each insert. Use
                    // the unlettered atlas so names never bleed into the gap.
                    let panel = atlas.sheets[38].as_ref().unwrap();
                    let line = (c.y as usize * s + y % s) * panel.width() as usize;
                    let len = next - offset;
                    let periods = (len + s) / (2 * s);
                    for (i, p) in gap.chunks_exact_mut(3).enumerate() {
                        let phase = (i * periods * 2 * s / len + (c.x as usize % 2) * s) % (2 * s);
                        let lamp = panel.pixels()[line + 2 * s + phase];
                        for (v, c) in p.iter_mut().zip([lamp.red(), lamp.green(), lamp.blue()]) {
                            *v = ((u32::from(c) * light + 127) / 255) as u8;
                        }
                    }
                } else if matches!(self.layout, Layout::Match { .. }) && bg {
                    gap.fill(0);
                } else if bg {
                    // Continue the slate around fixed-size screens and between buttons.
                    for (dx, pixel) in gap.chunks_exact_mut(3).enumerate() {
                        let tx = (end + offset + dx + stride - shift(36, s)) % stride;
                        let p = stone.pixels()[y * stride + tx];
                        for (v, c) in pixel.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                            *v = ((u32::from(c) * light + 127) / 255) as u8;
                        }
                    }
                } else if (c.sheet == 23 && (42..108).contains(&(y / s)))
                    || (c.sheet == 34 && !(46..88).contains(&(y / s)))
                {
                    // Replace the stone grain of the sampled column with a continuous
                    // run of the same tile used by office_art::stone_frame.
                    let ty = (y % s + c.y as usize * s) * 14 / s % th;
                    let grain = |x: usize| {
                        let t = tile.pixels()[ty * tw + (x * 14 / s) % tw];
                        (i32::from(t.green()) - 58) * 5 / 4 * light as i32 / 255
                    };
                    // The sides of the portrait well and the chart are beveled.
                    // Continue the flat desk surface instead of repeating their bright edges.
                    let colour = |sample: usize, k: usize| {
                        i32::from(row[sample * s * 3 + k])
                            - grain(frame.art[y / s * WIDTH + sample].x as usize * s)
                    };
                    let base: [i32; 3] = std::array::from_fn(|k| {
                        if c.sheet == 23 && matches!(cut, 58 | 183) && (47..104).contains(&(y / s))
                        {
                            let blend = (cut - 11) as i32;
                            (colour(11, k) * (219 - blend) + colour(230, k) * blend) / 219
                        } else {
                            colour(cut, k)
                        }
                    });
                    for (i, p) in gap.chunks_exact_mut(3).enumerate() {
                        let delta = grain(c.x as usize * s + i);
                        for k in 0..3 {
                            p[k] = (base[k] + delta).clamp(0, 255) as u8;
                        }
                    }
                } else {
                    // Extend a horizontal bevel or the empty part of the crest rail.
                    for (i, p) in gap.chunks_exact_mut(3).enumerate() {
                        let at = (end + i % s) * 3;
                        p.copy_from_slice(&row[at..at + 3]);
                    }
                }
                start = end;
                offset = next;
            }
            out[(start + offset) * 3..].copy_from_slice(&row[start * 3..]);
            if seams == pages::STADIUM && (15 * s..100 * s).contains(&y) {
                // Add about five percent to the stadium only. All of its
                // overlays are already composited, so they stay registered.
                let left = 6 * s;
                let original = 142 * s;
                let target = original + shift(23, s) - shift(18, s);
                let dest = left + shift(18, s);
                for i in 0..target {
                    let u = i * (original - 1);
                    let x = left + u / (target - 1);
                    let f = u % (target - 1);
                    for k in 0..3 {
                        let j = x * 3 + k;
                        out[(dest + i) * 3 + k] = ((row[j] as usize * (target - 1 - f)
                            + row[j + 3] as usize * f)
                            / (target - 1)) as u8;
                    }
                }
            }
        }
        if self.layout == Layout::Selection {
            // Complete the nine-club strip before painting the pointer. The two
            // outside slots wrap around the same 64 clubs as the DOS carousel.
            for (code, left) in self.neighbours.into_iter().zip([18 * s, width - 56 * s]) {
                let side = 38 * s;
                if let Some(image) = atlas.crests.get(code as usize, s) {
                    for (dy, line) in image.pixels().chunks_exact(side).enumerate() {
                        let at = ((48 * s + dy) * width + left) * 3;
                        for (dst, p) in self.rgb[at..].chunks_exact_mut(3).zip(line) {
                            for (v, c) in dst.iter_mut().zip([p.red(), p.green(), p.blue()]) {
                                *v = ((u32::from(c) * light.min(243) + 121) / 243) as u8;
                            }
                        }
                    }
                } else if crate::package::active()
                    && let Ok(pic) = crate::package::picture(80 + u16::from(code))
                {
                    // Imported DOS packs store palette indices instead of SVG.
                    for dy in 0..side {
                        for dx in 0..side {
                            let at = ((48 * s + dy) * width + left + dx) * 3;
                            let index = pic.pixels[dy / s * 38 + dx / s] as usize;
                            self.rgb[at..at + 3]
                                .copy_from_slice(&frame.dac[index].map(super::Vga::dac_to_rgb8));
                        }
                    }
                }
            }
        }
        for window in self.windows.iter().rev() {
            window.paint(&mut self.rgb, width, s);
        }
        if let Some((x, y)) = cursor {
            let arrow = atlas.sheets[CURSOR].as_ref().unwrap();
            for dy in 0..(11 * s).min(height.saturating_sub(y)) {
                for dx in 0..(11 * s).min(width.saturating_sub(x)) {
                    let p = arrow.pixels()[dy * 11 * s + dx];
                    let at = ((y + dy) * width + x + dx) * 3;
                    for (v, c) in
                        self.rgb[at..at + 3]
                            .iter_mut()
                            .zip([p.red(), p.green(), p.blue()])
                    {
                        *v = ((u32::from(*v) * (255 - u32::from(p.alpha()))
                            + u32::from(c) * light
                            + 127)
                            / 255) as u8;
                    }
                }
            }
        }
        &self.rgb
    }
}

#[test]
fn every_interactive_column_round_trips() {
    for seams in [
        CENTER, HEADER, TEAMS, LABEL, MANAGERS, DESK, MENU, SIDEBAR, TITLE, STANDINGS, MODES, FOOT,
        MATCH, BOARD, COUNTERS, PANEL, STATS, BANNER, EVENT, MANAGER,
    ] {
        for x in 0..WIDTH {
            let at = forward(x, seams);
            for dx in 0..3 {
                assert_eq!(inverse(at + dx, seams), (x, false));
            }
        }
        assert_eq!((0..WIDE).filter(|x| inverse(*x, seams).1).count(), EXTRA);
    }
}

#[test]
fn hot_seat_boards_keep_their_slots_and_crest_targets() {
    let mut wide = Wide::default();
    for scene in [None, Some(0), Some(113)] {
        wide.layout = Layout::Match { scene };
        for top in [0, 115] {
            let y = top + 50;
            if scene.is_some_and(|start| (start..start + 127).contains(&y)) {
                continue;
            }
            assert_eq!(wide.seams(y), BOARD);
            for (base, offset) in [(0, 0), (161, 160)] {
                assert_eq!(forward(base + 3, BOARD), 3 * (base + 3) + offset);
                for (crest, extra) in [(22, 40), (101, 120)] {
                    for x in base + crest..base + crest + 38 {
                        assert_eq!(
                            wide.mouse((3 * x + offset + extra) as i32, (y * 3) as i32),
                            (x as i32, y as i32, false)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn upper_highlight_keeps_the_lower_scoreboards_wide() {
    let mut frame = DisplayFrame::new();
    frame.height = 480;
    frame.art[135 * WIDTH + 4] = super::Cell::asset(38, 1, 20);
    frame.art[5 * WIDTH + 70] = super::Cell::asset(super::MATCH_SCENE, 1, 0);
    let layout = Layout::detect(&frame);
    assert_eq!(layout.seams(50), MATCH);
    assert_eq!(layout.seams(150), BOARD);
    assert_eq!(layout.seams(210), COUNTERS);
}

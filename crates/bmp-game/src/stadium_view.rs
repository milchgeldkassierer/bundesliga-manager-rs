//! MOD2026 (PRD R43): the stadium picture of the stadium screen. The original has twelve
//! pictures of a size and a condition, with two light masts and a score board from a sheet.
//! A mod game shows a stadium rendered for the mod instead: in four sizes, three conditions
//! and three stages of its roof, with the floodlights and the score board of their stage, the
//! stalls and seats of its comfort, the seats in the club's colours and the standing places
//! as grey terraces, and by night where it has floodlights. Not part of the original.
//!
//! The pictures come from `tools/stadium-render.py` and `tools/stadium-convert.py`, which
//! describe the layout of the sheets. Their palette entries are the program's own
//! ([`COLOUR_FIRST`]); no picture of the game uses them.

use bmp_formats::vga::VgaImage;

use crate::mod2026::decode_crest;
use crate::scene_kits::{KIT_COLOUR_COUNT, KIT_COLOUR_FIRST, Rgb};
use crate::state::Manager;

/// Size of the stadium picture in pixels of the 320x240 screen.
pub const WIDTH: u16 = 138;
pub const HEIGHT: u16 = 81;

/// The first palette entry of the stadium picture: right after the kit colours.
pub const COLOUR_FIRST: usize = KIT_COLOUR_FIRST + KIT_COLOUR_COUNT;
/// Colours of the surroundings, the same for every club.
const FIXED_COLOURS: usize = 40;
/// Shades of each of the three colours of the stands: the club's two and the terraces'.
const SHADES: usize = 8;
/// The number of palette entries of the stadium picture.
pub const COLOUR_COUNT: usize = FIXED_COLOURS + 3 * SHADES;
/// The first entry of the seats' shades and that of the terraces'.
const SEATS: u8 = (COLOUR_FIRST + FIXED_COLOURS) as u8;
const TERRACE: u8 = SEATS + 2 * SHADES as u8;

/// The sheet's cells: a row per size and roof, a column per condition (and level).
const ROOFS: u8 = 3;
const LEVELS: u8 = 3;

/// The seats' colours of a club without a kit in the mod's data.
const NO_KIT: [Rgb; 2] = [[30, 80, 190], [110, 160, 230]];
/// The colour of a standing terrace.
const CONCRETE: Rgb = [104, 101, 95];
/// What the seats of a run-down and of a used stadium bleach to, and how far (of 256).
const BLEACHED: Rgb = [118, 118, 112];
const BLEACHING: [u32; 3] = [60, 30, 0];
/// The wooden benches of little comfort, and how much of them the seats have (of 256).
const BENCH: Rgb = [108, 92, 72];
const BENCHES: [u32; 3] = [205, 80, 0];
/// The brightest and the darkest a seat gets in its strongest channel: the colours stay calm,
/// and black seats still show their rows.
const BRIGHTEST: u32 = 172;
const DARKEST: u32 = 46;

macro_rules! sheets {
    ($($file:literal),*) => {
        [$((
            include_bytes!(concat!("../../../docs/mod2026/stadium/", $file)),
            include_bytes!(concat!("../../../docs/mod2026/stadium/hires/", $file)),
        )),*]
    };
}

/// A sheet and its 2x version.
type Sheet = (&'static [u8], &'static [u8]);

/// The sheets by day and by night: the stadium, its stalls, its score boards.
const DAY: [Sheet; 3] = sheets!("day-base.png", "day-stall.png", "day-board.png");
const NIGHT: [Sheet; 3] = sheets!("night-base.png", "night-stall.png", "night-board.png");
/// The floodlights: a stadium with them is shown by night.
const LIGHT: [Sheet; 1] = sheets!("night-light.png");
/// The blocks of seats per size and roof: the share of standing places (1..=255 of 255) from
/// which on a block is a standing terrace.
const BLOCKS: [Sheet; 1] = sheets!("blocks.png");

/// What the picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StadiumView {
    /// 0..=3: up to 14 000, 34 000, 54 000 places, more.
    pub size: u8,
    /// 0..=2: no covered places, some, three of four.
    pub roof: u8,
    /// The share of the standing places in all places, of 255.
    pub standing: u8,
    /// 0..=2: run-down, used, new.
    pub look: u8,
    /// 0..=2: wooden benches, a beer wagon and portable toilets; some stalls; all of them.
    pub comfort: u8,
    /// 0..=3: the stage of the floodlights and of the score board.
    pub lights: u8,
    pub board: u8,
}

impl StadiumView {
    /// The view of the stadium of `m`.
    pub fn of(m: &Manager) -> Self {
        let places = m.stadium[0][0].saturating_add(m.stadium[1][0]);
        let standing = i64::from(m.stadium[1][0].max(0)) * 255 / i64::from(places.max(1));
        let covered = m.stadium[2][0];
        let grade = |v: i32| ((v - 1) / 2).clamp(0, 2) as u8;
        let stage = |v: i32| v.clamp(0, i32::from(LEVELS)) as u8;
        Self {
            size: [14_000, 34_000, 54_000]
                .iter()
                .filter(|&&p| places > p)
                .count() as u8,
            roof: if covered <= 0 {
                0
            } else if i64::from(covered) * 4 >= i64::from(places) * 3 {
                2
            } else {
                1
            },
            standing: standing.min(255) as u8,
            look: grade(m.stadium[5][0]),
            comfort: grade(m.stadium[6][0]),
            lights: stage(m.stadium[3][0]),
            board: stage(m.stadium[4][0]),
        }
    }

    /// By night with floodlights, else by day.
    fn sheets(&self) -> &'static [Sheet; 3] {
        if self.lights > 0 { &NIGHT } else { &DAY }
    }

    /// The picture and its 2x version, in the palette entries from [`COLOUR_FIRST`] on.
    pub fn pictures(&self) -> Result<(VgaImage, VgaImage), String> {
        let [base, stall, board] = self.sheets();
        let cell = ROOFS * self.size + self.roof;
        let draw = |pick: fn(&Sheet) -> &'static [u8], scale: usize| {
            let mut image = VgaImage {
                width: scale as u16 * WIDTH,
                height: scale as u16 * HEIGHT,
                pixels: vec![0; scale * scale * usize::from(WIDTH) * usize::from(HEIGHT)],
            };
            let level = |level: u8| LEVELS * self.look + level - 1;
            lay(&mut image, pick(base), cell, self.look)?;
            let mut blocks = VgaImage {
                pixels: vec![0; image.pixels.len()],
                ..image
            };
            lay(&mut blocks, pick(&BLOCKS[0]), self.size, self.roof)?;
            for (p, &from) in image.pixels.iter_mut().zip(&blocks.pixels) {
                if (SEATS..TERRACE).contains(p) && from != 0 && from <= self.standing {
                    *p = TERRACE + (*p - SEATS) % SHADES as u8;
                }
            }
            lay(&mut image, pick(stall), cell, level(self.comfort + 1))?;
            if self.lights > 0 {
                lay(&mut image, pick(&LIGHT[0]), cell, level(self.lights))?;
            }
            if self.board > 0 {
                lay(&mut image, pick(board), cell, level(self.board))?;
            }
            Ok::<_, String>(image)
        };
        Ok((draw(|s| s.0, 1)?, draw(|s| s.1, 2)?))
    }

    /// The colours of the entries from [`COLOUR_FIRST`] on for a club with the colours `club`
    /// ([`crate::scene_kits::club_colours`]).
    pub fn colours(&self, club: Option<[Rgb; 2]>) -> Result<[Rgb; COLOUR_COUNT], String> {
        let reader = png::Decoder::new(self.sheets()[0].0)
            .read_info()
            .map_err(|e| e.to_string())?;
        let entries = reader
            .info()
            .palette
            .as_deref()
            .and_then(|p| p.get(3 * COLOUR_FIRST..3 * (COLOUR_FIRST + COLOUR_COUNT)))
            .ok_or("no palette")?;
        let mut colours = [[0; 3]; COLOUR_COUNT];
        colours.copy_from_slice(entries.as_chunks().0);
        let [first, second] = club.unwrap_or(NO_KIT).map(|c| self.seat_colour(c));
        for (shades, colour) in colours[FIXED_COLOURS..]
            .as_chunks_mut::<SHADES>()
            .0
            .iter_mut()
            .zip([first, second, CONCRETE])
        {
            for shade in shades {
                let part = u16::from(shade[0]);
                *shade = colour.map(|v| (u16::from(v) * part / 255) as u8);
            }
        }
        Ok(colours)
    }

    /// The colour of a seat in full light: the club's, calmed down, bleached by the age of
    /// the stadium, and with little comfort the wood of a bench.
    fn seat_colour(&self, club: Rgb) -> Rgb {
        let [r, g, b] = club.map(u32::from);
        let grey = (54 * r + 183 * g + 19 * b) / 256;
        let pale = [r, g, b].map(|v| (43 * grey + 57 * v) / 100);
        let top = pale.into_iter().max().unwrap_or(0).max(BRIGHTEST);
        let calm = pale.map(|v| (v * BRIGHTEST / top * 216 + 100 * 40) / 256);
        let lift = DARKEST.saturating_sub(calm.into_iter().max().unwrap_or(0));
        let seat = calm.map(|v| (v + lift) as u8);
        let wood = blend(seat, BENCH, BENCHES[usize::from(self.comfort.min(2))]);
        blend(wood, BLEACHED, BLEACHING[usize::from(self.look.min(2))])
    }
}

/// `share` of 256 of `b` in `a`.
fn blend(a: Rgb, b: Rgb, share: u32) -> Rgb {
    std::array::from_fn(|i| {
        ((u32::from(a[i]) * (256 - share) + u32::from(b[i]) * share) / 256) as u8
    })
}

/// Lays the cell `(row, column)` of the sheet `png` over `image`; entry 0 is clear.
fn lay(image: &mut VgaImage, png: &[u8], row: u8, column: u8) -> Result<(), String> {
    let sheet = decode_crest(png)?;
    let (w, h) = (usize::from(image.width), usize::from(image.height));
    let width = usize::from(sheet.width);
    let left = usize::from(column) * w;
    for (y, line) in image.pixels.chunks_exact_mut(w).enumerate() {
        let start = (usize::from(row) * h + y) * width + left;
        let source = (left + w <= width)
            .then(|| sheet.pixels.get(start..start + w))
            .flatten()
            .ok_or_else(|| format!("no cell {row}/{column}"))?;
        for (d, &s) in line.iter_mut().zip(source) {
            if s != 0 {
                *d = s;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::GameState;

    fn manager(stadium: [i32; 7]) -> Manager {
        let mut m = GameState::zeroed().managers[0].clone();
        for (item, v) in m.stadium.iter_mut().zip(stadium) {
            item[0] = v;
        }
        m
    }

    #[test]
    fn the_view_follows_the_stadium() {
        let v = StadiumView::of(&manager([0, 14_000, 0, 0, 0, 1, 2]));
        assert_eq!((v.size, v.roof, v.look, v.comfort), (0, 0, 0, 0));
        assert_eq!((v.lights, v.board, v.standing), (0, 0, 255));
        let v = StadiumView::of(&manager([7001, 7000, 3500, 1, 2, 4, 3]));
        assert_eq!((v.size, v.roof, v.look, v.comfort), (1, 1, 1, 1));
        assert_eq!((v.lights, v.board, v.standing), (1, 2, 127));
        let v = StadiumView::of(&manager([54_000, 0, 40_500, 3, 3, 6, 6]));
        assert_eq!((v.size, v.roof, v.look, v.comfort), (2, 2, 2, 2));
        assert_eq!((v.lights, v.board, v.standing), (3, 3, 0));
        let v = StadiumView::of(&manager([130_000, 0, 0, 0, 0, 0, 0]));
        assert_eq!((v.size, v.look, v.comfort), (3, 0, 0));
    }

    /// Owner decision 2026-12-16: by night with floodlights, by day without, nothing to switch.
    #[test]
    fn floodlights_make_it_night() {
        let lit = |lights| StadiumView::of(&manager([20_000, 0, 0, lights, 0, 6, 6])).sheets();
        assert!(lit(0) == &DAY);
        assert!((1..=3).all(|n| lit(n) == &NIGHT));
    }

    /// Every stage has a picture that fills its frame, in both sizes, in the entries of the
    /// stadium picture; each stage of an item looks different.
    #[test]
    fn every_stage_has_its_picture() {
        let own = |p: &u8| (COLOUR_FIRST..COLOUR_FIRST + COLOUR_COUNT).contains(&usize::from(*p));
        for n in 0..4 * 3 * 3 * 2 {
            let view = StadiumView {
                size: n / 18,
                roof: n / 6 % 3,
                standing: 0,
                look: n / 2 % 3,
                comfort: 0,
                lights: n % 2,
                board: 0,
            };
            let views = (1..=LEVELS).flat_map(|stage| {
                [
                    // With a board and stalls that the other views do not have together.
                    StadiumView {
                        lights: stage,
                        board: 3,
                        comfort: 2,
                        ..view
                    },
                    StadiumView {
                        board: stage,
                        ..view
                    },
                    StadiumView {
                        comfort: stage - 1,
                        ..view
                    },
                    StadiumView {
                        standing: 85 * stage,
                        ..view
                    },
                ]
            });
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for v in views {
                let (low, high) = v.pictures().unwrap();
                assert!(low.pixels.iter().chain(&high.pixels).all(own), "{v:?}");
                assert_eq!(high.pixels.len(), 4 * low.pixels.len());
                assert!(!seen.contains(&high.pixels), "{v:?}");
                seen.push(high.pixels);
            }
        }
    }

    /// The terraces cover the share of the standing places in the visible stands.
    #[test]
    fn the_terraces_cover_the_share_of_the_standing_places() {
        for n in 0..12 {
            for standing in [0, 64, 128, 191, 255] {
                let mut view = StadiumView::of(&manager([1, 0, 0, 0, 0, 6, 6]));
                (view.size, view.roof, view.standing) = (n / 3, n % 3, standing);
                let (_, high) = view.pictures().unwrap();
                let stands = high.pixels.iter().filter(|&&p| p >= SEATS).count();
                let terraces = high.pixels.iter().filter(|&&p| p >= TERRACE).count();
                let share = 255 * terraces / stands;
                assert!(
                    share.abs_diff(usize::from(standing)) <= 28,
                    "{view:?}: {share}"
                );
            }
        }
    }

    #[test]
    fn the_seats_take_the_calmed_colours_of_the_club() {
        let full = FIXED_COLOURS + SHADES - 1;
        let mut view = StadiumView::of(&manager([20_000, 0, 0, 0, 0, 6, 6]));
        let yellow = [255, 227, 0];
        let colours = view.colours(Some([yellow, [0, 0, 0]])).unwrap();
        let [r, g, b] = colours[full];
        assert!(
            r > g && g > b + 60 && r < 180,
            "a calm yellow: {:?}",
            colours[full]
        );
        assert!(
            colours[full + SHADES]
                .into_iter()
                .all(|v| (40..=50).contains(&v))
        );
        assert_eq!(colours[COLOUR_COUNT - 1], CONCRETE);
        let plain = view.colours(None).unwrap();
        assert_eq!(colours[..FIXED_COLOURS], plain[..FIXED_COLOURS]);
        assert!(plain[full][2] > plain[full][0], "blue without a kit");
        // Benches and old seats have less of the club's colour.
        let colourful = |view: &StadiumView| {
            let c = view.colours(Some([yellow; 2])).unwrap()[full];
            c[0] - c[2]
        };
        let new = colourful(&view);
        view.comfort = 0;
        assert!(3 * u16::from(colourful(&view)) < 2 * u16::from(new));
        (view.comfort, view.look) = (2, 0);
        assert!(colourful(&view) < new);
    }

    /// The palette entries are free: after the kit colours and below the black entry 255.
    #[test]
    fn the_palette_entries_are_the_pictures_own() {
        assert_eq!(COLOUR_FIRST, 188);
        const { assert!(COLOUR_FIRST + COLOUR_COUNT < 255) };
    }
}

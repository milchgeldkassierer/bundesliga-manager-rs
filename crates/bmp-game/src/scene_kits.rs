//! MOD2026 (PRD R36): the kits of the goal scenes. The original's scenes show a red side and
//! a blue side whoever plays. A mod game draws the home club in the cells of the red side
//! and the away club in those of the blue side, each in the colours of its real kit
//! (`docs/mod2026/data/kits.json`, from the clubs' Wikipedia articles), and gives the two
//! goalkeepers a colour of their own. Not part of the original.
//!
//! The scene files and the sprite sheet stay as they are: the colours go into palette
//! entries that no picture uses ([`KIT_COLOUR_FIRST`]), and a copy of the sheet in memory
//! is repainted with them ([`recolour_sheet`]).

use std::sync::OnceLock;

use bmp_formats::tore::Scene;
use serde_json::Value;

use crate::reputation::club_identity;
use crate::state::{GERMAN_CLUBS, GameState};

const KITS_JSON: &str = include_str!("../../../docs/mod2026/data/kits.json");

/// A colour as 8-bit red, green and blue.
pub type Rgb = [u8; 3];

/// One kit of a club: the shirt's main colour, the colour of its stripes or halves where it
/// has a second one, and the shorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kit {
    pub shirt: Rgb,
    pub second: Option<Rgb>,
    pub shorts: Rgb,
}

/// The home kit and the alternative kit of a club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClubKits {
    pub home: Kit,
    pub away: Kit,
}

/// The three colours a side is drawn with: the shirt, the shirt's shaded side (or its
/// second colour) and the shorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outfit {
    pub shirt: Rgb,
    pub shade: Rgb,
    pub shorts: Rgb,
}

/// The first palette entry of the kit colours: right after the mod's crest and portrait
/// colours ([`crate::mod2026::MOD_COLOURS`]); no picture uses the entries from here on.
pub const KIT_COLOUR_FIRST: usize = crate::mod2026::MOD_COLOURS.end;
/// The palette entries of one outfit: shirt, shade, shorts.
pub const OUTFIT_COLOURS: usize = 3;
/// The outfits of a scene: the home side, the away side, the home keeper, the away keeper.
pub const OUTFITS: usize = 4;
/// The number of kit colours.
pub const KIT_COLOUR_COUNT: usize = OUTFITS * OUTFIT_COLOURS;

/// The player cells of the sprite sheet: 59 of the red side, then 59 of the blue side.
const SIDE_CELLS: u16 = 59;
/// The cells of the sheet are 12x11 pixels, 24 in a row.
const CELL_WIDTH: usize = 12;
const CELL_HEIGHT: usize = 11;
const CELLS_PER_ROW: usize = 24;
/// The two palette entries the original paints a side's kit with: the main colour and the
/// dark one, for the red side and the blue side.
const KIT_ENTRIES: [[u8; 2]; 2] = [[17, 16], [5, 8]];
/// The rows of an upright figure's kit that are its shirt; the rows below are the shorts.
const SHIRT_ROWS: usize = 4;
/// The widest kit of an upright figure; a wider one belongs to a figure that lies or dives.
const UPRIGHT_WIDTH: usize = 5;

/// The squared distance of two colours below which two shirts cannot be told apart.
const CLASH: u32 = 150 * 150;
/// The squared distance from which a shirt's second colour, or the colour of the shorts,
/// counts as a colour of its own and not as a tone of the shirt's.
const OWN_COLOUR: u32 = 130 * 130;

/// The colours a goalkeeper may wear, in the order they are tried.
const KEEPER_COLOURS: [Rgb; 7] = [
    [250, 220, 30],
    [255, 130, 20],
    [240, 90, 170],
    [70, 200, 250],
    [150, 80, 220],
    [150, 150, 160],
    [30, 30, 30],
];

/// The kits of the clubs in the order of `clubs.json` and `foreign.json`: a German club's
/// row is its identity ([`club_identity`]), a foreign club's its slot.
pub fn parse_kits(json: &str) -> Result<Vec<Option<ClubKits>>, String> {
    let rows: Vec<Value> = serde_json::from_str(json).map_err(|e| format!("kits.json: {e}"))?;
    if rows.len() != bmp_formats::mana::CLUB_COUNT {
        return Err("kits.json: expected 200 rows".into());
    }
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            if row["slot"] != i
                || ["home", "away"].iter().any(|side| {
                    row[*side]
                        .get("second")
                        .is_some_and(|v| colour(v).is_none())
                })
            {
                return Err(format!("kits.json[{i}]: invalid slot or second colour"));
            }
            club_kits_of(row).map(Some).ok_or_else(|| {
                format!("kits.json[{i}]: expected six hex digits per shirt/shorts colour")
            })
        })
        .collect()
}

fn all_kits() -> &'static [Option<ClubKits>] {
    if let Some(data) = crate::mod2026::extras() {
        return &data.kits;
    }
    static KITS: OnceLock<Vec<Option<ClubKits>>> = OnceLock::new();
    KITS.get_or_init(|| {
        // The embedded file is checked by `tests/mod2026_kits.rs`; a row it does not hold
        // leaves its club in the original's colours.
        let rows: Vec<Value> = serde_json::from_str(KITS_JSON).unwrap_or_default();
        rows.iter().map(club_kits_of).collect()
    })
}

fn colour(value: &Value) -> Option<Rgb> {
    let text = value.as_str()?;
    if text.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(text, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn kit_of(value: &Value) -> Option<Kit> {
    Some(Kit {
        shirt: colour(&value["shirt"])?,
        second: colour(&value["second"]),
        shorts: colour(&value["shorts"])?,
    })
}

fn club_kits_of(row: &Value) -> Option<ClubKits> {
    Some(ClubKits {
        home: kit_of(&row["home"])?,
        away: kit_of(&row["away"])?,
    })
}

/// The squared distance of two colours as the eye weighs them ("redmean").
pub fn distance(a: Rgb, b: Rgb) -> u32 {
    let mean = (u32::from(a[0]) + u32::from(b[0])) / 2;
    let d = |i: usize| u32::from(a[i].abs_diff(b[i])).pow(2);
    (((512 + mean) * d(0)) >> 8) + 4 * d(1) + (((767 - mean) * d(2)) >> 8)
}

/// The shaded side of a colour: darker, or lighter where the colour is too dark to darken.
fn shaded(c: Rgb) -> Rgb {
    let light = (2 * u32::from(c[0]) + 5 * u32::from(c[1]) + u32::from(c[2])) / 8;
    if light >= 56 {
        c.map(|v| (u16::from(v) * 3 / 4) as u8)
    } else {
        c.map(|v| v.saturating_add(64))
    }
}

/// The colours `kit` is drawn with: a second shirt colour takes the place of the shade, and
/// shorts in the shirt's colour are drawn in its shade, as the original draws them.
pub fn outfit(kit: &Kit) -> Outfit {
    let shade = match kit.second {
        Some(second) if distance(second, kit.shirt) >= OWN_COLOUR => second,
        _ => shaded(kit.shirt),
    };
    let shorts = if distance(kit.shorts, kit.shirt) < OWN_COLOUR {
        shaded(kit.shirt)
    } else {
        kit.shorts
    };
    Outfit {
        shirt: kit.shirt,
        shade,
        shorts,
    }
}

/// The kits of a match: the home club plays in its home kit; the away club too, unless its
/// shirt cannot be told from the home shirt: then it takes its alternative kit, and where
/// that one is as close, a plain white or black one.
pub fn match_kits(home: &ClubKits, away: &ClubKits) -> [Kit; 2] {
    let apart = |kit: &Kit| distance(kit.shirt, home.home.shirt);
    let plain = |c: Rgb| Kit {
        shirt: c,
        second: None,
        shorts: c,
    };
    let choices = [
        away.home,
        away.away,
        plain([255, 255, 255]),
        plain([20, 20, 20]),
    ];
    let kit = choices
        .iter()
        .find(|kit| apart(kit) >= CLASH)
        .or_else(|| choices.iter().max_by_key(|kit| apart(kit)))
        .copied()
        .unwrap_or(away.home);
    [home.home, kit]
}

/// The outfits of the two goalkeepers: for each the first of [`KEEPER_COLOURS`] that can be
/// told from both sides' shirts and from the other keeper.
pub fn keeper_outfits(sides: &[Outfit; 2]) -> [Outfit; 2] {
    let mut taken = vec![sides[0].shirt, sides[1].shirt];
    [0, 1].map(|_| {
        let free = |c: &&Rgb| taken.iter().all(|&t| distance(**c, t) >= CLASH);
        let apart = |c: &&Rgb| taken.iter().map(|&t| distance(**c, t)).min();
        let c = KEEPER_COLOURS
            .iter()
            .find(free)
            .or_else(|| KEEPER_COLOURS.iter().max_by_key(apart))
            .copied()
            .unwrap_or(KEEPER_COLOURS[0]);
        taken.push(c);
        Outfit {
            shirt: c,
            shade: shaded(c),
            shorts: shaded(c),
        }
    })
}

/// The row of the club in slot `club` in `kits.json`: a German club's identity
/// ([`club_identity`]), a foreign club's slot.
fn kit_row(state: &GameState, club: u8) -> usize {
    if usize::from(club) < GERMAN_CLUBS {
        usize::from(club_identity(state, club))
    } else {
        usize::from(club)
    }
}

/// The kit colours of the match of the clubs in slots `home` and `away`, in the order of
/// the palette entries from [`KIT_COLOUR_FIRST`] on: the outfits of the home side, the away
/// side, the home keeper and the away keeper. `None` where one of the clubs has no kit in
/// the mod's data: the scene then keeps the original's colours.
pub fn match_colours(state: &GameState, home: u8, away: u8) -> Option<[Rgb; KIT_COLOUR_COUNT]> {
    row_colours(kit_row(state, home), kit_row(state, away))
}

/// [`match_colours`] of the clubs in the rows `home` and `away` of `kits.json`.
pub fn row_colours(home: usize, away: usize) -> Option<[Rgb; KIT_COLOUR_COUNT]> {
    Some(pair_colours(&(*all_kits().get(home)?)?, &(*all_kits().get(away)?)?))
}

/// Resolve player and keeper colours for a pair in a dynamically opened package.
pub fn pair_colours(home: &ClubKits, away: &ClubKits) -> [Rgb; KIT_COLOUR_COUNT] {
    let kits = match_kits(home, away);
    let sides = [outfit(&kits[0]), outfit(&kits[1])];
    let keepers = keeper_outfits(&sides);
    let mut colours = [[0; 3]; KIT_COLOUR_COUNT];
    for (k, o) in sides.iter().chain(&keepers).enumerate() {
        colours[OUTFIT_COLOURS * k..][..OUTFIT_COLOURS]
            .copy_from_slice(&[o.shirt, o.shade, o.shorts]);
    }
    colours
}

/// The two colours of the club in slot `club`: its shirt, and the first of the shirt's second
/// colour and the shorts that differs from it, else a shade of the shirt. `None` where the
/// club has no kit in the mod's data.
pub fn club_colours(state: &GameState, club: u8) -> Option<[Rgb; 2]> {
    let kit = (*all_kits().get(kit_row(state, club))?)?.home;
    let second = [kit.second, Some(kit.shorts)]
        .into_iter()
        .flatten()
        .find(|&c| distance(c, kit.shirt) >= OWN_COLOUR)
        .unwrap_or_else(|| shaded(kit.shirt));
    Some([kit.shirt, second])
}

/// The first palette entry of outfit `outfit` (0 home side, 1 away side, 2 home keeper,
/// 3 away keeper).
pub fn outfit_entry(outfit: usize) -> u8 {
    (KIT_COLOUR_FIRST + OUTFIT_COLOURS * outfit) as u8
}

/// Repaints the kits of the player cells of the sprite sheet `pixels` (`width` pixels wide):
/// the cells of the red side with the three palette entries from `first[0]` on, those of the
/// blue side with the entries from `first[1]` on (shirt, shade, shorts). The main colour of
/// a kit becomes the shirt and the dark colour its shade; in an upright figure the kit's
/// rows from the fifth on are the shorts.
pub fn recolour_sheet(pixels: &mut [u8], width: usize, first: [u8; 2]) {
    for cell in 0..usize::from(2 * SIDE_CELLS) {
        let side = cell / usize::from(SIDE_CELLS);
        let [main, dark] = KIT_ENTRIES[side];
        let x0 = cell % CELLS_PER_ROW * CELL_WIDTH;
        let y0 = cell / CELLS_PER_ROW * CELL_HEIGHT;
        let at = |x: usize, y: usize| (y0 + y) * width + x0 + x;
        let kit: Vec<(usize, usize)> = (0..CELL_HEIGHT)
            .flat_map(|y| (0..CELL_WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                pixels
                    .get(at(x, y))
                    .is_some_and(|&p| p == main || p == dark)
            })
            .collect();
        let (Some(left), Some(right), Some(top)) = (
            kit.iter().map(|p| p.0).min(),
            kit.iter().map(|p| p.0).max(),
            kit.iter().map(|p| p.1).min(),
        ) else {
            continue;
        };
        let upright = right - left < UPRIGHT_WIDTH;
        for (x, y) in kit {
            let part = if upright && y - top >= SHIRT_ROWS {
                2
            } else {
                usize::from(pixels[at(x, y)] == dark)
            };
            pixels[at(x, y)] = first[side] + part as u8;
        }
    }
}

/// The side of a sprite cell: 0 the red side, 1 the blue side, `None` for the referee, the
/// ball and the goals.
fn side_of(sprite: u16) -> Option<usize> {
    (sprite < 2 * SIDE_CELLS).then(|| usize::from(sprite / SIDE_CELLS))
}

/// The goalkeepers of `scene` (as it is played, that is after the mirroring): for every
/// frame the object that is the keeper of the red side and the one of the blue side.
///
/// A scene file holds all 22 players in every frame, sorted by their depth, so an object's
/// place in the frame says nothing about who it is. The keeper of a side is the player
/// nearest its goal line in the first frame (the red side defends the left goal); from
/// frame to frame the players of a side are followed by pairing the nearest positions
/// first.
pub fn keeper_objects(scene: &Scene) -> Vec<[Option<usize>; 2]> {
    let mut keepers = vec![[None; 2]; scene.frames.len()];
    for side in 0..2 {
        let players = |f: usize| -> Vec<(usize, i32, i32)> {
            scene.frames[f]
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| side_of(o.sprite) == Some(side))
                .map(|(k, o)| (k, i32::from(o.x), i32::from(o.y)))
                .collect()
        };
        let Some(first) = scene.frames.first().map(|_| players(0)) else {
            continue;
        };
        let keeper = if side == 0 {
            first.iter().enumerate().min_by_key(|(_, p)| p.1)
        } else {
            first.iter().enumerate().max_by_key(|(_, p)| p.1)
        };
        let Some((keeper, _)) = keeper else {
            continue;
        };
        let mut tracks: Vec<(i32, i32)> = first.iter().map(|p| (p.1, p.2)).collect();
        keepers[0][side] = Some(first[keeper].0);
        for (f, entry) in keepers.iter_mut().enumerate().skip(1) {
            let now = players(f);
            let mut pairs: Vec<(i32, usize, usize)> = Vec::with_capacity(tracks.len() * now.len());
            for (i, t) in tracks.iter().enumerate() {
                for (j, p) in now.iter().enumerate() {
                    pairs.push(((t.0 - p.1).pow(2) + (t.1 - p.2).pow(2), i, j));
                }
            }
            pairs.sort_unstable();
            let mut track_done = vec![false; tracks.len()];
            let mut object_done = vec![false; now.len()];
            for (_, i, j) in pairs {
                if track_done[i] || object_done[j] {
                    continue;
                }
                track_done[i] = true;
                object_done[j] = true;
                tracks[i] = (now[j].1, now[j].2);
                if i == keeper {
                    entry[side] = Some(now[j].0);
                }
            }
        }
    }
    keepers
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_formats::tore::{Frame, OBJECTS_PER_FRAME, SceneObject};

    const WHITE: Rgb = [255, 255, 255];
    const BLACK: Rgb = [0, 0, 0];
    const RED: Rgb = [255, 0, 0];
    const YELLOW: Rgb = [255, 227, 0];

    fn kit(shirt: Rgb, shorts: Rgb) -> Kit {
        Kit {
            shirt,
            second: None,
            shorts,
        }
    }

    #[test]
    fn the_away_side_changes_its_kit_when_the_shirts_clash() {
        let home = ClubKits {
            home: kit(RED, RED),
            away: kit(WHITE, WHITE),
        };
        let dortmund = ClubKits {
            home: kit(YELLOW, BLACK),
            away: kit(BLACK, BLACK),
        };
        assert_eq!(match_kits(&home, &dortmund), [home.home, dortmund.home]);
        // A dark red shirt against the red one: the alternative kit.
        let dark_red = ClubKits {
            home: kit([176, 0, 0], BLACK),
            away: kit(WHITE, WHITE),
        };
        assert_eq!(match_kits(&home, &dark_red), [home.home, dark_red.away]);
        // Both kits clash: a plain kit that does not.
        let reds = ClubKits {
            home: kit([240, 0, 0], WHITE),
            away: kit([200, 0, 20], WHITE),
        };
        assert_eq!(match_kits(&home, &reds)[1], kit(WHITE, WHITE));
        // A club against itself (never drawn, but nothing may panic or clash).
        assert_eq!(match_kits(&home, &home), [home.home, home.away]);
    }

    #[test]
    fn an_outfit_keeps_two_colours_apart() {
        // Shorts in the shirt's colour are its shade.
        let all_white = outfit(&kit(WHITE, WHITE));
        assert_eq!(all_white.shirt, WHITE);
        assert_eq!(all_white.shade, [191, 191, 191]);
        assert_eq!(all_white.shorts, all_white.shade);
        // A black shirt is shaded lighter.
        assert_eq!(outfit(&kit(BLACK, WHITE)).shade, [64, 64, 64]);
        // Stripes take the place of the shade.
        let stripes = outfit(&Kit {
            shirt: BLACK,
            second: Some([0, 60, 200]),
            shorts: BLACK,
        });
        assert_eq!(stripes.shade, [0, 60, 200]);
        assert_eq!(stripes.shorts, [64, 64, 64]);
    }

    #[test]
    fn the_keepers_differ_from_both_sides_and_from_each_other() {
        let sides = [
            outfit(&kit(YELLOW, BLACK)),
            outfit(&kit([255, 130, 20], WHITE)),
        ];
        let [a, b] = keeper_outfits(&sides);
        for keeper in [a, b] {
            for side in sides {
                assert!(distance(keeper.shirt, side.shirt) >= CLASH);
            }
        }
        assert!(distance(a.shirt, b.shirt) >= CLASH);
        assert_eq!(a.shirt, KEEPER_COLOURS[2]);
        assert_eq!(b.shirt, KEEPER_COLOURS[3]);
    }

    /// A sheet with one upright figure and one lying figure per side, painted like the
    /// original's cells: main colour with a dark column, dark shorts.
    #[test]
    fn a_sheet_is_repainted_by_shirt_shade_and_shorts() {
        let width = CELLS_PER_ROW * CELL_WIDTH;
        let mut sheet = vec![0u8; width * CELL_HEIGHT * 5];
        let mut paint = |cell: usize, rows: &[&str], [main, dark]: [u8; 2]| {
            let (x0, y0) = (
                cell % CELLS_PER_ROW * CELL_WIDTH,
                cell / CELLS_PER_ROW * CELL_HEIGHT,
            );
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.bytes().enumerate() {
                    sheet[(y0 + y) * width + x0 + x] = match c {
                        b'R' => main,
                        b'r' => dark,
                        b's' => 9,
                        _ => 0,
                    };
                }
            }
        };
        let upright = [
            ".....ss.....",
            ".....ss.....",
            "....RRR.....",
            "....srRR....",
            "....srRs....",
            "....srRs....",
            ".....rrs....",
            ".....sR.....",
            ".....ss.....",
        ];
        let lying = [
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            ".ss....ss...",
            "..ssRRRRRRss",
            ".sssRrrssRss",
        ];
        paint(0, &upright, KIT_ENTRIES[0]);
        paint(14, &lying, KIT_ENTRIES[0]);
        paint(59, &upright, KIT_ENTRIES[1]);
        // The referee's cell holds the red side's colours and stays as it is.
        paint(118, &upright, KIT_ENTRIES[0]);
        recolour_sheet(&mut sheet, width, [200, 210]);
        let read = |cell: usize, x: usize, y: usize| {
            let (x0, y0) = (
                cell % CELLS_PER_ROW * CELL_WIDTH,
                cell / CELLS_PER_ROW * CELL_HEIGHT,
            );
            sheet[(y0 + y) * width + x0 + x]
        };
        // Upright: shirt rows 2..=5, shorts from row 6 on whatever the original's colour.
        assert_eq!(read(0, 4, 2), 200);
        assert_eq!(read(0, 5, 3), 201);
        assert_eq!(read(0, 6, 5), 200);
        assert_eq!(read(0, 5, 6), 202);
        assert_eq!(read(0, 6, 7), 202);
        assert_eq!(read(0, 5, 0), 9, "skin stays");
        // Lying: no shorts, the dark colour is the shade.
        assert_eq!(read(14, 4, 8), 200);
        assert_eq!(read(14, 5, 9), 201);
        // The blue side takes its own entries.
        assert_eq!(read(59, 4, 2), 210);
        assert_eq!(read(59, 5, 6), 212);
        // Not a player's cell.
        assert_eq!(read(118, 4, 2), KIT_ENTRIES[0][0]);
    }

    fn frame(objects: &[(u16, u8, u16)]) -> Frame {
        let mut frame = Frame {
            camera_x: 0,
            camera_y: 0,
            objects: [SceneObject::default(); OBJECTS_PER_FRAME],
        };
        // The unused objects are the ball's cell far away from everything.
        for o in &mut frame.objects {
            o.sprite = 145;
        }
        for (slot, &(x, y, sprite)) in frame.objects.iter_mut().zip(objects) {
            *slot = SceneObject {
                x,
                y,
                y_high: 0,
                sprite,
            };
        }
        frame
    }

    /// The keeper is followed through the changing order of the objects, also while a team
    /// mate runs past him.
    #[test]
    fn the_keeper_is_followed_through_the_frames() {
        let scene = Scene {
            sound_frames: [0xff; 4],
            last_frame: 2,
            frames: vec![
                // Red: keeper at x 11, a player at 60. Blue: a player at 200, keeper at 298.
                frame(&[(60, 10, 0), (11, 30, 0), (200, 20, 117), (298, 24, 117)]),
                // The red player runs towards the keeper and is drawn after him now; the
                // blue keeper dives.
                frame(&[(11, 30, 0), (30, 31, 3), (294, 23, 104), (200, 26, 117)]),
                frame(&[(14, 28, 4), (11, 30, 0), (200, 20, 117), (290, 22, 103)]),
            ],
            author: Vec::new(),
            trailing: Vec::new(),
        };
        assert_eq!(
            keeper_objects(&scene),
            [[Some(1), Some(3)], [Some(0), Some(2)], [Some(1), Some(3)]]
        );
    }

    /// Every German club of a new game's order and every foreign slot has kits.
    #[test]
    fn every_club_of_the_data_has_kits() {
        let kits = all_kits();
        assert_eq!(kits.len(), crate::state::CLUB_COUNT);
        assert!(kits.iter().all(Option::is_some));
    }
}

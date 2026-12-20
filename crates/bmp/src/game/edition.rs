//! MOD2026 (PRD R25): the choice between the original game and Mod 2026 before the game
//! starts. Not part of the original, but drawn with its parts: the office's marble
//! background, its bevelled panels, its fonts and its crest pictures.
//!
//! The screen runs on the original's data directory, so it shows the mod's crests from the
//! pictures the program embeds and loads the mod's crest colours into the palette itself.
//!
//! This screen is the pilot of the language layer (`docs/i18n/PLAN.md`): its texts stay
//! the German constants below, and every place that draws one asks [`text!`] for it, which
//! returns the constant itself while the game is German. The `// i18n:` notes give
//! `tools/i18n.py extract` the font and the room of the texts whose box it cannot read
//! from the drawing call. "ORIGINAL" is two texts here, the title of a tile and a button:
//! the note `ctx=look` and `text!("look", ...)` keep them apart.

use bmp_game::mod2026::{self, CRESTS, FOREIGN_CRESTS};
use bmp_i18n::text;

use super::tables::{centered, fill, line, panel, text_at};
use super::{PROGRAM_VERSION, load_main_pictures, office_show_cached_background};
use crate::gfx::Bitmap;
use crate::host::{Host, LEFT_DOWN, Run};

/// The game a run plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// The original game on the original data.
    Original,
    /// Mod 2026 on its generated data directory.
    Mod2026,
}

/// What the player chose on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub edition: Edition,
    /// Whether Mod 2026 starts in the HD view instead of the original look (PRD R49).
    pub hd: bool,
}

/// Left edge of the two tiles, their top, width and height (the face of a panel).
const TILE_X: [i16; 2] = [5, 0xa3];
const TILE_Y: i16 = 0x2c;
const TILE_W: i16 = 0x96;
const TILE_H: i16 = 0xa6;
/// Crests of a tile: their left edges inside the tile and their top.
const CREST_X: [i16; 3] = [0xc, 0x38, 0x64];
const CREST_Y: i16 = 0x24;
/// Side of a crest picture.
const CREST: i16 = 0x26;
/// First row of a tile's list and the row height (font 2).
const LIST_Y: i16 = 0x5a;
const LIST_ROW: i16 = 8;

/// The strip below the tiles with Mod 2026's look (PRD R49): its panel, the baseline of its
/// texts, where they start, and the left edge and width of the buttons "ORIGINAL" and "HD".
const LOOK_Y: i16 = 0xd4;
const LOOK_H: i16 = 0xe;
const LOOK_W: i16 = TILE_X[1] + TILE_W - TILE_X[0];
const LOOK_TEXT_Y: i16 = LOOK_Y + 9;
const LOOK_LABEL_X: i16 = 0xc;
const LOOK_HINT_X: i16 = 0xcb;
const LOOK_BUTTONS: [(i16, i16); 2] = [(0x68, 0x38), (0xa3, 0x20)];
// i18n: font=micro4 box=90 note="label left of the two buttons ORIGINAL and HD"
const LOOK_LABEL: &[u8] = b"GRAFIK IN MOD 2026:";
const LOOK_NAMES: [&[u8]; 2] = [
    // i18n: ctx=look font=micro4 box=56 note="button: the original look of Mod 2026"
    b"ORIGINAL",
    // i18n: ctx=look font=micro4 box=32 note="button: the HD view of Mod 2026"
    b"HD",
];
// i18n: font=micro4 box=107 note="hint right of the two buttons"
const LOOK_HINT: &[u8] = b"TAB WECHSELT JEDERZEIT";
/// In place of the hint when the HD view cannot be used (no `HD` folder beside the program, or `--lowres`).
// i18n: font=micro4 box=107
const LOOK_NO_HD: &[u8] = b"HD NICHT VERF\x9aGBAR";

/// The picture of the title banner, as the start menu shows it, and its height.
const BANNER: u16 = 4;
const BANNER_H: i16 = 0x2c;
/// The line below the tiles.
// i18n: font=micro4 box=240 note="line below the two tiles; the program's version stands right of it"
const HINT: &[u8] = b"EIN KLICK AUF EINE KACHEL STARTET DAS SPIEL";
/// Baseline of the line below the tiles, and where the program's version ends in it: at the
/// right edge of the tiles.
const HINT_Y: i16 = 0xec;
const VERSION_RIGHT: i16 = TILE_X[1] + TILE_W;

/// A tile's texts: its name, the season below it and the list (a line that starts with a
/// blank continues the entry above it).
struct Tile {
    name: &'static [u8],
    season: &'static [u8],
    list: &'static [&'static [u8]],
}

const TILES: [Tile; 2] = [
    Tile {
        // i18n: font=newbold box=150 note="title of a tile; newbold has capitals, digits and - . : only"
        name: b"ORIGINAL",
        // i18n: font=micro4 box=150 note="line below the title of a tile"
        season: b"SAISON 1992/93 ODER 1963/64",
        // i18n: font=micro4 box=131 note="list of a tile; a line that starts with a blank continues the entry above it"
        list: &[
            b"DAS SPIEL VON 1991, UNVER\x8eNDERT",
            b"VEREINE, SPIELER UND WAPPEN",
            b" VON DAMALS",
            b"BUNDESLIGA, 2. LIGA UND",
            b" AMATEUR-OBERLIGA",
            b"ZWEI-PUNKTE-REGEL, D-MARK",
            b"DFB-POKAL UND DREI",
            b" EUROPAPOKALE IM K.O.-MODUS",
            b"L\x8eDT DIE SPIELST\x8eNDE",
            b" DES ORIGINALS",
        ],
    },
    Tile {
        // i18n: font=newbold box=150 note="title of a tile; newbold has capitals, digits and - . : only"
        name: b"MOD 2026",
        // i18n: font=micro4 box=150 note="line below the title of a tile"
        season: b"SAISON 2026/27",
        // i18n: font=micro4 box=131 note="list of a tile; a line that starts with a blank continues the entry above it"
        list: &[
            b"VEREINE UND KADER VON HEUTE",
            b"3. LIGA, DREI PUNKTE, EURO",
            b"DFB-POKAL MIT 64 VEREINEN",
            b"EUROPAPOKALE MIT LIGAPHASE",
            b"FEILSCHEN MIT DEN SPONSOREN",
            b"TORSZENEN IN VEREINSFARBEN",
            b"ZEITUNG MIT SPIELBERICHTEN",
            b"STADIEN BEI TAG UND NACHT",
            b"LIGA-STATISTIKEN UND ARCHIV",
            b"ORIGINAL-LOOK ODER HD",
        ],
    },
];

/// The original's first three crest pictures, and the mod's crests of the same German clubs'
/// places plus one foreign club.
const ORIGINAL_CRESTS: [u16; 3] = [80, 81, 82];
/// Index into [`CRESTS`] of the mod tile's two German crests, and the club number of its
/// foreign one ([`FOREIGN_CRESTS`]).
const MOD_CRESTS: [usize; 2] = [0, 1];
const MOD_FOREIGN_CREST: u8 = 65;

/// The tile at pointer position `(mx, my)`.
fn tile_at(mx: i16, my: i16) -> Option<usize> {
    TILE_X
        .iter()
        .position(|&x| (x..x + TILE_W).contains(&mx) && (TILE_Y..TILE_Y + TILE_H).contains(&my))
}

/// The look button at pointer position `(mx, my)`: 0 = original, 1 = HD.
fn look_at(mx: i16, my: i16) -> Option<usize> {
    look_buttons().iter().position(|&(x, w)| {
        (x..x + w).contains(&mx) && (LOOK_Y + 2..LOOK_Y + LOOK_H - 2).contains(&my)
    })
}

/// Languages (`docs/i18n/PLAN.md`, D9): the buttons of the languages right of the look
/// buttons, each named in its own language (`crate::lang::CHOICES`). They are drawn only
/// when `crate::lang::choice_offered()`; the look buttons are then the narrower
/// [`LOOK_BUTTONS_NARROW`] and the hint beside them moves into the line below the tiles.
const LANG_BUTTONS: [(i16, i16); 3] = [(0xb5, 42), (0xe1, 42), (0x10d, 42)];
const LOOK_BUTTONS_NARROW: [(i16, i16); 2] = [(0x68, 46), (0x99, 22)];
/// Right edge of the line below the tiles when the hint of the look stands in it too.
const HINT_RIGHT: i16 = 0x11e;

/// The left edges and widths of the two look buttons.
fn look_buttons() -> [(i16, i16); 2] {
    if crate::lang::choice_offered() {
        LOOK_BUTTONS_NARROW
    } else {
        LOOK_BUTTONS
    }
}

/// The language button at pointer position `(mx, my)`.
fn lang_at(mx: i16, my: i16) -> Option<usize> {
    LANG_BUTTONS.iter().position(|&(x, w)| {
        (x..x + w).contains(&mx) && (LOOK_Y + 2..LOOK_Y + LOOK_H - 2).contains(&my)
    })
}

/// Draws the language buttons: the selected language is lit.
fn draw_lang(host: &mut Host) {
    host.set_font(2);
    for (&(x, w), (code, name)) in LANG_BUTTONS.iter().zip(crate::lang::CHOICES) {
        let chosen = bmp_i18n::language() == code;
        let (face, text) = if chosen { (0xb, 8) } else { (8, 1) };
        let (right, bottom) = (x + w - 1, LOOK_Y + LOOK_H - 3);
        fill(host, x, LOOK_Y + 2, right, bottom, 0xb);
        fill(host, x + 1, LOOK_Y + 3, right - 1, bottom - 1, face);
        centered(host, name, x, x + w, LOOK_TEXT_Y, text, 0xff);
    }
}

/// Draws the whole screen over the background, in the selected language.
fn draw_screen(host: &mut Host, hd: bool, available: bool) -> Result<(), String> {
    let banner = host.load_picture(BANNER)?;
    let screen = host.screen();
    host.g
        .blit_bitmap(banner, 0, 0, screen, 0, -3, 0x140, BANNER_H);
    host.g.free(banner);
    for t in 0..TILES.len() {
        draw_tile(host, t)?;
    }
    panel(host, TILE_X[0], LOOK_Y, LOOK_W, LOOK_H, false);
    host.set_font(2);
    text_at(host, text!(LOOK_LABEL), LOOK_LABEL_X, LOOK_TEXT_Y, 1);
    // i18n: asked LOOK_HINT, LOOK_NO_HD
    let hint = text!(if available { LOOK_HINT } else { LOOK_NO_HD });
    let choice = crate::lang::choice_offered();
    if !choice {
        text_at(host, hint, LOOK_HINT_X, LOOK_TEXT_Y, 0xb);
    }
    draw_look(host, hd, available);
    if choice {
        draw_lang(host);
    }
    host.set_font(2);
    if choice {
        let line = [text!(HINT), b" - ", hint].concat();
        centered(host, &line, 0, HINT_RIGHT, HINT_Y, 1, 0);
    } else {
        centered(host, text!(HINT), 0, 0x140, HINT_Y, 1, 0);
    }
    let version = PROGRAM_VERSION.as_bytes();
    let x = VERSION_RIGHT - host.g.rastport_text_width(&host.rp, version);
    text_at(host, version, x + 1, HINT_Y + 1, 0);
    text_at(host, version, x, HINT_Y, 1);
    Ok(())
}

/// Draws the two look buttons: the chosen one is lit, and "HD" is dark when it cannot be used.
fn draw_look(host: &mut Host, hd: bool, available: bool) {
    host.set_font(2);
    for (k, &(x, w)) in look_buttons().iter().enumerate() {
        let chosen = (k == 1) == hd;
        let (face, text) = match (chosen, k == 1 && !available) {
            (true, _) => (0xb, 8),
            (false, false) => (8, 1),
            (false, true) => (8, 4),
        };
        let (right, bottom) = (x + w - 1, LOOK_Y + LOOK_H - 3);
        fill(host, x, LOOK_Y + 2, right, bottom, 0xb);
        fill(host, x + 1, LOOK_Y + 3, right - 1, bottom - 1, face);
        centered(
            host,
            text!("look", LOOK_NAMES[k]),
            x,
            x + w,
            LOOK_TEXT_Y,
            text,
            0xff,
        );
    }
}

/// Draws the embedded crest `png` of picture `n` at `(x, y)`, with its 2x version when the
/// display layer is on.
fn embedded_crest(host: &mut Host, n: u16, png: &[u8], x: i16, y: i16) -> Result<(), String> {
    let image = mod2026::decode_crest(png)?;
    let crest = if let Some(id) = host.packed_crest(n, &image) {
        id
    } else {
        match mod2026::hires_picture(n, &image) {
            Some(high) if !host.g.art.is_empty() => host.own_picture(&image, &high),
            _ => host.g.alloc(Bitmap::from_image(&image)),
        }
    };
    let screen = host.screen();
    host.g.blit_bitmap(crest, 0, 0, screen, x, y, CREST, CREST);
    host.g.free(crest);
    Ok(())
}

/// A tile's name, highlighted while the pointer is over the tile.
fn draw_name(host: &mut Host, t: usize, hover: bool) {
    let x = TILE_X[t];
    host.set_font(3);
    let color = if hover { 0x1d } else { 0xb };
    let name = text!(TILES[t].name);
    centered(host, name, x, x + TILE_W, TILE_Y + 0x11, color, 0);
}

fn draw_tile(host: &mut Host, t: usize) -> Result<(), String> {
    let x = TILE_X[t];
    panel(host, x, TILE_Y, TILE_W, TILE_H, false);
    draw_name(host, t, false);
    let rule = (TILE_Y + 0x15) as u8;
    line(host, x + 3, rule, x + TILE_W - 3, rule, 0xb);
    host.set_font(2);
    let season = text!(TILES[t].season);
    centered(host, season, x, x + TILE_W, TILE_Y + 0x1f, 0xb, 0xff);
    for (k, &cx) in CREST_X.iter().enumerate() {
        let (cx, cy) = (x + cx, TILE_Y + CREST_Y);
        if t == 0 {
            let crest = host.load_picture(ORIGINAL_CRESTS[k])?;
            let screen = host.screen();
            host.g
                .blit_bitmap(crest, 0, 0, screen, cx, cy, CREST, CREST);
            host.g.free(crest);
        } else if let Some(&i) = MOD_CRESTS.get(k) {
            embedded_crest(host, CRESTS[i].0.into(), CRESTS[i].1, cx, cy)?;
        } else if let Some(&(_, png)) = FOREIGN_CRESTS.iter().find(|c| c.0 == MOD_FOREIGN_CREST) {
            let n =
                mod2026::foreign_crest_picture(MOD_FOREIGN_CREST).ok_or("not a foreign club")?;
            embedded_crest(host, n, png, cx, cy)?;
        }
    }
    let rule = (TILE_Y + 0x4f) as u8;
    line(host, x + 3, rule, x + TILE_W - 3, rule, 0xb);
    host.set_font(2);
    for (k, &text) in TILES[t].list.iter().enumerate() {
        let text = text!(text);
        let y = TILE_Y + LIST_Y + LIST_ROW * k as i16;
        match text.strip_prefix(b" ") {
            Some(rest) => text_at(host, rest, x + 0xf, y, 1),
            None => {
                fill(host, x + 7, y - 3, x + 9, y - 1, 0xb);
                text_at(host, text, x + 0xf, y, 1);
            }
        }
    }
    Ok(())
}

/// Shows the two tiles and the look of Mod 2026 and waits for a click on a tile. `hd` is the
/// look chosen so far, `available` whether the HD view can be used.
///
/// The host must be one of the original's data directory; nothing of the game has to be
/// loaded yet.
pub fn choose(host: &mut Host, hd: bool, available: bool) -> Result<Run<Choice>, String> {
    let mut hd = hd && available;
    if available {
        host.offer_hd(hd);
    }
    host.load_palette_slots()?;
    load_main_pictures(host)?;
    if office_show_cached_background(host).is_err() {
        return Ok(Err(crate::host::Quit));
    }
    host.g.palette_load_slot(0, 0x100);
    // The mod's crest colours, which the original's palette file does not hold.
    for (i, [r, g, b]) in mod2026::crest_colours()?.into_iter().enumerate() {
        let entry = (mod2026::CREST_COLOUR_FIRST + i) as u8;
        host.g.palette_set_entry(entry, r, g, b);
    }
    host.fade_mod_colours = true;
    draw_screen(host, hd, available)?;
    // A new host hides the pointer; the game shows it with its title picture.
    host.g.mouse_pointer_show();
    let mut run = |host: &mut Host| -> Run<Choice> {
        host.screen_fade(1)?;
        let mut hover = None;
        loop {
            let ev = host.input_poll_mouse()?;
            let (mx, my) = host.mouse_xy();
            let over = tile_at(mx, my);
            if over != hover {
                host.g.mouse_pointer_hide(0);
                for t in [hover, over].into_iter().flatten() {
                    draw_name(host, t, Some(t) == over);
                }
                host.g.mouse_pointer_show();
                hover = over;
            }
            if ev == LEFT_DOWN
                && let Some(k) = look_at(mx, my)
                && (k == 0 || available)
                && hd != (k == 1)
            {
                host.hd.modern = k == 1;
            }
            if ev == LEFT_DOWN
                && crate::lang::choice_offered()
                && let Some(k) = lang_at(mx, my)
                && bmp_i18n::language() != crate::lang::CHOICES[k].0
            {
                // A language that cannot be loaded leaves the screen as it is.
                if let Err(e) = crate::lang::choose(crate::lang::CHOICES[k].0) {
                    eprintln!("{e}");
                }
                host.languages_changed();
                host.input_wait_release()?;
                office_show_cached_background(host)?;
                host.g.mouse_pointer_hide(0);
                if let Err(e) = draw_screen(host, hd, available) {
                    eprintln!("{e}");
                }
                host.g.mouse_pointer_show();
                host.screen_fade(1)?;
                hover = None;
            }
            // Tab or a click has switched the look.
            if available && host.hd.modern != hd {
                hd = host.hd.modern;
                host.g.mouse_pointer_hide(0);
                draw_look(host, hd, available);
                host.g.mouse_pointer_show();
            }
            if ev == LEFT_DOWN
                && let Some(t) = over
            {
                host.input_wait_release()?;
                host.screen_fade(0)?;
                let edition = if t == 0 {
                    Edition::Original
                } else {
                    Edition::Mod2026
                };
                // Tab may have been pressed during the fade.
                let hd = available && host.hd.modern;
                return Ok(Choice { edition, hd });
            }
        }
    };
    Ok(run(host))
}

/// The module the texts of this screen are entries of (`msgctxt` in `translations/`).
#[cfg(test)]
const MODULE: &str = module_path!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_answer_clicks_inside_them_only() {
        assert_eq!(tile_at(TILE_X[0], TILE_Y), Some(0));
        assert_eq!(
            tile_at(TILE_X[0] + TILE_W - 1, TILE_Y + TILE_H - 1),
            Some(0)
        );
        assert_eq!(tile_at(TILE_X[1] + 10, TILE_Y + 10), Some(1));
        assert_eq!(tile_at(TILE_X[0] + TILE_W, TILE_Y + 10), None);
        assert_eq!(tile_at(TILE_X[1] + 10, TILE_Y - 1), None);
        assert_eq!(tile_at(TILE_X[1] + 10, TILE_Y + TILE_H), None);
    }

    #[test]
    fn look_buttons_lie_in_the_strip_between_label_and_hint() {
        // What follows the look buttons in the strip: the language buttons, or the hint.
        let next = if crate::lang::choice_offered() {
            LANG_BUTTONS[0].0
        } else {
            LOOK_HINT_X
        };
        for (k, &(x, w)) in look_buttons().iter().enumerate() {
            assert_eq!(look_at(x, LOOK_Y + 5), Some(k));
            assert_eq!(look_at(x + w - 1, LOOK_Y + 5), Some(k));
            assert_eq!(look_at(x + w, LOOK_Y + 5), None);
            assert_eq!(look_at(x, LOOK_Y), None);
            assert_eq!(tile_at(x, LOOK_Y + 5), None);
            assert!(x > LOOK_LABEL_X && x + w < next);
        }
        // Both layouts of the look buttons keep clear of what stands beside them.
        for &(x, w) in &LOOK_BUTTONS {
            assert!(x > LOOK_LABEL_X && x + w < LOOK_HINT_X);
        }
        for &(x, w) in &LOOK_BUTTONS_NARROW {
            assert!(x > LOOK_LABEL_X && x + w < LANG_BUTTONS[0].0);
        }
    }

    /// The language buttons stand side by side inside the screen and answer clicks inside
    /// them only.
    #[test]
    fn language_buttons_lie_right_of_the_look_buttons() {
        let mut left = LOOK_BUTTONS_NARROW[1].0 + LOOK_BUTTONS_NARROW[1].1;
        for (k, &(x, w)) in LANG_BUTTONS.iter().enumerate() {
            assert!(x > left && x + w < 320, "button {k}");
            assert_eq!(lang_at(x, LOOK_Y + 5), Some(k));
            assert_eq!(lang_at(x + w - 1, LOOK_Y + 5), Some(k));
            assert_eq!(lang_at(x + w, LOOK_Y + 5), None);
            assert_eq!(lang_at(x, LOOK_Y), None);
            left = x + w;
        }
    }

    /// The lists fit the tiles: at most 31 characters of the small font per line, and the
    /// last row ends above the tile's bottom edge.
    #[test]
    fn lists_fit_the_tiles() {
        for tile in &TILES {
            for text in tile.list {
                assert!(text.len() <= 31, "{}", String::from_utf8_lossy(text));
            }
            let last = LIST_Y + LIST_ROW * (tile.list.len() as i16 - 1);
            assert!(last < TILE_H - 2, "{}", String::from_utf8_lossy(tile.name));
        }
        assert!(FOREIGN_CRESTS.iter().any(|c| c.0 == MOD_FOREIGN_CREST));
        assert!(MOD_CRESTS.iter().all(|&i| i < CRESTS.len()));
    }

    /// Every text of the screen, as the drawing code names it.
    fn screen_texts() -> Vec<&'static [u8]> {
        let mut texts = vec![LOOK_LABEL, LOOK_HINT, LOOK_NO_HD, HINT];
        for tile in &TILES {
            texts.extend([tile.name, tile.season]);
            texts.extend(tile.list);
        }
        texts
    }

    /// The texts of this screen as the drawing code asks for them: `text!` names the module
    /// it stands in, which here would be the test module.
    const SCREEN: &str = "bmp::game::edition";
    fn shown(german: &'static [u8]) -> &'static [u8] {
        bmp_i18n::tr(SCREEN, german)
    }

    /// The pilot of the language layer: German is the constant itself, and a selected
    /// language replaces exactly the texts its catalogue translates.
    #[test]
    fn the_screen_asks_the_language_layer_for_its_texts() {
        assert_eq!(MODULE, SCREEN);
        for german in screen_texts() {
            assert!(std::ptr::eq(shown(german), german));
            assert!(std::ptr::eq(text!(german), german));
        }
        // SAMPLE texts, not a translation: the real files are `translations/*.po`.
        let sample = r#"
msgctxt "bmp::game::edition"
msgid "TAB WECHSELT JEDERZEIT"
msgstr "TAB CAMBIA IN OGNI MOMENTO"

msgctxt "bmp::game::edition"
msgid "LÄDT DIE SPIELSTÄNDE"
msgstr "CARICA I SALVATAGGI"

msgctxt "bmp::game::edition"
msgid " DES ORIGINALS"
msgstr " DELL'ORIGINALE"

msgctxt "bmp::game::office"
msgid "ORIGINAL"
msgstr "ANOTHER MODULE'S TEXT"

msgctxt "bmp::game::edition|look"
msgid "ORIGINAL"
msgstr "CLASSICO"
"#;
        let catalog = bmp_i18n::Catalog::from_po("it", &[sample]).unwrap();
        let catalog: &'static bmp_i18n::Catalog = Box::leak(Box::new(catalog));
        bmp_i18n::with_language(Some(catalog), || {
            assert_eq!(shown(LOOK_HINT), b"TAB CAMBIA IN OGNI MOMENTO");
            assert_eq!(shown(TILES[0].list[8]), b"CARICA I SALVATAGGI");
            // The blank that marks a continuation line stays, so the list keeps its shape.
            assert_eq!(
                shown(TILES[0].list[9]).strip_prefix(b" "),
                Some(&b"DELL'ORIGINALE"[..])
            );
            // Not translated, or translated for another module only: German.
            assert_eq!(shown(HINT), HINT);
            assert_eq!(shown(TILES[0].name), b"ORIGINAL");
            // The button of the same German wording is a text of its own.
            let look = |k: usize| bmp_i18n::tr("bmp::game::edition|look", LOOK_NAMES[k]);
            assert_eq!(look(0), b"CLASSICO");
            assert_eq!(look(1), b"HD");
        });
        assert!(std::ptr::eq(shown(LOOK_HINT), LOOK_HINT));
    }

    /// The embedded drafts translate this screen within the rooms its `// i18n:` notes
    /// state (`translations/de.pot`; the widths are checked by `bmp-i18n`'s tests).
    #[test]
    fn the_embedded_languages_cover_the_screen() {
        for code in crate::lang::known().into_iter().skip(1) {
            let catalog = crate::lang::load(code).unwrap().expect("a catalogue");
            let catalog: &'static bmp_i18n::Catalog = Box::leak(Box::new(catalog));
            bmp_i18n::with_language(Some(catalog), || {
                let changed = screen_texts()
                    .into_iter()
                    .filter(|&t| shown(t) != t)
                    .count();
                assert!(
                    changed >= 20,
                    "{code}: only {changed} texts of the screen are translated"
                );
                for tile in &TILES {
                    for &line in tile.list {
                        let same = line.starts_with(b" ") == shown(line).starts_with(b" ");
                        assert!(same, "{code}: {}", String::from_utf8_lossy(line));
                    }
                }
            });
        }
    }
}

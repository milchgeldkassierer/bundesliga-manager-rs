//! The Mod 2026 portrait sheets `docs/mod2026/portraits/` (PRD R18): their sizes, their
//! palette and the palette entries they use, and the photo sources of the mod's portraits.

use std::collections::BTreeSet;

use bmp_game::mod2026::{
    self, CREST_COLOUR_FIRST, HIRES_PORTRAIT_SHEET, PORTRAIT_COLOUR_COUNT, PORTRAIT_COLOUR_FIRST,
    PORTRAIT_PITCH, PORTRAIT_SHEET,
};

/// The palette entries the original's portraits use.
const ORIGINAL_ENTRIES: [u8; 22] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 16, 17, 18, 19, 24, 25, 26, 27, 28, 29, 31,
];
/// The background of a portrait.
const BACKGROUND: u8 = 8;

fn palette(png: &[u8]) -> Vec<u8> {
    let reader = png::Decoder::new(png).read_info().unwrap();
    reader.info().palette.as_deref().unwrap().to_vec()
}

#[test]
fn sheets_have_the_cells_of_the_original_and_twice_their_size() {
    let low = mod2026::decode_crest(PORTRAIT_SHEET).unwrap();
    let hires = mod2026::decode_crest(HIRES_PORTRAIT_SHEET).unwrap();
    assert_eq!(low.height, 40);
    assert_eq!((low.width + 1) % PORTRAIT_PITCH, 0);
    let faces = mod2026::ORIGINAL_PORTRAITS + mod2026::portrait_count(low.width);
    assert!(faces > mod2026::ORIGINAL_PORTRAITS);
    assert!(faces <= u16::from(u8::MAX), "a face is a byte");
    assert_eq!((hires.width, hires.height), (2 * low.width, 2 * low.height));
}

/// Both sheets carry one palette (the crest pictures' up to entry 127, then the portrait
/// colours in 6-bit precision) and use only the entries of the original's portraits and the
/// portrait colours.
#[test]
fn sheets_use_the_original_portrait_entries_and_the_portrait_colours() {
    let (_, crest) = mod2026::CRESTS[0];
    let crest_palette = palette(crest);
    let own = PORTRAIT_COLOUR_FIRST..PORTRAIT_COLOUR_FIRST + PORTRAIT_COLOUR_COUNT;
    let allowed: BTreeSet<u8> = ORIGINAL_ENTRIES
        .into_iter()
        .chain(own.clone().map(|i| i as u8))
        .collect();
    for (name, png) in [
        ("sheet", PORTRAIT_SHEET),
        ("hires sheet", HIRES_PORTRAIT_SHEET),
    ] {
        let pal = palette(png);
        assert_eq!(pal.len(), 3 * own.end, "{name}");
        assert_eq!(
            pal[..3 * own.start],
            crest_palette[..3 * own.start],
            "{name}"
        );
        assert!(own.start >= CREST_COLOUR_FIRST);
        for (i, v) in pal[3 * own.start..].iter().enumerate() {
            assert_eq!(
                *v,
                ((v >> 2) << 2) | (v >> 6),
                "{name}: value {i} is not 6-bit"
            );
        }
        let image = mod2026::decode_crest(png).unwrap();
        let used: BTreeSet<u8> = image.pixels.iter().copied().collect();
        // Entry 0 fills the columns between the portraits.
        let foreign: Vec<&u8> = used
            .iter()
            .filter(|i| **i != 0 && !allowed.contains(i))
            .collect();
        assert!(foreign.is_empty(), "{name}: entries {foreign:?}");
    }
    let colours = mod2026::portrait_colours().unwrap();
    let distinct: BTreeSet<[u8; 3]> = colours.into_iter().collect();
    assert_eq!(
        distinct.len(),
        PORTRAIT_COLOUR_COUNT,
        "portrait colours repeat"
    );
}

/// Every portrait of the mod stands on the original portraits' background and fills a good
/// part of its cell, in both sizes.
#[test]
fn mod_portraits_stand_on_the_background() {
    let low = mod2026::decode_crest(PORTRAIT_SHEET).unwrap();
    let faces = usize::from(mod2026::portrait_count(low.width));
    for (png, scale) in [(PORTRAIT_SHEET, 1usize), (HIRES_PORTRAIT_SHEET, 2)] {
        let image = mod2026::decode_crest(png).unwrap();
        let width = usize::from(image.width);
        let size = 40 * scale;
        for face in 0..faces {
            let x0 = face * usize::from(PORTRAIT_PITCH) * scale;
            let cell: Vec<u8> = (0..size)
                .flat_map(|y| image.pixels[y * width + x0..y * width + x0 + size].to_vec())
                .collect();
            let person = cell.iter().filter(|&&p| p != BACKGROUND).count();
            assert_eq!(
                cell[0],
                BACKGROUND,
                "face {} (x{scale}): top left corner",
                face + 5
            );
            assert!(
                (size * size * 3 / 10..size * size * 9 / 10).contains(&person),
                "face {} (x{scale}): {person} pixels of person",
                face + 5
            );
        }
    }
}

/// `SOURCES.md` names one freely licensed photo per portrait of the mod, in slot order.
#[test]
fn every_mod_portrait_has_a_dated_free_source() {
    let sources = include_str!("../../../docs/mod2026/portraits/SOURCES.md");
    let rows: Vec<Vec<&str>> = sources
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Slot") && !l.starts_with("| ---"))
        .map(|l| l.trim_matches('|').split(" | ").map(str::trim).collect())
        .collect();
    let low = mod2026::decode_crest(PORTRAIT_SHEET).unwrap();
    assert_eq!(rows.len(), usize::from(mod2026::portrait_count(low.width)));
    for (k, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), 7, "{row:?}");
        let slot = usize::from(mod2026::ORIGINAL_PORTRAITS) + 1 + k;
        assert_eq!(row[0], slot.to_string());
        assert!(
            row[2].starts_with("https://commons.wikimedia.org/wiki/File:"),
            "{row:?}"
        );
        let free = ["CC BY", "CC0", "Public domain"];
        assert!(free.iter().any(|l| row[3].starts_with(l)), "{row:?}");
        assert!(!row[4].is_empty() && row[4] != "?", "{row:?}");
        assert!(row[6].starts_with("2026-"), "{row:?}");
    }
}

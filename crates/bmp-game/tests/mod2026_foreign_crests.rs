//! Validates the crests of the foreign clubs `docs/mod2026/crests/foreign/<slot>.png` (PRD
//! R23): one per club of `foreign.json`, each listed in `foreign/SOURCES.md`, in the size and
//! with the palette of the German clubs' crests, embedded as `FOREIGN_CRESTS`; and their 2x
//! versions `foreign/hires/<slot>.png`, embedded as `FOREIGN_HIRES_CRESTS`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use bmp_game::mod2026::{CRESTS, FOREIGN_CRESTS, FOREIGN_HIRES_CRESTS};

const FOREIGN_JSON: &str = include_str!("../../../docs/mod2026/data/foreign.json");
const SOURCES_MD: &str = include_str!("../../../docs/mod2026/crests/foreign/SOURCES.md");

fn foreign_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/mod2026/crests/foreign")
}

/// Slot and name of every foreign club.
fn clubs() -> BTreeMap<u8, String> {
    let json: serde_json::Value = serde_json::from_str(FOREIGN_JSON).unwrap();
    json.as_array()
        .expect("foreign.json is a list")
        .iter()
        .map(|club| {
            let slot = u8::try_from(club["slot"].as_u64().unwrap()).unwrap();
            (slot, club["name"].as_str().unwrap().to_owned())
        })
        .collect()
}

/// The slots of the `<slot>.png` files directly in `dir`.
fn png_numbers(dir: &Path) -> BTreeSet<u8> {
    std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".png").map(|n| n.parse().unwrap())
        })
        .collect()
}

/// Size, palette and pixels of an 8-bit indexed PNG.
#[derive(PartialEq)]
struct Indexed {
    size: (u32, u32),
    palette: Vec<u8>,
    pixels: Vec<u8>,
}

fn decode(bytes: &[u8], name: &str) -> Indexed {
    let mut reader = png::Decoder::new(bytes)
        .read_info()
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let info = reader.info();
    assert_eq!(
        (info.color_type, info.bit_depth),
        (png::ColorType::Indexed, png::BitDepth::Eight),
        "{name} must be 8-bit indexed"
    );
    let size = (info.width, info.height);
    let palette = info.palette.as_deref().unwrap_or_default().to_vec();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader
        .next_frame(&mut pixels)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    pixels.truncate(frame.buffer_size());
    Indexed {
        size,
        palette,
        pixels,
    }
}

#[test]
fn every_foreign_club_has_an_embedded_crest_and_its_2x_version() {
    let slots: BTreeSet<u8> = clubs().into_keys().collect();
    assert_eq!(slots, (64..=199).collect());
    for (dir, table) in [
        (foreign_dir(), FOREIGN_CRESTS),
        (foreign_dir().join("hires"), FOREIGN_HIRES_CRESTS),
    ] {
        assert_eq!(png_numbers(&dir), slots, "{}", dir.display());
        assert_eq!(
            table.iter().map(|&(n, _)| n).collect::<BTreeSet<u8>>(),
            slots
        );
        for &(slot, png) in table {
            let path = dir.join(format!("{slot}.png"));
            assert_eq!(png, std::fs::read(&path).unwrap(), "{}", path.display());
        }
    }
}

#[test]
fn sources_list_every_foreign_crest_once() {
    let clubs = clubs();
    let mut listed = BTreeSet::new();
    for line in SOURCES_MD.lines().filter(|l| l.starts_with("| ")) {
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells[0] == "Slot" {
            continue;
        }
        let [slot, club, url, fetched] = cells[..] else {
            panic!("SOURCES.md row needs 4 cells: {line}");
        };
        let slot: u8 = slot.parse().unwrap_or_else(|_| panic!("slot `{slot}`"));
        assert!(listed.insert(slot), "slot {slot} listed twice");
        assert_eq!(
            Some(club),
            clubs.get(&slot).map(String::as_str),
            "slot {slot}"
        );
        assert!(
            url.starts_with("https://upload.wikimedia.org/"),
            "slot {slot}: URL `{url}`"
        );
        let date: Vec<&str> = fetched.split('-').collect();
        assert!(
            date.len() == 3 && fetched.len() == 10 && date.iter().all(|p| p.parse::<u16>().is_ok()),
            "slot {slot}: date `{fetched}`"
        );
    }
    assert_eq!(listed, clubs.into_keys().collect());
}

/// A foreign crest is a picture like a German club's: the same size and palette, and only
/// colour indices the game's palette has for crests. Its 2x version has twice the size and
/// no colour index the foreign crests lack.
#[test]
fn foreign_crests_have_the_crest_size_and_colours() {
    let german = decode(CRESTS[0].1, "crest");
    let crests: Vec<Indexed> = FOREIGN_CRESTS
        .iter()
        .map(|&(slot, png)| decode(png, &format!("foreign/{slot}.png")))
        .collect();
    let indices: BTreeSet<u8> = crests.iter().flat_map(|c| c.pixels.clone()).collect();
    // Entries 0..31 are the original's, 64..127 the mod's crest colours.
    assert!(indices.iter().all(|&i| i < 32 || (64..128).contains(&i)));
    for ((crest, &(slot, _)), &(_, hires)) in
        crests.iter().zip(FOREIGN_CRESTS).zip(FOREIGN_HIRES_CRESTS)
    {
        assert_eq!(crest.size, german.size, "foreign/{slot}.png size");
        assert_eq!(crest.palette, german.palette, "foreign/{slot}.png palette");
        let colours: BTreeSet<u8> = crest.pixels.iter().copied().collect();
        assert!(colours.len() > 1, "foreign/{slot}.png is one colour");
        let hires = decode(hires, &format!("foreign/hires/{slot}.png"));
        assert_eq!(
            hires.size,
            (2 * crest.size.0, 2 * crest.size.1),
            "hires/{slot}.png"
        );
        assert_eq!(hires.palette, crest.palette, "hires/{slot}.png palette");
        assert!(
            hires.pixels.iter().all(|i| indices.contains(i)),
            "foreign/hires/{slot}.png uses a colour index no foreign crest uses"
        );
    }
}

/// No two clubs share a crest (a wrong logo source would likely repeat one).
#[test]
fn foreign_crests_differ() {
    let crests: Vec<(u8, Indexed)> = FOREIGN_CRESTS
        .iter()
        .map(|&(slot, png)| (slot, decode(png, &format!("foreign/{slot}.png"))))
        .collect();
    for (i, (a, crest)) in crests.iter().enumerate() {
        for (b, other) in &crests[i + 1..] {
            assert!(
                crest != other,
                "foreign crests {a} and {b} are the same picture"
            );
        }
    }
}

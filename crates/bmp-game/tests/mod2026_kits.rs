//! Validates the Mod 2026 kit colours `docs/mod2026/data/kits.json` (PRD R36): one row per
//! club of `clubs.json` and `foreign.json` in their order, colours as six hex digits, a
//! second shirt colour only where it can be told from the first, and a Wikipedia source.

use serde_json::Value;

const KITS_JSON: &str = include_str!("../../../docs/mod2026/data/kits.json");
const CLUBS_JSON: &str = include_str!("../../../docs/mod2026/data/clubs.json");
const FOREIGN_JSON: &str = include_str!("../../../docs/mod2026/data/foreign.json");

fn rows(json: &str) -> Vec<Value> {
    match serde_json::from_str(json).unwrap() {
        Value::Array(rows) => rows,
        other => panic!("not an array: {other}"),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not a string in {value}"))
}

fn colour(value: &Value, key: &str) -> [u8; 3] {
    let hex = text(value, key);
    assert_eq!(hex.len(), 6, "`{key}` of {value}");
    let part =
        |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or_else(|e| panic!("{hex}: {e}"));
    [part(0), part(2), part(4)]
}

#[test]
fn every_club_has_a_row_in_the_order_of_the_club_lists() {
    let kits = rows(KITS_JSON);
    let clubs: Vec<Value> = rows(CLUBS_JSON)
        .into_iter()
        .chain(rows(FOREIGN_JSON))
        .collect();
    assert_eq!(kits.len(), 200);
    assert_eq!(kits.len(), clubs.len());
    for (row, (kit, club)) in kits.iter().zip(&clubs).enumerate() {
        assert_eq!(kit["slot"].as_u64(), Some(row as u64));
        assert_eq!(text(kit, "name"), text(club, "name"), "row {row}");
    }
}

#[test]
fn every_kit_has_its_colours() {
    for club in rows(KITS_JSON) {
        for kit in ["home", "away"] {
            let kit = &club[kit];
            assert!(kit.is_object(), "{club}");
            let shirt = colour(kit, "shirt");
            colour(kit, "shorts");
            if !kit["second"].is_null() {
                // A second colour is one the eye tells from the first.
                let second = colour(kit, "second");
                let apart = bmp_game::scene_kits::distance(shirt, second);
                assert!(apart >= 130 * 130, "{club}: {apart}");
            }
        }
    }
}

#[test]
fn every_row_names_its_wikipedia_article_and_its_day() {
    for club in rows(KITS_JSON) {
        let source = text(&club, "source");
        assert!(
            source.starts_with("https://en.wikipedia.org/wiki/") && source.len() > 31,
            "{source}"
        );
        let fetched = text(&club, "fetched");
        assert_eq!(fetched.len(), 10, "{fetched}");
        assert!(fetched.starts_with("2026-"), "{fetched}");
    }
}

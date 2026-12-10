//! Validates the Mod 2026 dataset of the foreign clubs `docs/mod2026/data/foreign.json`
//! (PRD R16): slots, the three fields of the European cups, name format, strengths and sources.

use std::collections::HashSet;

use bmp_formats::font::encode_cp437;
use bmp_formats::mana::{CLUB_COUNT, CLUB_NAME_LEN, GERMAN_CLUB_COUNT};
use bmp_game::cups::MOD_EURO_FIELDS;
use serde_json::Value;

const FOREIGN_JSON: &str = include_str!("../../../docs/mod2026/data/foreign.json");

/// The longest name of a foreign club in the original `MANA.DAT` (`HEART OF MIDLOTHIAN`).
const MAX_NAME_CHARS: usize = 19;

/// The competitions in the order of [`MOD_EURO_FIELDS`]: cup rows 1..=3.
const COMPETITIONS: [&str; 3] = ["CL", "UCOL", "EL"];

/// The clubs of one European first round.
const FIRST_ROUND_CLUBS: usize = 32;

fn clubs() -> Vec<Value> {
    match serde_json::from_str(FOREIGN_JSON).unwrap() {
        Value::Array(slots) => slots,
        other => panic!("not an array: {other}"),
    }
}

fn int(value: &Value, key: &str) -> i64 {
    value[key]
        .as_i64()
        .unwrap_or_else(|| panic!("`{key}` is not an integer"))
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("`{key}` is not a string"))
}

fn is_date(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 3
        && [4, 2, 2]
            .iter()
            .zip(&parts)
            .all(|(len, part)| part.len() == *len && part.bytes().all(|b| b.is_ascii_digit()))
}

/// The strength of a squad value: 76 at 150 million euros, 12 points per e-fold, 30..=99.
fn strength_of(value: i64) -> i64 {
    let s = 76.0 + 12.0 * (value as f64 / 150e6).ln();
    (s.round() as i64).clamp(30, 99)
}

#[test]
fn slots_are_the_foreign_slots_in_order() {
    let clubs = clubs();
    assert_eq!(clubs.len(), CLUB_COUNT - GERMAN_CLUB_COUNT);
    for (slot, club) in (GERMAN_CLUB_COUNT..).zip(&clubs) {
        assert_eq!(int(club, "slot"), slot as i64);
    }
}

#[test]
fn every_cup_has_its_field_ordered_by_squad_value() {
    let clubs = clubs();
    for (&(lo, hi), competition) in MOD_EURO_FIELDS.iter().zip(COMPETITIONS) {
        let field =
            &clubs[usize::from(lo) - GERMAN_CLUB_COUNT..=usize::from(hi) - GERMAN_CLUB_COUNT];
        // A first round takes 32 clubs at most; no German club has to fill a field.
        assert!(field.len() >= FIRST_ROUND_CLUBS, "{competition}");
        for club in field {
            assert_eq!(text(club, "competition"), competition, "{club}");
        }
        for pair in field.windows(2) {
            assert!(
                int(&pair[0], "squad_value_eur") >= int(&pair[1], "squad_value_eur"),
                "{} before {}",
                text(&pair[0], "name"),
                text(&pair[1], "name")
            );
        }
    }
}

#[test]
fn names_use_the_mana_dat_text_format() {
    let mut names = HashSet::new();
    let mut ids = HashSet::new();
    for club in &clubs() {
        let name = text(club, "name");
        let bytes = encode_cp437(name);
        assert!(
            !name.is_empty() && bytes.len() < CLUB_NAME_LEN && bytes.len() <= MAX_NAME_CHARS,
            "{name}"
        );
        // Lower case includes the CP437 umlauts ä ö ü; MANA.DAT names only use Ä Ö Ü ß.
        assert!(
            !bytes
                .iter()
                .any(|b| b.is_ascii_lowercase() || matches!(b, 0x84 | 0x94 | 0x81)),
            "lower-case letter in {name}"
        );
        // encode_cp437 maps every character the game cannot store to 0x7f.
        assert!(!bytes.contains(&0x7f), "unencodable character in {name}");
        assert!(names.insert(name.to_string()), "duplicate {name}");
        assert!(
            ids.insert(int(club, "transfermarkt_id")),
            "duplicate id of {name}"
        );
    }
}

#[test]
fn strengths_follow_the_squad_values() {
    for club in &clubs() {
        let value = int(club, "squad_value_eur");
        assert!(value > 0, "{club}");
        assert_eq!(int(club, "strength"), strength_of(value), "{club}");
    }
    assert_eq!(strength_of(150_000_000), 76);
    assert_eq!(strength_of(1_500_000_000), 99);
    assert_eq!(strength_of(2_000_000), 30);
}

#[test]
fn every_club_names_a_dated_transfermarkt_source() {
    for club in &clubs() {
        assert!(
            text(club, "source").starts_with("https://www.transfermarkt.de/"),
            "{club}"
        );
        assert!(is_date(text(club, "fetched")), "{club}");
        assert!(!text(club, "club").is_empty(), "{club}");
        assert!(
            matches!(text(club, "entry"), "league phase" | "qualifying"),
            "{club}"
        );
    }
}

const COEFFICIENTS_JSON: &str = include_str!("../../../docs/mod2026/data/coefficients.json");

/// PRD R21: every club names its country, and the ranking has exactly the game's countries:
/// Germany first, then every country of a foreign club, each with five seasons that add up
/// to its total and with a dated source.
#[test]
fn countries_have_a_five_year_coefficient() {
    let countries = match serde_json::from_str(COEFFICIENTS_JSON).unwrap() {
        Value::Array(rows) => rows,
        other => panic!("not an array: {other}"),
    };
    assert_eq!(countries.len(), bmp_game::euro_coeff::COUNTRIES);
    assert_eq!(text(&countries[0], "code"), "GER");
    let mut codes = HashSet::new();
    let mut ranks = HashSet::new();
    for country in &countries {
        let code = text(country, "code");
        assert!(codes.insert(code), "duplicate {code}");
        assert!(ranks.insert(int(country, "uefa_rank")), "rank of {code}");
        let name = text(country, "name");
        let bytes = encode_cp437(name);
        assert!(!bytes.is_empty() && bytes.len() <= 15, "{name}");
        assert!(!bytes.contains(&0x7f), "unencodable character in {name}");
        let seasons = country["seasons"].as_array().unwrap();
        assert_eq!(seasons.len(), bmp_game::euro_coeff::SEASONS, "{code}");
        let sum: f64 = seasons.iter().map(|s| s.as_f64().unwrap()).sum();
        let total = country["total"].as_f64().unwrap();
        // UEFA cuts every season at three decimals.
        assert!((sum - total).abs() < 0.006, "{code}: {sum} {total}");
        assert!(
            seasons
                .iter()
                .all(|s| (0.0..=31.0).contains(&s.as_f64().unwrap()))
        );
        assert!(text(country, "source").starts_with("https://"), "{code}");
        assert!(is_date(text(country, "fetched")), "{code}");
    }
    let mut used = HashSet::new();
    let clubs = clubs();
    for club in &clubs {
        let code = text(club, "country");
        assert!(codes.contains(code), "{}: {code}", text(club, "name"));
        used.insert(code);
    }
    assert!(!used.contains("GER"));
    assert_eq!(used.len() + 1, countries.len(), "a country without a club");
}

//! Mod 2026 (`docs/mod2026/PRD.md`): the generator of the mod data directory and the switch
//! that tells mod data from the original data.
//!
//! Not part of the original program: everything here is mod-only (`docs/mod2026/CHANGES.md`).

pub mod competitions;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bmp_formats::font::{EURO, encode_cp437};
use bmp_formats::mana::{
    CLUB_COUNT, GERMAN_CLUB_COUNT, ManaDat, PLAYER_NAME_LEN, PLAYERS_PER_CLUB,
};
use bmp_formats::pal;
use bmp_formats::vga::{self, ICON_SHEET, VgaImage};
use serde_json::Value;

use crate::rng::Rng;
use crate::strength;

/// The marker file whose presence in the data directory switches mod behaviour on.
pub const MARKER: &str = "MOD2026.DAT";

/// Fixed content of [`MARKER`], so that two builds of the same input are byte-identical.
const MARKER_CONTENT: &[u8] = b"Mod 2026 data directory, written by `bmp mod2026 build`.\n";

/// The clubs of the 64 German slots (`docs/mod2026/data/README.md`).
const CLUBS_JSON: &str = include_str!("../../../docs/mod2026/data/clubs.json");
/// The squads of the 64 German slots.
const SQUADS_JSON: &str = include_str!("../../../docs/mod2026/data/squads.json");
/// The foreign clubs of slots 64..199: the fields of the three European cups 2026/27.
const FOREIGN_JSON: &str = include_str!("../../../docs/mod2026/data/foreign.json");

/// The club slot of the DFB-Pokal winner of 2025/26, FC Bayern München: a new game's holder,
/// whose place in the Europa League passes to the league (PRD R19).
pub const DFB_POKAL_WINNER_2026: u8 = 0;
/// The club slot of the DFB-Pokal's runner-up of 2025/26, VfB Stuttgart.
pub const DFB_POKAL_RUNNER_UP_2026: u8 = 3;

/// Market values in euros and the skill a pool player of a new game gets for them
/// ([`market_skill`]); between two entries the skill rises evenly with the value. The steps
/// are about 5 skill points per doubling of the value at the bottom and per two and a half
/// times the value at the top, so a squad of the 3. Liga lands around 45, one of the
/// 2. Bundesliga around 58 and one of the Bundesliga between 65 and 95.
const MARKET_SKILLS: [(u32, u8); 13] = [
    (25_000, 30),
    (50_000, 36),
    (100_000, 41),
    (250_000, 48),
    (500_000, 53),
    (1_000_000, 58),
    (2_500_000, 65),
    (5_000_000, 70),
    (10_000_000, 75),
    (25_000_000, 82),
    (50_000_000, 87),
    (100_000_000, 92),
    (200_000_000, 97),
];

/// Supported first seasons of modern data packages.
pub const PACKAGE_YEARS: std::ops::RangeInclusive<u16> = 2026..=2099;

pub fn package_start_year() -> u16 {
    PACKAGE.get().map_or(crate::newgame::MOD2026_START_YEAR, |d| d.start_year)
}

/// What a new mod game takes from the mod's squads, by club (the order of
/// `docs/mod2026/data/clubs.json`, which is the club's crest number) and MANA.DAT name slot.
struct SquadFacts {
    /// The market value in euros; 0 where the squad has no player or he has no value.
    values: [[u32; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
    /// The age in years on July 1 of the package year; 0 where the squad has no player.
    ages: [[u8; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
    /// The name field of MANA.DAT; empty where the squad has no player.
    names: [[[u8; PLAYER_NAME_LEN]; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
    /// Optional fixed foot (1 = L, 2 = R, 3 = L+R); 0 = random draw as in the original.
    feet: [[u8; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
}

// A package is selected once, before the first career or any facts cache.
struct Dataset {
    start_year: u16,
    layout: crate::league_layout::LeagueLayout,
    clubs: Vec<Value>,
    squads: Vec<Value>,
    extras: Option<Extras>,
}
pub(crate) struct Extras {
    pub kits: Vec<Option<crate::scene_kits::ClubKits>>,
    pub europe: crate::euro_coeff::Data,
}
// A career borrows immutable data for the lifetime of the process. The start
// menu can revisit a dataset without leaking or replacing those references.
use std::sync::atomic::{AtomicUsize, Ordering};
static SELECTED: AtomicUsize = AtomicUsize::new(0);
static COUNT: OnceLock<usize> = OnceLock::new();

pub fn select_package(index: usize, count: usize) {
    assert!(index < count);
    assert_eq!(*COUNT.get_or_init(|| count), count);
    SELECTED.store(index, Ordering::Release);
}

pub fn package_index() -> usize {
    SELECTED.load(Ordering::Acquire)
}

pub struct PerPackage<T> {
    first: OnceLock<T>,
    others: OnceLock<Vec<OnceLock<T>>>,
}
impl<T> PerPackage<T> {
    pub const fn new() -> Self {
        Self { first: OnceLock::new(), others: OnceLock::new() }
    }
}
impl<T> std::ops::Deref for PerPackage<T> {
    type Target = OnceLock<T>;
    fn deref(&self) -> &Self::Target {
        match package_index() {
            0 => &self.first,
            i => &self.others.get_or_init(|| {
                (1..*COUNT.get().unwrap()).map(|_| OnceLock::new()).collect()
            })[i - 1],
        }
    }
}
static PACKAGE: PerPackage<Dataset> = PerPackage::new();
pub(crate) fn extras() -> Option<&'static Extras> {
    PACKAGE.get()?.extras.as_ref()
}

pub fn package_layout() -> &'static crate::league_layout::LeagueLayout {
    PACKAGE.get().map_or(&crate::league_layout::MOD2026, |d| &d.layout)
}

pub fn activate_dataset(
    profile: &str,
    clubs: &str,
    squads: &str,
    foreign: &str,
    supplemental: Option<(&str, &str, &str)>,
) -> Result<ManaDat, String> {
    let clubs = dataset(clubs, "clubs.json")?;
    let squads = dataset(squads, "squads.json")?;
    let layout = competitions::parse(profile, &clubs)?;
    let spec: Value = serde_json::from_str(profile).map_err(|e| e.to_string())?;
    let start_year = match spec.get("startYear") {
        None => crate::newgame::MOD2026_START_YEAR,
        Some(year) => year.as_u64().and_then(|n| u16::try_from(n).ok())
            .filter(|n| PACKAGE_YEARS.contains(n)).ok_or("invalid startYear")?,
    };
    let mut mana =
        ManaDat::parse(&vec![0; bmp_formats::mana::FILE_SIZE]).map_err(|e| e.to_string())?;
    write_dataset(&mut mana, &clubs, &squads, foreign, &layout)?;
    let extras = if let Some((kits, coefficients, association)) = supplemental {
        for (i, squad) in squads.iter().enumerate() {
            if squad["slot"] != i || clubs[i]["crest"] != 80 + i {
                return Err(format!("invalid squad slot or crest at index {i}"));
            }
        }
        let teams: Vec<Value> = serde_json::from_str(foreign).map_err(|e| e.to_string())?;
        for (i, team) in teams.iter().enumerate() {
            let slot = i + GERMAN_CLUB_COUNT;
            let cup = crate::cups::MOD_EURO_FIELDS
                .iter()
                .position(|&(a, b)| (a..=b).contains(&(slot as u8)))
                .ok_or("missing competition field")?;
            if team["slot"] != slot
                || team["competition"] != ["CL", "UCOL", "EL"][cup]
                || mana.clubs[slot].name_bytes().len() >= 20
            {
                return Err(format!(
                    "foreign.json: invalid slot, competition or name length at slot {slot}"
                ));
            }
        }
        Some(Extras {
            kits: crate::scene_kits::parse_kits(kits)?,
            europe: crate::euro_coeff::parse_data(coefficients, foreign, association)?,
        })
    } else {
        None
    };
    PACKAGE
        .set(Dataset {
            start_year,
            layout,
            clubs,
            squads,
            extras,
        })
        .map_err(|_| "package already active")?;
    Ok(mana)
}

fn parse_foot(value: &Value) -> u8 {
    match value.as_str().map(str::trim).unwrap_or("") {
        "L" | "l" => 1,
        "R" | "r" => 2,
        "L+R" | "l+r" | "B" | "b" => 3,
        _ => 0,
    }
}

fn squad_facts() -> &'static SquadFacts {
    static FACTS: PerPackage<SquadFacts> = PerPackage::new();
    FACTS.get_or_init(|| {
        let mut facts = SquadFacts {
            values: [[0; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
            ages: [[0; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
            names: [[[0; PLAYER_NAME_LEN]; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
            feet: [[0; PLAYERS_PER_CLUB]; GERMAN_CLUB_COUNT],
        };
        // The embedded file is checked by the generator's tests; a slot it does not fill
        // stays without a value and an age.
        let squads = PACKAGE
            .get()
            .map(|p| p.squads.clone())
            .unwrap_or_else(|| dataset(SQUADS_JSON, "squads.json").unwrap_or_default());
        for (club, squad) in squads.iter().enumerate().take(GERMAN_CLUB_COUNT) {
            let players = squad["players"].as_array().map_or(&[][..], Vec::as_slice);
            for (slot, player) in players.iter().enumerate().take(PLAYERS_PER_CLUB) {
                facts.values[club][slot] = player["market_value_eur"]
                    .as_u64()
                    .map_or(0, |v| v.min(u64::from(u32::MAX)) as u32);
                facts.ages[club][slot] = player["age"]
                    .as_u64()
                    .and_then(|v| u8::try_from(v).ok())
                    .filter(|&a| (15..=55).contains(&a))
                    .or_else(|| {
                        player["birth_date"]
                            .as_str()
                            .and_then(|date| age_on(date, (package_start_year(), 7, 1)))
                    })
                    .unwrap_or(0);
                facts.names[club][slot] = player["name"]
                    .as_str()
                    .and_then(|name| field(name).ok())
                    .unwrap_or([0; PLAYER_NAME_LEN]);
                facts.feet[club][slot] = parse_foot(&player["foot"]);
            }
        }
        facts
    })
}

/// The age in whole years on the day `on` of somebody born on `birth_date` (`YYYY-MM-DD`);
/// `None` for another text, a birth date after `on` or an age above 255.
fn age_on(birth_date: &str, on: (u16, u8, u8)) -> Option<u8> {
    let mut parts = birth_date.split('-');
    let year: u16 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let before_birthday = (on.1, on.2) < (month, day);
    let age =
        on.0.checked_sub(year)?
            .checked_sub(u16::from(before_birthday))?;
    u8::try_from(age).ok()
}

/// The skill of a market value of `value` euros by [`MARKET_SKILLS`].
fn skill_of_value(value: u32) -> u8 {
    let (first, last) = (MARKET_SKILLS[0], MARKET_SKILLS[MARKET_SKILLS.len() - 1]);
    if value <= first.0 {
        return first.1;
    }
    for pair in MARKET_SKILLS.windows(2) {
        let ((v0, s0), (v1, s1)) = (pair[0], pair[1]);
        if value < v1 {
            let part = u64::from(value - v0) * u64::from(s1 - s0) / u64::from(v1 - v0);
            return s0 + part as u8;
        }
    }
    last.1
}

/// The skill that the real market value gives the player of MANA.DAT name slot `slot` of the
/// club with crest number `identity` ([`crate::reputation::club_identity`]); `None` where the
/// mod's squads have no such player.
pub fn market_skill(identity: u8, slot: usize) -> Option<u8> {
    let value = *squad_facts().values.get(usize::from(identity))?.get(slot)?;
    (value != 0).then(|| skill_of_value(value))
}

/// The capacity of the real stadium of the club with crest number `identity` (the order of
/// `docs/mod2026/data/clubs.json`); `None` where the mod's clubs have no such club or
/// stadium.
pub fn stadium_capacity(identity: u8) -> Option<u32> {
    static CAPACITIES: PerPackage<[u32; GERMAN_CLUB_COUNT]> = PerPackage::new();
    let capacities = CAPACITIES.get_or_init(|| {
        let mut capacities = [0; GERMAN_CLUB_COUNT];
        // The embedded file is checked by the generator's tests; a club it does not hold
        // stays without a stadium.
        let clubs = PACKAGE
            .get()
            .map(|p| p.clubs.clone())
            .unwrap_or_else(|| dataset(CLUBS_JSON, "clubs.json").unwrap_or_default());
        for (capacity, club) in capacities.iter_mut().zip(&clubs) {
            *capacity = club["stadium"]["capacity"]
                .as_u64()
                .map_or(0, |v| v.min(u64::from(u32::MAX)) as u32);
        }
        capacities
    });
    let capacity = *capacities.get(usize::from(identity))?;
    (capacity != 0).then_some(capacity)
}

/// The real age on July 1 of the package year of the player of
/// MANA.DAT name slot `slot` of the club with crest number `identity`; `None` where the
/// mod's squads have no such player.
pub fn real_age(identity: u8, slot: usize) -> Option<u8> {
    let age = *squad_facts().ages.get(usize::from(identity))?.get(slot)?;
    (age != 0).then_some(age)
}

/// The name, as MANA.DAT holds it, of the player of name slot `slot` of the club with crest
/// number `identity`; `None` where the mod's squads have no such player.
pub fn squad_name(identity: u8, slot: usize) -> Option<&'static [u8]> {
    let name = squad_facts().names.get(usize::from(identity))?.get(slot)?;
    let name = bmp_formats::mana::c_str(name);
    (!name.is_empty()).then_some(name)
}

/// Optional fixed foot (`1 = L`, `2 = R`, `3 = L+R`) for the player with `player_name`
/// in club `identity`; `None` when the dataset leaves the foot random.
pub fn fixed_foot_for_player(identity: u8, player_name: &[u8]) -> Option<u8> {
    let club = usize::from(identity);
    let names = squad_facts().names.get(club)?;
    let feet = squad_facts().feet.get(club)?;
    for (slot, name) in names.iter().enumerate() {
        if bmp_formats::mana::c_str(name) == player_name {
            let foot = feet[slot];
            if (1..=3).contains(&foot) {
                return Some(foot);
            }
        }
    }
    None
}

/// The crest pictures `docs/mod2026/crests/<n>.png` as (picture number, PNG bytes), sorted by
/// number (embedded by `build.rs`).
pub const CRESTS: &[(u8, &[u8])] = include!(concat!(env!("OUT_DIR"), "/mod2026_crests.rs"));

/// MOD2026: the first palette entry of the mod's own crest colours. No original picture uses
/// an entry above 31 and TEAMED keeps entry 32 black, so entries 64..127 are free; the
/// generator writes the colours into `PIC/1.PAL` and the fade covers them
/// (`docs/mod2026/CHANGES.md`).
pub const CREST_COLOUR_FIRST: usize = 64;
/// The number of crest colours.
pub const CREST_COLOUR_COUNT: usize = 64;

/// MOD2026: the mod's own manager portraits (`docs/mod2026/portraits/sheet.png`, written by
/// `tools/portrait-make.py`), in cells of [`PORTRAIT_PITCH`] pixels as in the original's
/// portrait sheet `PIC/0.VGA`; the generator puts them behind the original's
/// [`ORIGINAL_PORTRAITS`] (PRD R18). The original's portraits are not embedded.
pub const PORTRAIT_SHEET: &[u8] = include_bytes!("../../../docs/mod2026/portraits/sheet.png");
/// The 2x version of [`PORTRAIT_SHEET`] for the 2x display layer.
pub const HIRES_PORTRAIT_SHEET: &[u8] =
    include_bytes!("../../../docs/mod2026/portraits/hires/sheet.png");
/// The picture number of the portrait sheet.
pub const PORTRAIT_PICTURE: u8 = 0;
/// The number of portraits of the original's sheet.
pub const ORIGINAL_PORTRAITS: u16 = 4;
/// The width of a portrait's cell in the sheet: 40 pixels of portrait and one of gap, none
/// after the last.
pub const PORTRAIT_PITCH: u16 = 41;
/// MOD2026: the first palette entry of the mod's portrait colours, right after the crest
/// colours.
pub const PORTRAIT_COLOUR_FIRST: usize = CREST_COLOUR_FIRST + CREST_COLOUR_COUNT;
/// The number of portrait colours.
pub const PORTRAIT_COLOUR_COUNT: usize = 48;
/// MOD2026: the palette entries of the mod's own colours, the crest colours and the portrait
/// colours.
pub const MOD_COLOURS: std::ops::Range<usize> =
    CREST_COLOUR_FIRST..PORTRAIT_COLOUR_FIRST + PORTRAIT_COLOUR_COUNT;

/// The number of portraits a sheet of `width` pixels holds.
pub fn portrait_count(width: u16) -> u16 {
    (width + 1) / PORTRAIT_PITCH
}

/// `N` palette entries of the indexed PNG `png` from entry `first` on, as 6-bit DAC values
/// (the tools write them as `(v << 2) | (v >> 4)`).
fn png_colours<const N: usize>(png: &[u8], first: usize) -> Result<[[u8; 3]; N], String> {
    let reader = png::Decoder::new(png)
        .read_info()
        .map_err(|e| e.to_string())?;
    let palette = reader.info().palette.as_deref().unwrap_or_default();
    let bytes = palette
        .get(3 * first..3 * (first + N))
        .ok_or_else(|| format!("no palette entries {first}..{}", first + N))?;
    let mut colours = [[0; 3]; N];
    for (colour, [r, g, b]) in colours.iter_mut().zip(bytes.as_chunks::<3>().0) {
        *colour = [r >> 2, g >> 2, b >> 2];
    }
    Ok(colours)
}

/// The crest colours as 6-bit DAC values: entries 64..127 of the palette every crest PNG
/// carries (`tools/crest-convert.py`).
pub fn crest_colours() -> Result<[[u8; 3]; CREST_COLOUR_COUNT], String> {
    let &(n, png) = CRESTS.first().ok_or("no crest PNG")?;
    png_colours(png, CREST_COLOUR_FIRST).map_err(|e| format!("crest {n}.png: {e}"))
}

/// The portrait colours as 6-bit DAC values: the entries from 128 on of the palette of
/// [`PORTRAIT_SHEET`] (`tools/portrait-make.py`).
pub fn portrait_colours() -> Result<[[u8; 3]; PORTRAIT_COLOUR_COUNT], String> {
    png_colours(PORTRAIT_SHEET, PORTRAIT_COLOUR_FIRST).map_err(|e| format!("portrait sheet: {e}"))
}

/// `PIC/1.PAL` of `source` with the crest colours in entries 64..127 and the portrait
/// colours in the entries after them, in all three palettes, or `None` when `source` has no
/// palette file.
pub fn mod_palette(source: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = source.join(pal::PAL_FILE_PATH);
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut file = pal::PalFile::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let colours = crest_colours()?;
    let portrait = portrait_colours()?;
    let mut out = Vec::with_capacity(bytes.len());
    for palette in &mut file.palettes {
        palette.entries[CREST_COLOUR_FIRST..CREST_COLOUR_FIRST + CREST_COLOUR_COUNT]
            .copy_from_slice(&colours);
        palette.entries[PORTRAIT_COLOUR_FIRST..PORTRAIT_COLOUR_FIRST + PORTRAIT_COLOUR_COUNT]
            .copy_from_slice(&portrait);
        out.extend_from_slice(&palette.to_dac_bytes());
    }
    Ok(Some(out))
}

/// The currency after an amount, v1.0.0's `" DM"` or the mod's `" €"` (one glyph where `DM`
/// has two, so a text never gets wider; `docs/mod2026/CHANGES.md`).
pub fn currency(mod2026: bool) -> &'static [u8] {
    if mod2026 { &[b' ', EURO] } else { b" DM" }
}

/// The 2x versions `docs/mod2026/crests/hires/<n>.png` of [`CRESTS`] for the 2x display layer,
/// in the same shape (embedded by `build.rs`).
pub const HIRES_CRESTS: &[(u8, &[u8])] =
    include!(concat!(env!("OUT_DIR"), "/mod2026_hires_crests.rs"));

/// MOD2026 (PRD R23): the crests of the foreign clubs `docs/mod2026/crests/foreign/<slot>.png`
/// as (club number 64..199, PNG bytes), sorted by number (embedded by `build.rs`). The
/// original has four pictures for all foreign clubs (`PIC/144.VGA`..`PIC/147.VGA`).
pub const FOREIGN_CRESTS: &[(u8, &[u8])] =
    include!(concat!(env!("OUT_DIR"), "/mod2026_foreign_crests.rs"));

/// The 2x versions `docs/mod2026/crests/foreign/hires/<slot>.png` of [`FOREIGN_CRESTS`].
pub const FOREIGN_HIRES_CRESTS: &[(u8, &[u8])] =
    include!(concat!(env!("OUT_DIR"), "/mod2026_foreign_hires_crests.rs"));

/// The picture number of the first foreign club's crest: the original's pictures end at 229,
/// so club 64..199 gets `PIC/300.VGA`..`PIC/435.VGA`.
const FOREIGN_CREST_FIRST: u16 = 300;
/// The first foreign club ([`crate::cups::FIRST_FOREIGN_TEAM`]).
const FIRST_FOREIGN: u8 = crate::cups::FIRST_FOREIGN_TEAM;

/// The picture number of foreign club `team`'s crest in mod data, `None` for a German club.
pub fn foreign_crest_picture(team: u8) -> Option<u16> {
    let slot = team.checked_sub(FIRST_FOREIGN)?;
    Some(FOREIGN_CREST_FIRST + u16::from(slot))
}

/// The file of picture `n` below a data directory, for the mod's pictures above 255
/// ([`vga::file_name`] takes the original's one-byte numbers).
pub fn picture_file(n: u16) -> String {
    format!("PIC/{n}.VGA")
}

/// Whether `data_dir` holds mod data, i.e. contains [`MARKER`].
pub fn is_active(data_dir: &Path) -> bool {
    data_dir.join(MARKER).is_file()
}

/// Writes the mod data directory `out`: a copy of every file below `from` with the mod clubs
/// written into `MANA.DAT` and every crest of [`CRESTS`] written as `PIC/<n>.VGA` (replacing
/// the copied original picture; numbers without a PNG keep it), the crests of
/// [`FOREIGN_CRESTS`] as the new pictures of [`foreign_crest_picture`], the icon sheet `PIC/3.VGA`
/// with [`third_tier_captions`] and [`cup_captions`] (when `from` has one), `PIC/1.PAL` with
/// the [`crest_colours`] and the [`portrait_colours`] (when `from` has one), the portrait
/// sheet `PIC/0.VGA` with the portraits of [`PORTRAIT_SHEET`] behind its own (when `from` has
/// one), then [`MARKER`].
///
/// Refuses, before anything is created or written, an `out` that is `from` or lies inside
/// it, one that is or lies inside the owner's play directory `<repo>/BMP`, one that
/// already holds files, a `from` without a valid `MANA.DAT`, a dataset that does not fit it,
/// a crest PNG that is not an 8-bit indexed picture, an icon sheet whose captions are not
/// laid out as in the original and a portrait sheet that does not hold the original's
/// number of portraits. The
/// copies are written as new files, so they do not inherit the read-only permissions of the
/// pristine copy.
pub fn build(from: &Path, out: &Path) -> Result<(), String> {
    build_guarding(from, out, &repo_play_dir())
}

/// [`build`] with `play_dir` as the play directory that is never written.
fn build_guarding(from: &Path, out: &Path, play_dir: &Path) -> Result<(), String> {
    let source = fs::canonicalize(from).map_err(|e| format!("{}: {e}", from.display()))?;
    if !source.is_dir() {
        return Err(format!("{}: not a directory", from.display()));
    }
    let target = resolve(out).map_err(|e| format!("{}: {e}", out.display()))?;
    if target.starts_with(&source) {
        return Err(format!(
            "--out {} is the --from directory or lies inside it",
            out.display()
        ));
    }
    let play_dir = resolve(play_dir).map_err(|e| e.to_string())?;
    if target.starts_with(&play_dir) {
        return Err(format!(
            "--out {} is the play directory {}, which is never written",
            out.display(),
            play_dir.display()
        ));
    }
    if target.exists() {
        let mut entries = fs::read_dir(&target).map_err(|e| format!("{}: {e}", out.display()))?;
        if entries.next().is_some() {
            return Err(format!("--out {} is not empty", out.display()));
        }
    }
    let mana = mod_mana(&source)?;
    let encoded = |n: u8, png: &[u8], kind: &str| {
        decode_crest(png)
            .map(|crest| vga::encode(&crest))
            .map_err(|e| format!("{kind} {n}.png: {e}"))
    };
    let mut crests = Vec::with_capacity(CRESTS.len() + FOREIGN_CRESTS.len());
    for &(n, png) in CRESTS {
        crests.push((vga::file_name(n), encoded(n, png, "crest")?));
    }
    // MOD2026 (PRD R23): a crest for every foreign club.
    for &(slot, png) in FOREIGN_CRESTS {
        let n = foreign_crest_picture(slot).ok_or(format!("foreign crest {slot}.png: no club"))?;
        crests.push((picture_file(n), encoded(slot, png, "foreign crest")?));
    }
    // MOD2026: the office's third-tier buttons read "3. LIGA" instead of "AM-OBERL.".
    let icon_sheet = mod_icon_sheet(&source)?;
    // MOD2026: the crest colours in palette entries 64..127, the portrait colours after them.
    let palette = mod_palette(&source)?;
    // MOD2026: the portrait sheet with the mod's portraits behind the original's four.
    let portraits = mod_portraits(&source)?;
    copy_tree(&source, &target).map_err(|e| format!("{}: {e}", out.display()))?;
    fs::write(target.join("MANA.DAT"), mana).map_err(|e| format!("{}: {e}", out.display()))?;
    for (file, bytes) in crests {
        let path = target.join(file);
        fs::create_dir_all(path.parent().expect("PIC/<n>.VGA has a parent"))
            .and_then(|()| fs::write(&path, bytes))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let Some(bytes) = icon_sheet {
        let path = target.join(vga::file_name(ICON_SHEET));
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let Some(bytes) = palette {
        let path = target.join(pal::PAL_FILE_PATH);
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let Some(bytes) = portraits {
        let path = target.join(vga::file_name(PORTRAIT_PICTURE));
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    fs::write(target.join(MARKER), MARKER_CONTENT).map_err(|e| format!("{}: {e}", out.display()))
}

/// Whether `sheet` is [`ORIGINAL_PORTRAITS`] cells followed by the mod's portraits `own`.
fn ends_with_mod_portraits(sheet: &VgaImage, own: &VgaImage) -> bool {
    let first = usize::from(ORIGINAL_PORTRAITS * PORTRAIT_PITCH);
    let (width, own_width) = (usize::from(sheet.width), usize::from(own.width));
    sheet.height == own.height
        && width == first + own_width
        && sheet
            .pixels
            .chunks(width)
            .zip(own.pixels.chunks(own_width))
            .all(|(row, own_row)| &row[first..] == own_row)
}

/// `PIC/0.VGA` for the mod: the portrait sheet of `source` with the portraits of
/// [`PORTRAIT_SHEET`] behind its own, or `None` when `source` has no portrait sheet. Refuses
/// a sheet that is not [`ORIGINAL_PORTRAITS`] portraits of the mod's height: the game would
/// count its faces wrongly.
pub fn mod_portraits(source: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = source.join(vga::file_name(PORTRAIT_PICTURE));
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let old = vga::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let own = decode_crest(PORTRAIT_SHEET).map_err(|e| format!("portrait sheet: {e}"))?;
    if (old.width, old.height) != (ORIGINAL_PORTRAITS * PORTRAIT_PITCH - 1, own.height) {
        return Err(format!(
            "{}: not a portrait sheet of {ORIGINAL_PORTRAITS} portraits",
            path.display()
        ));
    }
    let mut pixels =
        Vec::with_capacity(old.pixels.len() + own.pixels.len() + usize::from(old.height));
    for (old_row, own_row) in old
        .pixels
        .chunks(usize::from(old.width))
        .zip(own.pixels.chunks(usize::from(own.width)))
    {
        pixels.extend_from_slice(old_row);
        pixels.push(0);
        pixels.extend_from_slice(own_row);
    }
    Ok(Some(vga::encode(&VgaImage {
        width: old.width + 1 + own.width,
        height: old.height,
        pixels,
    })))
}

/// The Scale2x (EPX) image of the indexed picture `pixels` of `width x height`
/// (`docs/mod2026/fonts/README.md`); a pixel outside the picture counts as its nearest inside.
fn scale2x(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let at = |x: isize, y: isize| {
        let x = x.clamp(0, width as isize - 1) as usize;
        let y = y.clamp(0, height as isize - 1) as usize;
        pixels[y * width + x]
    };
    let mut out = vec![0; 4 * width * height];
    for y in 0..height as isize {
        for x in 0..width as isize {
            let (e, b, d, f, h) = (
                at(x, y),
                at(x, y - 1),
                at(x - 1, y),
                at(x + 1, y),
                at(x, y + 1),
            );
            let quad = if b != h && d != f {
                [
                    if d == b { d } else { e },
                    if b == f { f } else { e },
                    if d == h { d } else { e },
                    if h == f { f } else { e },
                ]
            } else {
                [e; 4]
            };
            for (k, v) in quad.into_iter().enumerate() {
                out[(2 * y as usize + k / 2) * 2 * width + 2 * x as usize + k % 2] = v;
            }
        }
    }
    out
}

/// The 2x version of the mod's portrait sheet `low` (the loaded `PIC/0.VGA`), or `None` when
/// `low` does not end with the mod's portraits (the original's sheet, without mod data): the
/// first [`ORIGINAL_PORTRAITS`] portraits as their Scale2x images (the columns between them
/// doubled), then [`HIRES_PORTRAIT_SHEET`].
pub fn hires_portraits(low: &VgaImage) -> Option<VgaImage> {
    let own = decode_crest(PORTRAIT_SHEET).ok()?;
    if !ends_with_mod_portraits(low, &own) {
        return None;
    }
    let hires_own = decode_crest(HIRES_PORTRAIT_SHEET).ok()?;
    if (hires_own.width, hires_own.height) != (2 * own.width, 2 * own.height) {
        return None;
    }
    let (width, height) = (usize::from(low.width), usize::from(low.height));
    let (pitch, own_width) = (usize::from(PORTRAIT_PITCH), usize::from(own.width));
    let first = usize::from(ORIGINAL_PORTRAITS) * pitch;
    let mut pixels = vec![0; 4 * width * height];
    for y in 0..2 * height {
        let row = &mut pixels[y * 2 * width..(y + 1) * 2 * width];
        for (x, pixel) in row[..2 * first].iter_mut().enumerate() {
            *pixel = low.pixels[(y / 2) * width + x / 2];
        }
        row[2 * first..]
            .copy_from_slice(&hires_own.pixels[y * 2 * own_width..(y + 1) * 2 * own_width]);
    }
    let size = pitch - 1;
    for face in 0..usize::from(ORIGINAL_PORTRAITS) {
        let x0 = face * pitch;
        let cell: Vec<u8> = (0..height)
            .flat_map(|y| low.pixels[y * width + x0..y * width + x0 + size].to_vec())
            .collect();
        let big = scale2x(&cell, size, height);
        for y in 0..2 * height {
            pixels[y * 2 * width + 2 * x0..y * 2 * width + 2 * (x0 + size)]
                .copy_from_slice(&big[y * 2 * size..(y + 1) * 2 * size]);
        }
    }
    Some(VgaImage {
        width: 2 * low.width,
        height: 2 * low.height,
        pixels,
    })
}

/// The picture of the sponsor logos of the contract screen (`PIC/32.VGA`).
pub const SPONSOR_LOGOS_PICTURE: u16 = 0x20;

/// The 2x version of the loaded picture `n` (pixels `low`): [`hires_portraits`] for the
/// portrait sheet, [`hires_logos`] for the sponsor logos, else [`hires_crest`].
pub fn hires_picture(n: u16, low: &VgaImage) -> Option<VgaImage> {
    if n == u16::from(PORTRAIT_PICTURE) {
        hires_portraits(low)
    } else if n == SPONSOR_LOGOS_PICTURE {
        Some(hires_logos(low))
    } else {
        hires_crest(n, low)
    }
}

/// The 2x version of the sponsor logo sheet `low` (PRD R30): its Scale2x image, made from
/// the data when the picture is loaded. The logos are flat drawings, whose edges and
/// lettering Scale2x rounds; it only ever takes a neighbour's colour.
pub fn hires_logos(low: &VgaImage) -> VgaImage {
    let (width, height) = (usize::from(low.width), usize::from(low.height));
    VgaImage {
        width: 2 * low.width,
        height: 2 * low.height,
        pixels: scale2x(&low.pixels, width, height),
    }
}

/// The palette indices of an 8-bit indexed crest or portrait PNG, in its own size.
pub fn decode_crest(png: &[u8]) -> Result<VgaImage, String> {
    let mut reader = png::Decoder::new(png)
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    if (info.color_type, info.bit_depth) != (png::ColorType::Indexed, png::BitDepth::Eight) {
        return Err("not an 8-bit indexed picture".into());
    }
    let size = |v: u32| u16::try_from(v).map_err(|_| format!("size {v} above 65535"));
    let (width, height) = (size(info.width)?, size(info.height)?);
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    pixels.truncate(frame.buffer_size());
    Ok(VgaImage {
        width,
        height,
        pixels,
    })
}

/// The 2x version of picture `n` from [`HIRES_CRESTS`], when `low` is exactly the mod crest
/// `n` of [`CRESTS`]. A picture with the same number that is not the mod crest (the original
/// crest, or one changed in the team editor) has no 2x version: it would show another crest.
/// A foreign club's picture ([`foreign_crest_picture`]) is looked up in [`FOREIGN_CRESTS`]
/// and [`FOREIGN_HIRES_CRESTS`] alike.
pub fn hires_crest(n: u16, low: &VgaImage) -> Option<VgaImage> {
    let foreign = n
        .checked_sub(FOREIGN_CREST_FIRST)
        .and_then(|slot| u8::try_from(slot).ok()?.checked_add(FIRST_FOREIGN));
    let (n, crests, hires) = match foreign {
        Some(slot) => (slot, FOREIGN_CRESTS, FOREIGN_HIRES_CRESTS),
        None => (u8::try_from(n).ok()?, CRESTS, HIRES_CRESTS),
    };
    let png = |table: &[(u8, &'static [u8])]| {
        let i = table.binary_search_by_key(&n, |&(m, _)| m).ok()?;
        decode_crest(table[i].1).ok()
    };
    if png(crests)? != *low {
        return None;
    }
    png(hires)
}

/// The columns of a cell that a button shows.
const ICON_WIDTH: usize = vga::ICON_SIZE.0 as usize;
/// The (`2. LIGA`, `AM-OBERL.`) icon codes of the tables submenu's table, fixtures and
/// strength buttons (pinned to the office's submenu by a test in `bmp`).
pub const CAPTION_CELLS: [(i16, i16); 3] = [(13, 14), (16, 17), (19, 20)];
/// The rows of a cell that hold its caption: five glyph rows and the shadow row.
const CAPTION_ROWS: std::ops::Range<usize> = 16..22;
/// The first column of the box of the caption's digit, three glyph columns and the shadow.
const DIGIT_X: usize = 6;
/// The caption's `2`: `W` white, `A` anti-alias, `.` background.
const DIGIT_TWO: [&[u8; 3]; 5] = [b"WWA", b"..W", b"AWA", b"W..", b"WWW"];
/// The `3` drawn in its place, in the same style.
const DIGIT_THREE: [&[u8; 3]; 5] = [b"WWA", b"..W", b".WA", b"..W", b"WWA"];

/// The digit box of `mask` in the colours `[background, white, anti-alias, shadow]`: every
/// glyph pixel casts a shadow one pixel right and down, below the glyph pixels.
fn render_digit(mask: &[&[u8; 3]; 5], [background, white, anti, shadow]: [u8; 4]) -> [[u8; 4]; 6] {
    let mut digit = [[background; 4]; 6];
    let glyph = || {
        mask.iter()
            .enumerate()
            .flat_map(|(y, row)| row.iter().enumerate().map(move |(x, &c)| (x, y, c)))
            .filter(|&(_, _, c)| c != b'.')
    };
    for (x, y, _) in glyph() {
        digit[y + 1][x + 1] = shadow;
    }
    for (x, y, c) in glyph() {
        digit[y][x] = if c == b'W' { white } else { anti };
    }
    digit
}

/// The index in `pixels` of pixel (`x`, `y`) of icon `code` in a sheet `width` pixels wide.
fn icon_index(width: usize, code: i16, x: usize, y: usize) -> usize {
    let (left, top) = vga::icon_origin(code);
    (index(top) + y) * width + index(left) + x
}

/// A non-negative coordinate of the icon sheet as an index.
fn index(v: i16) -> usize {
    usize::try_from(v).expect("icon codes and their origins are non-negative")
}

/// Makes the tables submenu's third-tier buttons read `3. LIGA`: copies the `2. LIGA` caption
/// of each [`CAPTION_CELLS`] pair over the `AM-OBERL.` caption and draws a `3` over its `2`, in
/// the caption's own colours. Refuses, leaving `sheet` unchanged, a sheet whose captions are
/// not laid out as in the original.
fn third_tier_captions(sheet: &mut VgaImage) -> Result<(), String> {
    let (width, height) = (usize::from(sheet.width), usize::from(sheet.height));
    let codes = CAPTION_CELLS.iter().flat_map(|&(from, to)| [from, to]);
    let (left, top) = codes
        .map(vga::icon_origin)
        .fold((0, 0), |(l, t), (x, y)| (l.max(x), t.max(y)));
    if width < index(left) + ICON_WIDTH || height < index(top) + CAPTION_ROWS.end {
        return Err(format!("{width}x{height} is too small for the captions"));
    }
    let at = |code, x, y| icon_index(width, code, x, y);
    let band = |sheet: &VgaImage, code: i16| -> Vec<u8> {
        CAPTION_ROWS
            .flat_map(|y| (0..ICON_WIDTH).map(move |x| (x, y)))
            .map(|(x, y)| sheet.pixels[at(code, x, y)])
            .collect()
    };
    let digit = |sheet: &VgaImage, code: i16| -> Vec<u8> {
        CAPTION_ROWS
            .flat_map(|y| (DIGIT_X..DIGIT_X + 4).map(move |x| sheet.pixels[at(code, x, y)]))
            .collect()
    };
    let (source, target) = (CAPTION_CELLS[0].0, CAPTION_CELLS[0].1);
    for (from, to) in CAPTION_CELLS {
        if band(sheet, from) != band(sheet, source) || band(sheet, to) != band(sheet, target) {
            return Err(format!(
                "the captions of icons {from} and {to} differ from their row's"
            ));
        }
    }
    let top = CAPTION_ROWS.start;
    let roles = [
        (0, top),
        (DIGIT_X, top),
        (DIGIT_X + 2, top),
        (DIGIT_X + 1, top + 1),
    ]
    .map(|(x, y)| sheet.pixels[at(source, x, y)]);
    if (1..4).any(|i| roles[..i].contains(&roles[i])) {
        return Err("the caption's colours are not four distinct ones".into());
    }
    if render_digit(&DIGIT_TWO, roles).concat() != digit(sheet, source) {
        return Err(format!("icon {source} does not read 2. LIGA"));
    }
    let three = render_digit(&DIGIT_THREE, roles);
    for (from, to) in CAPTION_CELLS {
        for y in CAPTION_ROWS {
            for x in 0..ICON_WIDTH {
                sheet.pixels[at(to, x, y)] = match x.checked_sub(DIGIT_X) {
                    Some(dx) if dx < 4 => three[y - top][dx],
                    _ => sheet.pixels[at(from, x, y)],
                };
            }
        }
    }
    Ok(())
}

/// The (`LANDES MEISTER`, `POKAL SIEGER`, `UEFA-CUP`) icon codes of the cup submenu's European
/// cup buttons (pinned to the office's submenu by a test in `bmp`).
pub const CUP_CELLS: [i16; 3] = [28, 29, 30];
/// The two-line captions written over [`CUP_CELLS`]: `CHAMPIONS` does not fit the 32 columns
/// in this font (33 without its shadow), so it is cut like the original's `BUNDESL.`.
const CUP_CAPTIONS: [[&[u8]; 2]; 3] = [
    [b"CHAMP.", b"LEAGUE"],
    [b"CONF.", b"LEAGUE"],
    [b"EUROPA", b"LEAGUE"],
];
/// The rows of a cell that hold a two-line caption: four glyph rows and the shadow row each.
const CUP_CAPTION_ROWS: std::ops::Range<usize> = 12..22;
/// The rows of one line of a two-line caption.
const LINE_ROWS: usize = 5;
/// The second line of `POKAL SIEGER` and its first column, redrawn to check the font.
const SIEGER: (&[u8], usize) = (b"SIEGER", 6);
/// The 4-row font of the two-line captions: `W` white, `a` dark and `b` light anti-alias, `.`
/// background. Letters of the original's two-line captions are drawn as there; `C`, `F`, `H`,
/// `U` and `.` are new in the same style, and so are `-`, `5`, `J`, `K`, `T`, `V`, `W` and
/// `Z` of the mod's own buttons ([`mod_buttons`]).
const SMALL_FONT: [(u8, [&[u8]; 4]); 24] = [
    (b'-', [b"..", b"WW", b"..", b".."]),
    (b'.', [b".", b".", b".", b"W"]),
    (b'5', [b"WWW", b"WWa", b"..W", b"WWa"]),
    (b'A', [b"aWa", b"W.W", b"WWW", b"W.W"]),
    (b'C', [b"aWW", b"W..", b"W..", b"aWW"]),
    (b'E', [b"WWW", b"WWa", b"W..", b"WWW"]),
    (b'F', [b"WWW", b"WWa", b"W..", b"W.."]),
    (b'G', [b"aWW", b"W..", b"W.W", b"aWa"]),
    (b'H', [b"W.W", b"WWW", b"W.W", b"W.W"]),
    (b'I', [b"W", b"W", b"W", b"W"]),
    (b'J', [b"..W", b"..W", b"W.W", b"aWa"]),
    (b'K', [b"W.W", b"WW.", b"WW.", b"W.W"]),
    (b'L', [b"W..", b"W..", b"W..", b"WWW"]),
    (b'M', [b"WaW", b"WWW", b"W.W", b"W.W"]),
    (b'N', [b"WaW", b"WWW", b"WWW", b"WaW"]),
    (b'O', [b"aWa", b"W.W", b"W.W", b"aWa"]),
    (b'P', [b"WWa", b"W.W", b"WWa", b"W.."]),
    (b'R', [b"WWa", b"W.W", b"WWa", b"W.W"]),
    (b'S', [b"bWW", b"Wa.", b".bW", b"WWb"]),
    (b'T', [b"WWW", b".W.", b".W.", b".W."]),
    (b'U', [b"W.W", b"W.W", b"W.W", b"aWa"]),
    (b'V', [b"W.W", b"W.W", b"aWa", b".W."]),
    (b'W', [b"W.W.W", b"W.W.W", b"W.W.W", b"aWaWa"]),
    (b'Z', [b"WWW", b".bW", b"Wb.", b"WWW"]),
];

/// The glyph of `c` in [`SMALL_FONT`].
fn small_glyph(c: u8) -> &'static [&'static [u8]; 4] {
    let i = SMALL_FONT
        .binary_search_by_key(&c, |&(g, _)| g)
        .unwrap_or_else(|_| panic!("no glyph for {}", char::from(c)));
    &SMALL_FONT[i].1
}

/// The width of `text` in [`SMALL_FONT`], one column between glyphs, without the shadow.
fn small_text_width(text: &[u8]) -> usize {
    let glyphs: usize = text.iter().map(|&c| small_glyph(c)[0].len()).sum();
    glyphs + text.len().saturating_sub(1)
}

/// One line of a two-line caption, `text` from column `x`, in the colours `[background, white,
/// dark anti-alias, light anti-alias, shadow]`: every glyph pixel casts a shadow one pixel
/// right and down, below the glyph pixels.
fn caption_line(text: &[u8], x: usize, roles: [u8; 5]) -> [[u8; ICON_WIDTH]; LINE_ROWS] {
    let [background, white, dark, light, shadow] = roles;
    let mut line = [[background; ICON_WIDTH]; LINE_ROWS];
    let mut pixels = Vec::new();
    let mut left = x;
    for &c in text {
        let glyph = small_glyph(c);
        for (y, row) in glyph.iter().enumerate() {
            for (dx, &p) in row.iter().enumerate() {
                if p != b'.' {
                    pixels.push((left + dx, y, p));
                }
            }
        }
        left += glyph[0].len() + 1;
    }
    for &(x, y, _) in &pixels {
        line[y + 1][x + 1] = shadow;
    }
    for &(x, y, p) in &pixels {
        line[y][x] = match p {
            b'W' => white,
            b'a' => dark,
            _ => light,
        };
    }
    line
}

/// The caption band ([`CUP_CAPTION_ROWS`]) of two lines, each centred in the button.
fn cup_caption(lines: [&[u8]; 2], roles: [u8; 5]) -> Vec<[u8; ICON_WIDTH]> {
    lines
        .iter()
        .flat_map(|text| caption_line(text, (ICON_WIDTH - small_text_width(text)) / 2, roles))
        .collect()
}

/// Makes the cup submenu's European cup buttons read `CHAMP. LEAGUE`, `CONF. LEAGUE` and
/// `EUROPA LEAGUE` ([`CUP_CAPTIONS`]): replaces the caption band of each [`CUP_CELLS`] icon by
/// two lines in the font of the original's two-line captions, in their own colours. Refuses,
/// leaving `sheet` unchanged, a sheet whose cup buttons are not laid out as in the original
/// (checked by redrawing `SIEGER` from [`SMALL_FONT`]). Returns the captions' colours:
/// background, white, dark and light anti-alias, shadow.
fn cup_captions(sheet: &mut VgaImage) -> Result<[u8; 5], String> {
    let (width, height) = (usize::from(sheet.width), usize::from(sheet.height));
    let (left, top) = CUP_CELLS
        .map(vga::icon_origin)
        .iter()
        .fold((0, 0), |(l, t), &(x, y)| (l.max(x), t.max(y)));
    if width < index(left) + ICON_WIDTH || height < index(top) + CUP_CAPTION_ROWS.end {
        return Err(format!(
            "{width}x{height} is too small for the cup captions"
        ));
    }
    let at = |code, x, y| icon_index(width, code, x, y);
    let rows = |sheet: &VgaImage, code: i16, ys: std::ops::Range<usize>| -> Vec<u8> {
        ys.flat_map(|y| (0..ICON_WIDTH).map(move |x| (x, y)))
            .map(|(x, y)| sheet.pixels[at(code, x, y)])
            .collect()
    };
    let art = 0..CUP_CAPTION_ROWS.start;
    for code in CUP_CELLS {
        if rows(sheet, code, art.clone()) != rows(sheet, CUP_CELLS[0], art.clone()) {
            return Err(format!(
                "the picture of icon {code} differs from icon {}",
                CUP_CELLS[0]
            ));
        }
    }
    let (text, x) = SIEGER;
    let line = CUP_CAPTION_ROWS.start + LINE_ROWS;
    let roles = [(0, 0), (x + 1, 0), (x + 1, 1), (x, 0), (x + 3, 1)]
        .map(|(dx, dy)| sheet.pixels[at(CUP_CELLS[1], dx, line + dy)]);
    if (1..5).any(|i| roles[..i].contains(&roles[i])) {
        return Err("the cup caption's colours are not five distinct ones".into());
    }
    if caption_line(text, x, roles).concat() != rows(sheet, CUP_CELLS[1], line..line + LINE_ROWS) {
        return Err(format!("icon {} does not read POKAL SIEGER", CUP_CELLS[1]));
    }
    for (code, lines) in CUP_CELLS.into_iter().zip(CUP_CAPTIONS) {
        for (dy, row) in cup_caption(lines, roles).iter().enumerate() {
            for (x, &p) in row.iter().enumerate() {
                sheet.pixels[at(code, x, CUP_CAPTION_ROWS.start + dy)] = p;
            }
        }
    }
    Ok(roles)
}

/// The rows of a cell that a button shows.
const ICON_HEIGHT: usize = vga::ICON_SIZE.1 as usize;
/// The icon codes of the mod's own buttons (PRD R10, R21, R37): the league statistics in the
/// Info submenu, the five-year ranking in the cup submenu and the archive of the seasons in
/// the Info submenu. They are the first cells of an eighth row that [`mod_buttons`] adds to
/// the sheet (pinned to the office's submenus by a test in `bmp`).
pub const STATISTICS_CELL: i16 = 42;
pub const RANKING_CELL: i16 = 43;
pub const ARCHIVE_CELL: i16 = 44;
/// MOD2026 (PRD R52): the finances button of the Info submenu.
pub const FINANCE_CELL: i16 = 45;
/// The archive button's caption, one line of [`SMALL_FONT`] like the statistics button's.
const ARCHIVE_CAPTION: &[u8] = b"ARCHIV";
/// The archive button's picture, drawn for the mod: a cabinet of three drawers with their
/// label cards and handles. `W` white, `a` dark and `b` light anti-alias, `s` shadow, `.`
/// background (the colours of the captions).
const ARCHIVE_PICTURE: [&[u8; ICON_WIDTH]; 15] = [
    b"................................",
    b".....WWWWWWWWWWWWWWWWWWWWWW.....",
    b".....W....................Ws....",
    b".....W..bbbbbb....aWWWWa..Ws....",
    b".....W....................Ws....",
    b".....WWWWWWWWWWWWWWWWWWWWWWs....",
    b".....W....................Ws....",
    b".....W..bbbbbb....aWWWWa..Ws....",
    b".....W....................Ws....",
    b".....WWWWWWWWWWWWWWWWWWWWWWs....",
    b".....W....................Ws....",
    b".....W..bbbbbb....aWWWWa..Ws....",
    b".....W....................Ws....",
    b".....WWWWWWWWWWWWWWWWWWWWWWs....",
    b"......ssssssssssssssssssssss....",
];
/// The finances button's caption, one line like the archive button's.
const FINANCE_CAPTION: &[u8] = b"FINANZEN";
/// The finances button's picture, drawn for the mod: an account in the shape of a T, the
/// bookings on both sides and a sum below each. The letters are [`ARCHIVE_PICTURE`]'s.
const FINANCE_PICTURE: [&[u8; ICON_WIDTH]; 15] = [
    b"................................",
    b"................................",
    b"....WWWWWWWWWWWWWWWWWWWWWWWW....",
    b".....sssssssssssWWsssssssssss...",
    b"................WWs.............",
    b".....bbbbbbbb...WWs..bbbbbbb....",
    b"................WWs.............",
    b".....bbbbbb.....WWs..bbbbb......",
    b"................WWs.............",
    b".....bbbbbbbb...WWs..bbbbbbbb...",
    b"................WWs.............",
    b".....bbbbb......WWs.............",
    b"................WWs.............",
    b"....aWWWWWWWa...WWs.aWWWWWWWa...",
    b".....ssssssss....ss..ssssssss...",
];
/// The `BUNDESL.` button of the tables submenu: its table is the picture of both buttons.
const TABLE_CELL: i16 = 12;
/// The rows of the table's picture; the caption follows ([`CAPTION_ROWS`]).
const TABLE_ROWS: std::ops::Range<usize> = 0..16;
/// The statistics button's caption, one line of [`SMALL_FONT`] below the table.
const STATISTICS_CAPTION: &[u8] = b"STATISTIK";
/// The row of the statistics caption's first glyph row.
const STATISTICS_CAPTION_ROW: usize = 17;
/// The ranking button's two-line caption ([`CUP_CAPTION_ROWS`]).
const RANKING_CAPTION: [&[u8]; 2] = [b"5-JAHRE", b"WERTUNG"];
/// The rows of the table's picture that make the ranking button's shorter table above its
/// two-line caption: the top of the frame, three of the five lines, the bottom and its shadow.
const SHORT_TABLE_ROWS: [usize; 12] = [2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15];

/// Adds the mod's own buttons to the sheet ([`STATISTICS_CELL`], [`RANKING_CELL`],
/// [`ARCHIVE_CELL`], [`FINANCE_CELL`]): an eighth row of cells with the table of the
/// `BUNDESL.` button over the caption `STATISTIK`, a shorter table over `5-JAHRE WERTUNG`,
/// the mod's own picture of a cabinet ([`ARCHIVE_PICTURE`]) over `ARCHIV` and its picture of
/// an account ([`FINANCE_PICTURE`]) over `FINANZEN`, in the colours `roles` of the two-line
/// captions. Refuses a sheet whose `BUNDESL.` and `2. LIGA` buttons do not show
/// the same table.
fn mod_buttons(sheet: &mut VgaImage, roles: [u8; 5]) -> Result<(), String> {
    let width = usize::from(sheet.width);
    let (left, top) = vga::icon_origin(FINANCE_CELL);
    if width < index(left) + ICON_WIDTH {
        return Err(format!("{width} columns are too few for the mod's buttons"));
    }
    let at = |code, x, y| icon_index(width, code, x, y);
    let table: Vec<Vec<u8>> = TABLE_ROWS
        .map(|y| {
            (0..ICON_WIDTH)
                .map(|x| sheet.pixels[at(TABLE_CELL, x, y)])
                .collect()
        })
        .collect();
    let second_tier = CAPTION_CELLS[0].0;
    for (y, row) in table.iter().enumerate() {
        if (0..ICON_WIDTH).any(|x| sheet.pixels[at(second_tier, x, y)] != row[x]) {
            return Err(format!(
                "the pictures of icons {TABLE_CELL} and {second_tier} differ"
            ));
        }
    }
    let background = roles[0];
    let height = index(top) + ICON_HEIGHT;
    if usize::from(sheet.height) < height {
        sheet.pixels.resize(width * height, background);
        sheet.height = u16::try_from(height).map_err(|_| "the sheet is too high".to_string())?;
    }
    for code in [STATISTICS_CELL, RANKING_CELL, ARCHIVE_CELL, FINANCE_CELL] {
        for y in 0..ICON_HEIGHT {
            for x in 0..ICON_WIDTH {
                sheet.pixels[at(code, x, y)] = background;
            }
        }
    }
    for (y, row) in table.iter().enumerate() {
        for (x, &p) in row.iter().enumerate() {
            sheet.pixels[at(STATISTICS_CELL, x, y)] = p;
        }
    }
    let x = (ICON_WIDTH - 1 - small_text_width(STATISTICS_CAPTION)) / 2;
    for (dy, row) in caption_line(STATISTICS_CAPTION, x, roles)
        .iter()
        .enumerate()
    {
        for (x, &p) in row.iter().enumerate() {
            sheet.pixels[at(STATISTICS_CELL, x, STATISTICS_CAPTION_ROW + dy)] = p;
        }
    }
    for (y, &from) in SHORT_TABLE_ROWS.iter().enumerate() {
        for (x, &p) in table[from].iter().enumerate() {
            sheet.pixels[at(RANKING_CELL, x, y)] = p;
        }
    }
    for (dy, row) in cup_caption(RANKING_CAPTION, roles).iter().enumerate() {
        for (x, &p) in row.iter().enumerate() {
            sheet.pixels[at(RANKING_CELL, x, CUP_CAPTION_ROWS.start + dy)] = p;
        }
    }
    let [_, white, dark, light, shadow] = roles;
    for (cell, picture, caption) in [
        (ARCHIVE_CELL, &ARCHIVE_PICTURE, ARCHIVE_CAPTION),
        (FINANCE_CELL, &FINANCE_PICTURE, FINANCE_CAPTION),
    ] {
        for (y, row) in picture.iter().enumerate() {
            for (x, &p) in row.iter().enumerate() {
                sheet.pixels[at(cell, x, y)] = match p {
                    b'W' => white,
                    b'a' => dark,
                    b'b' => light,
                    b's' => shadow,
                    _ => background,
                };
            }
        }
        let x = (ICON_WIDTH - 1 - small_text_width(caption)) / 2;
        for (dy, row) in caption_line(caption, x, roles).iter().enumerate() {
            for (x, &p) in row.iter().enumerate() {
                sheet.pixels[at(cell, x, STATISTICS_CAPTION_ROW + dy)] = p;
            }
        }
    }
    Ok(())
}

/// [`ICON_SHEET`] of `source` with [`third_tier_captions`], [`cup_captions`] and
/// [`mod_buttons`] applied, as file bytes; `None` when `source` has none.
pub fn mod_icon_sheet(source: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = source.join(vga::file_name(ICON_SHEET));
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut sheet = vga::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    third_tier_captions(&mut sheet)
        .and_then(|()| cup_captions(&mut sheet))
        .and_then(|roles| mod_buttons(&mut sheet, roles))
        .map_err(|e| format!("{}: not the original icon sheet: {e}", path.display()))?;
    Ok(Some(vga::encode(&sheet)))
}

/// The `MANA.DAT` of `source` with [`write_mod_clubs`] applied, as file bytes.
fn mod_mana(source: &Path) -> Result<Vec<u8>, String> {
    let path = source.join("MANA.DAT");
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut mana = ManaDat::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    write_mod_clubs(&mut mana)?;
    Ok(mana.to_bytes())
}

/// Writes the German slots 0..63 from the dataset (name, crest, the 2025/26 table as the
/// 2-point pair, goals and rank, players) and recomputes their strengths with
/// [`strength::MOD2026`]. The foreign slots 64..199 get the name and the strength of the
/// clubs of `foreign.json` (PRD R16), all three strength values alike.
pub(crate) fn write_mod_clubs(mana: &mut ManaDat) -> Result<(), String> {
    let clubs = dataset(CLUBS_JSON, "clubs.json")?;
    competitions::validate(competitions::BUNDLED, &clubs)?;
    let squads = dataset(SQUADS_JSON, "squads.json")?;
    write_dataset(mana, &clubs, &squads, FOREIGN_JSON, &crate::league_layout::MOD2026)
}

fn write_dataset(
    mana: &mut ManaDat,
    clubs: &[Value],
    squads: &[Value],
    foreign_json: &str,
    layout: &crate::league_layout::LeagueLayout,
) -> Result<(), String> {
    for (slot, (club, squad)) in clubs.iter().zip(squads).enumerate() {
        write_club(mana, slot, club, squad).map_err(|e| format!("dataset slot {slot}: {e}"))?;
    }
    let foreign =
        match serde_json::from_str(foreign_json).map_err(|e| format!("foreign.json: {e}"))? {
            Value::Array(slots) if slots.len() == CLUB_COUNT - GERMAN_CLUB_COUNT => slots,
            _ => return Err("foreign.json: not an array of the foreign slots".into()),
        };
    for (slot, club) in (GERMAN_CLUB_COUNT..).zip(&foreign) {
        let written = (|| {
            mana.clubs[slot].name = field(text(club, "name")?)?;
            mana.strength[slot] = [byte(int(club, "strength")?, "strength")?; 3];
            Ok::<(), String>(())
        })();
        written.map_err(|e| format!("foreign.json slot {slot}: {e}"))?;
    }
    // Fixed seed: the MSC start state (srand(1)) the team editor starts with, so two builds
    // write the same bytes.
    let groups = std::array::from_fn::<_, 4, _>(|i| strength::Group {
        end: if i == 3 { GERMAN_CLUB_COUNT } else { usize::from(layout.last_team(i))+1 },
        size: if i == 3 { 20 } else { layout.team_count[i] as i8 },
        ..strength::MOD2026.0[i]
    });
    strength::recompute_strengths_grouped(mana, &mut Rng::default(), &strength::Grouping(&groups));
    Ok(())
}

/// The array of 64 slots in `json`.
fn dataset(json: &str, file: &str) -> Result<Vec<Value>, String> {
    match serde_json::from_str(json).map_err(|e| format!("{file}: {e}"))? {
        Value::Array(slots) if slots.len() == GERMAN_CLUB_COUNT => Ok(slots),
        _ => Err(format!("{file}: not an array of {GERMAN_CLUB_COUNT} slots")),
    }
}

fn write_club(mana: &mut ManaDat, slot: usize, club: &Value, squad: &Value) -> Result<(), String> {
    let players = squad["players"]
        .as_array()
        .ok_or("`players` is not an array")?;
    if players.len() > PLAYERS_PER_CLUB {
        return Err(format!(
            "{} players, at most {PLAYERS_PER_CLUB}",
            players.len()
        ));
    }
    mana.crest[slot] = byte(int(club, "crest")?, "crest")?;
    if club.get("previousPoints").is_some() {
        mana.points[slot] =
            serde_json::from_value(club["previousPoints"].clone()).map_err(|e| e.to_string())?;
        mana.goals[slot] =
            serde_json::from_value(club["previousGoals"].clone()).map_err(|e| e.to_string())?;
        mana.rank[slot] = byte(int(club, "previousRank")?, "previousRank")?;
    } else {
        let table = club.get("previousTable").unwrap_or(&club["table_2025_26"]);
        let [wins, draws, losses] = [
            int(table, "wins")?,
            int(table, "draws")?,
            int(table, "losses")?,
        ];
        // Block 3 stays a 2-point pair: the strength recomputation reads it with the original rule.
        let per_win = i64::from(crate::league_layout::ORIGINAL.points_per_win);
        mana.points[slot] = [
            byte(per_win * wins + draws, "plus points")?,
            byte(per_win * losses + draws, "minus points")?,
        ];
        mana.goals[slot] = [
            byte(int(table, "goals_for")?, "goals_for")?,
            byte(int(table, "goals_against")?, "goals_against")?,
        ];
        mana.rank[slot] = byte(int(table, "rank")?, "rank")?;
    }
    let record = &mut mana.clubs[slot];
    record.name = field(text(club, "name")?)?;
    for (k, player) in record.players.iter_mut().enumerate() {
        *player = match players.get(k) {
            Some(p) => field(text(p, "name")?)?,
            None => [0; PLAYER_NAME_LEN],
        };
    }
    Ok(())
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("`{key}` is not a string"))
}

fn int(value: &Value, key: &str) -> Result<i64, String> {
    value[key]
        .as_i64()
        .ok_or_else(|| format!("`{key}` is not an integer"))
}

fn byte(n: i64, what: &str) -> Result<u8, String> {
    u8::try_from(n).map_err(|_| format!("{what} {n} does not fit a byte"))
}

/// `name` in CP437, NUL-padded to a name field of `N` bytes that keeps its NUL terminator.
fn field<const N: usize>(name: &str) -> Result<[u8; N], String> {
    let bytes = encode_cp437(name);
    if bytes.len() >= N {
        return Err(format!("`{name}` is longer than {} bytes", N - 1));
    }
    let mut field = [0; N];
    field[..bytes.len()].copy_from_slice(&bytes);
    Ok(field)
}

/// `<main checkout>/BMP`, the owner's play directory, for the checkout this crate was built
/// from (see [`play_dir_of`]).
fn repo_play_dir() -> PathBuf {
    let git_common_dir = env!("BMP_GIT_COMMON_DIR");
    play_dir_of(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        (!git_common_dir.is_empty()).then(|| Path::new(git_common_dir)),
    )
}

/// The play directory `BMP` of the main checkout, derived like `tools/check.sh` does: next to
/// `git_common_dir` (`git rev-parse --git-common-dir`, the main checkout's `.git` also for a
/// worktree), or `<manifest_dir>/../../BMP` when there is no git metadata (e.g. a source
/// tarball).
fn play_dir_of(manifest_dir: &Path, git_common_dir: Option<&Path>) -> PathBuf {
    match git_common_dir.and_then(Path::parent) {
        Some(main_checkout) => main_checkout.join("BMP"),
        None => manifest_dir.join("../../BMP"),
    }
}

/// `path` made absolute with every symbolic link resolved, also when it does not exist
/// (yet): the longest existing ancestor is canonicalised and the rest appended.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        match fs::canonicalize(existing) {
            Ok(base) => return Ok(rest.iter().rev().fold(base, |p, c| p.join(c))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                rest.push(existing.file_name().ok_or(e)?.to_owned());
                existing = existing
                    .parent()
                    .expect("a path with a file name has a parent");
            }
            Err(e) => return Err(e),
        }
    }
}

/// Copies every file below `from` to the same relative path below `to`, in sorted order.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let mut entries = fs::read_dir(from)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let target = to.join(entry.file_name());
        if entry.metadata()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::write(target, fs::read(entry.path())?)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_formats::mana;

    #[test]
    fn the_cup_final_of_2026_names_its_clubs() {
        let clubs = dataset(CLUBS_JSON, "clubs.json").unwrap();
        let name = |slot: u8| clubs[usize::from(slot)]["name"].as_str().unwrap();
        assert_eq!(name(DFB_POKAL_WINNER_2026), "FC BAYERN MÜNCHEN");
        assert_eq!(name(DFB_POKAL_RUNNER_UP_2026), "VFB STUTTGART");
    }

    #[test]
    fn currency_is_dm_or_euro() {
        assert_eq!(currency(false), b" DM");
        assert_eq!(currency(true), [b' ', EURO]);
    }

    /// A fresh, empty directory below the system temp directory.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bmp-mod2026-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Every file below `dir` as (relative path, bytes), sorted by path.
    fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(root: &Path, dir: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, files);
                } else {
                    let bytes = fs::read(&path).unwrap();
                    files.push((path.strip_prefix(root).unwrap().to_path_buf(), bytes));
                }
            }
        }
        let mut files = Vec::new();
        walk(dir, dir, &mut files);
        files.sort();
        files
    }

    /// A `MANA.DAT` that parses: every byte zero.
    fn zeroed_mana() -> Vec<u8> {
        vec![0; mana::FILE_SIZE]
    }

    /// Pixel `(x, y)` of icon `code` in `sheet`.
    fn icon_pixel(sheet: &mut VgaImage, code: i16, x: usize, y: usize) -> &mut u8 {
        &mut sheet.pixels[icon_index(usize::from(sheet.width), code, x, y)]
    }

    /// A sheet of the original's size in background 1 whose `2. LIGA` captions hold the `2` in
    /// white 15, anti-alias 7 and shadow 0 and a period, and whose `AM-OBERL.` captions hold
    /// marks in 9.
    fn synthetic_icon_sheet() -> VgaImage {
        let mut sheet = VgaImage {
            width: 197,
            height: 167,
            pixels: vec![1; 197 * 167],
        };
        let two = render_digit(&DIGIT_TWO, [1, 15, 7, 0]);
        for (from, to) in CAPTION_CELLS {
            for (dy, row) in two.iter().enumerate() {
                for (dx, &c) in row.iter().enumerate() {
                    *icon_pixel(&mut sheet, from, DIGIT_X + dx, CAPTION_ROWS.start + dy) = c;
                }
            }
            *icon_pixel(&mut sheet, from, 10, 20) = 15;
            for (x, y) in [(2, 16), (20, 18), (31, 21)] {
                *icon_pixel(&mut sheet, to, x, y) = 9;
            }
        }
        *icon_pixel(&mut sheet, 14, 0, 0) = 5;
        let (text, x) = SIEGER;
        let line = caption_line(text, x, SYNTHETIC_CUP_ROLES);
        for (dy, row) in line.iter().enumerate() {
            for (dx, &c) in row.iter().enumerate() {
                let y = CUP_CAPTION_ROWS.start + LINE_ROWS + dy;
                *icon_pixel(&mut sheet, CUP_CELLS[1], dx, y) = c;
            }
        }
        for code in CUP_CELLS {
            *icon_pixel(&mut sheet, code, 4, 3) = 8;
        }
        *icon_pixel(&mut sheet, CUP_CELLS[2], 20, 18) = 9;
        sheet
    }

    /// The cup caption colours of [`synthetic_icon_sheet`]: background, white, dark and light
    /// anti-alias, shadow.
    const SYNTHETIC_CUP_ROLES: [u8; 5] = [1, 15, 7, 6, 0];

    /// The indices of the caption bands of the [`CUP_CELLS`] in a sheet `width` pixels wide.
    fn cup_bands(width: u16) -> Vec<usize> {
        CUP_CELLS
            .iter()
            .flat_map(|&code| {
                CUP_CAPTION_ROWS.flat_map(move |y| {
                    (0..ICON_WIDTH).map(move |x| icon_index(usize::from(width), code, x, y))
                })
            })
            .collect()
    }

    /// `patched` with the pixels at `indices` taken from `original`.
    fn restored(patched: &VgaImage, original: &VgaImage, indices: &[usize]) -> VgaImage {
        let mut sheet = patched.clone();
        for &i in indices {
            sheet.pixels[i] = original.pixels[i];
        }
        sheet
    }

    /// The text of one caption line (`rows`, four glyph rows), read glyph by glyph: ink is any
    /// colour of `ink` (white, dark and light anti-alias), glyphs are the column runs with ink, each matched against
    /// [`SMALL_FONT`].
    fn read_caption_line(rows: &[&[u8]], ink: [u8; 3]) -> String {
        let [white, dark, _] = ink;
        let inked = |x: usize| rows.iter().any(|row| ink.contains(&row[x]));
        let mut text = String::new();
        let mut x = 0;
        while x < ICON_WIDTH {
            if !inked(x) {
                x += 1;
                continue;
            }
            let end = (x..ICON_WIDTH).find(|&e| !inked(e)).unwrap_or(ICON_WIDTH);
            let mask: Vec<Vec<u8>> = rows
                .iter()
                .map(|row| {
                    row[x..end]
                        .iter()
                        .map(|&p| match p {
                            p if p == white => b'W',
                            p if p == dark => b'a',
                            p if ink.contains(&p) => b'b',
                            _ => b'.',
                        })
                        .collect()
                })
                .collect();
            let glyph = SMALL_FONT
                .iter()
                .find(|(_, g)| g.iter().zip(&mask).all(|(a, b)| *a == b.as_slice()))
                .map_or('?', |&(c, _)| char::from(c));
            text.push(glyph);
            x = end;
        }
        text
    }

    /// Asserts that `patched` is `original` with only the caption bands of the [`CUP_CELLS`]
    /// changed, each to two lines in the caption colours `roles` (background, white, dark and
    /// light anti-alias, shadow) that read [`CUP_CAPTIONS`] and stay inside the button with
    /// their shadows; returns the lines read.
    fn assert_cup_captions(original: &VgaImage, patched: &VgaImage, roles: [u8; 5]) -> Vec<String> {
        assert_eq!(
            (patched.width, patched.height),
            (original.width, original.height)
        );
        let bands = cup_bands(original.width);
        for (i, (a, b)) in original.pixels.iter().zip(&patched.pixels).enumerate() {
            assert!(
                a == b || bands.contains(&i),
                "pixel {i} outside the cup captions changed"
            );
        }
        let [background, white, dark, light, _] = roles;
        let mut read = Vec::new();
        for code in CUP_CELLS {
            let at = |x, y| icon_index(usize::from(original.width), code, x, y);
            let band: Vec<Vec<u8>> = CUP_CAPTION_ROWS
                .map(|y| (0..ICON_WIDTH).map(|x| patched.pixels[at(x, y)]).collect())
                .collect();
            assert!(
                CUP_CAPTION_ROWS.clone().any(|y| (0..ICON_WIDTH)
                    .any(|x| patched.pixels[at(x, y)] != original.pixels[at(x, y)])),
                "icon {code} unchanged"
            );
            assert!(
                band.iter().flatten().all(|p| roles.contains(p)),
                "icon {code} uses a colour outside the caption's"
            );
            for row in &band {
                assert_eq!(row[0], background, "icon {code} clipped on the left");
                assert_eq!(
                    row[ICON_WIDTH - 1],
                    background,
                    "icon {code} clipped on the right"
                );
            }
            for line in band.chunks(LINE_ROWS) {
                let glyph_rows: Vec<&[u8]> = line[..4].iter().map(Vec::as_slice).collect();
                assert!(
                    !line[4].iter().any(|p| [white, dark, light].contains(p)),
                    "icon {code} draws glyphs into a shadow row"
                );
                read.push(read_caption_line(&glyph_rows, [white, dark, light]));
            }
        }
        let expected: Vec<String> = CUP_CAPTIONS
            .iter()
            .flatten()
            .map(|t| String::from_utf8(t.to_vec()).unwrap())
            .collect();
        assert_eq!(read, expected);
        read
    }

    #[test]
    fn small_font_is_sorted_and_four_rows_of_one_width() {
        assert!(SMALL_FONT.windows(2).all(|w| w[0].0 < w[1].0));
        for (c, glyph) in SMALL_FONT {
            assert!(
                glyph.iter().all(|row| row.len() == glyph[0].len()),
                "{}",
                char::from(c)
            );
        }
    }

    /// Every cup caption fits the button with its shadow and one background column on each
    /// side; `CHAMPIONS` would not.
    #[test]
    fn cup_captions_fit_the_button() {
        for text in CUP_CAPTIONS.iter().flatten() {
            assert!(small_text_width(text) < ICON_WIDTH - 2, "{text:?}");
        }
        assert!(small_text_width(b"CHAMPIONS") >= ICON_WIDTH - 2);
    }

    #[test]
    fn cup_captions_read_champions_conference_and_europa_league() {
        let original = synthetic_icon_sheet();
        let mut sheet = original.clone();
        cup_captions(&mut sheet).unwrap();
        assert_cup_captions(&original, &sheet, SYNTHETIC_CUP_ROLES);
    }

    #[test]
    fn cup_captions_refuse_an_unexpected_sheet() {
        let resized = |width: u16, height: u16| {
            let mut sheet = synthetic_icon_sheet();
            let mut pixels = Vec::new();
            for y in 0..usize::from(height) {
                let start = y * usize::from(sheet.width);
                pixels.extend_from_slice(&sheet.pixels[start..start + usize::from(width)]);
            }
            (sheet.width, sheet.height, sheet.pixels) = (width, height, pixels);
            sheet
        };
        let changed = |code: i16, x: usize, y: usize, c: u8| {
            let mut sheet = synthetic_icon_sheet();
            *icon_pixel(&mut sheet, code, x, y) = c;
            sheet
        };
        let (_, x) = SIEGER;
        for sheet in [
            resized(197, 141),
            changed(30, 4, 3, 2),
            changed(29, x + 1, 17, 3),
            changed(29, 20, 21, 3),
            changed(29, x + 1, 18, 15),
        ] {
            let mut patched = sheet.clone();
            assert!(cup_captions(&mut patched).is_err());
            assert_eq!(patched, sheet);
        }
        // Icon 30's caption band ends at row 141.
        cup_captions(&mut resized(197, 142)).unwrap();
        assert!(
            cup_captions(&mut resized(197, 141))
                .unwrap_err()
                .contains("too small")
        );
    }

    /// Asserts that `patched` is `original` with only the captions of the three `AM-OBERL.`
    /// buttons changed, each to its `2. LIGA` caption outside the digit box; returns the
    /// digit boxes of those captions.
    fn assert_captions_copied_from_2_liga(original: &VgaImage, patched: &VgaImage) -> Vec<Vec<u8>> {
        assert_eq!(
            (patched.width, patched.height),
            (original.width, original.height)
        );
        let at = |code, x, y| icon_index(usize::from(original.width), code, x, y);
        let captions: Vec<usize> = CAPTION_CELLS
            .iter()
            .flat_map(|&(_, to)| {
                CAPTION_ROWS.flat_map(move |y| (0..ICON_WIDTH).map(move |x| at(to, x, y)))
            })
            .collect();
        for (i, (a, b)) in original.pixels.iter().zip(&patched.pixels).enumerate() {
            assert!(
                a == b || captions.contains(&i),
                "pixel {i} outside the captions changed"
            );
        }
        let mut digits = Vec::new();
        for (from, to) in CAPTION_CELLS {
            let mut differs = false;
            let mut digit = Vec::new();
            for y in CAPTION_ROWS {
                for x in 0..ICON_WIDTH {
                    let new = patched.pixels[at(to, x, y)];
                    differs |= new != original.pixels[at(to, x, y)];
                    if (DIGIT_X..DIGIT_X + 4).contains(&x) {
                        digit.push(new);
                    } else {
                        assert_eq!(new, original.pixels[at(from, x, y)], "icon {to}");
                    }
                }
            }
            assert!(differs, "icon {to} unchanged");
            digits.push(digit);
        }
        digits
    }

    #[test]
    fn third_tier_captions_draw_3_liga() {
        let original = synthetic_icon_sheet();
        let mut sheet = original.clone();
        third_tier_captions(&mut sheet).unwrap();
        let three = render_digit(&DIGIT_THREE, [1, 15, 7, 0]).concat();
        assert_eq!(
            assert_captions_copied_from_2_liga(&original, &sheet),
            vec![three; 3]
        );
    }

    #[test]
    fn third_tier_captions_refuse_an_unexpected_sheet() {
        let resized = |width: u16, height: u16| VgaImage {
            width,
            height,
            pixels: vec![1; usize::from(width) * usize::from(height)],
        };
        let changed = |cells: &[i16], x: usize, y: usize| {
            let mut sheet = synthetic_icon_sheet();
            for &code in cells {
                *icon_pixel(&mut sheet, code, x, y) = 3;
            }
            sheet
        };
        let mut one_colour = synthetic_icon_sheet();
        for (from, _) in CAPTION_CELLS {
            for y in CAPTION_ROWS {
                for x in DIGIT_X..DIGIT_X + 4 {
                    *icon_pixel(&mut one_colour, from, x, y) = 1;
                }
            }
        }
        for sheet in [
            resized(196, 167),
            resized(197, 93),
            changed(&[16], 20, 18),
            changed(&[17], 20, 19),
            changed(&[13, 16, 19], 8, 18),
            one_colour,
        ] {
            let mut patched = sheet.clone();
            assert!(third_tier_captions(&mut patched).is_err());
            assert_eq!(patched, sheet);
        }
    }

    /// The size check covers every cell read: icon 17 reaches column 196, icon 20 the caption
    /// row 93.
    #[test]
    fn third_tier_captions_need_every_caption_inside_the_sheet() {
        let cropped = |height: u16| {
            let mut sheet = synthetic_icon_sheet();
            sheet.height = height;
            sheet
                .pixels
                .truncate(usize::from(sheet.width) * usize::from(height));
            sheet
        };
        third_tier_captions(&mut cropped(94)).unwrap();
        let mut narrow = synthetic_icon_sheet();
        narrow.width = 150;
        narrow.pixels.truncate(150 * usize::from(narrow.height));
        for mut sheet in [narrow, cropped(93)] {
            let error = third_tier_captions(&mut sheet).unwrap_err();
            assert!(error.contains("too small"), "{error}");
        }
    }

    #[test]
    fn build_refuses_an_unexpected_icon_sheet_and_writes_nothing() {
        let dir = temp("sheet");
        let from = dir.join("from");
        fs::create_dir_all(from.join("PIC")).unwrap();
        fs::write(from.join("MANA.DAT"), zeroed_mana()).unwrap();
        let small = VgaImage {
            width: 10,
            height: 10,
            pixels: vec![0; 100],
        };
        fs::write(from.join(vga::file_name(ICON_SHEET)), vga::encode(&small)).unwrap();
        let out = dir.join("out");

        let error = build(&from, &out).unwrap_err();

        assert!(error.contains("3.VGA"), "{error}");
        assert!(!out.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// With the original data, only the captions of the three `AM-OBERL.` buttons change, each
    /// to the `2. LIGA` caption with another digit. A `.VGA` file holds no palette (that is
    /// `PIC/1.PAL`, which the copy test keeps byte-identical); its header keeps the original
    /// width and height bytes, and only the packed length follows the new pixels.
    #[test]
    fn build_writes_mod_captions_into_the_icon_sheet() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let file = vga::file_name(ICON_SHEET);
        let before = fs::read(data.join(&file)).unwrap();
        let dir = temp("captions");
        let out = dir.join("out");
        build(&data, &out).unwrap();
        assert_eq!(fs::read(data.join(&file)).unwrap(), before);
        let after = fs::read(out.join(&file)).unwrap();
        assert_eq!(after[..2], before[..2], "width bytes");
        for bytes in [&before, &after] {
            let header = vga::parse_header(bytes).unwrap();
            assert_eq!(
                bytes.len(),
                vga::HEADER_LEN + usize::from(header.packed_len)
            );
        }
        let original = vga::parse(&before).unwrap();
        let mut patched = vga::parse(&after).unwrap();
        // The mod's own buttons are an eighth row below the original's cells.
        let (_, top) = vga::icon_origin(RANKING_CELL);
        assert_eq!(usize::from(patched.height), index(top) + ICON_HEIGHT);
        assert!(index(top) >= usize::from(original.height));
        let width = usize::from(patched.width);
        let cell = |sheet: &VgaImage, code: i16, rows: std::ops::Range<usize>| -> Vec<u8> {
            rows.flat_map(|y| (0..ICON_WIDTH).map(move |x| (x, y)))
                .map(|(x, y)| sheet.pixels[icon_index(width, code, x, y)])
                .collect()
        };
        assert_eq!(
            cell(&patched, STATISTICS_CELL, TABLE_ROWS),
            cell(&original, TABLE_CELL, TABLE_ROWS)
        );
        assert_eq!(
            cell(&patched, RANKING_CELL, 0..2),
            cell(&original, TABLE_CELL, 2..4)
        );
        assert_ne!(
            cell(&patched, RANKING_CELL, CUP_CAPTION_ROWS),
            cell(&patched, CUP_CELLS[0], CUP_CAPTION_ROWS)
        );
        // The archive button: the mod's own picture over a caption of the statistics
        // button's height, both in the sheet's own caption colours.
        let picture = cell(&patched, ARCHIVE_CELL, 0..ARCHIVE_PICTURE.len());
        let colours: std::collections::BTreeSet<u8> = picture.iter().copied().collect();
        assert_eq!(
            colours.len(),
            5,
            "background, white, two greys and the shadow"
        );
        let caption = STATISTICS_CAPTION_ROW..STATISTICS_CAPTION_ROW + LINE_ROWS;
        assert_ne!(
            cell(&patched, ARCHIVE_CELL, caption.clone()),
            cell(&patched, STATISTICS_CELL, caption.clone())
        );
        assert!(
            cell(&patched, ARCHIVE_CELL, caption)
                .iter()
                .all(|p| colours.contains(p))
        );
        // The finances button: its own picture and caption in the same colours.
        let account = cell(&patched, FINANCE_CELL, 0..FINANCE_PICTURE.len());
        assert_ne!(account, picture);
        assert_eq!(
            account
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<u8>>(),
            colours
        );
        let caption = STATISTICS_CAPTION_ROW..STATISTICS_CAPTION_ROW + LINE_ROWS;
        assert_ne!(
            cell(&patched, FINANCE_CELL, caption.clone()),
            cell(&patched, ARCHIVE_CELL, caption)
        );
        assert!(small_text_width(FINANCE_CAPTION) < ICON_WIDTH);
        patched.pixels.truncate(original.pixels.len());
        patched.height = original.height;
        let without_cups = restored(&patched, &original, &cup_bands(original.width));
        let digits = assert_captions_copied_from_2_liga(&original, &without_cups);
        let third_tier: Vec<usize> = (0..original.pixels.len())
            .filter(|&i| without_cups.pixels[i] != original.pixels[i])
            .collect();
        assert_eq!(digits.len(), 3);
        // The cup captions in the colours of POKAL SIEGER's second line: background, white,
        // dark and light anti-alias, shadow.
        let (_, x) = SIEGER;
        let at = |dx, dy| original.pixels[icon_index(usize::from(original.width), 29, dx, dy)];
        let roles = [
            at(0, 17),
            at(x + 1, 17),
            at(x + 1, 18),
            at(x, 17),
            at(x + 3, 18),
        ];
        let without_tables = restored(&patched, &original, &third_tier);
        assert_cup_captions(&original, &without_tables, roles);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hires_crest_needs_the_mod_crest() {
        for &(n, png) in CRESTS {
            let low = decode_crest(png).unwrap();
            let hires = hires_crest(n.into(), &low).unwrap();
            assert_eq!((hires.width, hires.height), (2 * low.width, 2 * low.height));
            let mut edited = low.clone();
            edited.pixels[0] ^= 1;
            assert_eq!(hires_crest(n.into(), &edited), None, "crest {n} edited");
        }
        let (n, png) = CRESTS[0];
        let low = decode_crest(png).unwrap();
        for other in [0, 22, 144, 256 + u16::from(n), 300, 435, 436] {
            assert_eq!(hires_crest(other, &low), None, "picture {other}");
        }
    }

    /// PRD R23: every foreign club has a crest picture above the original's numbers, with a
    /// 2x version of its own.
    #[test]
    fn foreign_clubs_have_crest_pictures() {
        assert_eq!(foreign_crest_picture(63), None);
        assert_eq!(foreign_crest_picture(64), Some(300));
        assert_eq!(foreign_crest_picture(199), Some(435));
        assert_eq!(picture_file(300), "PIC/300.VGA");
        let slots: Vec<u8> = FOREIGN_CRESTS.iter().map(|&(slot, _)| slot).collect();
        assert_eq!(slots, (64..=199).collect::<Vec<u8>>());
        for &(slot, png) in FOREIGN_CRESTS {
            let low = decode_crest(png).unwrap();
            let n = foreign_crest_picture(slot).unwrap();
            let hires = hires_crest(n, &low).unwrap();
            assert_eq!((hires.width, hires.height), (2 * low.width, 2 * low.height));
            assert_eq!(hires_picture(n, &low), Some(hires));
            // The German crest with the club's number is another picture.
            assert_eq!(hires_crest(slot.into(), &low), None, "picture {slot}");
        }
    }

    #[test]
    fn marker_decides_whether_mod_data_is_active() {
        let dir = temp("active");
        assert!(!is_active(&dir));
        fs::write(dir.join(MARKER), MARKER_CONTENT).unwrap();
        assert!(is_active(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_copies_the_data_and_writes_the_marker() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let dir = temp("copy");
        let out = dir.join("out");
        build(&data, &out).unwrap();
        let copied = tree(&out);
        let original = tree(&data);
        let crests: Vec<PathBuf> = CRESTS
            .iter()
            .map(|&(n, _)| PathBuf::from(vga::file_name(n)))
            .collect();
        let foreign: Vec<PathBuf> = (FIRST_FOREIGN..=199)
            .map(|slot| PathBuf::from(picture_file(foreign_crest_picture(slot).unwrap())))
            .collect();
        for file in &foreign {
            assert!(!original.iter().any(|f| &f.0 == file), "{}", file.display());
            let crest = vga::parse(&fs::read(out.join(file)).unwrap()).unwrap();
            assert_eq!((crest.width, crest.height), (38, 38), "{}", file.display());
        }
        for file in &original {
            if file.0 == Path::new("MANA.DAT")
                || file.0 == Path::new(&vga::file_name(ICON_SHEET))
                || file.0 == Path::new(&vga::file_name(PORTRAIT_PICTURE))
                || file.0 == Path::new(pal::PAL_FILE_PATH)
                || crests.contains(&file.0)
            {
                continue;
            }
            assert!(copied.contains(file), "{} not copied", file.0.display());
        }
        assert!(ManaDat::parse(&fs::read(out.join("MANA.DAT")).unwrap()).is_ok());
        assert!(is_active(&out));
        assert_eq!(
            copied.len(),
            original.len() + foreign.len() + usize::from(!is_active(&data))
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The mod's `PIC/0.VGA` is the source's portrait sheet with the mod's portraits behind
    /// its four; a sheet of another shape is refused before anything is written.
    #[test]
    fn build_writes_the_portrait_sheet() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let dir = temp("portraits");
        let out = dir.join("out");
        build(&data, &out).unwrap();
        let name = vga::file_name(PORTRAIT_PICTURE);
        let original = vga::parse(&fs::read(data.join(&name)).unwrap()).unwrap();
        let written = vga::parse(&fs::read(out.join(&name)).unwrap()).unwrap();
        let own = decode_crest(PORTRAIT_SHEET).unwrap();
        assert_eq!(portrait_count(original.width), ORIGINAL_PORTRAITS);
        assert_eq!(
            portrait_count(written.width),
            ORIGINAL_PORTRAITS + portrait_count(own.width)
        );
        let (old_width, width) = (usize::from(original.width), usize::from(written.width));
        for ((old_row, own_row), row) in original
            .pixels
            .chunks(old_width)
            .zip(own.pixels.chunks(usize::from(own.width)))
            .zip(written.pixels.chunks(width))
        {
            assert_eq!(old_row, &row[..old_width]);
            assert_eq!(row[old_width], 0);
            assert_eq!(own_row, &row[old_width + 1..]);
        }
        // A sheet of three portraits in the source: refused.
        let from = dir.join("from");
        copy_tree(&data, &from).unwrap();
        let narrow = usize::from(2 * PORTRAIT_PITCH + PORTRAIT_PITCH - 1);
        let other = VgaImage {
            width: narrow as u16,
            height: original.height,
            pixels: original
                .pixels
                .chunks(old_width)
                .flat_map(|row| row[..narrow].to_vec())
                .collect(),
        };
        fs::write(from.join(&name), vga::encode(&other)).unwrap();
        let refused = dir.join("refused");
        let error = build(&from, &refused).unwrap_err();
        assert!(error.contains("portrait sheet"), "{error}");
        assert!(!refused.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The 2x portrait sheet belongs to a sheet that ends with the mod's portraits: its first
    /// four portraits are the Scale2x images of the sheet's, the others the 2x portraits.
    #[test]
    fn hires_portraits_need_the_mod_sheet() {
        let own = decode_crest(PORTRAIT_SHEET).unwrap();
        let hires_own = decode_crest(HIRES_PORTRAIT_SHEET).unwrap();
        let first = usize::from(ORIGINAL_PORTRAITS * PORTRAIT_PITCH);
        let (own_width, height) = (usize::from(own.width), usize::from(own.height));
        // Four cells of a diagonal pattern stand for the original's portraits.
        let width = first + own_width;
        let mut low = VgaImage {
            width: width as u16,
            height: own.height,
            pixels: vec![0; width * height],
        };
        for y in 0..height {
            for x in 0..first {
                low.pixels[y * width + x] = if x % 41 == 40 {
                    0
                } else {
                    1 + u8::from(x % 41 > y)
                };
            }
            low.pixels[y * width + first..(y + 1) * width]
                .copy_from_slice(&own.pixels[y * own_width..(y + 1) * own_width]);
        }
        let hires = hires_portraits(&low).unwrap();
        assert_eq!((hires.width, hires.height), (2 * low.width, 2 * low.height));
        assert_eq!(
            hires_picture(PORTRAIT_PICTURE.into(), &low).as_ref(),
            Some(&hires)
        );
        let mut doubled = true;
        for y in 0..2 * height {
            let row = &hires.pixels[y * 2 * width..(y + 1) * 2 * width];
            assert_eq!(
                &row[2 * first..],
                &hires_own.pixels[y * 2 * own_width..(y + 1) * 2 * own_width]
            );
            for (x, &pixel) in row[..2 * first].iter().enumerate() {
                let logical = low.pixels[(y / 2) * width + x / 2];
                doubled &= pixel == logical;
                // Scale2x only ever takes a neighbour's colour; the gap columns stay.
                assert!((1..=2).contains(&pixel) || (x / 2 % 41 == 40 && pixel == 0));
            }
        }
        assert!(!doubled, "the diagonal is smoothed");
        // PRD R30: the sponsor logos are the Scale2x image of their sheet, whatever it holds.
        let sheet = VgaImage {
            width: 2,
            height: 2,
            pixels: vec![1, 2, 2, 2],
        };
        let logos = hires_picture(SPONSOR_LOGOS_PICTURE, &sheet).unwrap();
        assert_eq!((logos.width, logos.height), (4, 4));
        assert_eq!(logos.pixels, scale2x(&sheet.pixels, 2, 2));
        // Scale2x rounds the corner of a diagonal edge.
        assert_eq!(
            scale2x(&[1, 2, 2, 2], 2, 2),
            [1, 1, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]
        );
        let mut other = low.clone();
        *other.pixels.last_mut().unwrap() ^= 1;
        assert_eq!(hires_portraits(&other), None);
        assert_eq!(hires_portraits(&own), None);
        assert_eq!(hires_picture(80, &low), None);
    }

    /// The mod's `PIC/1.PAL` differs from the original only in entries 64..127, which hold the
    /// crest colours, and in the entries after them, which hold the portrait colours, in all
    /// three palettes; no original picture uses an entry above 31.
    #[test]
    fn build_writes_the_crest_colours_into_the_palette() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let dir = temp("palette");
        let out = dir.join("out");
        build(&data, &out).unwrap();
        let original = pal::PalFile::load(&data).unwrap();
        let modded = pal::PalFile::load(&out).unwrap();
        let colours = crest_colours().unwrap();
        let portrait = portrait_colours().unwrap();
        let crest_entries = CREST_COLOUR_FIRST..CREST_COLOUR_FIRST + CREST_COLOUR_COUNT;
        assert_eq!(MOD_COLOURS.end, 176);
        for (o, m) in original.palettes.iter().zip(&modded.palettes) {
            for i in 0..pal::PALETTE_ENTRIES {
                if crest_entries.contains(&i) {
                    assert_eq!(m.entries[i], colours[i - CREST_COLOUR_FIRST], "entry {i}");
                } else if MOD_COLOURS.contains(&i) {
                    assert_eq!(
                        m.entries[i],
                        portrait[i - PORTRAIT_COLOUR_FIRST],
                        "entry {i}"
                    );
                } else {
                    assert_eq!(m.entries[i], o.entries[i], "entry {i}");
                }
            }
        }
        for n in 0..=255u8 {
            let Ok(bytes) = fs::read(data.join(vga::file_name(n))) else {
                continue;
            };
            let Ok(picture) = vga::parse(&bytes) else {
                continue;
            };
            assert!(
                picture.pixels.iter().all(|&p| p < 32),
                "{n}.VGA uses an entry above 31"
            );
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_is_deterministic() {
        let dir = temp("twice");
        let from = dir.join("from");
        fs::create_dir_all(from.join("PIC")).unwrap();
        fs::write(from.join("MANA.DAT"), zeroed_mana()).unwrap();
        fs::write(from.join("PIC").join("80.VGA"), [4, 5]).unwrap();
        let sheet = vga::encode(&synthetic_icon_sheet());
        fs::write(from.join(vga::file_name(ICON_SHEET)), &sheet).unwrap();
        build(&from, &dir.join("a")).unwrap();
        build(&from, &dir.join("b")).unwrap();
        let a = tree(&dir.join("a"));
        // MANA.DAT, the marker, the icon sheet and the crests; PIC/80.VGA is one of them.
        assert_eq!(a.len(), 3 + CRESTS.len() + FOREIGN_CRESTS.len());
        assert_eq!(a, tree(&dir.join("b")));
        assert_ne!(
            fs::read(dir.join("a").join(vga::file_name(ICON_SHEET))).unwrap(),
            sheet
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_refuses_unsafe_targets_and_writes_nothing() {
        let dir = temp("refuse");
        let from = dir.join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("MANA.DAT"), [1]).unwrap();
        let before = tree(&dir);
        let play_dir_existed = repo_play_dir().exists();

        assert!(build(&from, &from).is_err());
        assert!(build(&from, &from.join("sub")).is_err());
        assert!(build(&from, &repo_play_dir()).is_err());
        assert!(build(&from, &repo_play_dir().join("sub")).is_err());
        let full = dir.join("full");
        fs::create_dir_all(&full).unwrap();
        fs::write(full.join("keep"), [9]).unwrap();
        assert!(build(&from, &full).is_err());

        assert_eq!(tree(&full), [(PathBuf::from("keep"), vec![9])]);
        fs::remove_dir_all(&full).unwrap();
        assert_eq!(tree(&dir), before);
        assert_eq!(repo_play_dir().exists(), play_dir_existed);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn play_dir_follows_the_main_checkout() {
        let manifest = Path::new("/w/tree/crates/bmp-game");
        // A worktree: the common git directory is the main checkout's `.git`.
        assert_eq!(
            play_dir_of(manifest, Some(Path::new("/m/main/.git"))),
            Path::new("/m/main/BMP")
        );
        // The main checkout itself: still `<repo>/BMP`.
        assert_eq!(
            play_dir_of(
                Path::new("/m/main/crates/bmp-game"),
                Some(Path::new("/m/main/.git"))
            ),
            Path::new("/m/main/BMP")
        );
        // No git metadata: next to the crate.
        assert_eq!(
            play_dir_of(manifest, None),
            Path::new("/w/tree/crates/bmp-game/../../BMP")
        );
    }

    #[test]
    fn repo_play_dir_matches_the_check_script() {
        // `tools/check.sh`: dirname of `git rev-parse --path-format=absolute --git-common-dir`.
        let Ok(output) = std::process::Command::new("git")
            .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
        else {
            return;
        };
        if !output.status.success() {
            return;
        }
        let common = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
        assert_eq!(repo_play_dir(), common.parent().unwrap().join("BMP"));
    }

    #[test]
    fn build_from_a_worktree_refuses_the_main_play_directory() {
        let dir = temp("worktree");
        let from = dir.join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("MANA.DAT"), zeroed_mana()).unwrap();
        let main_git = dir.join("main").join(".git");
        fs::create_dir_all(&main_git).unwrap();
        let worktree = dir.join("worktree").join("crates").join("bmp-game");
        fs::create_dir_all(&worktree).unwrap();
        let before = tree(&dir);

        let play_dir = play_dir_of(&worktree, Some(&main_git));
        assert_eq!(play_dir, dir.join("main").join("BMP"));
        let error = build_guarding(&from, &play_dir.join("sub"), &play_dir).unwrap_err();
        assert!(
            error.contains("is the play directory") && error.contains("never written"),
            "{error}"
        );
        assert!(build_guarding(&from, &play_dir, &play_dir).is_err());
        assert!(!play_dir.exists());
        assert_eq!(tree(&dir), before);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn build_resolves_symbolic_links_before_refusing() {
        let dir = temp("link");
        let from = dir.join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("MANA.DAT"), [1]).unwrap();
        std::os::unix::fs::symlink(&from, dir.join("link")).unwrap();
        let before = tree(&dir);

        assert!(build(&from, &dir.join("link").join("sub")).is_err());

        assert_eq!(tree(&dir), before);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn copies_of_read_only_files_are_writable() {
        let dir = temp("readonly");
        let from = dir.join("from");
        fs::create_dir_all(&from).unwrap();
        let source = from.join("MANA.DAT");
        fs::write(&source, zeroed_mana()).unwrap();
        let mut permissions = fs::metadata(&source).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&source, permissions.clone()).unwrap();

        let out = dir.join("out");
        let result = build(&from, &out);
        #[expect(
            clippy::permissions_set_readonly_false,
            reason = "restores the test file"
        )]
        permissions.set_readonly(false);
        fs::set_permissions(&source, permissions).unwrap();

        result.unwrap();
        fs::write(out.join("MANA.DAT"), [2]).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_refuses_an_unparsable_mana_dat_and_writes_nothing() {
        let dir = temp("unparsable");
        let from = dir.join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("MANA.DAT"), [1, 2, 3]).unwrap();
        let out = dir.join("out");

        assert!(build(&from, &out).is_err());

        assert!(!out.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Slot 40 (HANSA ROSTOCK, 3. Liga, rank 5, W/D/L 18/13/7, goals 74:49) gets its strength
    /// from its table with the 3. Liga group's base 20 and size 20, not from random numbers;
    /// one club of each other group pins that group's base and size.
    #[test]
    fn mod_clubs_get_table_based_strengths() {
        let mut m = ManaDat::parse(&zeroed_mana()).unwrap();
        write_mod_clubs(&mut m).unwrap();
        assert_eq!(m.clubs[40].name_bytes(), "FC HANSA ROSTOCK".as_bytes());
        // Group averages: points 39, scored 63, conceded 55; the rank term is 20 - 5.
        assert_eq!(m.strength[40], [37, 37, 37]);
        // Slot 9 (FSV MAINZ 05, Bundesliga): base 70, size 18, rank 10, averages 38/58/50.
        assert_eq!(m.strength[9], [80, 80, 79]);
        // Slot 25 (1.FC NÜRNBERG, 2. Bundesliga): base 34, size 18, rank 8, averages
        // 33/50/53; [46, 46, 46] scaled by 125/100.
        assert_eq!(m.strength[25], [57, 57, 57]);
        // Slot 57 (1.FC LOK LEIPZIG, pool): base 20, size 20, rank 1, averages 42/60/44.
        assert_eq!(m.strength[57], [42, 40, 40]);

        m.rank[40] = 15;
        let mut rng = Rng::default();
        strength::recompute_strengths_grouped(&mut m, &mut rng, &strength::MOD2026);
        assert_eq!(m.strength[40], [27, 27, 27]);
        assert_eq!(rng, Rng::default());
    }

    /// A squad of fewer than 20 players clears the remaining player fields, one of more than
    /// 20 is refused.
    #[test]
    fn short_squads_leave_empty_player_fields() {
        let mut m = ManaDat::parse(&zeroed_mana()).unwrap();
        m.clubs[0].players = vec![[b'X'; PLAYER_NAME_LEN]; PLAYERS_PER_CLUB];
        let clubs = dataset(CLUBS_JSON, "clubs.json").unwrap();
        let squad = |n: usize| {
            let players = (0..n).map(|k| serde_json::json!({ "name": format!("P{k}") }));
            serde_json::json!({ "players": players.collect::<Vec<_>>() })
        };

        write_club(&mut m, 0, &clubs[0], &squad(3)).unwrap();
        assert_eq!(&m.clubs[0].players[2][..3], b"P2\0");
        assert!(
            m.clubs[0].players[3..]
                .iter()
                .all(|p| *p == [0; PLAYER_NAME_LEN])
        );

        assert!(write_club(&mut m, 0, &clubs[0], &squad(PLAYERS_PER_CLUB + 1)).is_err());
    }

    #[test]
    fn market_values_map_to_skills() {
        assert_eq!(skill_of_value(1), 30);
        assert_eq!(skill_of_value(25_000), 30);
        assert_eq!(skill_of_value(75_000), 38);
        assert_eq!(skill_of_value(1_000_000), 58);
        assert_eq!(skill_of_value(199_999_999), 96);
        assert_eq!(skill_of_value(200_000_000), 97);
        assert_eq!(skill_of_value(u32::MAX), 97);
        let mut last = 0;
        for value in (0..300_000_000).step_by(12_345) {
            let skill = skill_of_value(value);
            assert!(skill >= last, "{value}");
            last = skill;
        }
    }

    #[test]
    fn market_skill_reads_the_squads() {
        // Bayern's first player is worth 18 million euros.
        assert_eq!(squad_facts().values[0][0], 18_000_000);
        assert_eq!(market_skill(0, 0), Some(78));
        assert_eq!(market_skill(0, PLAYERS_PER_CLUB), None);
        assert_eq!(market_skill(GERMAN_CLUB_COUNT as u8, 0), None);
        // Every club of the dataset has 20 valued players.
        for club in 0..GERMAN_CLUB_COUNT as u8 {
            for slot in 0..PLAYERS_PER_CLUB {
                assert!(market_skill(club, slot).is_some(), "{club} {slot}");
            }
        }
    }

    #[test]
    fn stadium_capacity_reads_the_clubs() {
        // FC Bayern München: Allianz Arena.
        assert_eq!(stadium_capacity(0), Some(75_024));
        assert_eq!(stadium_capacity(GERMAN_CLUB_COUNT as u8), None);
        for club in 0..GERMAN_CLUB_COUNT as u8 {
            let capacity = stadium_capacity(club);
            assert!(
                capacity.is_some_and(|c| (3_000..=90_000).contains(&c)),
                "{club}: {capacity:?}"
            );
        }
    }

    #[test]
    fn age_counts_whole_years_up_to_the_day() {
        assert_eq!(age_on("2000-07-01", (2026, 7, 1)), Some(26));
        assert_eq!(age_on("2000-07-02", (2026, 7, 1)), Some(25));
        assert_eq!(age_on("2000-06-30", (2026, 7, 1)), Some(26));
        assert_eq!(age_on("2000-12-31", (2026, 7, 1)), Some(25));
        assert_eq!(age_on("2026-07-01", (2026, 7, 1)), Some(0));
        assert_eq!(age_on("2026-07-02", (2026, 7, 1)), None);
        assert_eq!(age_on("2027-01-01", (2026, 7, 1)), None);
        assert_eq!(age_on("1700-01-01", (2026, 7, 1)), None);
        assert_eq!(age_on("2000-07", (2026, 7, 1)), None);
        assert_eq!(age_on("2000-07-01-01", (2026, 7, 1)), None);
        assert_eq!(age_on("born in 2000", (2026, 7, 1)), None);
    }

    #[test]
    fn real_age_reads_the_squads() {
        // Bayern's first player was born on 8 August 2003.
        assert_eq!(real_age(0, 0), Some(22));
        assert_eq!(real_age(0, PLAYERS_PER_CLUB), None);
        assert_eq!(real_age(GERMAN_CLUB_COUNT as u8, 0), None);
        // Every player of the dataset is between 15 and 45 years old.
        for club in 0..GERMAN_CLUB_COUNT as u8 {
            for slot in 0..PLAYERS_PER_CLUB {
                let age = real_age(club, slot);
                assert!(
                    age.is_some_and(|a| (15..=45).contains(&a)),
                    "{club} {slot}: {age:?}"
                );
            }
        }
    }

    #[test]
    fn parse_foot_and_fixed_age_work() {
        assert_eq!(parse_foot(&serde_json::json!("L")), 1);
        assert_eq!(parse_foot(&serde_json::json!("l")), 1);
        assert_eq!(parse_foot(&serde_json::json!("R")), 2);
        assert_eq!(parse_foot(&serde_json::json!("r")), 2);
        assert_eq!(parse_foot(&serde_json::json!("L+R")), 3);
        assert_eq!(parse_foot(&serde_json::json!("l+r")), 3);
        assert_eq!(parse_foot(&serde_json::json!("B")), 3);
        assert_eq!(parse_foot(&serde_json::json!("")), 0);
        assert_eq!(parse_foot(&serde_json::json!(null)), 0);
        assert_eq!(parse_foot(&serde_json::json!("random")), 0);
    }
}

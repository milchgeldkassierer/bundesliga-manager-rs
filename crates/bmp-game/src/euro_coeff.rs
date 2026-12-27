//! MOD2026 (PRD R21): the five-year ranking of the countries and the clubs it sends to the
//! European cups. Not part of the original, whose cups draw from all foreign clubs.
//!
//! Every country of the game's clubs ([`COUNTRIES`]: Germany and the countries of the foreign
//! clubs) has a coefficient for each of the last five seasons. A season's coefficient is the
//! points of the country's clubs in the three cups divided by the number of clubs the country
//! entered ([`season_rollover`]). The sum of the five seasons ranks the countries
//! ([`ranking`]), and the rank gives a country its places in the league phases
//! ([`places`]). The other places are drawn ([`allocate`]): the qualifying rounds are not
//! played.
//!
//! # Where it lives in the save
//!
//! The save format stays the original's. A club name field has 23 bytes and the mod's foreign
//! names have 19 characters at most, so the last three bytes of each of the 136 foreign name
//! fields are free ([`store`]): a marker, the cup of every foreign club (two bits) and per
//! country the five season coefficients and the points of the running season's knock-out
//! rounds. A game without the marker reads the real coefficients of 2021/22 to 2025/26
//! (`docs/mod2026/data/coefficients.json`).

use std::sync::OnceLock;

use bmp_formats::font::encode_cp437;
use serde_json::Value;

use crate::cups::{FIRST_FOREIGN_TEAM, NO_QUALIFIER};
use crate::euro_league;
use crate::matchsim::{CUP_ROW_CELLS, cup_row};
use crate::rng::Rng;
use crate::state::{CLUB_COUNT, GERMAN_CLUBS, GameState};

const COEFFICIENTS_JSON: &str = include_str!("../../../docs/mod2026/data/coefficients.json");
const FOREIGN_JSON: &str = include_str!("../../../docs/mod2026/data/foreign.json");

/// Countries of the ranking: Germany and the countries of the foreign clubs.
pub const COUNTRIES: usize = 40;
/// The country index of the German clubs.
pub const GERMANY: u8 = 0;
/// Seasons of the ranking.
pub const SEASONS: usize = 5;
/// A coefficient is kept in eighths of a point.
pub const COEFFICIENT_UNIT: u16 = 8;
/// Foreign clubs of the game.
const FOREIGN_CLUBS: usize = CLUB_COUNT - GERMAN_CLUBS;
/// The country of a row cell without a club.
const NO_COUNTRY: u8 = 0xff;

/// Bytes of a foreign club's name field that hold the store, from this index on.
const NAME_TAIL: usize = 20;
const TAIL_BYTES: usize = 3;
/// Store offset of the marker and its value.
const READY_AT: usize = 0;
const READY: u8 = 0xc5;
/// Store offset of the foreign clubs' cups, two bits each.
const CUP_AT: usize = 1;
/// Store offset of the countries' records: [`SEASONS`] coefficients, then the running
/// season's knock-out points (16 bits, low byte first, in half points).
const COUNTRY_AT: usize = CUP_AT + FOREIGN_CLUBS.div_ceil(4);
const COUNTRY_BYTES: usize = SEASONS + 2;
/// The store fits the name tails.
const _: () = assert!(COUNTRY_AT + COUNTRIES * COUNTRY_BYTES <= FOREIGN_CLUBS * TAIL_BYTES);

/// Points in half points: a win, a draw, a place in the Champions League's league phase and
/// each knock-out round reached, by cup row 1..=3.
const WIN: u16 = 4;
const DRAW: u16 = 2;
const CHAMPIONS_LEAGUE_BONUS: u16 = 12;
const ROUND_BONUS: [u16; 3] = [3, 1, 2];
/// Half points of an entered club that reached no league phase: what it won in the
/// qualifying rounds.
const QUALIFYING_CREDIT: u16 = 2;
/// Home goals from this value on: the match went to penalties.
const SHOOTOUT_MARK: u8 = 0x14;
/// Home goals from this value on: the match went to extra time.
const EXTRA_TIME_MARK: u8 = 10;

/// The most a random draw adds to a club's strength for its place in its own league.
const DOMESTIC_LUCK: i16 = 9;
/// A club of this strength or less has the smallest chance in the draw of the places left;
/// the chance grows with the power [`DRAW_POWER`] of the strength above it. The weakest club
/// of the mod has strength 30.
const DRAW_FLOOR: i16 = 29;
/// With the sixth power a club of strength 42 has a sixty-fourth of the chance of one of
/// strength 55, the strength of the clubs that just stay out when the strongest play.
const DRAW_POWER: u32 = 6;

pub(crate) struct Data {
    /// The countries' names in the game's text encoding, by country index.
    names: Vec<Vec<u8>>,
    /// The real coefficients of the five seasons before the mod's first one, in eighths.
    initial: Vec<[u8; SEASONS]>,
    /// The country of each foreign club.
    club_country: [u8; FOREIGN_CLUBS],
}

pub(crate) fn parse_data(
    coefficients: &str,
    foreign: &str,
    domestic: &str,
) -> Result<Data, String> {
    let countries: Vec<Value> =
        serde_json::from_str(coefficients).map_err(|e| format!("coefficients.json: {e}"))?;
    let foreign: Vec<Value> =
        serde_json::from_str(foreign).map_err(|e| format!("foreign.json: {e}"))?;
    if countries.len() != COUNTRIES
        || countries[0]["code"] != domestic
        || foreign.len() != FOREIGN_CLUBS
    {
        return Err("coefficients.json: expected 40 countries with the domestic association first and 136 foreign teams".into());
    }
    let mut seen = std::collections::HashSet::new();
    for (i, c) in countries.iter().enumerate() {
        let code = c["code"].as_str().unwrap_or_default();
        let name = c["name"].as_str().unwrap_or_default();
        if code.len() != 3
            || !code.bytes().all(|b| b.is_ascii_uppercase())
            || !seen.insert(code)
            || name.trim().is_empty()
            || name.chars().count() > 20
            || name.chars().any(char::is_control)
            || !c["seasons"].as_array().is_some_and(|s| {
                s.len() == SEASONS
                    && s.iter()
                        .all(|v| v.as_f64().is_some_and(|n| (0.0..=31.875).contains(&n)))
            })
        {
            return Err(format!(
                "coefficients.json[{i}]: invalid code, name or five-season record"
            ));
        }
    }
    let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let codes: Vec<String> = countries.iter().map(|c| text(c, "code")).collect();
    let names = countries
        .iter()
        .map(|c| encode_cp437(&text(c, "name")))
        .collect();
    let initial = countries
        .iter()
        .map(|c| {
            std::array::from_fn(|i| {
                let points = c["seasons"][i].as_f64().unwrap_or(0.0);
                (points * f64::from(COEFFICIENT_UNIT)).round().min(255.0) as u8
            })
        })
        .collect();
    let mut club_country = [NO_COUNTRY; FOREIGN_CLUBS];
    for (cell, club) in club_country.iter_mut().zip(&foreign) {
        let code = text(club, "country");
        let at = codes.iter().position(|c| *c == code);
        *cell = at
            .filter(|&i| i != 0)
            .ok_or_else(|| format!("foreign.json: unknown or domestic country {code}"))?
            as u8;
    }
    Ok(Data {
        names,
        initial,
        club_country,
    })
}

fn data() -> &'static Data {
    if let Some(data) = crate::mod2026::extras() {
        return &data.europe;
    }
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        parse_data(COEFFICIENTS_JSON, FOREIGN_JSON, "GER").expect("bundled ranking")
    })
}
/// The country index of `club`: [`GERMANY`] for a German club, 0xff for no club.
pub fn country_of(club: u8) -> u8 {
    match usize::from(club) {
        c if c < GERMAN_CLUBS => GERMANY,
        c if c < CLUB_COUNT => data().club_country[c - GERMAN_CLUBS],
        _ => NO_COUNTRY,
    }
}

/// The name of `country` in the game's text encoding.
pub fn country_name(country: u8) -> &'static [u8] {
    data().names.get(usize::from(country)).map_or(b"", |n| n)
}

/// Byte `i` of the store.
fn store(state: &GameState, i: usize) -> u8 {
    state.clubs[GERMAN_CLUBS + i / TAIL_BYTES].name[NAME_TAIL + i % TAIL_BYTES]
}

fn store_set(state: &mut GameState, i: usize, v: u8) {
    state.clubs[GERMAN_CLUBS + i / TAIL_BYTES].name[NAME_TAIL + i % TAIL_BYTES] = v;
}

fn ready(state: &GameState) -> bool {
    store(state, READY_AT) == READY
}

/// Sets the store up in a game that has none yet: the names end before it, no foreign club
/// is in a cup and the countries have their real coefficients.
fn ensure_ready(state: &mut GameState) {
    if ready(state) {
        return;
    }
    for club in &mut state.clubs[GERMAN_CLUBS..] {
        club.name[NAME_TAIL - 1..].fill(0);
    }
    for (country, seasons) in data().initial.iter().enumerate() {
        for (i, &v) in seasons.iter().enumerate() {
            store_set(state, COUNTRY_AT + country * COUNTRY_BYTES + i, v);
        }
    }
    store_set(state, READY_AT, READY);
}

/// The coefficients of `country`'s last five seasons in eighths of a point, the oldest first.
pub fn seasons(state: &GameState, country: u8) -> [u8; SEASONS] {
    let c = usize::from(country);
    if !ready(state) {
        return data().initial[c];
    }
    std::array::from_fn(|i| store(state, COUNTRY_AT + c * COUNTRY_BYTES + i))
}

fn knockout_points(state: &GameState, country: u8) -> u16 {
    if !ready(state) {
        return 0;
    }
    let at = COUNTRY_AT + usize::from(country) * COUNTRY_BYTES + SEASONS;
    u16::from_le_bytes([store(state, at), store(state, at + 1)])
}

fn set_knockout_points(state: &mut GameState, country: u8, points: u16) {
    let at = COUNTRY_AT + usize::from(country) * COUNTRY_BYTES + SEASONS;
    let [lo, hi] = points.to_le_bytes();
    store_set(state, at, lo);
    store_set(state, at + 1, hi);
}

/// Adds `points` (half points) to the running season of `club`'s country.
fn add_points(state: &mut GameState, club: u8, points: u16) {
    let country = country_of(club);
    if usize::from(country) < COUNTRIES && points != 0 {
        ensure_ready(state);
        let sum = knockout_points(state, country).saturating_add(points);
        set_knockout_points(state, country, sum);
    }
}

/// The European cup (row 1..=3) foreign club `club` plays in this season, 0 for none.
pub fn cup_of(state: &GameState, club: u8) -> u8 {
    let Some(i) = usize::from(club).checked_sub(GERMAN_CLUBS) else {
        return 0;
    };
    if i >= FOREIGN_CLUBS || !ready(state) {
        return 0;
    }
    store(state, CUP_AT + i / 4) >> (i % 4 * 2) & 3
}

fn set_cup(state: &mut GameState, club: u8, cup: u8) {
    let i = usize::from(club) - GERMAN_CLUBS;
    let cell = store(state, CUP_AT + i / 4) & !(3 << (i % 4 * 2));
    store_set(state, CUP_AT + i / 4, cell | cup << (i % 4 * 2));
}

/// The foreign clubs of European cup `cup` in the order of their slots.
pub fn foreign_clubs(state: &GameState, cup: u8) -> Vec<u8> {
    (FIRST_FOREIGN_TEAM..CLUB_COUNT as u8)
        .filter(|&club| cup_of(state, club) == cup)
        .collect()
}

/// One line of the five-year ranking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankRow {
    pub country: u8,
    /// The season coefficients in eighths of a point, the oldest first.
    pub seasons: [u8; SEASONS],
    /// Their sum.
    pub total: u16,
    /// The country's places in the league phases by cup row 1..=3 ([`places`]).
    pub places: [u8; 3],
}

/// The five-year ranking, best country first: by the sum of the five seasons, then by the
/// last season.
pub fn ranking(state: &GameState) -> Vec<RankRow> {
    let mut rows: Vec<RankRow> = (0..COUNTRIES as u8)
        .map(|country| {
            let seasons = seasons(state, country);
            RankRow {
                country,
                seasons,
                total: seasons.iter().map(|&v| u16::from(v)).sum(),
                places: [0; 3],
            }
        })
        .collect();
    rows.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.total),
            std::cmp::Reverse(r.seasons[SEASONS - 1]),
        )
    });
    let bonus = performance_places(&rows);
    for (rank, row) in rows.iter_mut().enumerate() {
        row.places = quota(rank);
        row.places[0] += u8::from(bonus.contains(&row.country));
    }
    rows
}

/// The two countries with the best coefficient of the last season: each gets one more place
/// in the Champions League.
fn performance_places(ranked: &[RankRow]) -> [u8; 2] {
    let mut by_season: Vec<&RankRow> = ranked.iter().collect();
    by_season.sort_by_key(|r| std::cmp::Reverse(r.seasons[SEASONS - 1]));
    [by_season[0].country, by_season[1].country]
}

/// The places of `country` in the league phases by cup row 1..=3: what its rank gives, and
/// one more in the Champions League for the two best countries of the last season.
pub fn places(state: &GameState, country: u8) -> [u8; 3] {
    ranking(state)
        .iter()
        .find(|r| r.country == country)
        .map_or([0; 3], |r| r.places)
}

/// The places a country of rank `rank` (0 = the best) has for sure, by cup row 1..=3
/// (Champions League, Conference League, Europa League).
const fn quota(rank: usize) -> [u8; 3] {
    match rank {
        0..=3 => [4, 1, 2],
        4 => [3, 1, 2],
        5 => [2, 1, 2],
        6..=9 => [1, 1, 1],
        10..=14 => [0, 1, 1],
        _ => [0, 0, 0],
    }
}

/// The most clubs a country of rank `rank` gets when the places left are drawn, by cup row.
const fn cap(rank: usize) -> [u8; 3] {
    match rank {
        0..=4 => [4, 1, 2],
        5 => [3, 2, 2],
        6..=14 => [2, 2, 3],
        _ => [1, 2, 2],
    }
}

/// The clubs a country of rank `rank` enters into the three cups, the qualifying rounds
/// included: the divisor of its season coefficient.
const fn entries(rank: usize) -> u8 {
    match rank {
        0..=4 => 7,
        5 => 6,
        6..=14 => 5,
        _ => 4,
    }
}

/// The strength of club `club` that places a foreign club in its own league and in the
/// draws, and any club in its pot of a league phase.
pub(crate) fn club_strength(state: &GameState, club: u8) -> i16 {
    let c = &state.clubs[usize::from(club)];
    c.base_strength.iter().map(|&v| i16::from(v)).sum::<i16>() / 3
}

/// Chooses the foreign clubs of the three European cups for a new season.
///
/// Each country's clubs get the order of their own league: by strength, a random draw on top
/// ([`DOMESTIC_LUCK`]). The Champions League takes its clubs first, then the Europa League,
/// then the Conference League; each cup has 36 clubs with its German qualifiers
/// ([`GameState::competition_slots`]). A country's best clubs not yet in a cup take the
/// places its rank gives ([`places`]). The places left stand for the qualifying rounds: they
/// are drawn among the next club of every country that has fewer clubs in the cup than its
/// rank allows ([`cap`]). A club's chance grows with the sixth power of its strength
/// ([`DRAW_FLOOR`], [`DRAW_POWER`]), so the weakest clubs of the game hardly ever reach a
/// league phase; a country without a club in the cup counts double.
pub(crate) fn allocate(state: &mut GameState, rng: &mut Rng) {
    ensure_ready(state);
    let ranked = ranking(state);
    let mut order: Vec<Vec<(i16, u8)>> = vec![Vec::new(); COUNTRIES];
    for club in FIRST_FOREIGN_TEAM..CLUB_COUNT as u8 {
        set_cup(state, club, 0);
        let country = usize::from(country_of(club));
        let key = club_strength(state, club) + rng.random_range(0, DOMESTIC_LUCK);
        order[country].push((key, club));
    }
    for clubs in &mut order {
        clubs.sort_by_key(|&(key, club)| (std::cmp::Reverse(key), club));
    }
    let next = |state: &GameState, country: usize| {
        order[country]
            .iter()
            .map(|&(_, club)| club)
            .find(|&club| cup_of(state, club) == 0)
    };
    for cup in [1u8, 3, 2] {
        let c = usize::from(cup) - 1;
        let places = euro_league::CLUBS.saturating_sub(german_clubs(state, cup));
        let mut count = [0u8; COUNTRIES];
        let mut taken = 0;
        for row in &ranked {
            let country = usize::from(row.country);
            if row.country == GERMANY {
                continue;
            }
            for _ in 0..row.places[c] {
                let Some(club) = next(state, country) else {
                    break;
                };
                if taken == places {
                    break;
                }
                set_cup(state, club, cup);
                count[country] += 1;
                taken += 1;
            }
        }
        let mut more = 0;
        while taken < places && usize::from(more) <= euro_league::CLUBS {
            let mut candidates: Vec<(u8, usize, i64)> = Vec::new();
            for (rank, row) in ranked.iter().enumerate() {
                let country = usize::from(row.country);
                let limit = cap(rank)[c].max(row.places[c]) + more;
                if row.country == GERMANY || count[country] >= limit {
                    continue;
                }
                if let Some(club) = next(state, country) {
                    let edge = i64::from((club_strength(state, club) - DRAW_FLOOR).max(1));
                    let first = if count[country] == 0 { 2 } else { 1 };
                    candidates.push((club, country, edge.pow(DRAW_POWER) * first));
                }
            }
            if candidates.is_empty() {
                more += 1;
                continue;
            }
            let total: i64 = candidates.iter().map(|&(_, _, w)| w).sum();
            let mut pick = i64::from(rng.random_range(0, 0x7ffe)) * total / 0x7fff;
            for &(club, country, weight) in &candidates {
                if pick < weight {
                    set_cup(state, club, cup);
                    count[country] += 1;
                    taken += 1;
                    break;
                }
                pick -= weight;
            }
        }
    }
}

/// The number of German qualifiers of European cup `cup`.
fn german_clubs(state: &GameState, cup: u8) -> usize {
    let c = usize::from(cup) - 1;
    state.competition_slots[c * 6..c * 6 + 6]
        .iter()
        .take_while(|&&t| t != NO_QUALIFIER)
        .count()
}

/// Counts the matches of a knock-out day of European cup `cup` for the countries of its
/// clubs: `slots` cells of the cup row were played. A match that went to penalties is a draw.
/// Call before the round is completed, while the row has the day's pairings and goals.
pub(crate) fn record_knockout_day(state: &mut GameState, cup: u8, slots: usize) {
    let row: Vec<u8> = state.cup_pairings.as_flattened()[cup_row(cup)].to_vec();
    let goals: Vec<u8> = state.cup_results.as_flattened()[cup_row(cup)].to_vec();
    for s in (0..slots.min(CUP_ROW_CELLS)).step_by(2) {
        let (mut home, away) = (goals[s], goals[s + 1]);
        let points = if home >= SHOOTOUT_MARK {
            [DRAW, DRAW]
        } else {
            if home >= EXTRA_TIME_MARK {
                home -= EXTRA_TIME_MARK;
            }
            match home.cmp(&away) {
                std::cmp::Ordering::Greater => [WIN, 0],
                std::cmp::Ordering::Equal => [DRAW, DRAW],
                std::cmp::Ordering::Less => [0, WIN],
            }
        };
        add_points(state, row[s], points[0]);
        add_points(state, row[s + 1], points[1]);
    }
}

/// Counts the bonus of `club` for a knock-out round of European cup `cup` it reached.
pub(crate) fn round_bonus(state: &mut GameState, cup: u8, club: u8) {
    add_points(state, club, ROUND_BONUS[usize::from(cup) - 1]);
}

/// Closes the season of the ranking: every country gets the coefficient of the season just
/// played, and the oldest of its five seasons drops out.
///
/// A country's points are two for a win and one for a draw of its clubs in the league phases
/// and the knock-out rounds, six for each club in the Champions League's league phase, a
/// bonus for each knock-out round a club reached and one point for each entered club that
/// reached no league phase (its qualifying rounds). The coefficient is the points divided by
/// the number of clubs the country entered ([`entries`]), or by its clubs in the league
/// phases when they are more.
pub(crate) fn season_rollover(state: &mut GameState) {
    ensure_ready(state);
    let ranked = ranking(state);
    let mut points = [0u32; COUNTRIES];
    let mut clubs = [0u8; COUNTRIES];
    for cup in 1..4u8 {
        if !euro_league::has_table(state, cup) {
            continue;
        }
        for row in euro_league::table(state, cup) {
            let country = usize::from(country_of(row.club));
            if country >= COUNTRIES {
                continue;
            }
            let bonus = if cup == 1 { CHAMPIONS_LEAGUE_BONUS } else { 0 };
            let won = WIN * u16::from(row.wins) + DRAW * u16::from(row.draws);
            points[country] += u32::from(won + bonus);
            clubs[country] += 1;
        }
    }
    for (rank, row) in ranked.iter().enumerate() {
        let country = usize::from(row.country);
        let entered = entries(rank).max(clubs[country]);
        let sum = points[country]
            + u32::from(knockout_points(state, row.country))
            + u32::from(QUALIFYING_CREDIT) * u32::from(entered - clubs[country]);
        // Half points to eighths.
        let coefficient = (sum * u32::from(COEFFICIENT_UNIT) / 2 / u32::from(entered)).min(255);
        let at = COUNTRY_AT + country * COUNTRY_BYTES;
        for i in 1..SEASONS {
            let v = store(state, at + i);
            store_set(state, at + i - 1, v);
        }
        store_set(state, at + SEASONS - 1, coefficient as u8);
        set_knockout_points(state, row.country, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    fn mod_state() -> GameState {
        let mut s = GameState::zeroed();
        s.week_competitions = MOD2026.week_competitions;
        s.competition_slots = [NO_QUALIFIER; 18];
        for (i, c) in s.clubs.iter_mut().enumerate() {
            c.base_strength = [if i < GERMAN_CLUBS {
                80
            } else {
                30 + (i % 70) as u8
            }; 3];
        }
        s
    }

    #[test]
    fn the_data_names_forty_countries() {
        let d = data();
        assert_eq!(d.names.len(), COUNTRIES);
        assert_eq!(country_name(GERMANY), b"DEUTSCHLAND");
        assert_eq!(country_of(0), GERMANY);
        assert_eq!(country_of(0xff), NO_COUNTRY);
        // Slot 64 is Manchester City.
        assert_eq!(country_name(country_of(64)), b"ENGLAND");
        assert!(d.club_country.iter().all(|&c| c != GERMANY));
        for country in 1..COUNTRIES as u8 {
            assert!(d.club_country.contains(&country), "country {country}");
        }
    }

    /// PRD R21: the game plays no qualifying rounds, so the places left go by strength. Over
    /// 300 seasons with the mod's clubs and seven German qualifiers the eight clubs below
    /// strength 45 reach a league phase less than once in four seasons between them, the
    /// clubs of Andorra and Gibraltar (strength 35 and 30) next to never, and none of the
    /// eight plays in the Champions League more than once.
    #[test]
    fn small_clubs_stay_out_of_the_league_phases() {
        with_layout(&MOD2026, || {
            let mut mana = crate::newgame::tests::synthetic_mana();
            crate::mod2026::write_mod_clubs(&mut mana).unwrap();
            let mut s = mod_state();
            for (club, strength) in s.clubs.iter_mut().zip(&mana.strength) {
                club.base_strength = *strength;
            }
            s.competition_slots[..4].copy_from_slice(&[0, 1, 2, 3]);
            s.competition_slots[6] = 6;
            s.competition_slots[12..14].copy_from_slice(&[4, 5]);
            let mut rng = Rng::new(21);
            let mut lowest = [i16::MAX; 4];
            let (mut small, mut smallest, mut small_top) = (0, 0, 0);
            const SEASONS: usize = 300;
            for _ in 0..SEASONS {
                allocate(&mut s, &mut rng);
                for club in FIRST_FOREIGN_TEAM..CLUB_COUNT as u8 {
                    let strength = club_strength(&s, club);
                    let cup = usize::from(cup_of(&s, club));
                    lowest[cup] = lowest[cup].min(strength);
                    small += usize::from(cup != 0 && strength < 45);
                    smallest += usize::from(cup != 0 && strength <= 35);
                    small_top += usize::from(cup == 1 && strength < 45);
                }
            }
            println!("lowest {lowest:?} small {small} smallest {smallest} top {small_top}");
            assert!(
                small * 4 < SEASONS,
                "{small} small clubs in {SEASONS} seasons"
            );
            assert!(smallest <= 2, "{smallest}");
            assert!(small_top <= 1, "{small_top}");
            assert!(lowest[3] >= 39, "{lowest:?}");
        });
    }

    #[test]
    fn a_new_game_has_the_real_ranking() {
        let s = mod_state();
        let rows = ranking(&s);
        let order: Vec<&[u8]> = rows
            .iter()
            .take(6)
            .map(|r| country_name(r.country))
            .collect();
        let want: [&[u8]; 6] = [
            b"ENGLAND",
            b"ITALIEN",
            b"SPANIEN",
            b"DEUTSCHLAND",
            b"FRANKREICH",
            b"PORTUGAL",
        ];
        assert_eq!(order, want);
        // England and Spain were the best countries of 2025/26: five clubs in the Champions
        // League.
        assert_eq!(rows[0].places, [5, 1, 2]);
        assert_eq!(rows[1].places, [4, 1, 2]);
        assert_eq!(rows[2].places, [5, 1, 2]);
        assert_eq!(places(&s, GERMANY), [4, 1, 2]);
        // Germany's 92.902 points in eighths.
        assert_eq!(rows[3].total, 130 + 137 + 155 + 147 + 174);
    }

    #[test]
    fn the_store_leaves_the_names_alone() {
        let mut s = mod_state();
        for (i, c) in s.clubs.iter_mut().enumerate() {
            let name = format!("CLUB NUMBER {i:03} XYZ");
            c.name[..name.len()].copy_from_slice(name.as_bytes());
        }
        let german: Vec<[u8; 23]> = s.clubs[..GERMAN_CLUBS].iter().map(|c| c.name).collect();
        ensure_ready(&mut s);
        for country in 0..COUNTRIES as u8 {
            set_knockout_points(&mut s, country, 0xffff);
        }
        for club in FIRST_FOREIGN_TEAM..CLUB_COUNT as u8 {
            set_cup(&mut s, club, 3);
        }
        for (i, c) in s.clubs.iter().enumerate() {
            if i < GERMAN_CLUBS {
                assert_eq!(c.name, german[i]);
            } else {
                assert_eq!(c.name(), format!("CLUB NUMBER {i:03} XYZ").as_bytes());
            }
        }
        assert_eq!(seasons(&s, GERMANY), data().initial[0]);
        assert_eq!(foreign_clubs(&s, 3).len(), FOREIGN_CLUBS);
    }

    #[test]
    fn allocation_fills_the_cups_by_the_ranking() {
        with_layout(&MOD2026, || {
            for seed in 1..40u16 {
                let mut s = mod_state();
                // Four German clubs in the Champions League, one in the Conference League,
                // two in the Europa League.
                for (cell, club) in [(0, 0), (1, 1), (2, 2), (3, 3), (6, 6), (12, 4), (13, 5)] {
                    s.competition_slots[cell] = club;
                }
                allocate(&mut s, &mut Rng::new(seed));
                let ranked = ranking(&s);
                for cup in 1..4u8 {
                    let c = usize::from(cup) - 1;
                    let clubs = foreign_clubs(&s, cup);
                    assert_eq!(clubs.len() + german_clubs(&s, cup), euro_league::CLUBS);
                    for (rank, row) in ranked.iter().enumerate() {
                        if row.country == GERMANY {
                            continue;
                        }
                        let n = clubs
                            .iter()
                            .filter(|&&t| country_of(t) == row.country)
                            .count();
                        let pool = (FIRST_FOREIGN_TEAM..CLUB_COUNT as u8)
                            .filter(|&t| country_of(t) == row.country)
                            .count();
                        if cup == 1 {
                            let least = usize::from(row.places[c]).min(pool);
                            let most = usize::from(cap(rank)[c].max(row.places[c]));
                            assert!(
                                (least..=most).contains(&n),
                                "seed {seed} rank {rank}: {n} clubs"
                            );
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn a_season_moves_the_ranking() {
        with_layout(&MOD2026, || {
            let mut s = mod_state();
            ensure_ready(&mut s);
            let before = seasons(&s, GERMANY);
            // A knock-out day: club 0 (Germany) beats club 64 (England), club 65 (Spain)
            // loses on penalties.
            let pairings = &mut s.cup_pairings.as_flattened_mut()[cup_row(1)];
            pairings[..4].copy_from_slice(&[0, 64, 65, 1]);
            let goals = &mut s.cup_results.as_flattened_mut()[cup_row(1)];
            goals[..4].copy_from_slice(&[12, 1, SHOOTOUT_MARK + 3, 4]);
            record_knockout_day(&mut s, 1, 4);
            round_bonus(&mut s, 1, 0);
            assert_eq!(knockout_points(&s, GERMANY), WIN + DRAW + 3);
            assert_eq!(knockout_points(&s, country_of(64)), 0);
            assert_eq!(knockout_points(&s, country_of(65)), DRAW);
            // No league phase was drawn: the rollover counts the knock-out points and the
            // credit of the seven entered clubs.
            s.week_competitions = [0; 95];
            season_rollover(&mut s);
            let after = seasons(&s, GERMANY);
            assert_eq!(after[..SEASONS - 1], before[1..]);
            let half_points = u32::from(WIN + DRAW + 3 + 7 * QUALIFYING_CREDIT);
            assert_eq!(u32::from(after[SEASONS - 1]), half_points * 4 / 7);
            assert_eq!(knockout_points(&s, GERMANY), 0);
        });
    }
}

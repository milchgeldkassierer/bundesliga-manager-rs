//! MOD2026: club reputation (PRD R11).
//!
//! The original moves the strength of every computer club by a random walk and presses it
//! into its league's bounds at the season end ([`crate::ai::league_strength_drift`]), so
//! after a few seasons every club is as good as any other of its league. The mod gives each
//! German club a reputation on the strength scale (1..=100):
//!
//! - It starts at the club's real standing ([`BASE_REPUTATION`]).
//! - The weekly drift pulls the club's strength towards it ([`strength_target`],
//!   [`pull_strength`]); the random walk stays, so form still swings.
//! - Every season start draws a season form for each club ([`draw_season_form`]): most
//!   seasons are ordinary, a few are weak or strong, and a rare one is a crisis or far above
//!   the club's standing. It shifts the strength target for that season only.
//! - Every season end moves it a twelfth of the way to the level of the season's table place
//!   ([`season_end_update`]): success raises it slowly, years in a lower league wear it down.
//!
//! The reputation is kept in two bytes of the club's table record that the original leaves
//! unused ([`crate::state::TeamTable::unknown_2f`]), in 1/256 points; 0 means "not set yet"
//! and reads as the base value, so saves from before this change load unchanged. The third
//! byte holds the season form. The record moves with the club through every slot swap.

use crate::ai::LEAGUE_STRENGTH_BOUNDS;
use crate::league_layout::layout;
use crate::rng::Rng;
use crate::runtime::Runtime;
use crate::state::{GERMAN_CLUBS, GameState};

/// The starting reputation of the mod's clubs in the order of `docs/mod2026/data/clubs.json`
/// (the club's identity, see [`club_identity`]). The values follow the clubs' real standing
/// in 2026 (members, crowds, revenue, the last ten league seasons) and are set on the scale
/// of the league strength bounds: about 70..=97 for Bundesliga clubs, 50..=72 for the
/// 2. Bundesliga and 26..=52 below.
pub const BASE_REPUTATION: [u8; GERMAN_CLUBS] = [
    99, // FC Bayern München
    91, // Borussia Dortmund
    88, // RB Leipzig
    85, // VfB Stuttgart
    79, // TSG Hoffenheim
    89, // Bayer Leverkusen
    81, // SC Freiburg
    86, // Eintracht Frankfurt
    74, // FC Augsburg
    76, // FSV Mainz 05
    75, // 1. FC Union Berlin
    80, // Borussia Mönchengladbach
    78, // Hamburger SV
    77, // 1. FC Köln
    78, // SV Werder Bremen
    76, // FC Schalke 04
    62, // SV Elversberg
    63, // SC Paderborn 07
    79, // VfL Wolfsburg
    66, // 1. FC Heidenheim
    70, // FC St. Pauli
    68, // Hannover 96
    63, // SV Darmstadt 98
    68, // 1. FC Kaiserslautern
    70, // Hertha BSC
    67, // 1. FC Nürnberg
    68, // VfL Bochum
    63, // Karlsruher SC
    61, // SG Dynamo Dresden
    62, // Holstein Kiel
    61, // Arminia Bielefeld
    59, // 1. FC Magdeburg
    58, // Eintracht Braunschweig
    59, // Greuther Fürth
    52, // VfL Osnabrück
    50, // FC Energie Cottbus
    66, // Fortuna Düsseldorf
    53, // Preußen Münster
    52, // Rot-Weiss Essen
    52, // MSV Duisburg
    54, // FC Hansa Rostock
    38, // SC Verl
    50, // Alemannia Aachen
    45, // SV Wehen Wiesbaden
    46, // SV Waldhof Mannheim
    38, // Viktoria Köln
    46, // FC Ingolstadt 04
    48, // Jahn Regensburg
    49, // 1. FC Saarbrücken
    26, // TSV Havelse
    44, // FC Erzgebirge Aue
    45, // SSV Ulm 1846
    38, // SV Meppen
    30, // Sonnenhof Großaspach
    36, // Fortuna Köln
    40, // Würzburger Kickers
    52, // TSV 1860 München
    38, // 1. FC Lok Leipzig
    40, // Carl Zeiss Jena
    36, // FSV Zwickau
    40, // Hallescher FC
    40, // FC Rot-Weiß Erfurt
    38, // Chemnitzer FC
    42, // Kickers Offenbach
];

/// The level of each Bundesliga table place: the title and the European places count most.
const TOP_TIER_LEVELS: [u8; 18] = [
    100, 95, 92, 90, 88, 86, 84, 82, 80, 79, 78, 77, 76, 75, 74, 72, 70, 68,
];
/// The level of the first and the last table place of the two lower league tiers.
const LOWER_TIER_LEVELS: [[i32; 2]; 2] = [[74, 54], [56, 32]];
/// The level of a season without a league (the clubs below the third tier).
const NO_LEAGUE_LEVEL: u8 = 38;
/// What the DFB-Pokal and the three European cups add to the season's level, in the order of
/// the holder bytes ([`GameState::winner_07ac`] and the three after it).
const CUP_BONUS: [u8; 4] = [4, 8, 5, 5];
/// The highest level of a season.
const MAX_LEVEL: u8 = 100;
/// The share of the way to the season's level that the reputation moves per season end.
const SEASON_SHARE: i32 = 12;
/// How far the strength target may lie below and above the bounds of the club's league: a
/// small club in a higher league profits from it, a big one in a lower league loses.
const TARGET_MARGIN: [i16; 2] = [0, 10];
/// The weekly pull moves each strength value one point towards the target with a chance of
/// `distance / PULL_RANGE`, always from this distance on.
const PULL_RANGE: i16 = 24;

/// The chance in percent of each kind of season that is not an ordinary one: a crisis, a weak
/// season, a strong season and a season far above the club's standing.
const FORM_CHANCES: [i16; 4] = [2, 10, 10, 2];
/// The sign and the bounds of the season form of each kind of [`FORM_CHANCES`].
const FORM_SIZES: [[i16; 3]; 4] = [[-1, 12, 22], [-1, 4, 10], [1, 4, 10], [1, 10, 18]];

/// The most reputation points that luck adds to a club for coming up into the third tier.
const PROMOTION_LUCK: i16 = 4;

/// The identity of the club in slot `club`: its crest number, which moves with the club
/// through every slot swap. The mod's MANA.DAT numbers the crests in the order of
/// `docs/mod2026/data/clubs.json`.
pub fn club_identity(state: &GameState, club: u8) -> u8 {
    state.clubs[usize::from(club)].crest & 0x7f
}

/// The reputation of the club in slot `club` in 1/256 points.
fn reputation_fixed(state: &GameState, club: u8) -> u16 {
    let [lo, hi, _] = state.team_tables[usize::from(club)].unknown_2f;
    match u16::from_le_bytes([lo, hi]) {
        0 => {
            let base = BASE_REPUTATION
                .get(usize::from(club_identity(state, club)))
                .copied()
                .unwrap_or(50);
            u16::from(base) << 8
        }
        stored => stored,
    }
}

/// The reputation (1..=100) of the German club in slot `club`.
pub fn reputation(state: &GameState, club: u8) -> u8 {
    ((reputation_fixed(state, club) + 0x80) >> 8) as u8
}

/// Sets the reputation of the club in slot `club` to `value` 1/256 points.
fn set_reputation_fixed(state: &mut GameState, club: u8, value: u16) {
    let [lo, hi] = value.max(1).to_le_bytes();
    let bytes = &mut state.team_tables[usize::from(club)].unknown_2f;
    (bytes[0], bytes[1]) = (lo, hi);
}

/// The season form of the club in slot `club`: what this season adds to its strength target.
pub fn season_form(state: &GameState, club: u8) -> i8 {
    state.team_tables[usize::from(club)].unknown_2f[2] as i8
}

/// Draws the season form of the club in slot `club` at the start of a season: one draw
/// `random_range(0, 99)` picks the kind of season by [`FORM_CHANCES`], and a season that is
/// not an ordinary one draws its size from [`FORM_SIZES`].
pub fn draw_season_form(state: &mut GameState, rng: &mut Rng, club: u8) {
    let mut r = rng.random_range(0, 99);
    let mut form = 0;
    for (chance, [sign, lo, hi]) in FORM_CHANCES.into_iter().zip(FORM_SIZES) {
        if r < chance {
            form = sign * rng.random_range(lo, hi);
            break;
        }
        r -= chance;
    }
    state.team_tables[usize::from(club)].unknown_2f[2] = form as i8 as u8;
}

/// The strength that the weekly drift pulls the club in slot `club` towards: its reputation,
/// kept within [`TARGET_MARGIN`] of the strength bounds of the league it plays in, plus its
/// season form.
pub fn strength_target(state: &GameState, rt: &Runtime, club: u8) -> u8 {
    let [lo, hi] = LEAGUE_STRENGTH_BOUNDS[(rt.league_of_club(club) >> 1) as usize];
    let level = i16::from(reputation(state, club)).clamp(
        i16::from(lo) - TARGET_MARGIN[0],
        i16::from(hi) + TARGET_MARGIN[1],
    );
    (level + i16::from(season_form(state, club))).clamp(1, 99) as u8
}

/// The weekly pull of the strength values `strength` and `base_strength` towards `target`:
/// one draw `random_range(0, PULL_RANGE - 1)` per club; each value further away than the
/// draw moves one point.
pub fn pull_strength(rng: &mut Rng, target: u8, values: [&mut [u8; 3]; 2]) {
    let r = rng.random_range(0, PULL_RANGE - 1);
    for v in values.into_iter().flatten() {
        let d = i16::from(target) - i16::from(*v);
        if r < d.abs() {
            *v = (i16::from(*v) + d.signum()) as u8;
        }
    }
}

/// A new game: every computer club starts with the strength of its reputation
/// ([`strength_target`]). The human managers' clubs keep the strength of their squads.
pub fn assign_initial_strengths(state: &mut GameState, rt: &Runtime) {
    for club in 0..GERMAN_CLUBS as u8 {
        if state.manager_index_of_team(club, 0xff) != 0 {
            continue;
        }
        let target = strength_target(state, rt, club);
        let c = &mut state.clubs[usize::from(club)];
        c.strength = [target; 3];
        c.base_strength = [target; 3];
    }
}

/// The slot from `first` on (the clubs below the third tier) whose club comes up next: the
/// best reputation, each club with a draw `random_range(0, PROMOTION_LUCK)` on top, among
/// the slots not in `came_up`. `None` when no slot is left.
pub fn promotion_pick(state: &GameState, rng: &mut Rng, first: u8, came_up: &[u8]) -> Option<u8> {
    let mut best = None;
    for slot in first..GERMAN_CLUBS as u8 {
        if came_up.contains(&slot) {
            continue;
        }
        let luck = rng.random_range(0, PROMOTION_LUCK) as u16;
        let score = reputation_fixed(state, slot) + (luck << 8);
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, slot));
        }
    }
    best.map(|(_, slot)| slot)
}

/// The level of table index `position` among the `count` clubs of league tier `tier`.
fn season_level(tier: usize, position: usize, count: usize) -> u8 {
    match tier {
        0 => TOP_TIER_LEVELS[position.min(TOP_TIER_LEVELS.len() - 1)],
        _ => {
            let [first, last] = LOWER_TIER_LEVELS[tier - 1];
            let steps = count.saturating_sub(1).max(1) as i32;
            (first - (first - last) * position.min(count - 1) as i32 / steps) as u8
        }
    }
}

/// The season end, on the final tables and before promotion and relegation: the reputation
/// of every German club moves 1/[`SEASON_SHARE`] of the way to the level of its season, which
/// is its table place ([`season_level`], [`NO_LEAGUE_LEVEL`] without a league) plus
/// [`CUP_BONUS`] for each cup it holds. No random number is drawn.
pub fn season_end_update(state: &mut GameState) {
    let mut level = [NO_LEAGUE_LEVEL; GERMAN_CLUBS];
    for tier in 0..3 {
        let count = usize::from(layout().team_count[tier]);
        for (position, &club) in state.league_teams[tier][..count].iter().enumerate() {
            if let Some(l) = level.get_mut(usize::from(club)) {
                *l = season_level(tier, position, count);
            }
        }
    }
    let holders = [
        state.winner_07ac,
        state.winner_07ad,
        state.winner_07ae,
        state.winner_07af,
    ];
    for (holder, bonus) in holders.into_iter().zip(CUP_BONUS) {
        if let Some(l) = usize::from(holder)
            .checked_sub(1)
            .and_then(|club| level.get_mut(club))
        {
            *l = (*l + bonus).min(MAX_LEVEL);
        }
    }
    for club in 0..GERMAN_CLUBS as u8 {
        let old = i32::from(reputation_fixed(state, club));
        let goal = i32::from(level[usize::from(club)]) << 8;
        set_reputation_fixed(state, club, (old + (goal - old) / SEASON_SHARE) as u16);
    }
}

/// A code page 437 letter of a club name as a character, for reports.
#[cfg(test)]
pub(crate) fn cp437(c: u8) -> char {
    match c {
        0x8e => 'Ä',
        0x99 => 'Ö',
        0x9a => 'Ü',
        0xe1 => 'ß',
        _ => char::from(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    /// A mod state whose slot `c` holds the club with crest number `c`, every league row in
    /// slot order.
    fn mod_state() -> GameState {
        let mut s = GameState::zeroed();
        for (c, club) in s.clubs[..GERMAN_CLUBS].iter_mut().enumerate() {
            club.crest = c as u8;
        }
        for t in 0..3 {
            for (i, c) in MOD2026.team_ids(t).enumerate() {
                s.league_teams[t][i] = c;
            }
        }
        s
    }

    #[test]
    fn reputation_starts_at_the_base_and_moves_with_the_club() {
        let mut s = mod_state();
        assert_eq!((reputation(&s, 0), reputation(&s, 49)), (99, 26));
        s.team_swap_slots(0, 49, true);
        assert_eq!((reputation(&s, 0), reputation(&s, 49)), (26, 99));
        set_reputation_fixed(&mut s, 49, 80 << 8);
        s.team_swap_slots(0, 49, true);
        assert_eq!((reputation(&s, 0), reputation(&s, 49)), (80, 26));
    }

    #[test]
    fn strength_target_follows_the_league_and_the_season_form() {
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            let mut s = mod_state();
            // Bayern in the Bundesliga (bounds 70..=93) and Havelse in the third tier.
            assert_eq!(strength_target(&s, &rt, 0), 99);
            assert_eq!(strength_target(&s, &rt, 49), 26);
            // Swapped: at most 10 above the third tier's 45, at least the Bundesliga's 70.
            s.team_swap_slots(0, 49, true);
            assert_eq!(strength_target(&s, &rt, 49), 55);
            assert_eq!(strength_target(&s, &rt, 0), 70);
            s.team_tables[0].unknown_2f[2] = (-12i8) as u8;
            assert_eq!(season_form(&s, 0), -12);
            assert_eq!(strength_target(&s, &rt, 0), 58);
        });
    }

    #[test]
    fn pull_moves_towards_the_target_only() {
        let mut rng = Rng::new(7);
        let (mut a, mut b) = ([10, 60, 90], [59, 61, 36]);
        for k in 1..=1000 {
            let before = (a, b);
            pull_strength(&mut rng, 60, [&mut a, &mut b]);
            for (new, old) in a.iter().chain(&b).zip(before.0.iter().chain(&before.1)) {
                let distance = |v: &u8| (60 - i16::from(*v)).abs();
                assert!(distance(new) <= distance(old));
                assert!(distance(old) - distance(new) <= 1);
            }
            // From the pull range on a value moves every week.
            if k <= 50 - PULL_RANGE {
                assert_eq!(i16::from(a[0]), 10 + k);
            }
        }
        assert_eq!((a, b), ([60; 3], [60; 3]));
    }

    #[test]
    fn season_form_is_rare_and_bounded() {
        let mut s = mod_state();
        let mut rng = Rng::new(3);
        let mut special = 0;
        for _ in 0..10_000 {
            draw_season_form(&mut s, &mut rng, 5);
            let form = season_form(&s, 5);
            assert!(form == 0 || (4..=22).contains(&-form) || (4..=18).contains(&form));
            special += u32::from(form != 0);
        }
        assert!((2000..2800).contains(&special), "{special}");
    }

    #[test]
    fn a_new_game_gives_computer_clubs_their_reputation() {
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            let mut s = mod_state();
            s.manager_count = 1;
            s.managers[0].team = 5;
            s.clubs[5].strength = [30; 3];
            assign_initial_strengths(&mut s, &rt);
            assert_eq!(s.clubs[5].strength, [30; 3], "the human manager's club");
            assert_eq!(
                (s.clubs[0].strength, s.clubs[0].base_strength),
                ([99; 3], [99; 3])
            );
            assert_eq!(s.clubs[49].strength, [26; 3]);
            // Elversberg (62) plays in the Bundesliga: at least its 70.
            assert_eq!(s.clubs[16].strength, [70; 3]);
        });
    }

    #[test]
    fn season_end_moves_a_twelfth_towards_the_season() {
        with_layout(&MOD2026, || {
            let mut s = mod_state();
            // Paderborn (slot 17) wins the Bundesliga, Bayern (slot 0) ends last.
            s.league_teams[0].swap(0, 17);
            // Wolfsburg (slot 18) tops the second tier and wins the DFB-Pokal.
            s.winner_07ac = 18 + 1;
            season_end_update(&mut s);
            let step = |from: i32, level: i32| (from * 256 + (level - from) * 256 / 12) as u16;
            assert_eq!(reputation_fixed(&s, 17), step(63, 100));
            assert_eq!(reputation_fixed(&s, 0), step(99, 68));
            assert_eq!(reputation_fixed(&s, 18), step(79, 74 + 4));
            // Offenbach (slot 63) plays in no league.
            assert_eq!(reputation_fixed(&s, 63), step(42, 38));
            assert_eq!((reputation(&s, 17), reputation(&s, 0)), (66, 96));
        });
    }

    #[test]
    fn the_best_reputation_comes_up() {
        let mut s = mod_state();
        let first = MOD2026.league_club_count();
        for slot in first..GERMAN_CLUBS as u8 {
            set_reputation_fixed(&mut s, slot, 30 << 8);
        }
        set_reputation_fixed(&mut s, 60, 60 << 8);
        set_reputation_fixed(&mut s, 58, 50 << 8);
        let mut rng = Rng::new(1);
        assert_eq!(promotion_pick(&s, &mut rng, first, &[]), Some(60));
        assert_eq!(promotion_pick(&s, &mut rng, first, &[60]), Some(58));
        let all: Vec<u8> = (first..GERMAN_CLUBS as u8).collect();
        assert_eq!(promotion_pick(&s, &mut rng, first, &all), None);
    }
}

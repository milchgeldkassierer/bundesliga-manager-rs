//! MOD2026 (PRD R20): the league phase of the European cups. Not part of the original, whose
//! cups are knock-out rounds from the first day on.
//!
//! Each cup starts with one table of [`CLUBS`] clubs: the German qualifiers and foreign clubs
//! of the cup's field ([`crate::cups::MOD_EURO_FIELDS`]). Every club plays [`MATCH_DAYS`]
//! matches against different opponents, half of them at home. The first [`DIRECT_PLACES`]
//! clubs go to the round of 16, the clubs up to place [`PLAYOFF_PLACES`] play the play-offs
//! for the other eight places, the rest is out. From the round of 16 on the cup is the
//! knock-out cup of [`crate::cups`] with its single final (PRD R19).
//!
//! # Where it lives in the save
//!
//! The save format stays the original's, so the league phase uses bytes that no code of the
//! game reads ([`store_get`]): the untraced bytes of the four manager records, three untraced
//! four-byte blocks and the upper half of each cup's first-leg goals (a round of 16 has 16
//! slots, so cells 16.. are free once the cups have at most 16 clubs). Each cup has a block
//! of [`BLOCK`] bytes: per club a byte of wins and draws and a byte of goal difference, the
//! foreign clubs as a bit mask over the cup's field, the seed of the league order and the
//! phase.
//!
//! A cup row holds 32 clubs, a match day has 36: the row holds the 16 pairings with every
//! German club, and the two others ([`EXTRA_PAIRINGS`]) are played in a pass of their own
//! before it ([`play_extra_pairings`]).
//!
//! Whether a game plays this format is read from its calendar ([`active`]): a mod save from
//! before it keeps its knock-out season and gets the format with the next season's calendar.

use std::sync::OnceLock;

use crate::cups::{self, CupDrawUi, FIRST_FOREIGN_TEAM, MOD_EURO_FIELDS, NO_QUALIFIER, NOT_IN_CUP};
use crate::league_layout::{MOD_EURO_LEAGUE_WEEK, is_mod2026};
use crate::matchsim::{CUP_ROW_CELLS, MatchHooks, TickerEvent, cup_row, matchday_play};
use crate::rng::Rng;
use crate::runtime::Runtime;
use crate::state::GameState;

/// Clubs of a cup's league phase.
pub const CLUBS: usize = 36;
/// Match days of the league phase by cup row 1..=3: the Champions League and the Europa
/// League play eight, the Conference League six.
pub const MATCH_DAYS: [u8; 3] = [8, 6, 8];
/// The most match days a league phase has.
const MAX_MATCH_DAYS: usize = 8;
/// Pairings of a match day.
pub const PAIRINGS: usize = CLUBS / 2;
/// Pairings of a match day that the cup row holds.
pub const ROW_PAIRINGS: usize = CUP_ROW_CELLS / 2;
/// Pairings of a match day played outside the cup row.
pub const EXTRA_PAIRINGS: usize = PAIRINGS - ROW_PAIRINGS;
/// Places of the table that go straight to the round of 16.
pub const DIRECT_PLACES: usize = 8;
/// Last place of the table that plays the play-offs.
pub const PLAYOFF_PLACES: usize = 24;
/// [`phase`] of the play-offs; lower values are the match days played.
pub const PHASE_PLAYOFF: u8 = MAX_MATCH_DAYS as u8 + 1;
/// [`phase`] from the round of 16 on.
pub const PHASE_KNOCKOUT: u8 = MAX_MATCH_DAYS as u8 + 2;
/// Cup round counter of the league phase.
const LEAGUE_ROUND: u8 = 1;
/// Cup round counter of the play-offs and of the round of 16.
const ROUND_OF_16: u8 = 2;
/// A row cell without a club.
const NO_CLUB: u8 = 0xff;
/// [`GameState::week_competitions`] bits of a day of the European cups.
const EURO_DAY: u8 = 0x70;

/// Bytes of a cup's block in the store.
const BLOCK: usize = 80;
/// Block offset of the wins (high nibble) and draws (low nibble) per club.
const WINS_DRAWS: usize = 0;
/// Block offset of the goal difference per club, a signed byte.
const GOAL_DIFF: usize = CLUBS;
/// Block offset of the bit mask of the cup's foreign clubs over its field.
const FIELD_MASK: usize = 2 * CLUBS;
/// Block offset of the seed of the league order.
const SEED: usize = FIELD_MASK + 6;
/// Block offset of the phase.
const PHASE: usize = SEED + 1;

/// Bytes of the store by part: the manager records' untraced bytes, three untraced blocks,
/// the upper halves of the first-leg goals.
const MANAGER_A: usize = 26;
const MANAGER_B: usize = 24;
const PART_A: usize = 4 * MANAGER_A;
const PART_B: usize = PART_A + 4 * MANAGER_B;
const PART_C: usize = PART_B + 12;
const FIRST_LEG_FREE: usize = CUP_ROW_CELLS / 2;

/// Where byte `i` of the store lives.
enum Cell {
    ManagerA(usize, usize),
    ManagerB(usize, usize),
    Far90c2(usize),
    Ds05d6(usize),
    Ds061c(usize),
    FirstLeg(usize),
}

fn cell(i: usize) -> Cell {
    if i < PART_A {
        Cell::ManagerA(i / MANAGER_A, i % MANAGER_A)
    } else if i < PART_B {
        let k = i - PART_A;
        Cell::ManagerB(k / MANAGER_B, k % MANAGER_B)
    } else if i < PART_C {
        match (i - PART_B) / 4 {
            0 => Cell::Far90c2((i - PART_B) % 4),
            1 => Cell::Ds05d6((i - PART_B) % 4),
            _ => Cell::Ds061c((i - PART_B) % 4),
        }
    } else {
        let k = i - PART_C;
        Cell::FirstLeg(k / FIRST_LEG_FREE * CUP_ROW_CELLS + FIRST_LEG_FREE + k % FIRST_LEG_FREE)
    }
}

/// Byte `i` of the store.
fn store_get(state: &GameState, i: usize) -> u8 {
    match cell(i) {
        Cell::ManagerA(m, k) => state.managers[m].unknown_01f[k],
        Cell::ManagerB(m, k) => state.managers[m].unknown_1c4[k],
        Cell::Far90c2(k) => state.far_90c2[k],
        Cell::Ds05d6(k) => state.ds_05d6[k],
        Cell::Ds061c(k) => state.ds_061c[k],
        Cell::FirstLeg(k) => state.cup_first_leg_goals[k],
    }
}

fn store_set(state: &mut GameState, i: usize, v: u8) {
    *match cell(i) {
        Cell::ManagerA(m, k) => &mut state.managers[m].unknown_01f[k],
        Cell::ManagerB(m, k) => &mut state.managers[m].unknown_1c4[k],
        Cell::Far90c2(k) => &mut state.far_90c2[k],
        Cell::Ds05d6(k) => &mut state.ds_05d6[k],
        Cell::Ds061c(k) => &mut state.ds_061c[k],
        Cell::FirstLeg(k) => &mut state.cup_first_leg_goals[k],
    } = v;
}

fn get(state: &GameState, cup: u8, k: usize) -> u8 {
    store_get(state, (usize::from(cup) - 1) * BLOCK + k)
}

fn set(state: &mut GameState, cup: u8, k: usize, v: u8) {
    store_set(state, (usize::from(cup) - 1) * BLOCK + k, v);
}

/// Whether the game plays its European cups with a league phase: a mod game whose calendar
/// has the league phase's days.
pub fn active(state: &GameState) -> bool {
    is_mod2026() && state.week_competitions[MOD_EURO_LEAGUE_WEEK] & EURO_DAY != 0
}

/// The phase of European cup `cup` (1..=3): the match days played while below
/// [`MATCH_DAYS`], then [`PHASE_PLAYOFF`] and [`PHASE_KNOCKOUT`].
pub fn phase(state: &GameState, cup: u8) -> u8 {
    get(state, cup, PHASE)
}

/// The match days of European cup `cup`'s league phase.
pub fn match_days(cup: u8) -> u8 {
    MATCH_DAYS[usize::from(cup) - 1]
}

/// Whether European cup `cup` is in its league phase.
pub fn in_league_phase(state: &GameState, cup: u8) -> bool {
    active(state) && phase(state, cup) < match_days(cup)
}

/// Whether European cup `cup` is in its play-offs.
pub fn in_playoffs(state: &GameState, cup: u8) -> bool {
    active(state) && phase(state, cup) == PHASE_PLAYOFF
}

/// Whether European cup `cup` has a table to show: from the first match day to the season's
/// end.
pub fn has_table(state: &GameState, cup: u8) -> bool {
    active(state) && phase(state, cup) <= PHASE_KNOCKOUT
}

/// The German qualifiers of European cup `cup`.
fn german_clubs(state: &GameState, cup: u8) -> Vec<u8> {
    let c = usize::from(cup) - 1;
    state.competition_slots[c * 6..c * 6 + 6]
        .iter()
        .copied()
        .take_while(|&t| t != NO_QUALIFIER)
        .collect()
}

/// The clubs of European cup `cup` in league order: the German qualifiers and the foreign
/// clubs of the field mask, mixed by the cup's seed. A mask that does not give [`CLUBS`]
/// clubs (a damaged save) is cut or filled up from the field.
pub fn clubs(state: &GameState, cup: u8) -> [u8; CLUBS] {
    let (lo, hi) = MOD_EURO_FIELDS[usize::from(cup) - 1];
    let mut list = german_clubs(state, cup);
    let in_mask = |bit: usize| get(state, cup, FIELD_MASK + bit / 8) >> (bit % 8) & 1 != 0;
    list.extend(
        (lo..=hi)
            .enumerate()
            .filter(|&(bit, _)| in_mask(bit))
            .map(|(_, id)| id),
    );
    list.truncate(CLUBS);
    let mut spare = (lo..=hi).enumerate().filter(|&(bit, _)| !in_mask(bit));
    while list.len() < CLUBS {
        list.push(spare.next().map_or(NO_CLUB, |(_, id)| id));
    }
    let mut x = u32::from(get(state, cup, SEED)) << 8 | u32::from(cup);
    for i in (1..CLUBS).rev() {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        list.swap(i, (x >> 16) as usize % (i + 1));
    }
    list.try_into().expect("a list of CLUBS clubs")
}

/// The pairings `[home, away]` of every match day by league index. Day `r` pairs the indices
/// by the circle method, so no two clubs meet twice; each two days are oriented along the
/// cycles their pairings form, which gives every club one home match in each two days.
fn schedule() -> &'static [[[u8; 2]; PAIRINGS]; MAX_MATCH_DAYS] {
    static SCHEDULE: OnceLock<[[[u8; 2]; PAIRINGS]; MAX_MATCH_DAYS]> = OnceLock::new();
    SCHEDULE.get_or_init(|| {
        let ring = CLUBS - 1;
        let mut days = [[[0u8; 2]; PAIRINGS]; MAX_MATCH_DAYS];
        for (r, day) in days.iter_mut().enumerate() {
            day[0] = [r as u8, ring as u8];
            for (i, pair) in day.iter_mut().enumerate().skip(1) {
                *pair = [((r + i) % ring) as u8, ((r + ring - i) % ring) as u8];
            }
        }
        let partners = |day: &[[u8; 2]; PAIRINGS]| {
            let mut p = [0usize; CLUBS];
            for &[x, y] in day {
                p[usize::from(x)] = usize::from(y);
                p[usize::from(y)] = usize::from(x);
            }
            p
        };
        for two in days.chunks_mut(2) {
            let (first, second) = (partners(&two[0]), partners(&two[1]));
            let mut home_first = [false; CLUBS];
            let mut seen = [false; CLUBS];
            for start in 0..CLUBS {
                if seen[start] {
                    continue;
                }
                let mut club = start;
                loop {
                    seen[club] = true;
                    home_first[club] = true;
                    let guest = first[club];
                    seen[guest] = true;
                    club = second[guest];
                    if club == start {
                        break;
                    }
                }
            }
            for (d, day) in two.iter_mut().enumerate() {
                for pair in day.iter_mut() {
                    if home_first[usize::from(pair[0])] != (d == 0) {
                        pair.swap(0, 1);
                    }
                }
            }
        }
        days
    })
}

/// The pairings `[home, away]` of match day `day` (0-based) of European cup `cup`: those of
/// the cup row, then the [`EXTRA_PAIRINGS`] played outside it, which are the last pairings
/// of the day without a German club.
pub fn day_pairings(
    state: &GameState,
    cup: u8,
    day: u8,
) -> ([[u8; 2]; ROW_PAIRINGS], [[u8; 2]; EXTRA_PAIRINGS]) {
    let clubs = clubs(state, cup);
    let day = &schedule()[usize::from(day).min(MAX_MATCH_DAYS - 1)];
    let all = day.map(|p| p.map(|i| clubs[usize::from(i)]));
    let foreign = |p: &[u8; 2]| p.iter().all(|&t| t >= FIRST_FOREIGN_TEAM);
    let mut extra_at: Vec<usize> = (0..PAIRINGS).rev().filter(|&i| foreign(&all[i])).collect();
    extra_at.truncate(EXTRA_PAIRINGS);
    // A cup has at most six German clubs, so at least twelve pairings are foreign.
    while extra_at.len() < EXTRA_PAIRINGS {
        extra_at.push(
            (0..PAIRINGS)
                .rev()
                .find(|i| !extra_at.contains(i))
                .unwrap_or(0),
        );
    }
    extra_at.sort_unstable();
    let mut row = [[0u8; 2]; ROW_PAIRINGS];
    let mut extra = [[0u8; 2]; EXTRA_PAIRINGS];
    let (mut r, mut e) = (0, 0);
    for (i, &pair) in all.iter().enumerate() {
        if extra_at.contains(&i) {
            extra[e] = pair;
            e += 1;
        } else {
            row[r] = pair;
            r += 1;
        }
    }
    (row, extra)
}

/// The pairings played outside the cup row on the current match day of European cup `cup`,
/// `None` outside the league phase.
pub fn extra_pairings(state: &GameState, cup: u8) -> Option<[[u8; 2]; EXTRA_PAIRINGS]> {
    in_league_phase(state, cup).then(|| day_pairings(state, cup, phase(state, cup)).1)
}

fn row_mut(state: &mut GameState, cup: u8) -> &mut [u8] {
    &mut state.cup_pairings.as_flattened_mut()[cup_row(cup)]
}

fn row(state: &GameState, cup: u8) -> &[u8] {
    &state.cup_pairings.as_flattened()[cup_row(cup)]
}

/// Puts match day `day` of European cup `cup` into its cup row, without goals.
fn load_day(state: &mut GameState, cup: u8, day: u8) {
    let (pairings, _) = day_pairings(state, cup, day);
    row_mut(state, cup).copy_from_slice(pairings.as_flattened());
    state.cup_results.as_flattened_mut()[cup_row(cup)].fill(0);
}

/// Clears the first-leg goals of European cup `cup`'s ties; the upper half of the row belongs
/// to the store.
pub(crate) fn clear_first_legs(state: &mut GameState, cup: u8) {
    let from = (usize::from(cup) - 1) * CUP_ROW_CELLS;
    state.cup_first_leg_goals[from..from + FIRST_LEG_FREE].fill(0);
}

/// Sets every manager's stage of European cup `cup`: `stage` with a club among `clubs`,
/// otherwise `out` unless the club never took part.
fn set_stages(state: &mut GameState, cup: u8, clubs: &[u8], stage: u8, out: u8) {
    let n = state.active_managers().len();
    for m in &mut state.managers[..n] {
        let cell = &mut m.values_132[usize::from(cup)];
        if clubs.contains(&m.team) {
            *cell = stage;
        } else if *cell != NOT_IN_CUP {
            *cell = out;
        }
    }
}

/// Draws the league phase of European cup `cup`: the foreign clubs that fill the table up to
/// [`CLUBS`], taken at random from the cup's field, and the league order. The table starts
/// empty and the first match day stands in the cup row.
pub fn draw(state: &mut GameState, rng: &mut Rng, cup: u8) {
    for k in 0..BLOCK {
        set(state, cup, k, 0);
    }
    let (lo, hi) = MOD_EURO_FIELDS[usize::from(cup) - 1];
    let mut field: Vec<u8> = (lo..=hi).collect();
    cups::shuffle(&mut field, rng);
    let foreign = CLUBS - german_clubs(state, cup).len().min(CLUBS);
    for &id in field.iter().take(foreign) {
        let bit = usize::from(id - lo);
        let k = FIELD_MASK + bit / 8;
        set(state, cup, k, get(state, cup, k) | 1 << (bit % 8));
    }
    set(state, cup, SEED, rng.random_range(0, 255) as u8);
    state.euro_second_leg_pending[usize::from(cup) - 1] = 0;
    clear_first_legs(state, cup);
    let n = state.active_managers().len();
    for m in &mut state.managers[..n] {
        m.values_132[usize::from(cup)] = NOT_IN_CUP;
    }
    let clubs = clubs(state, cup);
    set_stages(state, cup, &clubs, LEAGUE_ROUND, NOT_IN_CUP);
    load_day(state, cup, 0);
}

/// Enters the result of a league match of European cup `cup` into its table.
fn record(state: &mut GameState, cup: u8, clubs: &[u8; CLUBS], pair: [u8; 2], goals: [u8; 2]) {
    for side in 0..2 {
        let Some(i) = clubs.iter().position(|&t| t == pair[side]) else {
            continue;
        };
        let (own, other) = (goals[side], goals[1 - side]);
        let wd = get(state, cup, WINS_DRAWS + i);
        let wd = match own.cmp(&other) {
            std::cmp::Ordering::Greater => wd.wrapping_add(0x10),
            std::cmp::Ordering::Equal => wd.wrapping_add(1),
            std::cmp::Ordering::Less => wd,
        };
        set(state, cup, WINS_DRAWS + i, wd);
        let diff =
            i16::from(get(state, cup, GOAL_DIFF + i) as i8) + i16::from(own) - i16::from(other);
        set(state, cup, GOAL_DIFF + i, diff.clamp(-128, 127) as i8 as u8);
    }
}

/// One line of a league phase's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableRow {
    pub club: u8,
    pub played: u8,
    pub wins: u8,
    pub draws: u8,
    pub losses: u8,
    pub goal_diff: i8,
    pub points: u8,
}

/// The table of European cup `cup`, best club first: by points (3 for a win, 1 for a draw),
/// goal difference and wins, then by the league order.
pub fn table(state: &GameState, cup: u8) -> Vec<TableRow> {
    let played = phase(state, cup).min(match_days(cup));
    let mut rows: Vec<TableRow> = clubs(state, cup)
        .iter()
        .enumerate()
        .map(|(i, &club)| {
            let wd = get(state, cup, WINS_DRAWS + i);
            let (wins, draws) = (wd >> 4, wd & 0x0f);
            TableRow {
                club,
                played,
                wins,
                draws,
                losses: played.saturating_sub(wins + draws),
                goal_diff: get(state, cup, GOAL_DIFF + i) as i8,
                points: 3 * wins + draws,
            }
        })
        .collect();
    rows.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.points),
            std::cmp::Reverse(r.goal_diff),
            std::cmp::Reverse(r.wins),
        )
    });
    rows
}

/// The 1-based place of `club` in the table of European cup `cup`.
pub fn place(state: &GameState, cup: u8, club: u8) -> Option<usize> {
    table(state, cup)
        .iter()
        .position(|r| r.club == club)
        .map(|i| i + 1)
}

/// Enters the cup row's results of the match day just played into the table of European cup
/// `cup` and counts the day. The pairings played outside the row are entered by
/// [`play_extra_pairings`].
pub(crate) fn complete_day(state: &mut GameState, cup: u8) {
    let clubs = clubs(state, cup);
    let pairings: Vec<u8> = row(state, cup).to_vec();
    let goals: Vec<u8> = state.cup_results.as_flattened()[cup_row(cup)].to_vec();
    for s in (0..CUP_ROW_CELLS).step_by(2) {
        record(
            state,
            cup,
            &clubs,
            [pairings[s], pairings[s + 1]],
            [goals[s], goals[s + 1]],
        );
    }
    set(state, cup, PHASE, phase(state, cup) + 1);
}

/// Shows the draw of the 16 clubs of `new_row`'s ties when the players want to see it, and
/// puts them into the cup row with the round counter of the round of 16.
fn draw_ties(
    state: &mut GameState,
    cup: u8,
    new_row: &[u8; CUP_ROW_CELLS],
    ui: &mut dyn CupDrawUi,
) {
    let c = usize::from(cup);
    let shown = cups::cup_draw_screen_open(state, cup, ui);
    row_mut(state, cup).copy_from_slice(new_row);
    if shown {
        // The board places its labels by the round that was played.
        state.event_state[c] = LEAGUE_ROUND;
        for (i, &team) in new_row.iter().enumerate().take(CUP_ROW_CELLS / 2) {
            ui.animate_slot(state, cup, i as u8, team);
        }
    }
    state.event_state[c] = ROUND_OF_16;
    state.euro_second_leg_pending[c - 1] = 0;
    clear_first_legs(state, cup);
    if shown {
        ui.close(state, cup);
    }
}

/// After a league match day of European cup `cup` ([`complete_day`]): the next match day into
/// the cup row, or after the last one the play-offs. The places 9 to 16 are seeded and play
/// the return leg at home: 9 and 10 meet 23 and 24, 11 and 12 meet 21 and 22, 13 and 14 meet
/// 19 and 20, 15 and 16 meet 17 and 18, each pair drawn at random. The first eight wait in
/// the row's slots 16..24 in table order.
pub(crate) fn next_day_or_playoffs(
    state: &mut GameState,
    rng: &mut Rng,
    cup: u8,
    ui: &mut dyn CupDrawUi,
) {
    let day = phase(state, cup);
    if day < match_days(cup) {
        load_day(state, cup, day);
        return;
    }
    let rank: Vec<u8> = table(state, cup).iter().map(|r| r.club).collect();
    let mut new_row = [NO_CLUB; CUP_ROW_CELLS];
    for g in 0..4 {
        let seeded = [rank[DIRECT_PLACES + 2 * g], rank[DIRECT_PLACES + 2 * g + 1]];
        let mut unseeded = [
            rank[PLAYOFF_PLACES - 1 - 2 * g],
            rank[PLAYOFF_PLACES - 2 - 2 * g],
        ];
        if rng.random_range(0, 1) == 1 {
            unseeded.swap(0, 1);
        }
        for j in 0..2 {
            new_row[4 * g + 2 * j] = unseeded[j];
            new_row[4 * g + 2 * j + 1] = seeded[j];
        }
    }
    new_row[2 * DIRECT_PLACES..3 * DIRECT_PLACES].copy_from_slice(&rank[..DIRECT_PLACES]);
    set(state, cup, PHASE, PHASE_PLAYOFF);
    set_stages(
        state,
        cup,
        &rank[..PLAYOFF_PLACES],
        ROUND_OF_16,
        LEAGUE_ROUND,
    );
    draw_ties(state, cup, &new_row, ui);
}

/// After the play-offs' return legs of European cup `cup`: the round of 16. The winners (the
/// even slots of the eight ties) meet the first eight of the table, who play the return leg
/// at home: the first and second meet the winners of the ties of the places 15 to 18, the
/// third and fourth those of 13, 14, 19 and 20, and so on, each pair drawn at random.
pub(crate) fn draw_round_of_16(
    state: &mut GameState,
    rng: &mut Rng,
    cup: u8,
    ui: &mut dyn CupDrawUi,
) {
    let old: Vec<u8> = row(state, cup).to_vec();
    let top = &old[2 * DIRECT_PLACES..3 * DIRECT_PLACES];
    let mut new_row = [NO_CLUB; CUP_ROW_CELLS];
    for g in 0..4 {
        let mut direct = [top[6 - 2 * g], top[7 - 2 * g]];
        if rng.random_range(0, 1) == 1 {
            direct.swap(0, 1);
        }
        for j in 0..2 {
            new_row[4 * g + 2 * j] = old[2 * (2 * g + j)];
            new_row[4 * g + 2 * j + 1] = direct[j];
        }
    }
    set(state, cup, PHASE, PHASE_KNOCKOUT);
    set_stages(
        state,
        cup,
        &new_row[..2 * DIRECT_PLACES],
        ROUND_OF_16,
        LEAGUE_ROUND,
    );
    draw_ties(state, cup, &new_row, ui);
}

/// Whether `team` plays on the next day of European cup `cup`: it stands in a slot of the
/// cup's current round. The first eight of the table have no match in the play-offs.
pub fn plays(state: &GameState, cup: u8, team: u8) -> bool {
    let n = usize::from(cups::round_slots(state.event_state[usize::from(cup)]));
    row(state, cup)[..n].contains(&team)
}

/// A pairing of a league match day played outside the cup row, as the result lists show it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtraResult {
    pub pair: [u8; 2],
    /// Goals at half-time.
    pub half: [u8; 2],
    /// Goals after 90 minutes.
    pub full: [u8; 2],
}

/// The hooks of the pass of [`play_extra_pairings`]: no human club plays in it, so it has no
/// gate, no ticker, no screens and no newspaper; it keeps the half-time goals.
struct ExtraPass;

impl MatchHooks for ExtraPass {
    fn match_gate_receipts_and_aftermath(
        &mut self,
        _: &mut GameState,
        _: &mut Runtime,
        _: &mut Rng,
        _: u8,
        _: u8,
        _: u8,
        _: u8,
        _: u8,
        _: u8,
    ) -> u8 {
        0
    }

    fn match_ticker_events(
        &mut self,
        _: &mut GameState,
        _: &mut Runtime,
        _: &mut Rng,
        _: TickerEvent,
    ) {
    }

    fn cup_check_ties_extra_time(
        &mut self,
        _: &mut GameState,
        _: &mut Runtime,
        _: &mut Rng,
        _: u8,
        _: u8,
        _: bool,
    ) -> bool {
        false
    }

    fn cup_round_complete(&mut self, _: &mut GameState, _: &mut Runtime, _: &mut Rng, _: u8) {}

    fn match_rate_players_and_newspaper(
        &mut self,
        _: &mut GameState,
        _: &mut Runtime,
        _: &mut Rng,
        _: u8,
    ) {
    }

    fn period_end(
        &mut self,
        state: &mut GameState,
        rt: &mut Runtime,
        _: &mut Rng,
        _: u8,
        _: u8,
        tier: Option<u8>,
        to: u8,
    ) {
        if tier.is_some() || to != 45 {
            return;
        }
        for cup in 1..4u8 {
            let goals = &state.cup_results.as_flattened()[cup_row(cup)];
            for (j, extra) in rt.euro_extra[usize::from(cup) - 1].iter_mut().enumerate() {
                extra.half = [goals[2 * j], goals[2 * j + 1]];
            }
        }
    }
}

/// Plays the pairings of a league match day that the cup rows do not hold, before the day's
/// pass over the rows; `mask` has bit `c` for each cup `c` that plays today. Each cup's row lends its first slots to them, the match engine plays
/// them as a day of their own without a screen, and their results go into the tables and
/// into [`Runtime::euro_extra`] for the day's result lists. Does nothing outside the league
/// phase.
pub fn play_extra_pairings(state: &mut GameState, rt: &mut Runtime, rng: &mut Rng, mask: u8) {
    let cups: Vec<u8> = (1..4)
        .filter(|&cup| mask >> cup & 1 != 0 && in_league_phase(state, cup))
        .collect();
    rt.euro_extra = Default::default();
    if cups.is_empty() {
        return;
    }
    let mask = cups.iter().fold(0, |m, &cup| m | 1 << cup);
    let slots = 2 * EXTRA_PAIRINGS;
    let manager = state.current_manager;
    let saved_pairings = state.cup_pairings;
    let saved_results = state.cup_results;
    for &cup in &cups {
        let extra = day_pairings(state, cup, phase(state, cup)).1;
        row_mut(state, cup)[..slots].copy_from_slice(extra.as_flattened());
        state.cup_results.as_flattened_mut()[cup_row(cup)].fill(0);
        for (j, pair) in extra.iter().enumerate() {
            rt.euro_extra[usize::from(cup) - 1][j].pair = *pair;
        }
    }
    rt.euro_extra_pass = true;
    matchday_play(state, rt, rng, &mut ExtraPass, 0, mask);
    rt.euro_extra_pass = false;
    for &cup in &cups {
        let clubs = clubs(state, cup);
        let goals: Vec<u8> = state.cup_results.as_flattened()[cup_row(cup)][..slots].to_vec();
        for j in 0..EXTRA_PAIRINGS {
            let full = [goals[2 * j], goals[2 * j + 1]];
            let extra = &mut rt.euro_extra[usize::from(cup) - 1][j];
            extra.full = full;
            let pair = extra.pair;
            record(state, cup, &clubs, pair, full);
        }
    }
    state.cup_pairings = saved_pairings;
    state.cup_results = saved_results;
    state.current_manager = manager;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    fn drawn() -> (GameState, Rng) {
        let mut s = GameState::program_start();
        s.manager_count = 1;
        s.managers[0].team = 3;
        s.competition_slots = [NO_QUALIFIER; 18];
        s.competition_slots[..4].copy_from_slice(&[0, 1, 2, 3]);
        s.competition_slots[6] = 6;
        s.competition_slots[12..14].copy_from_slice(&[4, 5]);
        let mut rng = Rng::new(7);
        for cup in 1..4 {
            draw(&mut s, &mut rng, cup);
        }
        (s, rng)
    }

    #[test]
    fn schedule_gives_every_club_eight_opponents_and_four_home_matches() {
        let mut met = [[false; CLUBS]; CLUBS];
        let mut home = [0u8; CLUBS];
        for (d, day) in schedule().iter().enumerate() {
            let mut playing = [false; CLUBS];
            for &[h, a] in day {
                let (h, a) = (usize::from(h), usize::from(a));
                assert!(!playing[h] && !playing[a], "a club plays once a day");
                playing[h] = true;
                playing[a] = true;
                assert!(!met[h][a], "no pairing twice");
                met[h][a] = true;
                met[a][h] = true;
                home[h] += 1;
            }
            assert!(playing.iter().all(|&p| p));
            // After every second day each club had as many home as away matches, so a
            // league phase of six days is balanced too.
            if d % 2 == 1 {
                assert_eq!(home, [(d as u8).div_ceil(2); CLUBS]);
            }
        }
    }

    #[test]
    fn draw_fills_each_cup_from_its_own_field() {
        with_layout(&MOD2026, || {
            let (s, _) = drawn();
            assert!(active(&s));
            for cup in 1..4u8 {
                let clubs = clubs(&s, cup);
                let mut ids = clubs.to_vec();
                ids.sort_unstable();
                ids.dedup();
                assert_eq!(ids.len(), CLUBS, "cup {cup}");
                let (lo, hi) = MOD_EURO_FIELDS[usize::from(cup) - 1];
                let germans = german_clubs(&s, cup);
                for &t in &clubs {
                    assert!(
                        germans.contains(&t) || (lo..=hi).contains(&t),
                        "cup {cup}: {t}"
                    );
                }
                assert!(germans.iter().all(|t| clubs.contains(t)));
                assert_eq!(phase(&s, cup), 0);
                assert_eq!(
                    s.event_state[usize::from(cup)],
                    0,
                    "the caller sets the round"
                );
                // Every German club stands in the cup row on every match day.
                for day in 0..match_days(cup) {
                    let (row, extra) = day_pairings(&s, cup, day);
                    let mut all: Vec<u8> = row.as_flattened().to_vec();
                    all.extend_from_slice(extra.as_flattened());
                    all.sort_unstable();
                    assert_eq!(all, ids, "cup {cup} day {day}");
                    assert!(
                        extra
                            .as_flattened()
                            .iter()
                            .all(|&t| t >= FIRST_FOREIGN_TEAM)
                    );
                }
            }
            assert_eq!(s.managers[0].values_132[1..4], [1, NOT_IN_CUP, NOT_IN_CUP]);
        });
    }

    #[test]
    fn the_store_keeps_its_bytes_apart() {
        let mut s = GameState::program_start();
        for i in 0..3 * BLOCK {
            store_set(&mut s, i, i as u8);
        }
        for i in 0..3 * BLOCK {
            assert_eq!(store_get(&s, i), i as u8, "byte {i}");
        }
        // The lower halves of the first-leg rows stay the ties'.
        for cup in 0..3 {
            assert_eq!(s.cup_first_leg_goals[cup * 32..cup * 32 + 16], [0; 16]);
        }
    }

    #[test]
    fn results_make_the_table() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            let clubs = clubs(&s, 1);
            record(&mut s, 1, &clubs, [clubs[0], clubs[1]], [3, 1]);
            record(&mut s, 1, &clubs, [clubs[2], clubs[3]], [2, 2]);
            set(&mut s, 1, PHASE, 1);
            let t = table(&s, 1);
            assert_eq!(
                t[0],
                TableRow {
                    club: clubs[0],
                    played: 1,
                    wins: 1,
                    draws: 0,
                    losses: 0,
                    goal_diff: 2,
                    points: 3
                }
            );
            assert_eq!(t[1].points, 1);
            assert_eq!(t[2].points, 1);
            assert_eq!(t[CLUBS - 1].club, clubs[1]);
            assert_eq!(t[CLUBS - 1].goal_diff, -2);
            assert_eq!(t[CLUBS - 1].losses, 1);
            assert_eq!(place(&s, 1, clubs[0]), Some(1));
        });
    }

    #[test]
    fn the_table_seeds_the_playoffs_and_the_round_of_16() {
        with_layout(&MOD2026, || {
            let (mut s, mut rng) = drawn();
            let clubs = clubs(&s, 1);
            // League index i gets 35 - i goals of difference: the table is the league order.
            for i in 0..CLUBS {
                set(&mut s, 1, GOAL_DIFF + i, (CLUBS - 1 - i) as u8);
            }
            set(&mut s, 1, PHASE, match_days(1));
            s.event_state[1] = 1;
            s.managers[0].team = clubs[0];
            s.managers[0].values_132[1] = 1;
            s.manager_count = 2;
            s.managers[1].team = clubs[30];
            s.managers[1].values_132[1] = 1;
            next_day_or_playoffs(&mut s, &mut rng, 1, &mut |_| false);
            assert_eq!(phase(&s, 1), PHASE_PLAYOFF);
            assert_eq!(s.event_state[1], 2);
            let r = row(&s, 1).to_vec();
            assert_eq!(r[16..24], clubs[..8]);
            let at = |t: u8| clubs.iter().position(|&c| c == t).unwrap();
            for g in 0..4 {
                for j in 0..2 {
                    let (home, away) = (at(r[4 * g + 2 * j]), at(r[4 * g + 2 * j + 1]));
                    assert!((8 + 2 * g..10 + 2 * g).contains(&away), "seeded away first");
                    assert!(
                        (22 - 2 * g..24 - 2 * g).contains(&home),
                        "unseeded at home first"
                    );
                }
            }
            // The first of the table waits: in the cup, without a match.
            assert_eq!(s.managers[0].values_132[1], 2);
            assert!(!plays(&s, 1, clubs[0]));
            assert!(plays(&s, 1, r[0]));
            assert_eq!(s.managers[1].values_132[1], 1, "place 31 is out");

            // The home clubs of the return legs (odd slots after the venue swap) go through.
            let winners: Vec<u8> = (0..8).map(|k| r[2 * k + 1]).collect();
            for (k, &winner) in winners.iter().enumerate() {
                row_mut(&mut s, 1)[2 * k] = winner;
            }
            draw_round_of_16(&mut s, &mut rng, 1, &mut |_| false);
            assert_eq!(phase(&s, 1), PHASE_KNOCKOUT);
            assert_eq!(s.event_state[1], 2);
            let r = row(&s, 1).to_vec();
            for g in 0..4 {
                for j in 0..2 {
                    let (home, away) = (at(r[4 * g + 2 * j]), at(r[4 * g + 2 * j + 1]));
                    assert!(
                        (8 + 2 * g..10 + 2 * g).contains(&home),
                        "play-off winner at home"
                    );
                    assert!(
                        (6 - 2 * g..8 - 2 * g).contains(&away),
                        "direct club away first"
                    );
                }
            }
            assert_eq!(s.managers[0].values_132[1], 2);
            assert!(plays(&s, 1, clubs[0]));
        });
    }
}

//! MOD2026 (PRD R20): the league phase of the European cups. Not part of the original, whose
//! cups are knock-out rounds from the first day on.
//!
//! Each cup starts with one table of [`CLUBS`] clubs: the German qualifiers and the foreign
//! clubs the five-year ranking sends ([`crate::euro_coeff::allocate`], PRD R21). Every club
//! plays [`MATCH_DAYS`] matches against different opponents, half of them at home, and none
//! against a club of its own country ([`league_order`]). The clubs are cut into pots by
//! strength, and a club meets clubs of every pot ([`crate::euro_schedule`], PRD R22). The
//! first [`DIRECT_PLACES`] clubs go to the round of 16, the clubs up to place
//! [`PLAYOFF_PLACES`] play the play-offs for the other eight places, the rest is out. From
//! the round of 16 on the cup is the knock-out cup of [`crate::cups`] with its single final
//! (PRD R19).
//!
//! # Where it lives in the save
//!
//! The save format stays the original's, so the league phase uses bytes that no code of the
//! game reads ([`store_get`]): the untraced bytes of the four manager records, three untraced
//! four-byte blocks and the upper half of each cup's first-leg goals (a round of 16 has 16
//! slots, so cells 16.. are free once the cups have at most 16 clubs). Each cup has a block
//! of [`BLOCK`] bytes: per club a byte of wins and draws and a byte of goal difference, the
//! strength of the German qualifiers at the draw, the seed of the league order and the phase. Which foreign clubs play in the cup is kept with
//! the ranking ([`crate::euro_coeff::foreign_clubs`]).
//!
//! A cup row holds 32 clubs, a match day has 36: the row holds the 16 pairings with every
//! German club, and the two others ([`EXTRA_PAIRINGS`]) are played in a pass of their own
//! before it ([`play_extra_pairings`]).
//!
//! Whether a game plays this format is read from its calendar ([`active`]): a mod save from
//! before it keeps its knock-out season and gets the format with the next season's calendar.

use std::sync::Mutex;

use crate::cups::{self, CupDrawUi, FIRST_FOREIGN_TEAM, NO_QUALIFIER, NOT_IN_CUP};
use crate::euro_coeff::{self, country_of};
use crate::euro_schedule::{EIGHT_DAY_POT, EIGHT_DAYS, SIX_DAY_POT, SIX_DAYS};
use crate::league_layout::{MOD_EURO_LEAGUE_WEEK, MOD_EURO_LEAGUE_WEEKS, is_mod2026};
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
pub(crate) const NO_CLUB: u8 = 0xff;
/// [`GameState::week_competitions`] bits of a day of the European cups.
const EURO_DAY: u8 = 0x70;

/// Bytes of a cup's block in the store.
const BLOCK: usize = 80;
/// Block offset of the wins (high nibble) and draws (low nibble) per club.
const WINS_DRAWS: usize = 0;
/// Block offset of the goal difference per club, a signed byte.
const GOAL_DIFF: usize = CLUBS;
/// Block offset of the strength of the cup's German qualifiers when the league phase was
/// drawn, one byte per cell of the cup's row of [`GameState::competition_slots`] (PRD R22; a
/// bit mask of the cup's foreign clubs before PRD R21).
const DRAW_STRENGTH: usize = 2 * CLUBS;
/// Block offset of the seed of the league order.
const SEED: usize = DRAW_STRENGTH + 6;
/// Tries of [`league_order`] to keep the clubs of a country apart.
const ORDER_TRIES: usize = 200;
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

/// MOD2026 (PRD R33): sets the phase of European cup `cup` in a copy of the state that
/// shows a round played before ([`crate::cup_history::with_round`]).
pub(crate) fn set_phase(state: &mut GameState, cup: u8, phase: u8) {
    set(state, cup, PHASE, phase);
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

/// MOD2026: puts the managers' stages of the European cups right. Called for a new mod game
/// and for a loaded one.
///
/// PRD R34: a manager whose club is not among a cup's clubs does not take part in it. The
/// cups of a new game are drawn before its managers exist, so their stages were never set
/// to "not taking part", and the draw after the league phase then took them for clubs that
/// went out in it: the season's log named a European cup for a club that never played one.
///
/// PRD R24: a new game could once be started in the club's own league (the switch
/// `--own-league`, removed on the owner's word). Its first version left the managers outside
/// the cups their clubs play, and such saves still exist: while a cup's league phase runs,
/// every manager whose club is among its clubs is in its stage.
pub fn stages_fixup(state: &mut GameState) {
    if !active(state) {
        return;
    }
    for cup in 1..4u8 {
        let c = usize::from(cup);
        let league = state.event_state[c] == LEAGUE_ROUND && phase(state, cup) < match_days(cup);
        let clubs = clubs(state, cup);
        let n = state.active_managers().len();
        for m in &mut state.managers[..n] {
            if !clubs.contains(&m.team) {
                m.values_132[c] = NOT_IN_CUP;
            } else if league {
                m.values_132[c] = LEAGUE_ROUND;
            }
        }
    }
}

/// MOD2026 (PRD R34): takes the European cup out of the log of a manager's first season
/// when a save from before [`stages_fixup`] ran for new games has it there wrongly: the
/// season was played in the 3. Liga, where a new game's club starts without a place in
/// Europe, and the log has the club going out in a league phase. Called for a loaded mod
/// game.
pub fn first_season_log_fixup(state: &mut GameState) {
    const THIRD_TIER: u8 = 2;
    if state.logged_rounds < 1 {
        return;
    }
    let n = state.active_managers().len();
    for m in &mut state.managers[..n] {
        // The log has not moved on past its 50 seasons, so its first entry is the first
        // season.
        let [_, tier, _, euro] = m.round_log[0];
        if m.values_13a[1] == 0 && tier == THIRD_TIER && euro & 0x87 == LEAGUE_ROUND {
            m.round_log[0][3] = 0;
        }
    }
}

/// The clubs of a pot of European cup `cup`'s league phase: four pots of nine with eight match
/// days, six pots of six with six (PRD R22).
pub fn pot_size(cup: u8) -> usize {
    if usize::from(match_days(cup)) == EIGHT_DAYS.len() {
        EIGHT_DAY_POT
    } else {
        SIX_DAY_POT
    }
}

/// The strength that puts `club` into its pot of European cup `cup`: a foreign club's own
/// strength, which does not move, and for a German qualifier the strength it had when the
/// league phase was drawn ([`draw`] keeps it, because a German club's strength drifts).
fn pot_strength(state: &GameState, cup: u8, club: u8) -> u8 {
    if club >= FIRST_FOREIGN_TEAM {
        return strength_byte(state, club);
    }
    let cell = german_clubs(state, cup).iter().position(|&t| t == club);
    cell.map_or(0, |j| get(state, cup, DRAW_STRENGTH + j))
}

fn strength_byte(state: &GameState, club: u8) -> u8 {
    if usize::from(club) >= state.clubs.len() {
        return 0;
    }
    euro_coeff::club_strength(state, club).clamp(0, 255) as u8
}

/// The clubs of European cup `cup` in league order ([`league_order`]): the German qualifiers
/// and the foreign clubs chosen for the cup, the strongest in the first pot. A choice that
/// does not give [`CLUBS`] clubs (a save from before PRD R21) is cut or filled up with
/// foreign clubs of no cup.
pub fn clubs(state: &GameState, cup: u8) -> [u8; CLUBS] {
    let mut list = german_clubs(state, cup);
    list.extend(euro_coeff::foreign_clubs(state, cup));
    list.truncate(CLUBS);
    let mut spare = euro_coeff::foreign_clubs(state, 0).into_iter();
    while list.len() < CLUBS {
        list.push(spare.next().unwrap_or(NO_CLUB));
    }
    list.sort_by_key(|&club| (std::cmp::Reverse(pot_strength(state, cup, club)), club));
    let list: [u8; CLUBS] = list.try_into().expect("a list of CLUBS clubs");
    let key = (list, get(state, cup, SEED), cup);
    /// A cup's clubs by strength, seed and number, and the league order drawn for them.
    type Order = (([u8; CLUBS], u8, u8), [u8; CLUBS]);
    static ORDERS: Mutex<Vec<Order>> = Mutex::new(Vec::new());
    let mut orders = ORDERS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, order)) = orders.iter().find(|(k, _)| *k == key) {
        return order;
    }
    let order = league_order(&list, key.1, cup);
    if orders.len() >= 32 {
        orders.clear();
    }
    orders.push((key, order));
    order
}

/// Puts the clubs of `sorted` (the strongest first) at the league indices of European cup
/// `cup`'s schedule: each [`pot_size`] clubs of the order share a pot, and inside its pot a
/// club gets a place where it meets no club of its country; `seed` chooses among the
/// orders. The clubs are placed one by one, those of the countries with the most clubs
/// first, each at a random free place of its pot among those with the fewest opponents of
/// its country. The first of [`ORDER_TRIES`] tries without such a meeting is taken, else the
/// try with the fewest.
fn league_order(sorted: &[u8; CLUBS], seed: u8, cup: u8) -> [u8; CLUBS] {
    let pot = pot_size(cup);
    let mut meets = [[false; CLUBS]; CLUBS];
    for day in schedule(cup) {
        for &[a, b] in day {
            meets[usize::from(a)][usize::from(b)] = true;
            meets[usize::from(b)][usize::from(a)] = true;
        }
    }
    let mut x = u32::from(seed) << 8 | u32::from(cup);
    let mut random = |n: usize| {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (x >> 16) as usize % n
    };
    let size = |club: u8| {
        let country = country_of(club);
        sorted.iter().filter(|&&t| country_of(t) == country).count()
    };
    let mut best: Option<(usize, [u8; CLUBS])> = None;
    for _ in 0..ORDER_TRIES {
        // The clubs with their pots, in a random order, big countries first.
        let mut turn: Vec<(usize, u8)> = sorted.iter().copied().enumerate().collect();
        for i in (1..CLUBS).rev() {
            turn.swap(i, random(i + 1));
        }
        turn.sort_by_key(|&(_, club)| std::cmp::Reverse(size(club)));
        let mut order = [NO_CLUB; CLUBS];
        let mut used = [false; CLUBS];
        let mut same_country = 0;
        for (at, club) in turn {
            let country = country_of(club);
            let first = at / pot * pot;
            let cost = |k: usize| {
                (0..CLUBS)
                    .filter(|&j| used[j] && meets[k][j] && country_of(order[j]) == country)
                    .count()
            };
            let free: Vec<(usize, usize)> = (first..first + pot)
                .filter(|&k| !used[k])
                .map(|k| (cost(k), k))
                .collect();
            let least = free.iter().map(|&(c, _)| c).min().unwrap_or(0);
            let free: Vec<usize> = free
                .into_iter()
                .filter(|&(c, _)| c == least)
                .map(|(_, k)| k)
                .collect();
            let k = free[random(free.len())];
            order[k] = club;
            used[k] = true;
            same_country += least;
        }
        if same_country == 0 {
            return order;
        }
        if best.is_none_or(|(least, _)| same_country < least) {
            best = Some((same_country, order));
        }
    }
    best.map_or(*sorted, |(_, order)| order)
}

/// The pairings `[home, away]` of every match day of European cup `cup` by league index
/// ([`crate::euro_schedule`]).
fn schedule(cup: u8) -> &'static [[[u8; 2]; PAIRINGS]] {
    if usize::from(match_days(cup)) == EIGHT_DAYS.len() {
        &EIGHT_DAYS
    } else {
        &SIX_DAYS
    }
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
    let days = schedule(cup);
    let day = &days[usize::from(day).min(days.len() - 1)];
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

/// MOD2026 (PRD R53): the home games `team` has in the league phase of this season's European
/// cups, whether played or still to come: four in a phase of eight match days, three in one
/// of six. 0 for a club in no European cup and for a game without league phases.
pub fn league_home_games(state: &GameState, team: u8) -> u8 {
    if !active(state) {
        return 0;
    }
    (1..=3u8)
        .map(|cup| {
            let clubs = clubs(state, cup);
            let Some(index) = clubs.iter().position(|&club| club == team) else {
                return 0;
            };
            schedule(cup)
                .iter()
                .filter(|day| day.iter().any(|pair| usize::from(pair[0]) == index))
                .count() as u8
        })
        .sum()
}

/// The pairings played outside the cup row on the current match day of European cup `cup`,
/// `None` outside the league phase.
pub fn extra_pairings(state: &GameState, cup: u8) -> Option<[[u8; 2]; EXTRA_PAIRINGS]> {
    in_league_phase(state, cup).then(|| day_pairings(state, cup, phase(state, cup)).1)
}

/// The calendar week of match day `day` (0-based) of European cup `cup`'s league phase. The
/// Conference League plays on the last six of the eight days.
pub fn day_week(cup: u8, day: u8) -> Option<u16> {
    let first = MOD_EURO_LEAGUE_WEEKS.len() - usize::from(match_days(cup));
    (day < match_days(cup)).then(|| MOD_EURO_LEAGUE_WEEKS[first + usize::from(day)] as u16)
}

/// A copy of `state` that stands before match day `day` (0-based) of European cup `cup`'s
/// league phase: the lists show that day's pairings from it. The copy has the league
/// phase's round counter, also when the cup is past it (PRD R33): the lists count a
/// European cup's pairings by the first European cup's counter.
pub fn with_day(state: &GameState, cup: u8, day: u8) -> Box<GameState> {
    let mut shown = Box::new(state.clone());
    shown.event_state[usize::from(cup)] = LEAGUE_ROUND;
    shown.event_state[1] = LEAGUE_ROUND;
    set(&mut shown, cup, PHASE, day);
    load_day(&mut shown, cup, day);
    shown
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

/// Draws the league phase of European cup `cup`: the league order of its clubs in their pots
/// ([`clubs`]). The foreign clubs of all three cups are chosen with the first cup's draw
/// ([`euro_coeff::allocate`]). The table starts empty and the first match day stands in the
/// cup row.
pub fn draw(state: &mut GameState, rng: &mut Rng, cup: u8) {
    for k in 0..BLOCK {
        set(state, cup, k, 0);
    }
    let chosen = euro_coeff::foreign_clubs(state, cup).len() + german_clubs(state, cup).len();
    if cup == 1 || chosen != CLUBS {
        euro_coeff::allocate(state, rng);
    }
    set(state, cup, SEED, rng.random_range(0, 255) as u8);
    for (j, club) in german_clubs(state, cup).into_iter().enumerate() {
        let strength = strength_byte(state, club);
        set(state, cup, DRAW_STRENGTH + j, strength);
    }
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
/// 19 and 20, 15 and 16 meet 17 and 18, each pair drawn at random; when the draw pairs two
/// clubs of a country and the other pairing of the four clubs has fewer such ties, that one
/// is taken (PRD R21). The first eight wait in the row's slots 16..24 in table order.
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
        unseeded = apart(seeded, unseeded);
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

/// The order of `unseeded` in which fewer of its clubs meet a club of their own country in
/// `seeded`; the given order when the other one is no better.
fn apart(seeded: [u8; 2], unseeded: [u8; 2]) -> [u8; 2] {
    let same = |u: [u8; 2]| {
        (0..2)
            .filter(|&j| country_of(u[j]) == country_of(seeded[j]))
            .count()
    };
    let other = [unseeded[1], unseeded[0]];
    if same(other) < same(unseeded) {
        other
    } else {
        unseeded
    }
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
    // PRD R21: the round of 16 counts for the five-year ranking.
    for &club in &new_row[..2 * DIRECT_PLACES] {
        euro_coeff::round_bonus(state, cup, club);
    }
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

/// A pairing without a kept result in [`DayResults`].
const NO_RESULT: u8 = 0xff;
/// Bytes of [`DayResults`] in a save.
pub(crate) const RESULTS_LEN: usize = 3 * MAX_MATCH_DAYS * PAIRINGS * 2;

/// MOD2026 (PRD R27): the results of the league match days played, by cup row - 1, match day
/// and pairing in the order of [`day_pairings`] (the cup row's, then those played outside
/// it). The game's own state keeps the tables, not the results; these are for the list of a
/// day that is over. They live in [`Runtime::euro_results`], and a mod save carries them
/// after the original format's last byte ([`crate::mod_save`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayResults([[[[u8; 2]; PAIRINGS]; MAX_MATCH_DAYS]; 3]);

impl Default for DayResults {
    fn default() -> Self {
        Self([[[[NO_RESULT; 2]; PAIRINGS]; MAX_MATCH_DAYS]; 3])
    }
}

impl DayResults {
    /// The result of `pair` on match day `day` (0-based) of European cup `cup`, `None` when
    /// none was kept (the day was played before the game kept them).
    pub fn of(&self, state: &GameState, cup: u8, day: u8, pair: [u8; 2]) -> Option<[u8; 2]> {
        if day >= match_days(cup) {
            return None;
        }
        let (row, extra) = day_pairings(state, cup, day);
        let i = row.iter().chain(&extra).position(|p| *p == pair)?;
        let goals = self.0[usize::from(cup) - 1][usize::from(day)][i];
        (goals[0] != NO_RESULT).then_some(goals)
    }

    /// The results as they stand in a save.
    pub(crate) fn bytes(&self) -> &[u8] {
        self.0.as_flattened().as_flattened().as_flattened()
    }

    /// The results of the [`RESULTS_LEN`] bytes of a save.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Self {
        let mut kept = Self::default();
        kept.0
            .as_flattened_mut()
            .as_flattened_mut()
            .as_flattened_mut()
            .copy_from_slice(bytes);
        kept
    }
}

/// MOD2026 (PRD R27): keeps the results of the league match day just played by the cups of
/// `cup_mask` (bit `c` for cup `c`): the cup rows' goals and those of the pairings played
/// outside them ([`Runtime::euro_extra`]). Called after the day's last period, before the
/// rows get the next day.
pub(crate) fn remember_day(state: &GameState, rt: &mut Runtime, cup_mask: u8) {
    if rt.euro_extra_pass || rt.relegation_mode != 0 {
        return;
    }
    for cup in 1..4u8 {
        if cup_mask >> cup & 1 == 0 || !in_league_phase(state, cup) {
            continue;
        }
        let c = usize::from(cup) - 1;
        let goals = &state.cup_results.as_flattened()[cup_row(cup)];
        let kept = &mut rt.euro_results.0[c][usize::from(phase(state, cup))];
        for j in 0..ROW_PAIRINGS {
            kept[j] = [goals[2 * j], goals[2 * j + 1]];
        }
        for j in 0..EXTRA_PAIRINGS {
            kept[ROW_PAIRINGS + j] = rt.euro_extra[c][j].full;
        }
    }
}

/// MOD2026 (PRD R27): a copy of `state` whose table of European cup `cup` holds the match
/// day that was just played. The game enters a day's results after its result screens; the
/// table shown among them comes from this copy.
pub fn with_day_played(state: &GameState, cup: u8) -> Box<GameState> {
    let mut shown = Box::new(state.clone());
    complete_day(&mut shown, cup);
    shown
}

/// MOD2026 (PRD R27): of the cup rows in `rows`, those whose lists and tables a European
/// match day shows: the cups a manager's club is in (its stage is the cup's round, the
/// office's test for a match day of its own). All of `rows` when no manager's club is in
/// one of them, in a game without a league phase and from the relegation days on.
pub fn managers_cups(state: &GameState, rows: Vec<u8>) -> Vec<u8> {
    const RELEGATION_DAY: i32 = 0x13c;
    if !active(state) || state.day_counter >= RELEGATION_DAY {
        return rows;
    }
    let managers = state.active_managers();
    let own = |&cup: &u8| {
        let round = state.event_state[usize::from(cup)];
        cup != 0
            && round != NOT_IN_CUP
            && managers
                .iter()
                .any(|m| m.values_132[usize::from(cup)] == round)
    };
    let kept: Vec<u8> = rows.iter().copied().filter(own).collect();
    if kept.is_empty() { rows } else { kept }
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
        drawn_with(7)
    }

    fn drawn_with(seed: u16) -> (GameState, Rng) {
        let mut s = GameState::program_start();
        for (i, club) in s.clubs.iter_mut().enumerate() {
            club.base_strength = [30 + (i * 7 % 70) as u8; 3];
        }
        s.manager_count = 1;
        s.managers[0].team = 3;
        s.competition_slots = [NO_QUALIFIER; 18];
        s.competition_slots[..4].copy_from_slice(&[0, 1, 2, 3]);
        s.competition_slots[6] = 6;
        s.competition_slots[12..14].copy_from_slice(&[4, 5]);
        let mut rng = Rng::new(seed);
        for cup in 1..4 {
            draw(&mut s, &mut rng, cup);
        }
        (s, rng)
    }

    /// PRD R53: a club of a European cup has half of the league phase's match days at home,
    /// a club of none has none, and so has every club of a game without league phases.
    #[test]
    fn the_league_phase_gives_its_clubs_home_games() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            s.week_competitions[MOD_EURO_LEAGUE_WEEK] |= EURO_DAY;
            // Clubs 0 to 3 play the first cup, 6 the second, 4 and 5 the third.
            for (team, games) in [(0u8, 4u8), (3, 4), (6, 3), (4, 4), (5, 4), (7, 0), (20, 0)] {
                assert_eq!(league_home_games(&s, team), games, "club {team}");
            }
            // The count is the pairings' own: the days on which the club is the first named.
            let listed = (0..match_days(2))
                .filter(|&day| day_pairings(&s, 2, day).0.iter().any(|pair| pair[0] == 6))
                .count();
            assert_eq!(listed, 3);
            s.week_competitions[MOD_EURO_LEAGUE_WEEK] &= !EURO_DAY;
            assert_eq!(league_home_games(&s, 0), 0);
        });
        with_layout(&crate::league_layout::ORIGINAL, || {
            let (mut s, _) = drawn();
            s.week_competitions[MOD_EURO_LEAGUE_WEEK] |= EURO_DAY;
            assert_eq!(league_home_games(&s, 0), 0);
        });
    }

    /// PRD R22: the clubs are cut into pots by strength, and every club meets clubs of every
    /// pot: two of each with eight match days, one of each with six.
    #[test]
    fn every_club_meets_every_pot() {
        with_layout(&MOD2026, || {
            for seed in [3u16, 7, 11] {
                let (s, _) = drawn_with(seed);
                for cup in 1..4u8 {
                    let clubs = clubs(&s, cup);
                    let pot = pot_size(cup);
                    let pots = CLUBS / pot;
                    let strength = |i: usize| pot_strength(&s, cup, clubs[i]);
                    for k in 1..pots {
                        let weakest = (0..pot).map(|i| strength((k - 1) * pot + i)).min();
                        let strongest = (0..pot).map(|i| strength(k * pot + i)).max();
                        assert!(weakest >= strongest, "cup {cup} pot {k}");
                    }
                    let at = |t: u8| clubs.iter().position(|&c| c == t).unwrap() / pot;
                    let mut met = vec![vec![0usize; pots]; CLUBS];
                    for day in 0..match_days(cup) {
                        let (row, extra) = day_pairings(&s, cup, day);
                        for pair in row.iter().chain(&extra) {
                            let (a, b) = (at(pair[0]), at(pair[1]));
                            let index = |t: u8| clubs.iter().position(|&c| c == t).unwrap();
                            met[index(pair[0])][b] += 1;
                            met[index(pair[1])][a] += 1;
                        }
                    }
                    let per_pot = usize::from(match_days(cup)) / pots;
                    assert!(met.iter().all(|m| m == &vec![per_pot; pots]), "cup {cup}");
                }
            }
        });
    }

    /// PRD R21, R22: with the mod's real clubs, whose strongest come from few countries and
    /// share the first pot, the league order still keeps every country apart.
    #[test]
    fn the_mods_clubs_stay_apart_in_their_pots() {
        with_layout(&MOD2026, || {
            let mut mana = crate::newgame::tests::synthetic_mana();
            crate::mod2026::write_mod_clubs(&mut mana).unwrap();
            let mut same_country = 0;
            for seed in 1..120u16 {
                let mut s = GameState::program_start();
                for (club, strength) in s.clubs.iter_mut().zip(&mana.strength) {
                    club.base_strength = *strength;
                }
                // Five strong German clubs in the Champions League.
                for (i, club) in s.clubs[..7].iter_mut().enumerate() {
                    club.base_strength = [99 - 5 * i as u8; 3];
                }
                s.competition_slots = [NO_QUALIFIER; 18];
                s.competition_slots[..5].copy_from_slice(&[0, 1, 2, 3, 4]);
                s.competition_slots[6] = 6;
                s.competition_slots[12..14].copy_from_slice(&[5, 7]);
                let mut rng = Rng::new(seed);
                for cup in 1..4u8 {
                    draw(&mut s, &mut rng, cup);
                    for day in 0..match_days(cup) {
                        let (row, extra) = day_pairings(&s, cup, day);
                        for pair in row.iter().chain(&extra) {
                            if country_of(pair[0]) == country_of(pair[1]) {
                                same_country += 1;
                                println!("seed {seed} cup {cup} day {day}: {pair:?}");
                            }
                        }
                    }
                }
            }
            assert_eq!(same_country, 0);
        });
    }

    /// PRD R22: a German club keeps the pot of the draw when its strength drifts.
    #[test]
    fn a_german_club_keeps_its_pot() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            let before = [1u8, 2, 3].map(|cup| clubs(&s, cup));
            for club in &mut s.clubs[..FIRST_FOREIGN_TEAM as usize] {
                club.base_strength = [30; 3];
            }
            assert_eq!([1u8, 2, 3].map(|cup| clubs(&s, cup)), before);
        });
    }

    #[test]
    fn draw_fills_each_cup_with_the_chosen_clubs() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            assert!(active(&s));
            for cup in 1..4u8 {
                let clubs = clubs(&s, cup);
                let mut ids = clubs.to_vec();
                ids.sort_unstable();
                ids.dedup();
                assert_eq!(ids.len(), CLUBS, "cup {cup}");
                let germans = german_clubs(&s, cup);
                for &t in &clubs {
                    assert!(
                        germans.contains(&t) || euro_coeff::cup_of(&s, t) == cup,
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
            // PRD R24: a save of a game started in the club's own league without the cups'
            // stages gets them when it is loaded, as long as the league phase runs.
            // PRD R34: and a manager is out of the cups his club does not play.
            s.managers[0].values_132 = [0; 5];
            s.event_state[1..4].fill(LEAGUE_ROUND);
            stages_fixup(&mut s);
            assert_eq!(
                s.managers[0].values_132,
                [0, LEAGUE_ROUND, NOT_IN_CUP, NOT_IN_CUP, 0]
            );
            s.managers[0].values_132 = [0, 3, 1, 1, 0];
            set(&mut s, 1, PHASE, PHASE_PLAYOFF);
            stages_fixup(&mut s);
            assert_eq!(s.managers[0].values_132, [0, 3, NOT_IN_CUP, NOT_IN_CUP, 0]);

            // PRD R34: the log of a first season in the 3. Liga loses a league phase it
            // never played; any other entry stays.
            s.logged_rounds = 2;
            s.managers[0].round_log[0] = [55, 2, 1, 0x19];
            s.managers[0].round_log[1] = [50, 2, 1, 0x19];
            s.managers[1].round_log[0] = [5, 0, 1, 0x19];
            s.managers[2].round_log[0] = [55, 2, 1, 0x19];
            first_season_log_fixup(&mut s);
            assert_eq!(s.managers[0].round_log[0], [55, 2, 1, 0]);
            assert_eq!(s.managers[0].round_log[1], [50, 2, 1, 0x19]);
            assert_eq!(s.managers[1].round_log[0], [5, 0, 1, 0x19]);
            // Not an active manager.
            assert_eq!(s.managers[2].round_log[0], [55, 2, 1, 0x19]);
            s.managers[0].round_log[0] = [55, 2, 1, 0x1a];
            s.managers[0].values_13a[1] = 0;
            first_season_log_fixup(&mut s);
            assert_eq!(s.managers[0].round_log[0], [55, 2, 1, 0x1a]);
            s.managers[0].round_log[0] = [55, 2, 1, 0x19];
            s.managers[0].values_13a[1] = 1;
            first_season_log_fixup(&mut s);
            assert_eq!(s.managers[0].round_log[0], [55, 2, 1, 0x19]);
        });
    }

    /// PRD R21: no two clubs of a country meet in a league phase, whatever the draw.
    #[test]
    fn the_league_phase_keeps_countries_apart() {
        with_layout(&MOD2026, || {
            for seed in 1..80u16 {
                let (s, _) = drawn_with(seed);
                for cup in 1..4u8 {
                    for day in 0..match_days(cup) {
                        let (row, extra) = day_pairings(&s, cup, day);
                        for pair in row.iter().chain(&extra) {
                            assert_ne!(
                                country_of(pair[0]),
                                country_of(pair[1]),
                                "seed {seed} cup {cup} day {day}: {pair:?}"
                            );
                        }
                    }
                }
            }
        });
    }

    /// PRD R21: the list of another match day comes from a copy; the game's state stays.
    #[test]
    fn another_day_is_shown_from_a_copy() {
        with_layout(&MOD2026, || {
            let (s, _) = drawn();
            let before = s.clone();
            for cup in 1..4u8 {
                for day in 0..match_days(cup) {
                    let shown = with_day(&s, cup, day);
                    assert_eq!(phase(&shown, cup), day);
                    assert_eq!(day_pairings(&shown, cup, day), day_pairings(&s, cup, day));
                    let cells = crate::matchsim::CUP_ROW_CELLS;
                    let (listed, _) = day_pairings(&s, cup, day);
                    let row = &row(&shown, cup)[..cells.min(2 * listed.len())];
                    assert_eq!(row, listed.as_flattened(), "cup {cup} day {day}");
                }
            }
            assert!(s == before);
            assert_eq!(day_week(1, 0), Some(MOD_EURO_LEAGUE_WEEK as u16));
            assert_eq!(day_week(3, 7), Some(MOD_EURO_LEAGUE_WEEKS[7] as u16));
            assert_eq!(day_week(1, 8), None);
            // The Conference League starts on the third day.
            assert_eq!(day_week(2, 0), Some(MOD_EURO_LEAGUE_WEEKS[2] as u16));
            assert_eq!(day_week(2, 5), Some(MOD_EURO_LEAGUE_WEEKS[7] as u16));
            assert_eq!(day_week(2, 6), None);
            // A day's bits name its cups.
            for cup in 1..4u8 {
                for day in 0..match_days(cup) {
                    let week = usize::from(day_week(cup, day).unwrap());
                    assert_ne!(s.week_competitions[week] & (0x08 << cup), 0, "{cup} {day}");
                }
            }
        });
    }

    /// PRD R27: a league match day's results are kept when it is over, per cup and day, the
    /// pairings outside the cup row among them; a mod save carries them after its last byte.
    #[test]
    fn a_played_day_keeps_its_results() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            let mut rt = Runtime::default();
            set(&mut s, 1, PHASE, 2);
            load_day(&mut s, 1, 2);
            let (listed, extra) = day_pairings(&s, 1, 2);
            for j in 0..ROW_PAIRINGS {
                let goals = &mut s.cup_results.as_flattened_mut()[cup_row(1)];
                goals[2 * j] = j as u8;
                goals[2 * j + 1] = 9;
            }
            for (j, pair) in extra.iter().enumerate() {
                rt.euro_extra[0][j] = ExtraResult {
                    pair: *pair,
                    half: [1, 0],
                    full: [4, j as u8],
                };
            }
            // The pass of the pairings outside the rows keeps nothing.
            rt.euro_extra_pass = true;
            remember_day(&s, &mut rt, 0x02);
            assert_eq!(rt.euro_results, DayResults::default());
            rt.euro_extra_pass = false;
            remember_day(&s, &mut rt, 0x02);
            for (j, pair) in listed.iter().enumerate() {
                assert_eq!(rt.euro_results.of(&s, 1, 2, *pair), Some([j as u8, 9]));
            }
            for (j, pair) in extra.iter().enumerate() {
                assert_eq!(rt.euro_results.of(&s, 1, 2, *pair), Some([4, j as u8]));
            }
            // Another day, another cup and a pairing the day does not have: nothing.
            let first = |cup, day| day_pairings(&s, cup, day).0[0];
            assert_eq!(rt.euro_results.of(&s, 1, 1, first(1, 1)), None);
            assert_eq!(rt.euro_results.of(&s, 3, 2, first(3, 2)), None);
            let swapped = [listed[0][1], listed[0][0]];
            assert_eq!(rt.euro_results.of(&s, 1, 2, swapped), None);
            assert_eq!(rt.euro_results.of(&s, 1, 8, listed[0]), None);

            // The results survive their way through a save.
            let bytes = rt.euro_results.bytes().to_vec();
            assert_eq!(bytes.len(), RESULTS_LEN);
            assert_eq!(DayResults::from_bytes(&bytes), rt.euro_results);
        });
    }

    /// PRD R27: the table shown after a league match day has the day in it; the game's own
    /// table gets it afterwards.
    #[test]
    fn the_table_after_a_day_comes_from_a_copy() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            let home = row(&s, 1)[0];
            s.cup_results.as_flattened_mut()[cup_row(1)][0] = 3;
            let before = s.clone();
            let shown = with_day_played(&s, 1);
            assert!(s == before);
            assert_eq!(phase(&shown, 1), 1);
            let t = table(&shown, 1);
            assert_eq!((t[0].club, t[0].played, t[0].points), (home, 1, 3));
            assert_eq!(table(&s, 1)[0].points, 0);
        });
    }

    /// PRD R27: a European match day shows the cups of the managers' clubs, all of the day's
    /// cups when none of them is in one.
    #[test]
    fn a_match_day_shows_the_managers_cups() {
        with_layout(&MOD2026, || {
            let (mut s, _) = drawn();
            s.event_state[1..4].fill(LEAGUE_ROUND);
            // Club 3 plays the Champions League.
            assert_eq!(
                s.managers[0].values_132[1..4],
                [LEAGUE_ROUND, NOT_IN_CUP, NOT_IN_CUP]
            );
            assert_eq!(managers_cups(&s, vec![1, 3]), [1]);
            assert_eq!(managers_cups(&s, vec![2, 3]), [2, 3]);
            assert_eq!(managers_cups(&s, vec![0]), [0]);
            // A second manager's club plays the Europa League.
            s.manager_count = 2;
            s.managers[1].team = 4;
            s.managers[1].values_132[3] = LEAGUE_ROUND;
            assert_eq!(managers_cups(&s, vec![1, 2, 3]), [1, 3]);
            // Out of the cup: its round has moved on.
            s.event_state[1] = ROUND_OF_16;
            assert_eq!(managers_cups(&s, vec![1, 2, 3]), [3]);
            // The relegation days use the rows for their own matches.
            s.day_counter = 0x13c;
            assert_eq!(managers_cups(&s, vec![1, 2, 3]), [1, 2, 3]);
        });
        with_layout(&crate::league_layout::ORIGINAL, || {
            let s = GameState::program_start();
            assert_eq!(managers_cups(&s, vec![1, 2, 3]), [1, 2, 3]);
        });
    }

    /// PRD R21: the play-off draw takes the pairing with fewer ties inside a country.
    #[test]
    fn the_playoff_draw_keeps_countries_apart() {
        // Clubs 0 and 1 are German, 64 is English.
        assert_eq!(apart([0, 64], [1, 65]), [65, 1]);
        assert_eq!(apart([0, 64], [65, 1]), [65, 1]);
        // Both orders have a German tie: the drawn one stays.
        assert_eq!(apart([0, 1], [2, 64]), [2, 64]);
        assert_eq!(apart([64, 109], [154, 199]), [154, 199]);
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
            // A save of the play-offs loads: the empty cells of the row are no bad clubs, but
            // only in a European cup's row.
            let loads = |s: &GameState| {
                // The managers of this test hold foreign clubs, which no save has.
                let mut saved = s.clone();
                saved.managers[0].team = 3;
                saved.managers[1].team = 4;
                saved.check_saved_indices()
            };
            loads(&s).unwrap();
            let mut bad = s.clone();
            bad.cup_pairings[0][0] = NO_CLUB;
            assert!(matches!(
                loads(&bad),
                Err(crate::state::StateError::SavedIndex {
                    field: "cup_pairings",
                    index: 0
                })
            ));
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
            loads(&s).unwrap();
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

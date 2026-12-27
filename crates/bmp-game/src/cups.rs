//! Cup competitions of `BMMAIN.EXE` (`docs/re/logic/cups.md`): the DFB-Pokal (cup row 0),
//! the three European cups (rows 1..3), the relegation play-off and the promotion,
//! relegation and league shuffle of the season rollover.
//!
//! * Data model and helpers (§0, §2): [`team_is_euro_qualified`], [`cup_clear_match_goals`],
//!   [`cup_amateur_home_swap`], [`cup_tie_winner`]; `league_tier_of_team` 27c2:1bb5 is
//!   [`Runtime::league_of_club`].
//! * First-round draw (§3): [`cup_draw_first_round`], [`euro_cup_qualifiers_build`], and the
//!   decision part of the draw screen, [`cup_draw_screen_open`].
//! * Match-day processing (§4): [`cup_check_ties_extra_time`], [`cup_round_complete`],
//!   [`cup_draw_next_round`].
//! * Relegation play-off (§8): [`matchday_relegation_match`]; with the Mod 2026 layout also
//!   [`matchday_second_relegation_match`].
//! * Season rollover (§9.1, §9.2): [`season_promotion_relegation`], [`league_shuffle_teams`];
//!   the fixtures (§9.3) are [`crate::league::fixtures_build_round_pairings`].
//!
//! The match engine reaches §4 through [`MatchHooks`]; its implementer forwards the two cup
//! methods here:
//!
//! ```ignore
//! fn cup_check_ties_extra_time(&mut self, state, rt, rng, cup_mask, count, shootout) -> bool {
//!     cups::cup_check_ties_extra_time(state, rt, rng, self, cup_mask, count, shootout)
//! }
//! fn cup_round_complete(&mut self, state, rt, rng, euro) {
//!     cups::cup_round_complete(state, rt, rng, euro, &mut self.draw_screens)
//! }
//! ```
//!
//! Whether a draw is shown changes the logic (the amateur home rule of
//! [`cup_draw_next_round`]), and for most rounds the original asks the players first. The
//! draws therefore take a [`CupDrawUi`]: its [`CupDrawUi::ask`] receives the cup row and
//! answers the dialog "MÖCHTEN SIE DEM UNÜBERTROFFENEM SCHAUSPIEL ... AUSLOSUNG BEIWOHNEN ?"
//! (false under automatic play, DS:05d4); a plain `FnMut(u8) -> bool` is such a hook. Its other
//! methods are the screens (§5, §7), called where the original calls them and no-ops by
//! default; they draw no random numbers. The copy-protection check of the draw screen is
//! taken as passed, so it draws no random number either (cups.md §1).
//!
//! Call order at a season change (`season_main_loop`, #31): play-off, then
//! [`season_promotion_relegation`], [`league_shuffle_teams`], [`euro_cup_qualifiers_build`];
//! at the season start [`cup_clear_match_goals`], [`cup_draw_first_round`] `(c, false)` for
//! c = 0..=3, then `(c, true)` for c = 1..=3. A new game (#30) runs the shuffle, the
//! qualifiers, the goal clearing and the draws `(c, false)` for c = 1..=3, and later
//! `(0, false)` and `(c, true)` for c = 1..=3 (§9.4).

use crate::euro_league;
use crate::league_layout::{MOD_DFB_FIRST_ROUND_WEEK, MOD_EURO_FREE_WEEK};
use crate::league_layout::{is_mod2026, layout};
use crate::ledger::Text;
use crate::matchsim::{CUP_ROW_CELLS, MatchHooks, cup_row, match_penalty_shootout, matchday_play};
use crate::rng::Rng;
use crate::runtime::Runtime;
use crate::state::{CLUB_COUNT, GERMAN_CLUBS, GameState, MANAGER_SLOTS};

/// The balance a manager restarts with after relegation from the lowest tier
/// (`season.rs` reports it as "Sie beginnen neu mit 500.000 DM.").
pub const RESTART_BALANCE: i32 = 500_000;

/// DS:07d6: clubs left after each cup round, i.e. the pairings played in round `idx >= 1`.
pub const CUP_ROUND_PAIRINGS: [u8; 6] = [32, 16, 8, 4, 2, 1];
/// [`crate::state::Manager::values_132`] stage of a manager whose club is not in the cup.
pub const NOT_IN_CUP: u8 = 0x1e;
/// [`cup_tie_winner`] result of a tie still level after both legs.
pub const TIE_LEVEL: u8 = 0x1e;
/// Free entry of [`GameState::competition_slots`].
pub const NO_QUALIFIER: u8 = 0x80;
/// First foreign club id; lower ids are German.
pub const FIRST_FOREIGN_TEAM: u8 = GERMAN_CLUBS as u8;
/// Highest foreign club id of the European draws (0xc7).
const LAST_FOREIGN_TEAM: u8 = (CLUB_COUNT - 1) as u8;
/// MOD2026: the foreign clubs each European cup draws its first round from (PRD R16), first
/// and last club id by cup row 1..=3: the Champions League, the Conference League and the
/// Europa League. The slots follow the order of `docs/mod2026/data/foreign.json`.
pub const MOD_EURO_FIELDS: [(u8, u8); 3] = [(64, 108), (154, 199), (109, 153)];
/// DS:226d: UEFA-Cup places of the Bundesliga table.
const UEFA_PLACES: u8 = 4;
/// MOD2026: the German clubs a Champions League draw takes at most (PRD R19). The sixth cell
/// of the row stays free: the first-round draw reads a row up to its first free cell, and a
/// headline of the newspaper reads that cell as a selector.
const MOD_CHAMPIONS_LEAGUE_CLUBS: usize = 5;
/// Added to the home goals of a tie that went to a penalty shoot-out
/// ([`crate::matchsim::match_penalty_shootout`]).
const SHOOTOUT_MARK: u8 = 0x14;
/// Round counter of a cup's final.
const FINAL_ROUND: u8 = 5;
/// [`GameState::week_competitions`] of a day of the European cups.
const EURO_DAY: u8 = 0x70;
/// Last day of the season on which a level European tie goes by away goals.
const PLAYOFF_DAY: i32 = 315;
/// Index of DS:0608 ("show the DFB-Pokal draw") in [`GameState::options`]; DS:0609 (European
/// draws) follows.
pub(crate) const SHOW_DRAW_OPTION: usize = 10;

/// Pairings played in cup round `round` (DS:07d6).
pub(crate) fn round_pairings(round: u8) -> u8 {
    *CUP_ROUND_PAIRINGS
        .get(usize::from(round))
        .unwrap_or_else(|| panic!("cup round {round} outside DS:07d6"))
}

/// Slots played in cup round `round`: two per pairing, at most the [`CUP_ROW_CELLS`] of one row.
// DEVIATION: round 0, which the game only holds at program start and inside
// `cup_draw_first_round`, gives 64 slots in the original, so a corrupt save with it on a cup
// day plays and completes ties past the 32-slot rows of the cup tables (`state.md` §1.1).
pub(crate) fn round_slots(round: u8) -> u8 {
    (round_pairings(round) << 1).min(CUP_ROW_CELLS as u8)
}

/// The 32 draw slots of cup row `cup`.
fn slots(state: &GameState, cup: u8) -> &[u8] {
    &state.cup_pairings.as_flattened()[cup_row(cup)]
}

fn slots_mut(state: &mut GameState, cup: u8) -> &mut [u8] {
    &mut state.cup_pairings.as_flattened_mut()[cup_row(cup)]
}

/// The 32 match goals of cup row `cup`.
fn goals(state: &GameState, cup: u8) -> &[u8] {
    &state.cup_results.as_flattened()[cup_row(cup)]
}

fn goals_mut(state: &mut GameState, cup: u8) -> &mut [u8] {
    &mut state.cup_results.as_flattened_mut()[cup_row(cup)]
}

/// Range of European cup `cup` in [`GameState::cup_first_leg_goals`]; row 0 (FAR:21c2) is not
/// saved and never used.
fn first_leg_range(cup: u8) -> std::ops::Range<usize> {
    assert!(cup >= 1, "the DFB-Pokal has no first legs");
    cup_row(cup - 1)
}

/// Whether `team` is among the first [`Runtime::euro_qualified_count`] entries of
/// [`GameState::euro_qualified_list`].
///
/// Origin: BMMAIN.EXE 27c2:11e7 (team_is_euro_qualified)
pub fn team_is_euro_qualified(state: &GameState, rt: &Runtime, team: u8) -> bool {
    state
        .euro_qualified_list
        .iter()
        .take(usize::from(rt.euro_qualified_count))
        .any(|&t| t == team)
}

/// Clears the match goals of all four cup rows.
///
/// Origin: BMMAIN.EXE 27c2:1b6d (cup_clear_match_goals)
pub fn cup_clear_match_goals(state: &mut GameState) {
    state.cup_results = [[0; 2]; 64];
}

/// DFB-Pokal home rule: an amateur club `team_s` drawn into the odd (away) slot `s` against
/// the professional club `team_prev` of slot `s - 1` swaps to home, until the semi-final
/// round counter is reached. The checks run in the original's order, so `team_prev` of
/// slot 0 never matters.
///
/// Origin: BMMAIN.EXE 27c2:1187 (cup_amateur_home_swap)
pub fn cup_amateur_home_swap(
    state: &mut GameState,
    rt: &Runtime,
    team_s: u8,
    team_prev: u8,
    s: u8,
) {
    if rt.league_of_club(team_s) != 4
        || rt.league_of_club(team_prev) >= 4
        || state.event_state[0] >= 4
        || s & 1 == 0
    {
        return;
    }
    slots_mut(state, 0).swap(usize::from(s) - 1, usize::from(s));
}

/// [`cup_amateur_home_swap`] over the first `n` DFB-Pokal slots, reading each slot as the
/// previous swap left it.
fn amateur_home_swaps(state: &mut GameState, rt: &Runtime, n: u8) {
    for s in 0..n {
        let row = slots(state, 0);
        let i = usize::from(s);
        // Slot 0 reads FAR:76c9, the byte before the table; the rule ignores it.
        let prev = if i == 0 { 0 } else { row[i - 1] };
        cup_amateur_home_swap(state, rt, row[i], prev, s);
    }
}

/// Decides a two-legged tie of cup row `cup >= 1` after the return leg; `slot` is even and
/// its club played the first leg away. Returns 1 when the club of `slot + 1` goes through,
/// 0 when the club of `slot` does, [`TIE_LEVEL`] when the tie is level. Aggregate goals
/// decide, then away goals, except after day 315 (the relegation play-off), where any level
/// aggregate is [`TIE_LEVEL`]. The return-leg goals of `slot` lose their extra-time and
/// penalty markers; the sums are 16-bit, as in the original.
///
/// MOD2026 (PRD R19): a mod game has no away goals rule, so every level aggregate is
/// [`TIE_LEVEL`], and after a penalty shoot-out its score alone decides. (The original adds
/// the shoot-out's score to the first leg's goals, which lets the club that lost the
/// shoot-out go through when the two clubs scored differently in the first leg.)
///
/// Origin: BMMAIN.EXE 27c2:15e8 (cup_tie_winner)
pub fn cup_tie_winner(state: &GameState, cup: u8, slot: u8) -> u8 {
    let s = usize::from(slot);
    let goals = goals(state, cup);
    let first = &state.cup_first_leg_goals[first_leg_range(cup)];
    if is_mod2026() {
        if goals[s] >= SHOOTOUT_MARK {
            return u8::from(goals[s + 1] > goals[s] - SHOOTOUT_MARK);
        }
        let home = u16::from(first[s]) + u16::from(goals[s] % 10);
        let away = u16::from(first[s + 1]) + u16::from(goals[s + 1]);
        return match away.cmp(&home) {
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal => TIE_LEVEL,
            std::cmp::Ordering::Less => 0,
        };
    }
    let mut e = goals[s];
    while e > 9 {
        e -= 10;
    }
    let e = u16::from(e);
    let a = u16::from(first[s]);
    let b = u16::from(goals[s + 1]);
    let d = u16::from(first[s + 1]);
    if state.day_counter > PLAYOFF_DAY && b.wrapping_add(d).wrapping_sub(a) == e {
        return TIE_LEVEL;
    }
    if (d + b) as i16 > (a + e) as i16 {
        return 1;
    }
    let level = b.wrapping_add(d).wrapping_sub(e) == a;
    if level && a < b {
        return 1;
    }
    if level && a == b {
        return TIE_LEVEL;
    }
    0
}

/// The screens of the cup draws (cups.md §5) and of a won cup final (§7). The logic calls them
/// where the original does; none of them may touch the random generator.
pub trait CupDrawUi {
    /// The office background with the cup name and the question "An Alle: MÖCHTEN SIE DEM
    /// UNÜBERTROFFENEM SCHAUSPIEL EINER DFB-POKAL-/EUROPA-POKAL- AUSLOSUNG BEIWOHNEN ?" of cup
    /// row `cup`'s draw. On "yes" the draw board is shown; on "no" (and under automatic play)
    /// the screen is cleared (`cup_draw_screen_close` with FAR:57c8 = 0).
    ///
    /// Origin: BMMAIN.EXE 27c2:0006 (cup_draw_screen_open), the screen
    fn ask(&mut self, cup: u8) -> bool;

    /// The club `team` drawn into slot `slot` of a shown draw (`state.event_state[cup]` is the
    /// round being drawn).
    ///
    /// Origin: BMMAIN.EXE 27c2:0378 (cup_draw_animate_slot)
    fn animate_slot(&mut self, _state: &GameState, _cup: u8, _slot: u8, _team: u8) {}

    /// The end of a shown draw: "TASTE DRÜCKEN" when the board was shown, then the new
    /// pairings (`screen_cup_matches`, which overwrites the date globals).
    ///
    /// Origin: BMMAIN.EXE 27c2:089a (cup_draw_screen_close)
    fn close(&mut self, _state: &mut GameState, _cup: u8) {}

    /// Manager `m`'s club won the final of competition `comp` (1 = DFB-Pokal, 2..4 = European
    /// cups 1..3).
    ///
    /// Origin: BMMAIN.EXE 27c2:274d (screen_title_winner)
    fn title_winner(&mut self, _state: &GameState, _m: u8, _comp: u8) {}
}

impl<F: FnMut(u8) -> bool> CupDrawUi for F {
    fn ask(&mut self, cup: u8) -> bool {
        self(cup)
    }
}

/// Whether the draw of cup row `cup` is shown (FAR:57c8): never when the settings switch it
/// off (DS:0608 for the DFB-Pokal, DS:0609 for the European cups), always for the DFB-Pokal
/// final draw, otherwise as the players answer `ask(cup)`.
///
/// MOD2026 (PRD R48): the European finals have nothing to draw either, so their pairing is
/// shown like the DFB-Pokal final's.
///
/// Origin: BMMAIN.EXE 27c2:0006 (cup_draw_screen_open), without the screen
pub fn cup_draw_screen_open(state: &GameState, cup: u8, ui: &mut dyn CupDrawUi) -> bool {
    if state.options[SHOW_DRAW_OPTION + usize::from(cup != 0)] == 0 {
        return false;
    }
    let teams = round_pairings(state.event_state[usize::from(cup)]);
    if (cup == 0 || is_mod2026()) && teams < 4 {
        return true;
    }
    ui.ask(cup)
}

/// Draws the first round of cup row `cup`, or with `redisplay` only shows an existing
/// European draw (the screen opens, nothing is drawn).
///
/// DFB-Pokal: every human manager's club gets a distinct random slot `random_range(0, 31)`,
/// every other slot a league club `random_range(0, last)` (DS:2277, 57 in the original)
/// re-drawn until it is in no earlier slot and no manager's club; then the amateur home rule.
/// European cups: every slot gets a foreign club `random_range(64, 199)` re-drawn until it is
/// in no earlier slot of this cup, no slot of the other European cups (which may still hold
/// last season's draw) and no manager's club; then each German qualifier replaces the foreign
/// club of slot `random_range(1, 31)`, re-drawn while that slot holds a German club. Managers
/// whose club takes part get stage 1.
///
/// MOD2026: a European cup draws its foreign clubs from its own field ([`MOD_EURO_FIELDS`]).
/// The DFB-Pokal draw keeps the original's draws on `rng` (and drops them) and then
/// draws the mod's first round of all 64 German clubs from a copy of it
/// ([`mod_dfb_pokal_field`]): its 32 ties are stored with [`mod_dfb_store_field`], the first
/// 16 also in the cup row, and the round counter stays 0 (32 pairings, DS:07d6[0]); every
/// manager's stage is 0. A shown draw fills the board twice, 16 ties each.
///
/// Origin: BMMAIN.EXE 27c2:09e0 (cup_draw_first_round)
pub fn cup_draw_first_round(
    state: &mut GameState,
    rt: &Runtime,
    rng: &mut Rng,
    cup: u8,
    redisplay: bool,
    ui: &mut dyn CupDrawUi,
) {
    let c = usize::from(cup);
    let mut shown = false;
    state.event_state[c] = 0;
    // MOD2026 (PRD R20): a European cup starts with its league phase; the draw is the table's
    // clubs and the first match day.
    if cup != 0 && !redisplay && rt.mod2026 && euro_league::active(state) {
        euro_league::draw(state, rng, cup);
        state.event_state[c] = 1;
        return;
    }
    if cup == 0 || redisplay {
        shown = cup_draw_screen_open(state, cup, ui);
    }
    // MOD2026: the DFB-Pokal field is the mod's; the original's draw only runs for its numbers.
    let mod_dfb = cup == 0 && rt.mod2026 && !redisplay;
    let mod_rng = *rng;
    if cup == 0 || !redisplay {
        let euro = cup != 0;
        let (lo, hi) = if euro && rt.mod2026 {
            // MOD2026: every European cup has its own field of foreign clubs.
            MOD_EURO_FIELDS[c - 1]
        } else if euro {
            (FIRST_FOREIGN_TEAM, LAST_FOREIGN_TEAM)
        } else {
            // DS:2277: the last club of the lowest league tier.
            (0, rt.tier_club_ranges[2][1])
        };
        // MOD2026: the fields do not overlap, so only the cup's own row is compared; a save
        // from before the fields may still hold clubs of this field in another cup's row.
        let compared = if euro && rt.mod2026 {
            cup..cup + 1
        } else if euro {
            1..4
        } else {
            0..1
        };
        if cup == 1 {
            state.cup_first_leg_goals = [0; 96];
        }
        let managers = state.active_managers().len();
        for m in &mut state.managers[..managers] {
            m.values_132[c] = NOT_IN_CUP;
        }
        let mut human_slot = [0u8; MANAGER_SLOTS];
        if cup == 0 {
            for m in 0..managers {
                loop {
                    human_slot[m] = rng.random_range(0, 31) as u8;
                    if !human_slot[..m].contains(&human_slot[m]) {
                        break;
                    }
                }
                let manager = &mut state.managers[m];
                manager.values_132[0] = 1;
                let team = manager.team;
                slots_mut(state, 0)[usize::from(human_slot[m])] = team;
            }
        }
        for i in 0..CUP_ROW_CELLS as u8 {
            // A human manager's slot keeps its club but is animated like the others.
            let human = cup == 0 && human_slot[..managers].contains(&i);
            if !human {
                loop {
                    let t = rng.random_range(lo.into(), hi.into()) as u8;
                    slots_mut(state, cup)[usize::from(i)] = t;
                    let drawn = compared.clone().any(|j| {
                        let lim = if j == cup {
                            usize::from(i)
                        } else {
                            CUP_ROW_CELLS
                        };
                        slots(state, j)[..lim].contains(&t)
                    });
                    let managed = state.active_managers().iter().any(|m| m.team == t);
                    if !drawn && !managed {
                        break;
                    }
                }
            }
            if cup == 0 && shown && !mod_dfb {
                let team = slots(state, 0)[usize::from(i)];
                ui.animate_slot(state, 0, i, team);
            }
        }
        if mod_dfb {
            let field = mod_dfb_pokal_field(rt, &mut { mod_rng });
            mod_dfb_store_field(state, &field);
            mod_dfb_load_half(state, &field, MOD_DFB_FIRST_HALF);
            for m in &mut state.managers[..managers] {
                m.values_132[0] = 0;
            }
            // A mod save from before the 64-club cup lacks the first round's week.
            let week = &mut state.week_competitions[MOD_DFB_FIRST_ROUND_WEEK];
            if *week == 0 {
                *week = 0x08;
            }
            if shown {
                for (i, &team) in field.iter().enumerate() {
                    ui.animate_slot(state, 0, i as u8, team);
                }
            }
        } else if cup == 0 {
            amateur_home_swaps(state, rt, CUP_ROW_CELLS as u8);
        }
        if cup != 0 {
            state.euro_second_leg_pending[c - 1] = 0;
            // The original runs on into the next row until it meets 0x80; a row is never full.
            let qualifiers: Vec<u8> = state.competition_slots[(c - 1) * 6..]
                .iter()
                .copied()
                .take_while(|&t| t != NO_QUALIFIER)
                .collect();
            for team in qualifiers {
                let s = loop {
                    let s = rng.random_range(1, 31) as usize;
                    if slots(state, cup)[s] >= FIRST_FOREIGN_TEAM {
                        break s;
                    }
                };
                slots_mut(state, cup)[s] = team;
                for m in &mut state.managers[..managers] {
                    if m.team == team {
                        m.values_132[c] = 1;
                    }
                }
            }
        }
    }
    if cup != 0 && shown {
        for i in 0..CUP_ROW_CELLS as u8 {
            let team = slots(state, cup)[usize::from(i)];
            ui.animate_slot(state, cup, i, team);
        }
    }
    // MOD2026: the mod's first round has 32 pairings (DS:07d6[0]).
    state.event_state[c] = if mod_dfb { 0 } else { 1 };
    if shown {
        ui.close(state, cup);
    }
}

/// MOD2026: shuffles `v` with `random_range` draws (Fisher-Yates from the back).
pub(crate) fn shuffle(v: &mut [u8], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = rng.random_range(0, i as i16) as usize;
        v.swap(i, j);
    }
}

/// MOD2026: the clubs of the mod's DFB-Pokal first round: all German clubs.
pub const MOD_DFB_FIELD: usize = GERMAN_CLUBS;
/// MOD2026: [`Runtime::dfb_first_round_half`] of the first and the second 16 ties.
pub const MOD_DFB_FIRST_HALF: u8 = 1;
pub const MOD_DFB_SECOND_HALF: u8 = 2;
/// MOD2026: the `to` of a [`DfbRow`] taken after the half's match day.
pub const MOD_DFB_FINAL: u8 = 0xff;

/// MOD2026: the DFB-Pokal row of a half of the 64-club first round at the end of a period:
/// the period's last minute, the pairings and the goals.
pub type DfbRow = (u8, [u8; CUP_ROW_CELLS], [u8; CUP_ROW_CELLS]);

/// MOD2026: the DFB-Pokal row as a [`DfbRow`] after minute `to`.
pub fn mod_dfb_row(state: &GameState, to: u8) -> DfbRow {
    let mut row = (to, [0; CUP_ROW_CELLS], [0; CUP_ROW_CELLS]);
    row.1.copy_from_slice(slots(state, 0));
    row.2.copy_from_slice(goals(state, 0));
    row
}

/// MOD2026: puts a [`DfbRow`]'s pairings and goals into the DFB-Pokal row.
pub fn mod_dfb_put_row(state: &mut GameState, row: &DfbRow) {
    slots_mut(state, 0).copy_from_slice(&row.1);
    goals_mut(state, 0).copy_from_slice(&row.2);
}

/// MOD2026: the level of a first-round club for the order of the ties: 1 Bundesliga,
/// 2 2. Bundesliga, 4 the lower clubs (the cup list's tiers).
fn mod_dfb_level(rt: &Runtime, team: u8) -> u8 {
    let within =
        |tier: usize| (rt.tier_club_ranges[tier][0]..=rt.tier_club_ranges[tier][1]).contains(&team);
    if within(0) {
        1
    } else if within(1) {
        2
    } else {
        4
    }
}

/// MOD2026: orders the first round's ties like the cup list's groups (Bundesliga against
/// Bundesliga first, the lower clubs among themselves last), keeping the order within a group,
/// so the two pages of 16 ties read as one list.
pub fn mod_dfb_sort_field(rt: &Runtime, field: &mut [u8; MOD_DFB_FIELD]) {
    let mut ties: Vec<[u8; 2]> = field.chunks(2).map(|t| [t[0], t[1]]).collect();
    ties.sort_by_key(|t| {
        let (a, b) = (mod_dfb_level(rt, t[0]), mod_dfb_level(rt, t[1]));
        (a.min(b), a.max(b))
    });
    for (k, t) in ties.iter().enumerate() {
        field[2 * k..2 * k + 2].copy_from_slice(t);
    }
}

/// MOD2026: true when a human manager's club plays in half `half` of the field.
pub fn mod_dfb_half_has_human(state: &GameState, field: &[u8; MOD_DFB_FIELD], half: u8) -> bool {
    let from = usize::from(half - 1) * CUP_ROW_CELLS;
    let cells = &field[from..from + CUP_ROW_CELLS];
    state
        .active_managers()
        .iter()
        .any(|m| cells.contains(&m.team))
}

/// MOD2026: on a result screen of the second half played, after minute `minute`: the page of
/// the half played first and its row as it stood at the same minute. Once the second half is
/// decided (after 90 minutes without a level tie, or after 120) the first one's final row.
pub fn mod_dfb_first_played_row(
    state: &GameState,
    rt: &Runtime,
    minute: u8,
) -> Option<(u8, DfbRow)> {
    if rt.dfb_first_round_half != MOD_DFB_SECOND_HALF {
        return None;
    }
    let periods = &rt.dfb_first_half_periods;
    let last = periods.iter().find(|p| p.0 == MOD_DFB_FINAL)?;
    let g = goals(state, 0);
    let level = (0..CUP_ROW_CELLS / 2).any(|k| g[2 * k] == g[2 * k + 1]);
    let decided = minute >= 120 || (minute >= 90 && !level);
    let row = if decided {
        last
    } else {
        periods.iter().find(|p| p.0 == minute).unwrap_or(last)
    };
    Some((rt.dfb_first_played_half, *row))
}

/// MOD2026: the 64 slots of the mod's DFB-Pokal first round, like the real one: all German
/// clubs, the 18 Bundesliga and 18 2. Bundesliga clubs against the 20 3. Liga clubs and the 8
/// pool clubs (the amateurs). Each Bundesliga club meets a lower club, the remaining lower
/// clubs meet 2. Bundesliga clubs and the 2. Bundesliga clubs left over meet each other; the
/// lower club plays at home (the even slot). The clubs of a level are paired at random and
/// the ties come in random order within the groups of [`mod_dfb_sort_field`]. Not part of the
/// original, whose cup has 32 clubs.
pub fn mod_dfb_pokal_field(rt: &Runtime, rng: &mut Rng) -> [u8; MOD_DFB_FIELD] {
    let range = |tier: usize| rt.tier_club_ranges[tier][0]..=rt.tier_club_ranges[tier][1];
    let mut top: Vec<u8> = range(0).collect();
    let mut second: Vec<u8> = range(1).collect();
    let mut lower: Vec<u8> = (rt.tier_club_ranges[2][0]..MOD_DFB_FIELD as u8).collect();
    shuffle(&mut top, rng);
    shuffle(&mut second, rng);
    shuffle(&mut lower, rng);
    let mut ties: Vec<[u8; 2]> = Vec::with_capacity(MOD_DFB_FIELD / 2);
    let (mut lower, mut pros) = (lower.into_iter(), top.into_iter().chain(second));
    loop {
        match (lower.next(), pros.next()) {
            (Some(home), Some(away)) => ties.push([home, away]),
            (Some(a), None) => ties.push([a, lower.next().expect("an even field")]),
            (None, Some(a)) => ties.push([a, pros.next().expect("an even field")]),
            (None, None) => break,
        }
    }
    let mut order: Vec<u8> = (0..ties.len() as u8).collect();
    shuffle(&mut order, rng);
    let mut field = [0u8; MOD_DFB_FIELD];
    for (k, &t) in order.iter().enumerate() {
        field[2 * k..2 * k + 2].copy_from_slice(&ties[usize::from(t)]);
    }
    mod_dfb_sort_field(rt, &mut field);
    field
}

/// MOD2026: stores the first round's 64 slots: each club's slot + 1 in the byte
/// [`crate::state::TeamTable::unknown_22`]`[0]` of its table record (save block 16), which no
/// original code reads; it moves with the club like the rest of the record.
pub fn mod_dfb_store_field(state: &mut GameState, field: &[u8; MOD_DFB_FIELD]) {
    for t in &mut state.team_tables {
        t.unknown_22[0] = 0;
    }
    for (slot, &team) in field.iter().enumerate() {
        state.team_tables[usize::from(team)].unknown_22[0] = slot as u8 + 1;
    }
}

/// MOD2026: the stored first round ([`mod_dfb_store_field`]) while it is still to be played:
/// a mod game whose DFB-Pokal round counter is 0 and whose 64 slot bytes name every slot
/// once. `None` otherwise (an original game, a mod save from before the 64-club cup).
pub fn mod_dfb_first_round(state: &GameState, rt: &Runtime) -> Option<[u8; MOD_DFB_FIELD]> {
    if !rt.mod2026 || state.event_state[0] != 0 {
        return None;
    }
    let mut field = [0xffu8; MOD_DFB_FIELD];
    for (team, t) in state.team_tables.iter().enumerate() {
        let slot = usize::from(t.unknown_22[0]).checked_sub(1)?;
        let cell = field.get_mut(slot)?;
        if *cell != 0xff {
            return None;
        }
        *cell = team as u8;
    }
    // A field drawn before the ties were ordered.
    mod_dfb_sort_field(rt, &mut field);
    Some(field)
}

/// MOD2026: puts half `half` ([`MOD_DFB_FIRST_HALF`] or [`MOD_DFB_SECOND_HALF`]) of the first
/// round into the DFB-Pokal row with no goals, for its match day.
pub fn mod_dfb_load_half(state: &mut GameState, field: &[u8; MOD_DFB_FIELD], half: u8) {
    let from = usize::from(half - 1) * CUP_ROW_CELLS;
    slots_mut(state, 0).copy_from_slice(&field[from..from + CUP_ROW_CELLS]);
    goals_mut(state, 0).fill(0);
}

/// Builds the German qualifiers of the European cups from the final tables
/// ([`GameState::league_teams`]) and the title holders: Champions' Cup the champion and the
/// German holder (or, if already qualified, the runner-up); Cup Winners' Cup the DFB-Pokal
/// winner (else its runner-up) and the German holder (else the DFB-Pokal runner-up); UEFA
/// Cup the German holder and the next four unqualified Bundesliga clubs from rank 2 (one
/// more when the holder already qualified). Rows are padded with [`NO_QUALIFIER`]; every
/// qualifier is also appended to [`GameState::euro_qualified_list`], whose stale tail stays.
///
/// Like the original, a holder byte of 0 for the DFB-Pokal winner becomes club 0xff, the
/// second Champions' Cup entry and the DFB-Pokal runner-up as second Cup Winners' Cup entry
/// do not advance their row, and the UEFA places may run on into the 2. Bundesliga table.
///
/// Origin: BMMAIN.EXE 27c2:0ef2 (euro_cup_qualifiers_build)
pub fn euro_cup_qualifiers_build(state: &mut GameState, rt: &mut Runtime) {
    fn qualify(state: &mut GameState, rt: &mut Runtime, cell: usize, team: u8) {
        state.competition_slots[cell] = team;
        state.euro_qualified_list[usize::from(rt.euro_qualified_count)] = team;
        rt.euro_qualified_count += 1;
    }
    if rt.mod2026 {
        mod_euro_qualifiers_build(state, rt);
        return;
    }
    const CHAMPIONS: usize = 0;
    const CUP_WINNERS: usize = 6;
    const UEFA: usize = 12;
    let table: [u8; 60] = state.league_teams.as_flattened().try_into().unwrap();
    let mut uefa = UEFA_PLACES;
    rt.euro_qualified_count = 0;
    state.competition_slots = [NO_QUALIFIER; 18];

    qualify(state, rt, CHAMPIONS, table[0]);
    if state.winner_07ad != 0 {
        let holder = state.winner_07ad - 1;
        let team = if team_is_euro_qualified(state, rt, holder) {
            table[1]
        } else {
            holder
        };
        qualify(state, rt, CHAMPIONS + 1, team);
    }

    let mut n1 = 0;
    let dfb_winner = state.winner_07ac.wrapping_sub(1);
    let dfb_runner_up = state.dfb_cup_runner_up.wrapping_sub(1);
    if !team_is_euro_qualified(state, rt, dfb_winner) {
        qualify(state, rt, CUP_WINNERS, dfb_winner);
        n1 += 1;
    } else if !team_is_euro_qualified(state, rt, dfb_runner_up) {
        qualify(state, rt, CUP_WINNERS, dfb_runner_up);
        n1 += 1;
    }
    if state.winner_07ae != 0 {
        let holder = state.winner_07ae - 1;
        if !team_is_euro_qualified(state, rt, holder) {
            qualify(state, rt, CUP_WINNERS + n1, holder);
        } else if !team_is_euro_qualified(state, rt, dfb_runner_up) {
            qualify(state, rt, CUP_WINNERS + n1, dfb_runner_up);
        }
    }

    let mut n2 = 0;
    if state.winner_07af != 0 {
        let holder = state.winner_07af - 1;
        if !team_is_euro_qualified(state, rt, holder) {
            qualify(state, rt, UEFA, holder);
            n2 += 1;
        } else {
            uefa += 1;
        }
    }
    let mut src = 1;
    // DEVIATION: the original runs on past the 60 table entries while places are left, which
    // only a corrupt save with duplicate `league_teams` ids reaches; the port stops at the
    // table's end and leaves those places free (`state.md` §1.1).
    while uefa != 0 && src < table.len() {
        let team = table[src];
        if !team_is_euro_qualified(state, rt, team) {
            qualify(state, rt, UEFA + n2, team);
            n2 += 1;
            uefa -= 1;
        }
        src += 1;
    }
}

/// MOD2026 (PRD R19, R21): the German qualifiers of a mod game, by the rules of 2026/27 and
/// Germany's places in the five-year ranking ([`crate::euro_coeff::places`]; a country of
/// the first four has four places in the Champions League, two in the Europa League and one
/// in the Conference League).
///
/// * Champions League (row 1): the first clubs of the Bundesliga, as many as Germany has
///   places (at least the champion), then the German holder of the Champions League and
///   the German holder of the Europa League, each unless already qualified,
///   [`MOD_CHAMPIONS_LEAGUE_CLUBS`] at most.
/// * Europa League (row 3): the German holder of the Conference League and the DFB-Pokal
///   winner, each unless already qualified, and the best Bundesliga clubs not yet qualified
///   for the places left. A DFB-Pokal winner that is already qualified passes its place to
///   the league. The DFB-Pokal's runner-up gets nothing.
/// * Conference League (row 2): the best Bundesliga clubs not yet qualified after those.
///
/// The rows and the list are filled as [`euro_cup_qualifiers_build`] fills them.
fn mod_euro_qualifiers_build(state: &mut GameState, rt: &mut Runtime) {
    const ROW_CELLS: usize = 6;
    const CHAMPIONS: usize = 0;
    const CONFERENCE: usize = 1;
    const EUROPA: usize = 2;
    struct Rows([usize; 3]);
    impl Rows {
        fn qualify(&mut self, state: &mut GameState, rt: &mut Runtime, row: usize, team: u8) {
            state.competition_slots[row * ROW_CELLS + self.0[row]] = team;
            self.0[row] += 1;
            state.euro_qualified_list[usize::from(rt.euro_qualified_count)] = team;
            rt.euro_qualified_count += 1;
        }
    }
    let league = state.league_teams[0];
    let league = &league[..usize::from(layout().team_count[0])];
    // A holder byte is the club + 1, 0 without a German holder.
    let holder = |byte: u8| byte.checked_sub(1);
    let mut rows = Rows([0; 3]);
    rt.euro_qualified_count = 0;
    state.competition_slots = [NO_QUALIFIER; 18];

    let places = crate::euro_coeff::places(state, crate::euro_coeff::GERMANY);
    let champions = usize::from(places[CHAMPIONS]).clamp(1, MOD_CHAMPIONS_LEAGUE_CLUBS);
    for &team in &league[..champions] {
        rows.qualify(state, rt, CHAMPIONS, team);
    }
    for team in [holder(state.winner_07ad), holder(state.winner_07af)]
        .into_iter()
        .flatten()
    {
        if rows.0[CHAMPIONS] < MOD_CHAMPIONS_LEAGUE_CLUBS
            && !team_is_euro_qualified(state, rt, team)
        {
            rows.qualify(state, rt, CHAMPIONS, team);
        }
    }

    match holder(state.winner_07ae) {
        Some(team) if !team_is_euro_qualified(state, rt, team) => {
            rows.qualify(state, rt, EUROPA, team);
        }
        _ => {}
    }
    // The cup winner takes one of the Europa League's places.
    let mut league_places = usize::from(places[EUROPA]).saturating_sub(1);
    match holder(state.winner_07ac) {
        Some(team) if !team_is_euro_qualified(state, rt, team) && places[EUROPA] != 0 => {
            rows.qualify(state, rt, EUROPA, team);
        }
        _ if places[EUROPA] != 0 => league_places += 1,
        _ => {}
    }
    // The last of the league's places are the Conference League's.
    let conference = usize::from(places[CONFERENCE]);
    for place in (0..league_places + conference).rev() {
        let next = league
            .iter()
            .copied()
            .find(|&team| !team_is_euro_qualified(state, rt, team));
        let Some(team) = next else { break };
        let row = if place < conference {
            CONFERENCE
        } else {
            EUROPA
        };
        rows.qualify(state, rt, row, team);
    }
}

/// MOD2026 (PRD R19): brings the cup state of a loaded mod game to the single final of the
/// European cups. A save from before it still has both days of the final in its calendar,
/// and a final drawn before it still waits for a first leg: the first day becomes free
/// ([`MOD_EURO_FREE_WEEK`]) and such a final is played on the day left. A final whose first
/// leg was played keeps its return leg.
pub fn mod_single_final_fixup(state: &mut GameState) {
    // A game with the league phase (PRD R20) has its own calendar and draws its final as one
    // match.
    if euro_league::active(state) {
        return;
    }
    let weeks = &mut state.week_competitions;
    if weeks[MOD_EURO_FREE_WEEK] == EURO_DAY {
        weeks[MOD_EURO_FREE_WEEK] = 0;
    }
    let ahead = weeks[usize::from(state.season_week)..].contains(&EURO_DAY);
    for cup in 1..4 {
        if ahead && state.event_state[cup] == FINAL_ROUND {
            state.euro_second_leg_pending[cup - 1] = 1;
        }
    }
}

/// MOD2026 (PRD R48): whether cup row `cup` of a mod game is at its final, which is played on
/// neutral ground (the relegation play-offs borrow cup row 1 and are none).
pub fn mod_neutral_final(state: &GameState, rt: &Runtime, cup: u8) -> bool {
    rt.mod2026 && rt.relegation_mode == 0 && state.event_state[usize::from(cup)] == FINAL_ROUND
}

/// MOD2026 (PRD R48): the prize money in euros of the winner and the loser of a European
/// final, by cup row - 1: Champions League, Conference League, Europa League.
pub const MOD_FINAL_PRIZES: [[i32; 2]; 3] =
    [[900_000, 600_000], [500_000, 300_000], [700_000, 500_000]];

/// Pays the prize money of cup row `cup`'s decided final to the managers among its clubs.
fn mod_pay_final_prizes(state: &mut GameState, cup: u8, winner: u8, loser: u8) {
    let managers = state.active_managers().len();
    let prizes = MOD_FINAL_PRIZES[usize::from(cup) - 1];
    for m in &mut state.managers[..managers] {
        for (club, prize) in [winner, loser].into_iter().zip(prizes) {
            if m.team == club {
                m.balance = m.balance.wrapping_add(prize);
            }
        }
    }
}

/// Marks the ties of the cups in `mask` (1 = DFB-Pokal, 2 = relegation, 0x0e = European
/// cups) that are level after a match (`shootout == false`, after 90 minutes) or still level
/// after extra time (`shootout == true`, which then plays the penalties): +10 on the home
/// goals of each such tie. `count` is the number of slots played. A level DFB-Pokal tie of a
/// human manager's home club sets that manager's [`Runtime::manager_plays_now`]; any human
/// tie sets [`Runtime::live_match_shown`]. European ties count only after the return leg
/// and when [`cup_tie_winner`] finds them level. Returns whether a tie was level.
///
/// Origin: BMMAIN.EXE 27c2:1226 (cup_check_ties_extra_time)
pub fn cup_check_ties_extra_time<H: MatchHooks + ?Sized>(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    hooks: &mut H,
    mask: u8,
    count: u8,
    shootout: bool,
) -> bool {
    let mut any = false;
    rt.manager_plays_now[..state.active_managers().len()].fill(0);
    for cup in 0..4u8 {
        if (1 << cup) & mask == 0 {
            continue;
        }
        for s in (0..count).step_by(2) {
            let i = usize::from(s);
            let (home, away) = (slots(state, cup)[i], slots(state, cup)[i + 1]);
            if mask == 1 {
                let (g0, g1) = (goals(state, cup)[i], goals(state, cup)[i + 1]);
                if !(g1 == g0 || u16::from(g0).wrapping_sub(u16::from(g1)) == 10) {
                    continue;
                }
                any = true;
                let g = &mut goals_mut(state, 0)[i];
                *g = g.wrapping_add(10);
                let r = state.manager_index_of_team(home, away);
                if r != 0 {
                    // TODO(re): for a human away club (r = 0x81 + m) the original sets
                    // FAR:1d94 + m in the high-score buffer FAR:1d52, which is not modelled
                    // (cups.md §11.3).
                    if r & 0x80 == 0 {
                        rt.manager_plays_now[usize::from(r - 1)] = 1;
                    }
                    rt.live_match_shown = 1;
                }
            } else {
                assert!(
                    cup != 0,
                    "cup mask {mask:#x} mixes the DFB-Pokal into a European day"
                );
                if state.euro_second_leg_pending[usize::from(cup) - 1] == 0
                    || cup_tie_winner(state, cup, s) != TIE_LEVEL
                {
                    continue;
                }
                any = true;
                let g = &mut goals_mut(state, cup)[i];
                *g = g.wrapping_add(10);
                if state.manager_index_of_team(home, away) != 0 {
                    rt.live_match_shown = 1;
                }
            }
            if shootout {
                match_penalty_shootout(state, rt, rng, hooks, cup, s);
            }
        }
    }
    any
}

/// Draws the next round of cup row `cup` unless the final was played: the winners (even
/// slots) move to the front, then 20 swaps of slots `random_range(1, n) - 1` and
/// `random_range(1, n) - 1` mix the `n` clubs. A European draw clears the first-leg goals of
/// all three European cups. For the DFB-Pokal the amateur home rule follows; when the draw is
/// shown it also runs once with the old round counter, which gives amateurs home advantage
/// in the semi-final too.
///
/// Origin: BMMAIN.EXE 27c2:13a2 (cup_draw_next_round)
pub fn cup_draw_next_round(
    state: &mut GameState,
    rt: &Runtime,
    rng: &mut Rng,
    cup: u8,
    ui: &mut dyn CupDrawUi,
) {
    let c = usize::from(cup);
    let round = state.event_state[c];
    if round == FINAL_ROUND {
        return;
    }
    let n = round_pairings(round);
    if cup != 0 {
        // MOD2026 (PRD R20): the upper halves of the first-leg rows hold the league phase.
        if euro_league::active(state) {
            for euro in 1..4 {
                euro_league::clear_first_legs(state, euro);
            }
        } else {
            state.cup_first_leg_goals = [0; 96];
        }
        // MOD2026 (PRD R19): the final is one match. It is played as the return leg of a
        // goalless first leg, which gives it extra time, penalties and a winner.
        if rt.mod2026 && round + 1 == FINAL_ROUND {
            state.euro_second_leg_pending[c - 1] = 1;
        }
    }
    let shown = cup_draw_screen_open(state, cup, ui);
    state.event_state[c] = round.wrapping_add(1);
    let row = slots_mut(state, cup);
    // MOD2026: after the 64-club first round the 32 winners already stand in slots 0..31.
    if !(cup == 0 && rt.dfb_first_round_half == MOD_DFB_SECOND_HALF) {
        for i in 0..usize::from(n).min(16) {
            row[i] = row[2 * i];
        }
    }
    for _ in 0..20 {
        let a = (rng.random_range(1, n.into()) - 1) as usize;
        let b = (rng.random_range(1, n.into()) - 1) as usize;
        row.swap(a, b);
    }
    if shown {
        state.event_state[c] = round;
        for i in 0..n {
            let team = slots(state, cup)[usize::from(i)];
            ui.animate_slot(state, cup, i, team);
        }
        if cup == 0 {
            amateur_home_swaps(state, rt, n);
        }
        state.event_state[c] = round.wrapping_add(1);
        ui.close(state, cup);
    }
    if cup == 0 {
        amateur_home_swaps(state, rt, n);
    }
}

/// Completes a cup round after its match day; `euro` is the match day's cup mask - 1 (0 =
/// DFB-Pokal). Each tie's winner ends up in its even slot and its manager's stage becomes
/// round + 1.
///
/// European cups (only cup 1 in relegation mode, [`Runtime::relegation_mode`]): after a first
/// leg the goals are stored as first legs in return-leg order and the venues swap; after a
/// return leg [`cup_tie_winner`] decides (a non-zero result puts the club of `s + 1`
/// through), and a final sets the German holder byte (0 for a foreign winner). DFB-Pokal:
/// the home goals lose their markers for good and the away club wins only with strictly more
/// goals; the final sets the winner and runner-up. A decided final keeps its pairing and
/// goals for display. Outside relegation mode the goals are then cleared (not after a final)
/// and the next rounds drawn (European cups only after their return legs).
///
/// Origin: BMMAIN.EXE 27c2:16dc (cup_round_complete)
pub fn cup_round_complete(
    state: &mut GameState,
    rt: &Runtime,
    rng: &mut Rng,
    euro: u8,
    ui: &mut dyn CupDrawUi,
) {
    let n2 = usize::from(round_slots(state.event_state[usize::from(euro != 0)]));
    let managers = state.active_managers().len();
    let playing = rt.relegation_mode == 0;
    // MOD2026 (PRD R20): what the league phase does with each cup after this day.
    #[derive(Clone, Copy, PartialEq)]
    enum Step {
        Knockout,
        LeagueDay,
        Playoff,
    }
    let mut steps = [Step::Knockout; 4];
    // MOD2026 (PRD R20): `euro` + 1 is the day's cup mask; a mod day may leave a cup out.
    let played = |cup: u8| !rt.mod2026 || euro.wrapping_add(1) >> cup & 1 != 0;
    if euro != 0 {
        let last = if playing { 4 } else { 2 };
        for cup in 1..last {
            if !played(cup) {
                continue;
            }
            let c = usize::from(cup);
            if playing && euro_league::in_league_phase(state, cup) {
                steps[c] = Step::LeagueDay;
                euro_league::complete_day(state, cup);
                continue;
            }
            if playing && euro_league::in_playoffs(state, cup) {
                steps[c] = Step::Playoff;
            }
            // MOD2026 (PRD R21): the day's matches count for the five-year ranking.
            let ranked = playing && rt.mod2026 && euro_league::active(state);
            if ranked {
                crate::euro_coeff::record_knockout_day(state, cup, n2);
            }
            if state.euro_second_leg_pending[c - 1] == 0 {
                state.euro_second_leg_pending[c - 1] = 1;
                for s in (0..n2).step_by(2) {
                    let [g0, g1] = [goals(state, cup)[s], goals(state, cup)[s + 1]];
                    let first = &mut state.cup_first_leg_goals[first_leg_range(cup)];
                    first[s] = g1;
                    first[s + 1] = g0;
                    slots_mut(state, cup).swap(s, s + 1);
                }
            } else {
                state.euro_second_leg_pending[c - 1] = 0;
                let final_pair = [slots(state, cup)[0], slots(state, cup)[1]];
                for s in (0..n2).step_by(2) {
                    if cup_tie_winner(state, cup, s as u8) != 0 {
                        slots_mut(state, cup).swap(s, s + 1);
                    }
                    let winner = slots(state, cup)[s];
                    // MOD2026 (PRD R21): the bonus of the round reached; the winners of the
                    // play-offs get it with the draw of the round of 16.
                    if ranked && steps[c] == Step::Knockout && n2 > 2 {
                        crate::euro_coeff::round_bonus(state, cup, winner);
                    }
                    let stage = state.event_state[c].wrapping_add(1);
                    for m in &mut state.managers[..managers] {
                        if m.team == winner && playing {
                            m.values_132[c] = stage;
                        }
                    }
                }
                if n2 == 2 && playing {
                    let winner = slots(state, cup)[0];
                    let holder = match cup {
                        1 => &mut state.winner_07ad,
                        2 => &mut state.winner_07ae,
                        _ => &mut state.winner_07af,
                    };
                    *holder = if winner < FIRST_FOREIGN_TEAM {
                        winner + 1
                    } else {
                        0
                    };
                    // MOD2026 (PRD R48): the finalists get prize money instead of a gate.
                    if rt.mod2026 {
                        let before = Runtime::balances(state);
                        mod_pay_final_prizes(state, cup, winner, slots(state, cup)[1]);
                        rt.book_since(state, before, Text::FinalPrize, u16::from(cup), 0);
                    }
                    let r = state.manager_index_of_team(winner, 0xff);
                    if r != 0 {
                        ui.title_winner(state, r - 1, cup + 1);
                    }
                    slots_mut(state, cup)[..2].copy_from_slice(&final_pair);
                }
            }
        }
    } else {
        let final_pair = [slots(state, 0)[0], slots(state, 0)[1]];
        let mut decided = (0, 0);
        for s in (0..n2).step_by(2) {
            let (mut winner, mut loser) = (slots(state, 0)[s], slots(state, 0)[s + 1]);
            let g = goals_mut(state, 0);
            while g[s] > 9 {
                g[s] -= 10;
            }
            if g[s + 1] > g[s] {
                let row = slots_mut(state, 0);
                row[s] = row[s + 1];
                std::mem::swap(&mut winner, &mut loser);
            }
            let stage = state.event_state[0].wrapping_add(1);
            for m in &mut state.managers[..managers] {
                if m.team == winner && playing {
                    m.values_132[0] = stage;
                }
            }
            decided = (winner, loser);
        }
        // MOD2026: the halves of the 64-club first round. After the first one only the
        // winners are known; after the second one the 32 winners fill the row for the draw.
        match rt.dfb_first_round_half {
            MOD_DFB_FIRST_HALF => return,
            MOD_DFB_SECOND_HALF => {
                let row = slots_mut(state, 0);
                let second: [u8; 16] = std::array::from_fn(|k| row[2 * k]);
                row[..16].copy_from_slice(&rt.dfb_first_half_winners);
                row[16..].copy_from_slice(&second);
                for t in &mut state.team_tables {
                    t.unknown_22[0] = 0;
                }
            }
            _ => {}
        }
        if n2 == 2 {
            state.winner_07ac = decided.0.wrapping_add(1);
            state.dfb_cup_runner_up = decided.1.wrapping_add(1);
            let r = state.manager_index_of_team(slots(state, 0)[0], 0xff);
            if r != 0 {
                ui.title_winner(state, r - 1, 1);
            }
            slots_mut(state, 0)[..2].copy_from_slice(&final_pair);
        }
    }

    let clear = playing
        && if euro != 0 {
            state.euro_second_leg_pending[0] != 0 || state.event_state[1] < 5
        } else {
            state.event_state[0] < 5
        };
    if clear {
        cup_clear_match_goals(state);
    }
    let cups = if euro != 0 { 1..4 } else { 0..1 };
    for cup in cups {
        if !playing || (cup != 0 && !played(cup)) {
            continue;
        }
        let decided = cup == 0 || state.euro_second_leg_pending[usize::from(cup) - 1] == 0;
        match steps[usize::from(cup)] {
            Step::LeagueDay => euro_league::next_day_or_playoffs(state, rng, cup, ui),
            Step::Playoff if decided => euro_league::draw_round_of_16(state, rng, cup, ui),
            Step::Knockout if decided => cup_draw_next_round(state, rt, rng, cup, ui),
            _ => {}
        }
    }
}

/// Plays one leg of the relegation play-off between the 16th of the Bundesliga
/// (`league_teams[0][15]`) and the 3rd of the 2. Bundesliga (`league_teams[1][2]`), as pairing
/// 0 of cup row 1 in relegation mode: the 2. Bundesliga club is at home in the first leg.
/// The first leg's goals go to [`GameState::relegation_first_leg`]; after the return leg
/// [`GameState::relegation_result`] is [`cup_tie_winner`] (0 = the Bundesliga club stays up).
/// The borrowed cup cells are restored; the European round counter is left at 5.
///
/// Origin: BMMAIN.EXE 1310:02bf (matchday_relegation_match)
pub fn matchday_relegation_match<H: MatchHooks + ?Sized>(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    hooks: &mut H,
) {
    relegation_match(state, rt, rng, hooks, 0);
}

/// MOD2026: index of the second play-off's first-leg goals in [`GameState::ds_05b8`], which
/// holds the second play-off with the mod layout (the original never reads the block).
pub const SECOND_PLAYOFF_FIRST_LEG: usize = 0;
/// MOD2026: index of the second play-off's result in [`GameState::ds_05b8`] (as
/// [`GameState::relegation_result`]: 0 = the 2. Bundesliga club stays up).
pub const SECOND_PLAYOFF_RESULT: usize = 2;
/// MOD2026: index of the second play-off's "return leg next" flag in [`GameState::ds_05b8`]
/// (1 = the return leg; the program-start value 7 means the first leg).
pub const SECOND_PLAYOFF_RETURN_LEG: usize = 3;

/// MOD2026: plays one leg of the play-off between the 16th of the 2. Bundesliga and the 3rd of
/// the 3. Liga with the logic of [`matchday_relegation_match`]. It has no original
/// counterpart: it lends that play-off's leg flag, first-leg goals and result to the second
/// play-off's cells in [`GameState::ds_05b8`] for the leg, and takes them back afterwards.
pub fn matchday_second_relegation_match<H: MatchHooks + ?Sized>(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    hooks: &mut H,
) {
    let first = (
        state.euro_second_leg_pending[0],
        state.relegation_first_leg,
        state.relegation_result,
    );
    let cells = state.ds_05b8;
    state.euro_second_leg_pending[0] = u8::from(cells[SECOND_PLAYOFF_RETURN_LEG] == 1);
    state
        .relegation_first_leg
        .copy_from_slice(&cells[SECOND_PLAYOFF_FIRST_LEG..SECOND_PLAYOFF_FIRST_LEG + 2]);
    state.relegation_result = cells[SECOND_PLAYOFF_RESULT];

    relegation_match(state, rt, rng, hooks, 1);

    state.ds_05b8[SECOND_PLAYOFF_FIRST_LEG..SECOND_PLAYOFF_FIRST_LEG + 2]
        .copy_from_slice(&state.relegation_first_leg);
    state.ds_05b8[SECOND_PLAYOFF_RESULT] = state.relegation_result;
    state.ds_05b8[SECOND_PLAYOFF_RETURN_LEG] = state.euro_second_leg_pending[0];
    (
        state.euro_second_leg_pending[0],
        state.relegation_first_leg,
        state.relegation_result,
    ) = first;
}

/// The play-off pairing of league tier `tier`'s play-off place: its 16th and the 3rd of the
/// tier below.
pub fn relegation_playoff_pairing(state: &GameState, tier: usize) -> [u8; 2] {
    [
        state.league_teams[tier][layout().playoff_positions(tier).0],
        state.league_teams[tier + 1][layout().playoff_positions(tier).1],
    ]
}

/// One leg of the play-off of league tier `tier` (the body of [`matchday_relegation_match`]).
///
/// Origin: BMMAIN.EXE 1310:02bf (matchday_relegation_match)
fn relegation_match<H: MatchHooks + ?Sized>(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    hooks: &mut H,
    tier: usize,
) {
    state.event_state[1] = 5;
    rt.relegation_mode = 1;
    // UI: the title "Relegationsspiel" and, without automatic play, delay_ticks(50).
    let return_leg = state.euro_second_leg_pending[0] != 0;
    let saved_slots = [slots(state, 1)[0], slots(state, 1)[1]];
    let saved_goals = [goals(state, 1)[0], goals(state, 1)[1]];
    let saved_first = [state.cup_first_leg_goals[0], state.cup_first_leg_goals[1]];
    goals_mut(state, 1)[..2].fill(0);
    state.cup_first_leg_goals[..2].copy_from_slice(&if return_leg {
        state.relegation_first_leg
    } else {
        [0; 2]
    });
    // MOD2026: the pairing of `tier`; tier 0 is the original's.
    let [upper, lower] = relegation_playoff_pairing(state, tier);
    let pairing = if return_leg {
        [upper, lower]
    } else {
        [lower, upper]
    };
    slots_mut(state, 1)[..2].copy_from_slice(&pairing);

    matchday_play(state, rt, rng, hooks, 0, 2);

    if state.euro_second_leg_pending[0] == 0 {
        state.relegation_result = cup_tie_winner(state, 1, 0);
    } else {
        state.relegation_first_leg = [state.cup_first_leg_goals[0], state.cup_first_leg_goals[1]];
    }
    slots_mut(state, 1)[..2].copy_from_slice(&saved_slots);
    goals_mut(state, 1)[..2].copy_from_slice(&saved_goals);
    state.cup_first_leg_goals[..2].copy_from_slice(&saved_first);
    rt.relegation_mode = 0;
}

/// Shuffles which club plays in which fixture slot: per league tier 55 swaps of two random
/// club ids of the tier ([`GameState::team_swap_slots`], `random_range(lo, hi)` twice), each
/// also swapping the two ids' positions in the tier's table order.
///
/// Origin: BMMAIN.EXE 1310:09c5 (league_shuffle_teams)
pub fn league_shuffle_teams(state: &mut GameState, rt: &Runtime, rng: &mut Rng) {
    for (tier, &lo) in layout().first_team.iter().enumerate() {
        let count = rt.tier_team_count[tier];
        let hi = lo.wrapping_add(count as u8).wrapping_sub(1);
        for _ in 0..55 {
            let a = rng.random_range(lo.into(), hi.into()) as u8;
            let b = rng.random_range(lo.into(), hi.into()) as u8;
            state.team_swap_slots(a, b, true);
            let row = &mut state.league_teams[tier][..count.max(0) as usize];
            let i = row.iter().position(|&t| t == a);
            let j = row.iter().position(|&t| t == b);
            if let (Some(i), Some(j)) = (i, j) {
                row.swap(i, j);
            }
        }
    }
}

/// Promotion and relegation at the season end, on the final tables
/// ([`GameState::league_teams`]).
///
/// A human manager with a balance below -2 000 000 in one of the two Bundesligas loses the
/// licence: status 4, and the club moves to the bottom of its table, onto a relegation
/// place. Per tier the bottom clubs then swap slots ([`GameState::team_swap_slots`]) with the
/// top clubs of the tier below; the amateur tier swaps with the reserve clubs after the `n`
/// league clubs (58 in the original): `n + 3` or `n + 4` (`random_range(n + 3, n + 4)`, the
/// season's only random number), `n + 2`, `n + 1` and `n`. A Bundesliga
/// club that won the play-off ([`GameState::relegation_result`] 0) keeps its slot; with the
/// Mod 2026 layout so does a 2. Bundesliga club that won the second play-off
/// ([`matchday_second_relegation_match`]). The tier relegates its places plus the licence
/// withdrawals (plus one for a play-off its club won) that exceed those places. A human
/// manager going down gets status 2 (status 8 and 500 000 DM when dropping out of the amateur
/// tier, whose two swaps cancel), one coming up status 1. Every league round counter restarts at 1.
///
/// MOD2026: in a mod game the clubs that come up into the third tier are those with the best
/// reputation ([`crate::reputation::promotion_pick`]) instead of the fixed slots.
///
/// Origin: BMMAIN.EXE 2a58:3d99 (season_main_loop, promotion and relegation)
pub fn season_promotion_relegation(state: &mut GameState, rt: &Runtime, rng: &mut Rng) {
    let mut extra = [0i8; 3];
    for m in 0..state.active_managers().len() {
        let manager = &mut state.managers[m];
        manager.value_140 = 0;
        let league = manager.league as i8;
        if manager.balance >= -2_000_000 || league >= 2 {
            continue;
        }
        manager.value_140 = 4;
        let (l, team) = (league as usize, manager.team);
        let count = rt.tier_team_count[l] as usize;
        let row = &mut state.league_teams[l][..count];
        let Some(p) = row.iter().position(|&t| t == team) else {
            continue;
        };
        row.copy_within(p + 1.., p);
        row[count - 1] = team;
        extra[l] += 1;
        state.managers[m].league += 1;
    }

    // MOD2026: the slots below the third tier that already came up this season.
    let mut came_up = Vec::new();
    for l in 0..3 {
        let places = layout().relegation_places(l) as i8;
        // MOD2026: per tier with a play-off place (the original's is tier 0's).
        if playoff_upper_club_won(state, l) {
            extra[l] += 1;
        }
        extra[l] = if extra[l] > places {
            extra[l] - places
        } else {
            0
        };
        state.competition_rounds[l] = 1;
        let count = rt.tier_team_count[l] as usize;
        let relegated = i16::from(extra[l]) + i16::from(places);
        let mut k: u8 = 0;
        while i16::from(k) < relegated {
            let table = state.league_teams.as_flattened();
            let down = table[l * 20 + count - 1 - usize::from(k)];
            let up = if l < 2 {
                table[(l + 1) * 20 + usize::from(k)]
            } else {
                let n = rt
                    .tier_team_count
                    .iter()
                    .fold(0u8, |n, &c| n.wrapping_add(c as u8));
                // MOD2026: the club with the best reputation comes up.
                if let Some(slot) = rt
                    .mod2026
                    .then(|| crate::reputation::promotion_pick(state, rng, n, &came_up))
                    .flatten()
                {
                    came_up.push(slot);
                    slot
                } else if k == 0 && (n as i8) < 60 {
                    let n = i16::from(n as i8);
                    rng.random_range(n + 3, n + 4) as u8
                } else {
                    n.wrapping_add(3).wrapping_sub(k)
                }
            };
            // MOD2026: per tier with a play-off place (the original's is tier 0's).
            let playoff_slot = layout().relegation_playoff[l]
                && relegated - i16::from(k) == 1
                && playoff_upper_club_won(state, l);
            if !playoff_slot {
                let r = state.manager_index_of_team(down, 0xff);
                if r != 0 && state.managers[usize::from(r - 1)].value_140 == 0 {
                    let manager = &mut state.managers[usize::from(r - 1)];
                    if l < 2 {
                        manager.value_140 = 2;
                        manager.league = manager.league.wrapping_add(1);
                    } else {
                        manager.value_140 = 8;
                        let lost = manager.balance;
                        manager.balance = RESTART_BALANCE;
                        // MOD2026 (PRD R52): the account book starts over with him.
                        let fresh = RESTART_BALANCE.wrapping_sub(lost);
                        rt.book(state, usize::from(r - 1), Text::Restart, 0, 0, fresh);
                        state.team_swap_slots(down, up, true);
                    }
                }
                let r = state.manager_index_of_team(up, 0xff);
                if r != 0 && state.managers[usize::from(r - 1)].value_140 == 0 {
                    let manager = &mut state.managers[usize::from(r - 1)];
                    manager.league = manager.league.wrapping_sub(1);
                    manager.value_140 = 1;
                }
                state.team_swap_slots(down, up, true);
            }
            k += 1;
        }
    }
}

/// Whether the club at league tier `tier`'s play-off place won its play-off.
fn playoff_upper_club_won(state: &GameState, tier: usize) -> bool {
    match tier {
        0 => layout().relegation_playoff[0] && state.relegation_result == 0,
        // MOD2026: the second play-off ([`matchday_second_relegation_match`]).
        1 => layout().relegation_playoff[1] && state.ds_05b8[SECOND_PLAYOFF_RESULT] == 0,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchsim::TickerEvent;
    use crate::test_saves::save_states;
    use bmp_formats::savegame::SaveGame;

    /// Advances a copy of `rng` by `n` calls of `rand()`.
    fn advanced(rng: Rng, n: usize) -> Rng {
        let mut r = rng;
        for _ in 0..n {
            r.rand();
        }
        r
    }

    /// Number of `rand()` calls that took `start` to `end`.
    fn draws(start: Rng, end: Rng) -> usize {
        (0..10_000).find(|&n| advanced(start, n) == end).unwrap()
    }

    fn never_asked(cup: u8) -> bool {
        panic!("draw dialog of cup {cup}")
    }

    /// Match hooks that play cup days through this module: no gate money, no ticker, no
    /// newspaper, draws never shown. Records the gate pairings and the state after each cup
    /// round.
    #[derive(Default)]
    struct CupHooks {
        gates: Vec<(u8, u8)>,
        after_round: Vec<GameState>,
    }

    impl MatchHooks for CupHooks {
        fn match_gate_receipts_and_aftermath(
            &mut self,
            _: &mut GameState,
            _: &mut Runtime,
            _: &mut Rng,
            home: u8,
            away: u8,
            _: u8,
            _: u8,
            _: u8,
            _: u8,
        ) -> u8 {
            self.gates.push((home, away));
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
            state: &mut GameState,
            rt: &mut Runtime,
            rng: &mut Rng,
            cup_mask: u8,
            count: u8,
            shootout: bool,
        ) -> bool {
            cup_check_ties_extra_time(state, rt, rng, self, cup_mask, count, shootout)
        }

        fn cup_round_complete(
            &mut self,
            state: &mut GameState,
            rt: &mut Runtime,
            rng: &mut Rng,
            euro: u8,
        ) {
            cup_round_complete(state, rt, rng, euro, &mut |_| false);
            self.after_round.push(state.clone());
        }

        fn match_rate_players_and_newspaper(
            &mut self,
            _: &mut GameState,
            _: &mut Runtime,
            _: &mut Rng,
            _: u8,
        ) {
        }
    }

    /// One tie of European cup 1 at slot 0: first legs `[a, d]`, return goals `[e, b]`.
    fn tie(a: u8, d: u8, e: u8, b: u8, day: i32) -> u8 {
        let mut s = GameState::zeroed();
        s.day_counter = day;
        s.cup_first_leg_goals[..2].copy_from_slice(&[a, d]);
        goals_mut(&mut s, 1)[..2].copy_from_slice(&[e, b]);
        cup_tie_winner(&s, 1, 0)
    }

    #[test]
    fn cup_tie_winner_cases() {
        // Slot 1 wins on aggregate 2:1.
        assert_eq!(tie(0, 2, 1, 0, 100), 1);
        // 2:2, slot 0 scored its away goal: slot 0 through.
        assert_eq!(tie(1, 2, 1, 0, 100), 0);
        // 2:2, slot 1 scored more away goals.
        assert_eq!(tie(0, 1, 2, 1, 100), 1);
        // Fully level.
        assert_eq!(tie(1, 1, 1, 1, 100), TIE_LEVEL);
        // After day 315 a level aggregate ignores away goals; on day 315 it does not.
        assert_eq!(tie(1, 2, 1, 0, 316), TIE_LEVEL);
        assert_eq!(tie(1, 2, 1, 0, 315), 0);
        // Extra-time and penalty markers of the home goals are stripped.
        assert_eq!(tie(0, 3, 13, 0, 100), TIE_LEVEL);
        assert_eq!(tie(0, 3, 23, 0, 100), TIE_LEVEL);
        assert_eq!(tie(0, 3, 14, 0, 100), 0);
        // b + d - a wraps to 0xfffb and never equals a stripped goal count.
        assert_eq!(tie(5, 0, 0, 0, 316), 0);
    }

    /// The clubs of a mod game's rows: Champions League, Conference League, Europa League.
    fn mod_qualifiers(holders: [u8; 4]) -> [Vec<u8>; 3] {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let mut s = GameState::zeroed();
            for (i, t) in s.league_teams[0][..18].iter_mut().enumerate() {
                *t = 17 - i as u8;
            }
            [s.winner_07ac, s.winner_07ad, s.winner_07ae, s.winner_07af] = holders;
            s.dfb_cup_runner_up = 12;
            let mut rt = Runtime::default();
            euro_cup_qualifiers_build(&mut s, &mut rt);
            let rows: [Vec<u8>; 3] = std::array::from_fn(|r| {
                s.competition_slots[r * 6..(r + 1) * 6]
                    .iter()
                    .copied()
                    .take_while(|&t| t != NO_QUALIFIER)
                    .collect()
            });
            let listed: Vec<u8> = rows.concat();
            assert_eq!(usize::from(rt.euro_qualified_count), listed.len());
            let mut list = s.euro_qualified_list[..listed.len()].to_vec();
            let mut sorted = listed.clone();
            list.sort_unstable();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(list, sorted, "every club once");
            assert_eq!(s.competition_slots[5], NO_QUALIFIER);
            rows
        })
    }

    /// The table is 17, 16, .. 0, so the club of rank `r` is `18 - r`; a holder byte is the
    /// club + 1.
    #[test]
    fn mod_qualifiers_follow_the_rules_of_2026() {
        let rank = |r: u8| 18 - r;
        let holder = |r: u8| rank(r) + 1;
        // 2026/27: the cup winner is the champion, so the league gives two Europa League places.
        assert_eq!(
            mod_qualifiers([holder(1), 0, 0, 0]),
            [
                vec![rank(1), rank(2), rank(3), rank(4)],
                vec![rank(7)],
                vec![rank(5), rank(6)]
            ]
        );
        // No cup winner at all counts like one that is qualified.
        assert_eq!(mod_qualifiers([0; 4])[2], [rank(5), rank(6)]);
        // A cup winner from further down, here the 10th and a club outside the Bundesliga.
        for winner in [rank(10), 40] {
            assert_eq!(
                mod_qualifiers([winner + 1, 0, 0, 0]),
                [
                    vec![rank(1), rank(2), rank(3), rank(4)],
                    vec![rank(6)],
                    vec![winner, rank(5)]
                ]
            );
        }
        // The cup winner is the 5th: the 6th follows it, the 7th plays the Conference League.
        assert_eq!(
            mod_qualifiers([holder(5), 0, 0, 0])[1..],
            [vec![rank(7)], vec![rank(5), rank(6)]]
        );
        // The holders of the Champions League (9th) and the Europa League (8th) play the
        // Champions League, only one of them when both come on top of the four.
        assert_eq!(
            mod_qualifiers([holder(1), holder(9), 0, 0])[0],
            [rank(1), rank(2), rank(3), rank(4), rank(9)]
        );
        assert_eq!(
            mod_qualifiers([holder(1), 0, 0, holder(8)])[0],
            [rank(1), rank(2), rank(3), rank(4), rank(8)]
        );
        assert_eq!(
            mod_qualifiers([holder(1), holder(9), 0, holder(8)]),
            [
                vec![rank(1), rank(2), rank(3), rank(4), rank(9)],
                vec![rank(7)],
                vec![rank(5), rank(6)]
            ]
        );
        assert_eq!(
            mod_qualifiers([holder(1), holder(2), 0, holder(3)])[0].len(),
            4
        );
        // The holder of the Conference League (11th) plays the Europa League.
        assert_eq!(
            mod_qualifiers([holder(12), 0, holder(11), 0])[1..],
            [vec![rank(6)], vec![rank(11), rank(12), rank(5)]]
        );
        // The runner-up of the DFB-Pokal (club 12, the 6th) gets nothing for it.
        assert_eq!(mod_qualifiers([holder(2), 0, 0, 0])[2], [rank(5), rank(6)]);
    }

    #[test]
    fn mod_ties_have_no_away_goals_rule() {
        use crate::league_layout::{MOD2026, with_layout};
        // First leg 2:1 for the club of slot 1, return leg 1:0 for the club of slot 0: the
        // original sends the club with the away goal through, the mod plays on.
        assert_eq!(tie(1, 2, 1, 0, 100), 0);
        with_layout(&MOD2026, || {
            assert_eq!(tie(1, 2, 1, 0, 100), TIE_LEVEL);
            assert_eq!(tie(0, 0, 1, 1, 100), TIE_LEVEL);
            assert_eq!(tie(1, 2, 2, 0, 100), 0);
            assert_eq!(tie(1, 2, 1, 1, 100), 1);
            // Level after extra time (+10 on the home goals).
            assert_eq!(tie(1, 2, 12, 1, 100), TIE_LEVEL);
            // After the shoot-out its score decides, whatever the first leg was.
            assert_eq!(tie(1, 2, 0x14 + 4, 3, 100), 0);
            assert_eq!(tie(1, 2, 0x14 + 3, 4, 100), 1);
            assert_eq!(tie(2, 1, 0x14 + 11, 12, 100), 1);
        });
        // The original adds the shoot-out to the first leg.
        assert_eq!(tie(1, 2, 0x14 + 4, 3, 100), 1);
    }

    /// A mod game at the semi-finals' return legs of the European cups, the clubs of slot
    /// `2k` leading by a goal.
    fn mod_semi_final_state() -> GameState {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 2;
        s.event_state[1..4].fill(4);
        s.euro_second_leg_pending = [1; 3];
        for cup in 1..4u8 {
            for (i, slot) in slots_mut(&mut s, cup)[..4].iter_mut().enumerate() {
                *slot = 70 + 10 * cup + i as u8;
            }
            goals_mut(&mut s, cup)[..4].copy_from_slice(&[1, 0, 1, 0]);
        }
        slots_mut(&mut s, 1)[0] = 2;
        s
    }

    #[test]
    fn mod_final_is_one_match() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            let mut rng = Rng::new(5);
            let mut s = mod_semi_final_state();
            cup_round_complete(&mut s, &rt, &mut rng, 0x0d, &mut never_asked);
            assert_eq!(s.event_state[1..4], [5; 3]);
            // The final waits as the return leg of a goalless first leg.
            assert_eq!(s.euro_second_leg_pending, [1; 3]);
            assert_eq!(s.cup_first_leg_goals, [0; 96]);
            let finalists: [[u8; 2]; 3] =
                std::array::from_fn(|c| [slots(&s, c as u8 + 1)[0], slots(&s, c as u8 + 1)[1]]);
            assert!(finalists[0].contains(&2));

            // A level final goes to extra time and to penalties; no first leg is waited for.
            let mut level = s.clone();
            let mut rt2 = Runtime::default();
            assert!(cup_check_ties_extra_time(
                &mut level,
                &mut rt2,
                &mut rng,
                &mut CupHooks::default(),
                0x0e,
                2,
                false
            ));
            assert_eq!(goals(&level, 1)[..2], [10, 0]);

            // The away club wins cup 1's final 2:1, the home clubs the others.
            goals_mut(&mut s, 1)[..2].copy_from_slice(&[1, 2]);
            goals_mut(&mut s, 2)[..2].copy_from_slice(&[1, 0]);
            goals_mut(&mut s, 3)[..2].copy_from_slice(&[0x14 + 5, 4]);
            cup_round_complete(&mut s, &rt, &mut rng, 0x0d, &mut never_asked);
            assert_eq!(s.euro_second_leg_pending, [0; 3]);
            assert_eq!(s.event_state[1..4], [5; 3]);
            let german = |club: u8| {
                if club < FIRST_FOREIGN_TEAM {
                    club + 1
                } else {
                    0
                }
            };
            assert_eq!(s.winner_07ad, german(finalists[0][1]));
            assert_eq!(s.winner_07ae, german(finalists[1][0]));
            assert_eq!(s.winner_07af, german(finalists[2][0]));
            // The pairing and the result stay for the lists.
            assert_eq!(slots(&s, 1)[..2], finalists[0]);
            assert_eq!(goals(&s, 1)[..2], [1, 2]);
        });
    }

    /// MOD2026 (PRD R48): the finalists' managers get the prize money of their cup and result;
    /// nobody gets any in an earlier round, and the original has none.
    #[test]
    fn mod_final_pays_prize_money() {
        use crate::league_layout::{MOD2026, ORIGINAL, with_layout};
        // Managers of clubs 2 and 3 meet in slots 0 and 1 of `cup`; the result is 2:1.
        let play = |cup: u8, round: u8, relegation_mode: u8| {
            let mut s = GameState::zeroed();
            s.manager_count = 3;
            for (m, team) in [(0, 2), (1, 3), (2, 4)] {
                s.managers[m].team = team;
                s.managers[m].balance = 1_000;
            }
            s.event_state[1..4].fill(round);
            s.euro_second_leg_pending = [1; 3];
            for other in 1..4u8 {
                for (i, slot) in slots_mut(&mut s, other)[..4].iter_mut().enumerate() {
                    *slot = 70 + 10 * other + i as u8;
                }
                goals_mut(&mut s, other)[..4].copy_from_slice(&[2, 1, 2, 1]);
            }
            slots_mut(&mut s, cup)[..2].copy_from_slice(&[2, 3]);
            let mut away_wins = s.clone();
            goals_mut(&mut away_wins, cup)[..2].copy_from_slice(&[1, 2]);
            let rt = Runtime {
                relegation_mode,
                ..Runtime::default()
            };
            [s, away_wins].map(|mut s| {
                cup_round_complete(&mut s, &rt, &mut Rng::new(5), 0x0d, &mut never_asked);
                std::array::from_fn::<i32, 3, _>(|m| s.managers[m].balance - 1_000)
            })
        };
        with_layout(&MOD2026, || {
            // Cup rows 1..3: Champions League, Conference League, Europa League.
            for (cup, win, lose) in [
                (1, 900_000, 600_000),
                (2, 500_000, 300_000),
                (3, 700_000, 500_000),
            ] {
                assert_eq!(play(cup, 5, 0), [[win, lose, 0], [lose, win, 0]]);
                assert_eq!(play(cup, 4, 0), [[0; 3]; 2]);
            }
            // The relegation play-offs borrow cup row 1.
            assert_eq!(play(1, 5, 1), [[0; 3]; 2]);
        });
        with_layout(&ORIGINAL, || assert_eq!(play(1, 5, 0), [[0; 3]; 2]));
    }

    /// MOD2026 (PRD R48): the first of two equal clubs wins half of the finals; with the
    /// original's odds (`mod2026` off, under the mod's rules of a final) it has the home
    /// advantage.
    #[test]
    fn mod_finals_are_on_neutral_ground() {
        use crate::league_layout::{MOD2026, with_layout};
        use crate::matchsim::matchday_play;
        const DAYS: u32 = 8_000;
        // The share of finals the first club won, in thousandths.
        let first_wins = |cup_mask: u8, mod2026: bool| {
            let mut rng = Rng::new(7);
            let mut rt = Runtime {
                mod2026,
                ..Runtime::default()
            };
            let cups = (0..4u8).filter(|cup| cup_mask >> cup & 1 != 0);
            let mut start = GameState::zeroed();
            start.manager_count = 1;
            start.managers[0].team = 1;
            start.event_state[..4].fill(5);
            start.euro_second_leg_pending = [1; 3];
            for cup in 0..4u8 {
                for (i, slot) in slots_mut(&mut start, cup)[..2].iter_mut().enumerate() {
                    *slot = 70 + 10 * cup + i as u8;
                }
            }
            for c in &mut start.clubs {
                c.strength = [60; 3];
                c.base_strength = [50; 3];
                c.strength_1e = [50; 3];
                c.morale = 44;
            }
            let (mut wins, mut finals) = (0, 0);
            for _ in 0..DAYS {
                let mut s = start.clone();
                matchday_play(
                    &mut s,
                    &mut rt,
                    &mut rng,
                    &mut CupHooks::default(),
                    0,
                    cup_mask,
                );
                for cup in cups.clone() {
                    let [mut first, second] = [goals(&s, cup)[0], goals(&s, cup)[1]];
                    while first > 9 {
                        first -= 10;
                    }
                    assert_ne!(first, second);
                    wins += u32::from(first > second);
                    finals += 1;
                }
            }
            wins * 1000 / finals
        };
        for cup_mask in [0x01, 0x0e] {
            let share = with_layout(&MOD2026, || first_wins(cup_mask, true));
            assert!((485..=515).contains(&share), "{cup_mask:#x}: {share}");
            let share = with_layout(&MOD2026, || first_wins(cup_mask, false));
            assert!(share > 530, "{cup_mask:#x}: {share}");
        }
    }

    /// MOD2026 (PRD R48): no European final asks for a draw; its pairing is shown like the
    /// DFB-Pokal final's. The original asks.
    #[test]
    fn mod_european_final_has_no_draw_question() {
        use crate::league_layout::{MOD2026, ORIGINAL, with_layout};
        let mut s = GameState::zeroed();
        s.options[SHOW_DRAW_OPTION..][..2].fill(1);
        for cup in 1..4u8 {
            s.event_state[usize::from(cup)] = 4;
            with_layout(&MOD2026, || {
                assert!(cup_draw_screen_open(&s, cup, &mut never_asked));
            });
            with_layout(&ORIGINAL, || {
                assert!(!cup_draw_screen_open(&s, cup, &mut |_| false));
            });
            // The semi-finals are still drawn.
            s.event_state[usize::from(cup)] = 3;
            with_layout(&MOD2026, || {
                assert!(!cup_draw_screen_open(&s, cup, &mut |_| false));
            });
        }
        // The setting still switches the screens off.
        s.event_state[1] = 4;
        s.options[SHOW_DRAW_OPTION + 1] = 0;
        with_layout(&MOD2026, || {
            assert!(!cup_draw_screen_open(&s, 1, &mut never_asked));
        });
    }

    #[test]
    fn mod_fixup_frees_the_first_final_day() {
        use crate::league_layout::{
            MOD_EURO_FREE_WEEK, MOD2026, ORIGINAL, mod_knockout_calendar, with_layout,
        };
        with_layout(&MOD2026, || {
            // A knock-out season from before the single final: both days of the final.
            let old = || {
                let mut s = GameState::program_start();
                s.week_competitions = mod_knockout_calendar();
                s.week_competitions[MOD_EURO_FREE_WEEK] = 0x70;
                s
            };
            // The final drawn, no leg played.
            let mut s = old();
            s.season_week = 70;
            s.event_state[1..4].fill(5);
            mod_single_final_fixup(&mut s);
            assert_eq!(s.week_competitions, mod_knockout_calendar());
            assert_eq!(s.euro_second_leg_pending, [1; 3]);
            // Earlier in the season nothing but the calendar changes.
            let mut s = old();
            s.season_week = 40;
            s.event_state[1..4].fill(3);
            mod_single_final_fixup(&mut s);
            assert_eq!(s.week_competitions, mod_knockout_calendar());
            assert_eq!(s.euro_second_leg_pending, [0; 3]);
            // After the final (the play-off's days are no European days) nothing changes.
            let mut s = old();
            s.week_competitions = mod_knockout_calendar();
            s.season_week = 85;
            s.event_state[1..4].fill(5);
            let before = s.clone();
            mod_single_final_fixup(&mut s);
            assert!(s == before);
            // A season with the league phase has its own calendar: nothing changes.
            let mut s = GameState::program_start();
            s.season_week = 80;
            s.event_state[1..4].fill(5);
            let before = s.clone();
            mod_single_final_fixup(&mut s);
            assert!(s == before);
        });
        assert_eq!(ORIGINAL.week_competitions[MOD_EURO_FREE_WEEK], 0x70);
    }

    #[test]
    #[should_panic(expected = "no first legs")]
    fn the_dfb_cup_has_no_ties_over_two_legs() {
        cup_tie_winner(&GameState::zeroed(), 0, 0);
    }

    #[test]
    fn amateur_home_swap_rule() {
        let rt = Runtime::default();
        let swapped = |round: u8, pair: [u8; 2]| {
            let mut s = GameState::zeroed();
            s.event_state[0] = round;
            slots_mut(&mut s, 0)[..2].copy_from_slice(&pair);
            amateur_home_swaps(&mut s, &rt, 2);
            [slots(&s, 0)[0], slots(&s, 0)[1]] != pair
        };
        for round in 1..=3 {
            assert!(swapped(round, [3, 40]), "round {round}");
        }
        assert!(!swapped(4, [3, 40]));
        assert!(swapped(1, [20, 40]), "2. Bundesliga club is professional");
        assert!(!swapped(1, [41, 40]), "amateur v amateur");
        assert!(!swapped(1, [40, 3]), "amateur already at home");
        assert!(!swapped(1, [3, 20]), "no amateur");
        let mut s = GameState::zeroed();
        slots_mut(&mut s, 0)[..2].copy_from_slice(&[40, 3]);
        cup_amateur_home_swap(&mut s, &rt, 40, 3, 0);
        assert_eq!(slots(&s, 0)[..2], [40, 3], "slot 0 is a home slot");
    }

    /// Final tables 0..17 and 18..37; no holders.
    fn table_state() -> GameState {
        let mut s = GameState::zeroed();
        for i in 0..18 {
            s.league_teams[0][i] = i as u8;
        }
        for i in 0..20 {
            s.league_teams[1][i] = 18 + i as u8;
        }
        s
    }

    fn qualifiers(s: &GameState) -> [&[u8]; 3] {
        let rows = &s.competition_slots;
        let row = |c: usize| {
            let r = &rows[c * 6..c * 6 + 6];
            &r[..r.iter().position(|&t| t == NO_QUALIFIER).unwrap()]
        };
        [row(0), row(1), row(2)]
    }

    #[test]
    fn qualifiers_build_cases() {
        // (a) The champion also won the DFB-Pokal: its runner-up (club 20) plays the Cup
        // Winners' Cup; the UEFA Cup takes ranks 2..5.
        let mut s = table_state();
        s.winner_07ac = 1;
        s.dfb_cup_runner_up = 21;
        s.euro_qualified_list = [99; 10];
        let mut rt = Runtime {
            euro_qualified_count: 3,
            ..Runtime::default()
        };
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s), [&[0][..], &[20], &[1, 2, 3, 4]]);
        assert_eq!(s.competition_slots[1..6], [NO_QUALIFIER; 5]);
        assert_eq!(rt.euro_qualified_count, 6);
        assert_eq!(s.euro_qualified_list, [0, 20, 1, 2, 3, 4, 99, 99, 99, 99]);
        let base = s.clone();

        // (b) The champion holds the Champions' Cup: the runner-up takes the second place.
        let mut s = base.clone();
        s.winner_07ad = 1;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s), [&[0, 1][..], &[20], &[2, 3, 4, 5]]);
        // A holder from the table's middle qualifies itself.
        let mut s = base.clone();
        s.winner_07ad = 6;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s), [&[0, 5][..], &[20], &[1, 2, 3, 4]]);

        // (c) DS:07ac == 0 is not tested: club 0xff enters the Cup Winners' Cup.
        let mut s = base.clone();
        s.winner_07ac = 0;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s)[1], [0xff]);

        // The Cup Winners' Cup holder joins the DFB-Pokal entry.
        let mut s = base.clone();
        s.winner_07ae = 31;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s)[1], [20, 30]);

        // (d) The UEFA Cup holder is already qualified: five clubs from the table instead.
        let mut s = base.clone();
        s.winner_07af = 1;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s)[2], [1, 2, 3, 4, 5]);
        // An unqualified holder takes the first UEFA place.
        let mut s = base.clone();
        s.winner_07af = 11;
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s)[2], [10, 1, 2, 3, 4]);
        assert!(team_is_euro_qualified(&s, &rt, 10));
        assert!(!team_is_euro_qualified(&s, &rt, 5));
    }

    #[test]
    fn duplicate_table_ids_leave_uefa_places_free() {
        // Every entry is club 0, so only the champion qualifies from the table.
        let save = GameState::zeroed().to_savegame().to_bytes().unwrap();
        let mut s = GameState::from_savegame(&SaveGame::parse(&save).unwrap()).unwrap();
        let mut rt = Runtime::default();
        euro_cup_qualifiers_build(&mut s, &mut rt);
        assert_eq!(qualifiers(&s), [&[0][..], &[0xff], &[]]);
        assert_eq!(rt.euro_qualified_count, 2);
    }

    #[test]
    fn round_0_on_a_cup_day_completes_32_slots() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 31;
        for (i, t) in slots_mut(&mut s, 0).iter_mut().enumerate() {
            *t = i as u8;
        }
        goals_mut(&mut s, 0)[30..].copy_from_slice(&[0, 1]);
        cup_round_complete(&mut s, &rt, &mut Rng::new(9), 0, &mut |_| false);
        assert_eq!(s.managers[0].values_132[0], 1);
        assert_eq!(s.event_state[0], 1);
    }

    /// MOD2026: the first round draws all 64 German clubs; every Bundesliga club meets a lower
    /// club, which plays at home; the field is stored for the match day, its first half in the
    /// row; the round counter and the managers' stages are 0; the game's generator draws what
    /// the original's draw draws.
    #[test]
    fn mod_dfb_draw_takes_every_german_club() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, mod_dfb_draw_takes_every_german_club_in_the_mod);
    }

    fn mod_dfb_draw_takes_every_german_club_in_the_mod() {
        let rt = Runtime::default();
        assert!(rt.mod2026);
        let tier = |t: u8| match t {
            0..=17 => 0,
            18..=35 => 1,
            _ => 2,
        };
        for seed in 1..40 {
            let mut s = GameState::zeroed();
            s.manager_count = 2;
            s.managers[0].team = 3; // Bundesliga
            s.managers[1].team = 60; // pool
            let mut rng = Rng::new(seed);
            let mut original_rng = Rng::new(seed);
            let mut original = s.clone();
            let original_rt = Runtime {
                mod2026: false,
                ..rt.clone()
            };
            cup_draw_first_round(&mut s, &rt, &mut rng, 0, false, &mut |_| false);
            cup_draw_first_round(
                &mut original,
                &original_rt,
                &mut original_rng,
                0,
                false,
                &mut |_| false,
            );
            assert_eq!(rng, original_rng, "{seed}: the original's draws");
            assert_eq!(s.event_state[0], 0);
            assert_eq!(s.managers[0].values_132[0], 0);
            assert_eq!(s.managers[1].values_132[0], 0);
            assert_eq!(s.week_competitions[MOD_DFB_FIRST_ROUND_WEEK], 0x08);
            let field = mod_dfb_first_round(&s, &rt).expect("a stored first round");
            assert_eq!(slots(&s, 0), &field[..CUP_ROW_CELLS]);
            let mut sorted = field.to_vec();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..64).collect::<Vec<u8>>(), "{seed}: {field:?}");
            let mut kinds = [0; 4];
            for tie in field.chunks(2) {
                let (home, away) = (tier(tie[0]), tier(tie[1]));
                assert!(home >= away, "{seed}: the lower club at home {tie:?}");
                kinds[match (home, away) {
                    (2, 0) => 0,
                    (2, 1) => 1,
                    (1, 1) => 2,
                    _ => 3,
                }] += 1;
            }
            assert_eq!(kinds, [18, 10, 4, 0], "{seed}");
            // In the cup list's league order: Bundesliga ties, 2. Bundesliga among themselves,
            // then 2. Bundesliga against the lower clubs.
            let groups: Vec<u8> = field
                .chunks(2)
                .map(|t| match (tier(t[0]), tier(t[1])) {
                    (2, 0) => 0,
                    (1, 1) => 1,
                    _ => 2,
                })
                .collect();
            assert!(groups.is_sorted(), "{seed}: {groups:?}");
        }
    }

    /// MOD2026: the second half's result screens show the first half as it stood at the same
    /// minute, and its final row once the second half is decided.
    #[test]
    fn mod_dfb_second_half_screens_show_the_first_half() {
        let mut rt = Runtime::default();
        let mut s = GameState::zeroed();
        let row = |to: u8, g: u8| (to, [7; CUP_ROW_CELLS], [g; CUP_ROW_CELLS]);
        rt.dfb_first_half_periods = vec![row(45, 1), row(90, 2), row(MOD_DFB_FINAL, 3)];
        rt.dfb_first_played_half = MOD_DFB_SECOND_HALF;
        assert_eq!(
            mod_dfb_first_played_row(&s, &rt, 45),
            None,
            "not in the second half"
        );
        rt.dfb_first_round_half = MOD_DFB_SECOND_HALF;
        // A level tie in the live half: it goes on, the first half as at the minute.
        assert_eq!(mod_dfb_first_played_row(&s, &rt, 45), Some((2, row(45, 1))));
        assert_eq!(mod_dfb_first_played_row(&s, &rt, 90), Some((2, row(90, 2))));
        assert_eq!(
            mod_dfb_first_played_row(&s, &rt, 105).map(|r| r.1.0),
            Some(MOD_DFB_FINAL)
        );
        // No level tie after 90 minutes: decided, the first half's final row.
        for k in 0..CUP_ROW_CELLS / 2 {
            goals_mut(&mut s, 0)[2 * k] = 1;
        }
        assert_eq!(
            mod_dfb_first_played_row(&s, &rt, 90).map(|r| r.1.0),
            Some(MOD_DFB_FINAL)
        );
        assert_eq!(mod_dfb_first_played_row(&s, &rt, 45), Some((2, row(45, 1))));
        let mut put = GameState::zeroed();
        mod_dfb_put_row(&mut put, &row(45, 1));
        assert_eq!(mod_dfb_row(&put, 45), row(45, 1));
    }

    /// MOD2026: the two halves of the 64-club first round: the first half only decides its
    /// ties, the second half's round completion draws the 32 winners into 16 ties.
    #[test]
    fn mod_dfb_first_round_halves_draw_the_32_winners() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let mut rt = Runtime::default();
            let mut s = GameState::zeroed();
            s.manager_count = 1;
            s.managers[0].team = 40;
            let field = mod_dfb_pokal_field(&rt, &mut Rng::new(5));
            mod_dfb_store_field(&mut s, &field);
            assert_eq!(mod_dfb_first_round(&s, &rt), Some(field));
            let mut rng = Rng::new(9);
            // First half: the home clubs win.
            mod_dfb_load_half(&mut s, &field, MOD_DFB_FIRST_HALF);
            for k in 0..16 {
                goals_mut(&mut s, 0)[2 * k] = 2;
            }
            rt.dfb_first_round_half = MOD_DFB_FIRST_HALF;
            cup_round_complete(&mut s, &rt, &mut rng, 0, &mut |_| false);
            assert_eq!(s.event_state[0], 0);
            for k in 0..16 {
                rt.dfb_first_half_winners[k] = slots(&s, 0)[2 * k];
            }
            // Second half: the away clubs win.
            mod_dfb_load_half(&mut s, &field, MOD_DFB_SECOND_HALF);
            for k in 0..16 {
                goals_mut(&mut s, 0)[2 * k + 1] = 1;
            }
            rt.dfb_first_round_half = MOD_DFB_SECOND_HALF;
            cup_round_complete(&mut s, &rt, &mut rng, 0, &mut |_| false);
            assert_eq!(s.event_state[0], 1);
            let mut want: Vec<u8> = (0..16)
                .map(|k| field[2 * k])
                .chain((16..32).map(|k| field[2 * k + 1]))
                .collect();
            let mut got = slots(&s, 0).to_vec();
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want);
            assert!(s.team_tables.iter().all(|t| t.unknown_22[0] == 0));
            rt.dfb_first_round_half = 0;
            assert_eq!(mod_dfb_first_round(&s, &rt), None);
            // The manager's club (a 3. Liga club, at home in the first half) went through.
            let won = want.contains(&40);
            assert_eq!(s.managers[0].values_132[0], u8::from(won));
        });
    }

    #[test]
    fn dfb_first_round_draw() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 5;
        s.managers[0].values_132 = [0; 5];
        s.options[SHOW_DRAW_OPTION] = 1;
        s.event_state[0] = 3;
        let start = Rng::new(7);
        let mut rng = start;
        let mut asked = Vec::new();
        cup_draw_first_round(&mut s, &rt, &mut rng, 0, false, &mut |c| {
            asked.push(c);
            false
        });
        assert_eq!(asked, [0]);
        assert_eq!(s.event_state[0], 1);
        assert_eq!(s.managers[0].values_132[0], 1);

        // Replay: the human slot, then per other slot a club until it is new and unmanaged.
        let mut r = start;
        let human = r.random_range(0, 31) as usize;
        let mut drawn = [0u8; 32];
        drawn[human] = 5;
        for i in (0..32).filter(|&i| i != human) {
            drawn[i] = loop {
                let t = r.random_range(0, 57) as u8;
                if t != 5 && !drawn[..i].contains(&t) {
                    break t;
                }
            };
        }
        assert_eq!(rng, r);
        let mut sorted = slots(&s, 0).to_vec();
        sorted.sort();
        let mut expected = drawn.to_vec();
        expected.sort();
        assert_eq!(sorted, expected);
        assert!(sorted.windows(2).all(|w| w[0] != w[1]));
        assert!(sorted.iter().all(|&t| t <= 57));
        // After the amateur rule no amateur is away against a professional club.
        let row = slots(&s, 0);
        for s in (1..32).step_by(2) {
            assert!(!(row[s] >= 38 && row[s - 1] < 38), "slot {s}: {row:?}");
        }

        // Switched off, the dialog never appears.
        let mut s2 = GameState::zeroed();
        cup_draw_first_round(&mut s2, &rt, &mut Rng::new(7), 0, false, &mut never_asked);
    }

    /// Cups 2 and 3 hold foreign clubs 64..=127; manager 0's club 7 qualified for cup 1.
    fn euro_draw_state() -> GameState {
        let mut s = GameState::zeroed();
        for (i, t) in (64..128).enumerate() {
            slots_mut(&mut s, 2 + (i / 32) as u8)[i % 32] = t;
        }
        s.competition_slots = [NO_QUALIFIER; 18];
        s.competition_slots[0] = 7;
        s.manager_count = 1;
        s.managers[0].team = 7;
        s.euro_second_leg_pending = [1; 3];
        s.cup_first_leg_goals = [9; 96];
        s
    }

    #[test]
    fn euro_first_round_draw() {
        let rt = Runtime::default();
        let mut s = euro_draw_state();
        let mut rng = Rng::new(11);
        cup_draw_first_round(&mut s, &rt, &mut rng, 1, false, &mut never_asked);
        let row = slots(&s, 1);
        assert_eq!(row.iter().filter(|&&t| t == 7).count(), 1);
        assert_ne!(row[0], 7, "slot 0 never gets a German qualifier");
        let foreign: Vec<u8> = row.iter().copied().filter(|&t| t != 7).collect();
        assert_eq!(foreign.len(), 31);
        assert!(foreign.iter().all(|&t| (128..=199).contains(&t)));
        let mut sorted = foreign.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 31);
        assert_eq!(s.managers[0].values_132[1], 1);
        assert_eq!(s.euro_second_leg_pending, [0, 1, 1]);
        assert_eq!(s.cup_first_leg_goals, [0; 96]);
        assert_eq!(s.event_state[1], 1);

        // Cup 2 compares with cups 1 and 3 and keeps the first legs.
        let mut s = euro_draw_state();
        cup_draw_first_round(&mut s, &rt, &mut rng, 2, false, &mut never_asked);
        assert_eq!(s.cup_first_leg_goals, [9; 96]);
        assert_eq!(s.managers[0].values_132[2], NOT_IN_CUP);
        assert!(
            slots(&s, 2)
                .iter()
                .all(|&t| t >= 64 && !slots(&s, 3).contains(&t))
        );

        // Redisplay: the dialog opens, nothing is drawn.
        let mut s = euro_draw_state();
        s.options[SHOW_DRAW_OPTION + 1] = 1;
        let before = s.clone();
        let mut rng = Rng::new(11);
        let mut asked = 0;
        cup_draw_first_round(&mut s, &rt, &mut rng, 1, true, &mut |_| {
            asked += 1;
            true
        });
        assert_eq!(asked, 1);
        assert_eq!(rng, Rng::new(11));
        let mut expected = before;
        expected.event_state[1] = 1;
        assert_eq!(s, expected);
    }

    /// MOD2026: every European cup draws from its own field, also when the other cups' rows
    /// still hold clubs of it (a save from before the fields).
    #[test]
    fn mod_euro_draw_takes_the_cups_own_field() {
        let rt = Runtime {
            mod2026: true,
            ..Runtime::default()
        };
        for cup in 1..=3u8 {
            let (lo, hi) = MOD_EURO_FIELDS[usize::from(cup) - 1];
            let mut s = euro_draw_state();
            s.competition_slots = [NO_QUALIFIER; 18];
            s.competition_slots[usize::from(cup - 1) * 6] = 7;
            for other in (1..=3u8).filter(|&o| o != cup) {
                for (i, slot) in slots_mut(&mut s, other).iter_mut().enumerate() {
                    *slot = lo + (i as u8) % (hi - lo + 1);
                }
            }
            cup_draw_first_round(&mut s, &rt, &mut Rng::new(11), cup, false, &mut never_asked);
            let row = slots(&s, cup);
            assert_eq!(row.iter().filter(|&&t| t == 7).count(), 1, "cup {cup}");
            let mut foreign: Vec<u8> = row.iter().copied().filter(|&t| t != 7).collect();
            assert!(
                foreign.iter().all(|t| (lo..=hi).contains(t)),
                "cup {cup}: {row:?}"
            );
            foreign.sort();
            foreign.dedup();
            assert_eq!(foreign.len(), 31, "cup {cup}");
        }
        // The fields are the foreign clubs, each once.
        let mut all: Vec<u8> = MOD_EURO_FIELDS
            .iter()
            .flat_map(|&(lo, hi)| lo..=hi)
            .collect();
        all.sort();
        assert_eq!(
            all,
            (FIRST_FOREIGN_TEAM..=LAST_FOREIGN_TEAM).collect::<Vec<u8>>()
        );
    }

    #[test]
    fn ties_extra_time_marks_level_ties() {
        let mut s = GameState::zeroed();
        s.manager_count = 2;
        s.managers[0].team = 10;
        s.managers[1].team = 15;
        slots_mut(&mut s, 0)[..6].copy_from_slice(&[10, 11, 12, 13, 14, 15]);
        goals_mut(&mut s, 0)[..6].copy_from_slice(&[1, 1, 2, 1, 0, 0]);
        let mut rt = Runtime {
            manager_plays_now: [1; MANAGER_SLOTS],
            ..Runtime::default()
        };
        let mut rng = Rng::new(5);
        let mut hooks = CupHooks::default();
        assert!(cup_check_ties_extra_time(
            &mut s, &mut rt, &mut rng, &mut hooks, 1, 6, false
        ));
        assert_eq!(goals(&s, 0)[..6], [11, 1, 2, 1, 10, 0]);
        // The away club's manager is not flagged (cups.md §11.3); slots 2.. are untouched.
        assert_eq!(rt.manager_plays_now, [1, 0, 1, 1]);
        assert_eq!(rt.live_match_shown, 1);
        assert_eq!(rng, Rng::new(5));

        // Still level after extra time (+10 apart): penalties decide.
        goals_mut(&mut s, 0)[4] = 0;
        assert!(cup_check_ties_extra_time(
            &mut s, &mut rt, &mut rng, &mut hooks, 1, 2, true
        ));
        let g = goals(&s, 0);
        assert!(g[0] >= 0x16 && g[0] - 0x14 != g[1], "{g:?}");

        // European cups: only return legs of level ties count; no manager flag.
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 20;
        slots_mut(&mut s, 1)[..2].copy_from_slice(&[64, 65]);
        slots_mut(&mut s, 2)[..2].copy_from_slice(&[20, 66]);
        s.euro_second_leg_pending = [0, 1, 1];
        s.cup_first_leg_goals = [1; 96];
        for cup in 1..4 {
            goals_mut(&mut s, cup)[..2].copy_from_slice(&[1, 1]);
        }
        goals_mut(&mut s, 3)[0] = 2;
        let mut rt = Runtime::default();
        assert!(cup_check_ties_extra_time(
            &mut s, &mut rt, &mut rng, &mut hooks, 0x0e, 2, false
        ));
        assert_eq!(goals(&s, 1)[0], 1, "first leg");
        assert_eq!(goals(&s, 2)[0], 11);
        assert_eq!(goals(&s, 3)[0], 2, "decided on aggregate");
        assert_eq!(rt.manager_plays_now, [0; MANAGER_SLOTS]);
        assert_eq!(rt.live_match_shown, 1);
    }

    #[test]
    fn dfb_round_complete_and_next_draw() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 13;
        s.event_state[0] = 4;
        slots_mut(&mut s, 0)[..4].copy_from_slice(&[10, 11, 12, 13]);
        goals_mut(&mut s, 0)[..4].copy_from_slice(&[12, 1, 1, 3]);
        let start = Rng::new(9);
        let mut rng = start;
        cup_round_complete(&mut s, &rt, &mut rng, 0, &mut never_asked);
        assert_eq!(s.managers[0].values_132[0], 5);
        assert_eq!(s.event_state[0], 5);
        assert_eq!(s.cup_results, [[0; 2]; 64]);
        let mut finalists = [slots(&s, 0)[0], slots(&s, 0)[1]];
        finalists.sort();
        assert_eq!(finalists, [10, 13]);
        assert_eq!(draws(start, rng), 40);
        assert_eq!((s.winner_07ac, s.dfb_cup_runner_up), (0, 0));
    }

    /// Records the screen hooks of the draws.
    #[derive(Default)]
    struct DrawLog {
        answer: bool,
        asked: Vec<u8>,
        /// (cup, slot, team, round counter while animating)
        slots: Vec<(u8, u8, u8, u8)>,
        closed: Vec<(u8, u8)>,
        winners: Vec<(u8, u8)>,
    }

    impl CupDrawUi for DrawLog {
        fn ask(&mut self, cup: u8) -> bool {
            self.asked.push(cup);
            self.answer
        }
        fn animate_slot(&mut self, state: &GameState, cup: u8, slot: u8, team: u8) {
            self.slots
                .push((cup, slot, team, state.event_state[usize::from(cup)]));
        }
        fn close(&mut self, state: &mut GameState, cup: u8) {
            self.closed.push((cup, state.event_state[usize::from(cup)]));
        }
        fn title_winner(&mut self, _: &GameState, m: u8, comp: u8) {
            self.winners.push((m, comp));
        }
    }

    #[test]
    fn shown_first_round_animates_every_slot_with_the_same_draws() {
        let rt = Runtime::default();
        let setup = || {
            let mut s = GameState::zeroed();
            s.manager_count = 1;
            s.managers[0].team = 5;
            s.options[SHOW_DRAW_OPTION] = 1;
            s
        };
        let mut plain = setup();
        let mut rng_plain = Rng::new(7);
        cup_draw_first_round(&mut plain, &rt, &mut rng_plain, 0, false, &mut |_: u8| {
            false
        });
        let mut shown = setup();
        let mut rng_shown = Rng::new(7);
        let mut log = DrawLog {
            answer: true,
            ..Default::default()
        };
        cup_draw_first_round(&mut shown, &rt, &mut rng_shown, 0, false, &mut log);
        assert_eq!(rng_shown, rng_plain, "watching draws no random number");
        assert_eq!(shown, plain);
        assert_eq!(log.asked, [0]);
        // Every slot in order, the human club's too, before the amateur rule; round 0.
        assert_eq!(log.slots.len(), 32);
        assert!(
            log.slots
                .iter()
                .enumerate()
                .all(|(i, x)| x.1 == i as u8 && x.3 == 0)
        );
        assert!(log.slots.iter().any(|x| x.2 == 5));
        let mut teams: Vec<u8> = log.slots.iter().map(|x| x.2).collect();
        let mut row = slots(&shown, 0).to_vec();
        teams.sort();
        row.sort();
        assert_eq!(teams, row);
        assert_eq!(log.closed, [(0, 1)]);

        // Declined: no animation and no close.
        let mut log = DrawLog::default();
        cup_draw_first_round(&mut setup(), &rt, &mut Rng::new(7), 0, false, &mut log);
        assert_eq!(
            (log.asked.len(), log.slots.len(), log.closed.len()),
            (1, 0, 0)
        );
    }

    #[test]
    fn shown_euro_redisplay_animates_the_existing_draw() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.options[SHOW_DRAW_OPTION + 1] = 1;
        for (i, t) in slots_mut(&mut s, 2).iter_mut().enumerate() {
            *t = 64 + i as u8;
        }
        let before = slots(&s, 2).to_vec();
        let mut rng = Rng::new(3);
        let mut log = DrawLog {
            answer: true,
            ..Default::default()
        };
        cup_draw_first_round(&mut s, &rt, &mut rng, 2, true, &mut log);
        assert_eq!(rng, Rng::new(3));
        assert_eq!(slots(&s, 2), before);
        let teams: Vec<u8> = log.slots.iter().map(|x| x.2).collect();
        assert_eq!(teams, before);
        assert_eq!(log.closed, [(2, 1)]);
    }

    #[test]
    fn shown_next_round_animates_with_the_old_round_counter() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.options[SHOW_DRAW_OPTION] = 1;
        s.event_state[0] = 2;
        for i in 0..8 {
            slots_mut(&mut s, 0)[2 * i] = i as u8;
        }
        let mut log = DrawLog {
            answer: true,
            ..Default::default()
        };
        cup_draw_next_round(&mut s, &rt, &mut Rng::new(5), 0, &mut log);
        assert_eq!(log.slots.len(), 8);
        assert!(log.slots.iter().all(|x| x.3 == 2));
        assert_eq!(log.closed, [(0, 3)]);
    }

    #[test]
    fn won_finals_show_the_title_screen() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.manager_count = 2;
        s.managers[1].team = 11;
        s.event_state[0] = 5;
        slots_mut(&mut s, 0)[..2].copy_from_slice(&[10, 11]);
        goals_mut(&mut s, 0)[..2].copy_from_slice(&[0, 2]);
        let mut log = DrawLog::default();
        cup_round_complete(&mut s, &rt, &mut Rng::new(9), 0, &mut log);
        assert_eq!(log.winners, [(1, 1)]);
        assert!(log.asked.is_empty());

        // European cup 2, return leg of the final won by manager 0's club.
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 3;
        s.event_state[1] = 5;
        s.euro_second_leg_pending = [1; 3];
        slots_mut(&mut s, 2)[..2].copy_from_slice(&[3, 70]);
        goals_mut(&mut s, 2)[..2].copy_from_slice(&[2, 0]);
        let mut log = DrawLog::default();
        cup_round_complete(&mut s, &rt, &mut Rng::new(9), 0x0d, &mut log);
        assert!(log.winners.contains(&(0, 3)), "{:?}", log.winners);
    }

    #[test]
    fn dfb_final_sets_winner_and_runner_up() {
        let rt = Runtime::default();
        let final_state = |g: [u8; 2]| {
            let mut s = GameState::zeroed();
            s.manager_count = 1;
            s.managers[0].team = 11;
            s.event_state[0] = 5;
            slots_mut(&mut s, 0)[..2].copy_from_slice(&[10, 11]);
            goals_mut(&mut s, 0)[..2].copy_from_slice(&g);
            s
        };
        let mut s = final_state([0, 2]);
        let mut rng = Rng::new(9);
        cup_round_complete(&mut s, &rt, &mut rng, 0, &mut never_asked);
        assert_eq!((s.winner_07ac, s.dfb_cup_runner_up), (12, 11));
        assert_eq!(s.managers[0].values_132[0], 6);
        assert_eq!(slots(&s, 0)[..2], [10, 11], "the final's pairing is kept");
        assert_eq!(goals(&s, 0)[..2], [0, 2], "the final's goals are kept");
        assert_eq!(rng, Rng::new(9));

        // Penalties 4:3: the home byte loses its +20 for good.
        let mut s = final_state([24, 3]);
        cup_round_complete(&mut s, &rt, &mut rng, 0, &mut never_asked);
        assert_eq!((s.winner_07ac, s.dfb_cup_runner_up), (11, 12));
        assert_eq!(goals(&s, 0)[..2], [4, 3]);
        assert_eq!(
            s.managers[0].values_132[0], 0,
            "a lost final changes no stage"
        );
    }

    #[test]
    fn euro_legs_and_final() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 9;
        s.event_state[1..4].copy_from_slice(&[5; 3]);
        s.euro_second_leg_pending = [0, 1, 1];
        s.winner_07ae = 5;
        // Cup 1: first leg of the final, 2:1 for club 70.
        slots_mut(&mut s, 1)[..2].copy_from_slice(&[70, 7]);
        goals_mut(&mut s, 1)[..2].copy_from_slice(&[2, 1]);
        // Cup 2: return leg; club 80 (first leg away, 0:1) wins 3:0, a foreign holder.
        slots_mut(&mut s, 2)[..2].copy_from_slice(&[80, 81]);
        s.cup_first_leg_goals[32..34].copy_from_slice(&[0, 1]);
        goals_mut(&mut s, 2)[..2].copy_from_slice(&[3, 0]);
        // Cup 3: return leg; club 9 wins 0:2 after 0:0.
        slots_mut(&mut s, 3)[..2].copy_from_slice(&[90, 9]);
        goals_mut(&mut s, 3)[..2].copy_from_slice(&[0, 2]);
        let mut rng = Rng::new(9);
        cup_round_complete(&mut s, &rt, &mut rng, 0x0d, &mut never_asked);
        assert_eq!(s.euro_second_leg_pending, [1, 0, 0]);
        assert_eq!(
            s.cup_first_leg_goals[..2],
            [1, 2],
            "re-oriented to the return leg"
        );
        assert_eq!(slots(&s, 1)[..2], [7, 70], "venues swapped");
        assert_eq!((s.winner_07ae, s.winner_07af), (0, 10));
        assert_eq!(s.managers[0].values_132[3], 6);
        assert_eq!(slots(&s, 2)[..2], [80, 81]);
        assert_eq!(slots(&s, 3)[..2], [90, 9], "the final's pairing is kept");
        assert_eq!(s.cup_results, [[0; 2]; 64], "cleared after a first leg");
        assert_eq!(rng, Rng::new(9), "no draw after the finals");

        // A level semi-final return leg: the club of slot s + 1 goes through, the next round
        // of every European cup is drawn.
        let mut s = GameState::zeroed();
        s.event_state[1..4].copy_from_slice(&[4; 3]);
        s.euro_second_leg_pending = [1; 3];
        for cup in 1..4 {
            slots_mut(&mut s, cup)[..4].copy_from_slice(&[64, 65, 66, 67]);
        }
        let start = rng;
        cup_round_complete(&mut s, &rt, &mut rng, 0x0d, &mut never_asked);
        assert_eq!(draws(start, rng), 120);
        for cup in 1..4 {
            let mut f = [slots(&s, cup)[0], slots(&s, cup)[1]];
            f.sort();
            assert_eq!(f, [65, 67]);
        }
        assert_eq!(s.event_state[1..4], [5; 3]);
    }

    #[test]
    fn shown_semi_final_draw_gives_amateurs_home_advantage() {
        let rt = Runtime::default();
        let quarter_finals_played = || {
            let mut s = GameState::zeroed();
            s.event_state[0] = 3;
            for (i, t) in [40, 1, 41, 2].into_iter().enumerate() {
                slots_mut(&mut s, 0)[2 * i] = t;
            }
            s
        };
        let seed = (0..1000)
            .find(|&seed| {
                let mut s = quarter_finals_played();
                cup_draw_next_round(&mut s, &rt, &mut Rng::new(seed), 0, &mut never_asked);
                let row = slots(&s, 0);
                (1..4).step_by(2).any(|i| row[i] >= 38 && row[i - 1] < 38)
            })
            .expect("a draw with an amateur away against a professional");
        let mut unshown = quarter_finals_played();
        let mut rng_unshown = Rng::new(seed);
        cup_draw_next_round(&mut unshown, &rt, &mut rng_unshown, 0, &mut never_asked);
        let mut shown = quarter_finals_played();
        shown.options[SHOW_DRAW_OPTION] = 1;
        let mut rng_shown = Rng::new(seed);
        cup_draw_next_round(&mut shown, &rt, &mut rng_shown, 0, &mut |_| true);
        assert_eq!(rng_shown, rng_unshown);
        let row = slots_mut(&mut unshown, 0);
        for i in (1..4).step_by(2) {
            if row[i] >= 38 && row[i - 1] < 38 {
                row.swap(i - 1, i);
            }
        }
        unshown.options[SHOW_DRAW_OPTION] = 1;
        assert_eq!(shown, unshown);
        assert_eq!(shown.event_state[0], 4);
    }

    #[test]
    fn dfb_final_draw_is_shown_without_asking() {
        let rt = Runtime::default();
        let mut s = GameState::zeroed();
        s.options[SHOW_DRAW_OPTION] = 1;
        s.event_state[0] = 4;
        assert!(cup_draw_screen_open(&s, 0, &mut never_asked));
        cup_draw_next_round(&mut s, &rt, &mut Rng::new(3), 0, &mut never_asked);
        assert_eq!(s.event_state[0], 5);
    }

    #[test]
    fn relegation_round_leaves_cups_two_and_three_alone() {
        let rt = Runtime {
            relegation_mode: 1,
            ..Runtime::default()
        };
        let mut s = GameState::zeroed();
        s.event_state[1] = 5;
        for cup in 1..4 {
            slots_mut(&mut s, cup)[..2].copy_from_slice(&[0x40 + cup, 0x50 + cup]);
            goals_mut(&mut s, cup)[..2].copy_from_slice(&[cup, 2 * cup]);
        }
        for (i, g) in s.cup_first_leg_goals.iter_mut().enumerate() {
            *g = i as u8;
        }
        let untouched = |s: &GameState| {
            (
                s.euro_second_leg_pending[1..].to_vec(),
                s.cup_pairings.as_flattened()[64..].to_vec(),
                s.cup_results.as_flattened()[64..].to_vec(),
                s.cup_first_leg_goals[32..].to_vec(),
            )
        };
        let before = untouched(&s);
        let mut rng = Rng::new(5);
        cup_round_complete(&mut s, &rt, &mut rng, 1, &mut never_asked);
        assert_eq!(untouched(&s), before);
        assert_eq!(
            s.euro_second_leg_pending[0], 1,
            "cup row 1 played its first leg"
        );
        assert_eq!(rng, Rng::new(5));
    }

    #[test]
    fn relegation_match_borrows_and_restores_cup_one() {
        let mut s = GameState::zeroed();
        s.day_counter = 320;
        s.league_teams[0][15] = 15;
        s.league_teams[1][2] = 20;
        for club in [15, 20] {
            let c = &mut s.clubs[club];
            c.strength = [60; 3];
            c.base_strength = [50; 3];
            c.strength_1e = [50; 3];
            c.morale = 44;
        }
        s.event_state[1] = 2;
        slots_mut(&mut s, 1)[..2].copy_from_slice(&[100, 101]);
        goals_mut(&mut s, 1)[..2].copy_from_slice(&[3, 4]);
        s.cup_first_leg_goals[..2].copy_from_slice(&[5, 6]);
        s.relegation_result = 0x55;
        let borrowed = |s: &GameState| {
            (
                [slots(s, 1)[0], slots(s, 1)[1]],
                [goals(s, 1)[0], goals(s, 1)[1]],
                [s.cup_first_leg_goals[0], s.cup_first_leg_goals[1]],
            )
        };
        let before = borrowed(&s);
        let mut rt = Runtime::default();
        let mut rng = Rng::new(21);

        let mut hooks = CupHooks::default();
        matchday_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
        assert_eq!(hooks.gates, [(20, 15)]);
        let after = &hooks.after_round[0];
        assert_eq!(
            s.relegation_first_leg,
            [after.cup_first_leg_goals[0], after.cup_first_leg_goals[1]]
        );
        assert_eq!(
            s.relegation_first_leg,
            [goals(after, 1)[1], goals(after, 1)[0]]
        );
        assert_eq!(s.euro_second_leg_pending[0], 1);
        assert_eq!(s.relegation_result, 0x55);
        assert_eq!(borrowed(&s), before);
        assert_eq!((rt.relegation_mode, s.event_state[1]), (0, 5));

        let mut hooks = CupHooks::default();
        matchday_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
        assert_eq!(hooks.gates, [(15, 20)]);
        let after = &hooks.after_round[0];
        assert_eq!(after.cup_first_leg_goals[..2], s.relegation_first_leg);
        assert_eq!(s.relegation_result, cup_tie_winner(after, 1, 0));
        assert!(
            [0, 1].contains(&s.relegation_result),
            "decided by penalties at the latest"
        );
        assert_eq!(s.euro_second_leg_pending[0], 0);
        assert_eq!(borrowed(&s), before);
        assert_eq!(rt.relegation_mode, 0);
    }

    #[test]
    fn mod_dfb_draw_uses_league_clubs_once() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            for seed in 0..20 {
                let mut s = GameState::zeroed();
                s.manager_count = 1;
                s.managers[0].team = 20;
                s.event_state[0] = 3;
                let mut rng = Rng::new(seed);
                cup_draw_first_round(&mut s, &rt, &mut rng, 0, false, &mut |_| false);
                let mut sorted = mod_dfb_first_round(&s, &rt)
                    .expect("a first round")
                    .to_vec();
                sorted.sort();
                assert_eq!(sorted, (0..64).collect::<Vec<u8>>(), "seed {seed}");
            }
        });
    }

    /// Mod final tables in reverse id order (the Bundesliga's 1st is club 17, its 18th club 0;
    /// the 2. Bundesliga runs 35..=18, the 3. Liga 55..=36), club records marked with their id.
    fn reversed_mod_state() -> GameState {
        let mut s = identity_state();
        for t in 0..3 {
            let ids = layout().team_ids(t);
            for (i, id) in ids.rev().enumerate() {
                s.league_teams[t][i] = id;
            }
        }
        s
    }

    /// The slot that holds the record marked `id`.
    fn slot_of(s: &GameState, id: u8) -> u8 {
        (0..64).find(|&slot| marker(s, slot) == id).unwrap()
    }

    /// The league tier of slot `slot` (3 for the pool).
    fn tier_of(slot: u8) -> usize {
        (0..3)
            .find(|&t| layout().team_ids(t).contains(&slot))
            .unwrap_or(3)
    }

    #[test]
    fn package_moves_only_the_configured_places() {
        use crate::league_layout::{LeagueLayout, with_layout};
        for direct in 0..=4 {
            for playoff in [false, true] {
                let spec = Box::leak(Box::new(LeagueLayout::package(
                    [20, 18, 20], [direct; 3], [playoff, playoff, false],
                )));
                with_layout(spec, || {
                    for lower_wins in [false, true] {
                        let mut state = reversed_mod_state();
                        state.relegation_result = u8::from(lower_wins);
                        state.ds_05b8[SECOND_PLAYOFF_RESULT] = u8::from(lower_wins);
                        let before = state.league_teams;
                        let n = usize::from(direct);
                        for t in 0..2 {
                            let last = usize::from(spec.team_count[t]) - 1 - n;
                            assert_eq!(relegation_playoff_pairing(&state, t),
                                [before[t][last], before[t + 1][n]]);
                        }
                        season_promotion_relegation(&mut state, &Runtime::default(), &mut Rng::new(7));
                        let moves = n + usize::from(playoff && lower_wins);
                        for t in 0..3 {
                            let row = &before[t][..usize::from(spec.team_count[t])];
                            for (place, id) in row.iter().enumerate() {
                                let expected = if t > 0 && place < moves {
                                    t - 1
                                } else if place >= row.len() - if t == 2 { n } else { moves } {
                                    t + 1
                                } else {
                                    t
                                };
                                assert_eq!(tier_of(slot_of(&state, *id)), expected);
                            }
                        }
                    }
                });
            }
        }
    }

    #[test]
    fn mod_promotion_relegation_applies_the_2026_rules() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            let ends_in = |s: &GameState, ids: &[u8]| -> Vec<usize> {
                ids.iter().map(|&id| tier_of(slot_of(s, id))).collect()
            };
            let unchanged_clubs = |s: &GameState| {
                let mut markers: Vec<u8> = (0..64).map(|slot| marker(s, slot)).collect();
                markers.sort_unstable();
                assert!(markers.iter().copied().eq(0..64));
            };

            // Both play-offs won by the lower club.
            let mut s = reversed_mod_state();
            s.relegation_result = 1;
            s.ds_05b8[SECOND_PLAYOFF_RESULT] = 1;
            season_promotion_relegation(&mut s, &rt, &mut Rng::new(4));
            // Bundesliga 16th..18th, 2. Bundesliga 1st..3rd.
            assert_eq!(ends_in(&s, &[2, 1, 0]), [1; 3]);
            assert_eq!(ends_in(&s, &[35, 34, 33]), [0; 3]);
            // 2. Bundesliga 16th..18th, 3. Liga 1st..3rd.
            assert_eq!(ends_in(&s, &[20, 19, 18]), [2; 3]);
            assert_eq!(ends_in(&s, &[55, 54, 53]), [1; 3]);
            // 3. Liga 17th..20th and four pool clubs swap.
            assert_eq!(ends_in(&s, &[39, 38, 37, 36]), [3; 4]);
            assert_eq!(
                ends_in(&s, &[56, 57, 58, 59, 60, 61, 62, 63])
                    .iter()
                    .filter(|&&t| t == 2)
                    .count(),
                4
            );
            assert_eq!(ends_in(&s, &[3, 32, 52, 40]), [0, 1, 2, 2]);
            unchanged_clubs(&s);
            assert_eq!(s.competition_rounds, [1, 1, 1]);

            // Both play-offs won by the higher club.
            let mut s = reversed_mod_state();
            (s.relegation_result, s.ds_05b8[SECOND_PLAYOFF_RESULT]) = (0, 0);
            season_promotion_relegation(&mut s, &rt, &mut Rng::new(4));
            assert_eq!(ends_in(&s, &[2, 1, 0]), [0, 1, 1]);
            assert_eq!(ends_in(&s, &[35, 34, 33]), [0, 0, 1]);
            assert_eq!(ends_in(&s, &[20, 19, 18]), [1, 2, 2]);
            assert_eq!(ends_in(&s, &[55, 54, 53]), [1, 1, 2]);
            unchanged_clubs(&s);
        });
    }

    /// MOD2026: the pool clubs with the best reputation come up (PRD R11), not the fixed
    /// slots of the original's replacement rule.
    #[test]
    fn mod_pool_clubs_come_up_by_reputation() {
        use crate::league_layout::{MOD2026, with_layout};
        const SEED: u16 = 2026;
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            let mut s = reversed_mod_state();
            // Four pool clubs lead by more than the luck of the pick.
            let reputations = [50, 20, 60, 20, 20, 70, 20, 80];
            for (slot, reputation) in (56..64).zip(reputations) {
                s.team_tables[slot].unknown_2f = [0, reputation, 0];
            }
            let start = Rng::new(SEED);
            let mut rng = start;
            season_promotion_relegation(&mut s, &rt, &mut rng);
            // One draw per pool club that is still down: 8 + 7 + 6 + 5.
            assert_eq!(draws(start, rng), 26);
            // The 3. Liga's 20th..17th (clubs 36..=39) swap with the pool's best, best first.
            let promoted = [36, 37, 38, 39].map(|slot| marker(&s, slot));
            assert_eq!(promoted, [63, 61, 58, 56]);
            for id in [57, 59, 60, 62] {
                assert_eq!(marker(&s, id), id, "club {id} stays in the pool");
            }
        });
    }

    #[test]
    fn mod_both_playoffs_play_their_pairings() {
        use crate::league_layout::{MOD2026, with_layout};
        with_layout(&MOD2026, || {
            let mut s = identity_state();
            s.day_counter = 320;
            s.ds_05b8 = [7; 4];
            let (first, second) = ([15, 20], [33, 38]);
            assert_eq!(
                [0, 1].map(|t| relegation_playoff_pairing(&s, t)),
                [first, second]
            );
            for club in [first, second].concat() {
                let c = &mut s.clubs[usize::from(club)];
                c.strength = [60; 3];
                c.base_strength = [50; 3];
                c.strength_1e = [50; 3];
                c.morale = 44;
            }
            slots_mut(&mut s, 1)[..2].copy_from_slice(&[100, 101]);
            goals_mut(&mut s, 1)[..2].copy_from_slice(&[3, 4]);
            s.cup_first_leg_goals[..2].copy_from_slice(&[5, 6]);
            let borrowed = |s: &GameState| {
                (
                    [slots(s, 1)[0], slots(s, 1)[1]],
                    [goals(s, 1)[0], goals(s, 1)[1]],
                    [s.cup_first_leg_goals[0], s.cup_first_leg_goals[1]],
                )
            };
            let before = borrowed(&s);
            let mut rt = Runtime::default();
            let mut rng = Rng::new(21);

            // First legs: the lower club at home.
            let mut hooks = CupHooks::default();
            matchday_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
            assert_eq!(hooks.gates, [(20, 15)]);
            let first_play_off = (s.relegation_first_leg, s.relegation_result);
            let mut hooks = CupHooks::default();
            matchday_second_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
            assert_eq!(hooks.gates, [(38, 33)]);
            let after = &hooks.after_round[0];
            assert_eq!(
                s.ds_05b8[SECOND_PLAYOFF_FIRST_LEG..SECOND_PLAYOFF_FIRST_LEG + 2],
                after.cup_first_leg_goals[..2]
            );
            assert_eq!(s.ds_05b8[SECOND_PLAYOFF_RESULT], 7);
            assert_eq!(s.ds_05b8[SECOND_PLAYOFF_RETURN_LEG], 1);
            assert_eq!(s.euro_second_leg_pending[0], 1);
            assert_eq!(
                (s.relegation_first_leg, s.relegation_result),
                first_play_off
            );
            assert_eq!(borrowed(&s), before);

            // Return legs: the higher club at home.
            let mut hooks = CupHooks::default();
            matchday_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
            assert_eq!(hooks.gates, [(15, 20)]);
            let mut hooks = CupHooks::default();
            matchday_second_relegation_match(&mut s, &mut rt, &mut rng, &mut hooks);
            assert_eq!(hooks.gates, [(33, 38)]);
            let after = &hooks.after_round[0];
            assert_eq!(
                s.ds_05b8[SECOND_PLAYOFF_RESULT],
                cup_tie_winner(after, 1, 0)
            );
            assert!([0, 1].contains(&s.relegation_result));
            assert!([0, 1].contains(&s.ds_05b8[SECOND_PLAYOFF_RESULT]));
            assert_eq!(s.ds_05b8[SECOND_PLAYOFF_RETURN_LEG], 0);
            assert_eq!(s.euro_second_leg_pending[0], 0);
            assert_eq!(borrowed(&s), before);

            // The winner of each play-off plays in the higher tier.
            let results = [s.relegation_result, s.ds_05b8[SECOND_PLAYOFF_RESULT]];
            season_promotion_relegation(&mut s, &rt, &mut rng);
            for (t, (pairing, result)) in [(first, results[0]), (second, results[1])]
                .into_iter()
                .enumerate()
            {
                let [upper, lower] = pairing;
                let (winner, loser) = if result == 0 {
                    (upper, lower)
                } else {
                    (lower, upper)
                };
                assert_eq!(tier_of(slot_of(&s, winner)), t, "play-off {t}");
                assert_eq!(tier_of(slot_of(&s, loser)), t + 1, "play-off {t}");
            }
        });
    }

    /// Identity final tables, club records marked with their id.
    fn identity_state() -> GameState {
        let mut s = GameState::zeroed();
        for (t, &first) in layout().first_team.iter().enumerate() {
            for i in 0..20 {
                s.league_teams[t][i] = first + i as u8;
            }
        }
        for id in 0..64 {
            s.clubs[id].name[0] = id as u8;
        }
        s.competition_rounds = [5; 3];
        s
    }

    fn marker(s: &GameState, id: u8) -> u8 {
        s.clubs[usize::from(id)].name[0]
    }

    #[test]
    fn promotion_relegation_swaps_the_right_slots() {
        let rt = Runtime::default();
        let start = Rng::new(4);
        let reserve = Rng::new(4).random_range(61, 62) as u8;
        let mut s = identity_state();
        let mut rng = start;
        season_promotion_relegation(&mut s, &rt, &mut rng);
        assert_eq!(draws(start, rng), 1);
        let swaps = [
            (17, 18),
            (16, 19),
            (37, 38),
            (36, 39),
            (35, 40),
            (34, 41),
            (57, reserve),
            (56, 60),
            (55, 59),
            (54, 58),
        ];
        for (down, up) in swaps {
            assert_eq!(
                (marker(&s, down), marker(&s, up)),
                (up, down),
                "{down}/{up}"
            );
        }
        assert_eq!(marker(&s, 15), 15, "the play-off winner stays up");
        assert_eq!(s.competition_rounds, [1, 1, 1]);

        let mut s = identity_state();
        s.relegation_result = 1;
        season_promotion_relegation(&mut s, &rt, &mut start.clone());
        assert_eq!((marker(&s, 15), marker(&s, 20)), (20, 15));

        let managed = |team: u8, league: u8, balance: i32| {
            let mut s = identity_state();
            s.manager_count = 1;
            let m = &mut s.managers[0];
            (m.team, m.league, m.balance, m.value_140) = (team, league, balance, 9);
            season_promotion_relegation(&mut s, &rt, &mut start.clone());
            s
        };
        let s = managed(17, 0, 0);
        let m = &s.managers[0];
        assert_eq!((m.value_140, m.league, m.team), (2, 1, 18));
        let s = managed(18, 1, 0);
        let m = &s.managers[0];
        assert_eq!((m.value_140, m.league, m.team), (1, 0, 17));
        let s = managed(57, 2, -5);
        let m = &s.managers[0];
        assert_eq!((m.value_140, m.balance, m.team), (8, 500_000, 57));
        assert_eq!(marker(&s, 57), 57, "both swaps cancel");

        // Licence withdrawn: club 3 drops to the bottom and is relegated first; its manager
        // keeps status 4 and goes down one tier only.
        let s = managed(3, 0, -2_000_001);
        let m = &s.managers[0];
        assert_eq!((m.value_140, m.league, m.team), (4, 1, 18));
        let mut table: Vec<u8> = (0..18).filter(|&t| t != 3).collect();
        table.push(3);
        assert_eq!(s.league_teams[0][..18], table[..]);
        assert_eq!((marker(&s, 3), marker(&s, 18)), (18, 3));
        assert_eq!((marker(&s, 17), marker(&s, 19)), (19, 17));
        assert_eq!(marker(&s, 16), 16, "now 16th: the play-off winner");
        assert_eq!(managed(3, 0, -2_000_000).managers[0].value_140, 0);
        let s = managed(25, 1, -2_000_001);
        let m = &s.managers[0];
        assert_eq!(
            (m.value_140, m.league),
            (4, 2),
            "the 2. Bundesliga withdraws licences too"
        );
        assert_eq!(managed(45, 2, -2_000_001).managers[0].value_140, 0);
    }

    #[test]
    fn league_shuffle_keeps_records_with_their_clubs() {
        let rt = Runtime::default();
        let mut s = identity_state();
        s.manager_count = 1;
        s.managers[0].team = 5;
        s.winner_07ac = 6;
        let start = Rng::new(13);
        let mut rng = start;
        league_shuffle_teams(&mut s, &rt, &mut rng);
        assert_eq!(draws(start, rng), 330);
        for (t, &first) in layout().first_team.iter().enumerate() {
            let n = usize::from(rt.tier_team_count[t] as u8);
            let mut ids = s.league_teams[t][..n].to_vec();
            ids.sort();
            assert_eq!(ids, (first..first + n as u8).collect::<Vec<_>>());
            for (i, &id) in s.league_teams[t][..n].iter().enumerate() {
                assert_eq!(marker(&s, id), first + i as u8, "tier {t} rank {i}");
            }
        }
        assert_eq!(marker(&s, s.managers[0].team), 5);
        assert_eq!(marker(&s, s.winner_07ac - 1), 5);
        assert_ne!(s.managers[0].team, 5, "seed 13 moves club 5");
    }

    #[test]
    fn league_shuffle_draws_from_the_whole_tier() {
        let rt = Runtime::default();
        let mut moved = [[false; 2]; 3];
        for seed in 0..40 {
            let mut s = identity_state();
            league_shuffle_teams(&mut s, &rt, &mut Rng::new(seed));
            for (t, &first) in layout().first_team.iter().enumerate() {
                let last = usize::from(rt.tier_team_count[t] as u8) - 1;
                moved[t][0] |= s.league_teams[t][0] != first;
                moved[t][1] |= s.league_teams[t][last] != first + last as u8;
            }
        }
        assert_eq!(moved, [[true; 2]; 3], "first and last club of every tier");
    }

    #[test]
    fn real_saves_qualifier_list_matches_the_rows() {
        for (path, s) in save_states() {
            let rows: Vec<u8> = s
                .competition_slots
                .iter()
                .copied()
                .filter(|&t| t != NO_QUALIFIER)
                .collect();
            assert_eq!(
                s.euro_qualified_list[..rows.len()],
                rows[..],
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn real_saves_euro_draws_place_every_qualifier() {
        let rt = Runtime::default();
        for (path, mut s) in save_states() {
            let mut rng = Rng::new(17);
            for cup in 1..4 {
                cup_draw_first_round(&mut s, &rt, &mut rng, cup, false, &mut never_asked);
            }
            let mut foreign = Vec::new();
            for cup in 1..4u8 {
                let c = usize::from(cup);
                let row = slots(&s, cup);
                let qualifiers: Vec<u8> = s.competition_slots[(c - 1) * 6..c * 6]
                    .iter()
                    .copied()
                    .take_while(|&t| t != NO_QUALIFIER)
                    .collect();
                for &q in &qualifiers {
                    assert_eq!(row[1..].iter().filter(|&&t| t == q).count(), 1);
                }
                let others: Vec<u8> = row
                    .iter()
                    .copied()
                    .filter(|t| !qualifiers.contains(t))
                    .collect();
                assert_eq!(others.len(), 32 - qualifiers.len(), "{}", path.display());
                assert!(others.iter().all(|&t| t >= FIRST_FOREIGN_TEAM));
                foreign.extend(others);
            }
            let n = foreign.len();
            foreign.sort();
            foreign.dedup();
            assert_eq!(foreign.len(), n, "{}", path.display());
        }
    }

    #[test]
    fn real_saves_dfb_round_completes() {
        let rt = Runtime::default();
        for (path, mut s) in save_states() {
            let round = s.event_state[0];
            if !(1..5).contains(&round) {
                continue;
            }
            let n2 = usize::from(round_pairings(round)) * 2;
            let mut winners: Vec<u8> = slots(&s, 0)[..n2].iter().step_by(2).copied().collect();
            for s2 in (0..n2).step_by(2) {
                goals_mut(&mut s, 0)[s2..s2 + 2].copy_from_slice(&[1, 0]);
            }
            let start = Rng::new(3);
            let mut rng = start;
            cup_round_complete(&mut s, &rt, &mut rng, 0, &mut |_| false);
            assert_eq!(s.event_state[0], round + 1, "{}", path.display());
            let mut drawn = slots(&s, 0)[..n2 / 2].to_vec();
            drawn.sort();
            winners.sort();
            assert_eq!(drawn, winners, "{}", path.display());
            assert_eq!(draws(start, rng), 40);
        }
    }

    #[test]
    fn real_saves_league_shuffle_keeps_managers_with_their_clubs() {
        let rt = Runtime::default();
        for (path, before) in save_states() {
            let mut s = before.clone();
            league_shuffle_teams(&mut s, &rt, &mut Rng::new(29));
            for (m, old) in s.active_managers().iter().zip(before.active_managers()) {
                if usize::from(old.team) < 64 {
                    assert_eq!(
                        s.clubs[usize::from(m.team)].name,
                        before.clubs[usize::from(old.team)].name,
                        "{}",
                        path.display()
                    );
                }
            }
            for t in 0..3 {
                let n = usize::from(rt.tier_team_count[t] as u8);
                let (mut a, mut b) = (
                    s.league_teams[t][..n].to_vec(),
                    before.league_teams[t][..n].to_vec(),
                );
                a.sort();
                b.sort();
                assert_eq!(a, b);
            }
        }
    }
}

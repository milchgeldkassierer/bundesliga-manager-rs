//! Globals of `BMMAIN.EXE` that a `.MAN` save game does not store.
//!
//! [`crate::state::GameState`] holds exactly the 61 saved blocks. The game also keeps state in
//! globals outside those blocks: tables initialised at start-up, per-match scratch data and
//! statistics counters. They live in [`Runtime`], which starts from the values the original has
//! after program start (`docs/re/logic/state.md` §5, `docs/re/logic/ai.md` §5). Fields are added
//! when a ported function needs them.

use bmp_formats::savegame::HighScoreEntry;

use crate::league_layout::{is_mod2026, layout};
use crate::matchsim::CUP_ROW_CELLS;
use crate::opponent::OpponentMatch;
use crate::squad::LineupRules;
use crate::state::{Layout, MANAGER_SLOTS, NewsRecord};

/// Booking slot value of [`Runtime::booked_players`] that holds nobody.
pub const NO_BOOKING: i8 = 0x7f;
/// DS:224c: season start-day offset (0 in the shipped data).
pub const SEASON_START_DAY: i8 = 0;

/// A match shown in the live view: the fixture row and the even pairing slot of the home team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveMatch {
    /// `FAR:305c[k]`: league tier, or cup row.
    pub row: u8,
    /// `FAR:0028[k]`: even slot of the home team in the pairing row.
    pub slot: u8,
}

/// A league fixture lost by forfeit because a human manager could not field a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forfeit {
    /// `FAR:549c[k]`: 1 = the home club's manager forfeited, 2 = the away club's.
    pub side: u8,
    /// `FAR:4bd0[k]`: league tier.
    pub tier: u8,
    /// `FAR:57a6[k]`: 0-based round (`competition_rounds[tier] - 1`).
    pub round_index: u8,
    /// `FAR:0170[k]`: even pairing slot.
    pub slot: u8,
}

/// The non-persistent globals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    /// DS:226f, DS:2270 (`char`): first club index of the 2. Bundesliga and of the lower tier.
    pub tier_bounds: [i8; 2],
    /// DS:225e (`char`): number of clubs per league tier.
    pub tier_team_count: [i8; 3],
    /// DS:2262 (`char`): number of rounds per league tier.
    pub tier_round_count: [i8; 3],
    /// DS:2272: inclusive club index range `[lo, hi]` of each tier, plus foreign clubs.
    pub tier_club_ranges: [[u8; 2]; 4],
    /// FAR:90c6: lineup changes per manager since the last match day.
    pub lineup_change_count: [u8; MANAGER_SLOTS],
    /// FAR:2e99: a human manager's match is shown live. Cleared by `matchday_play`
    /// (1310:15db), set by its gate-money hook (2a58:20b2) and by the cup extra-time check
    /// (27c2:1226); card and injury events (1310:2ee5) only happen while it is set.
    pub live_match_shown: u8,
    /// FAR:6dbc/6dbd: home and away goals of the last unstored quick result, as left by
    /// `match_reschedule_chances` (1310:347f) after its subtraction. Only that function reads
    /// and writes it: `match_simulate_quick_result` (1f9d:08e9) returns its unstored result
    /// instead of writing here, and the field stays because 1310:347f reads the previous
    /// value when the quick result skips a fixture whose result cell is 0x1e.
    pub quick_sim_result: [u8; 2],
    /// FAR:21da + 2 * m: home and away goals of manager `m`'s last quick-simulated match.
    pub manager_last_score: [[u8; 2]; MANAGER_SLOTS],
    /// FAR:515c `[tier][slot][goal]`: goal minutes of the league fixtures, 0 = none.
    pub league_goal_minutes: [[[u8; 8]; 20]; 3],
    /// FAR:4d3c (= FAR:433c + 10 * 256) `[cup row][slot][goal]`: goal minutes of the cup
    /// fixtures, 0 = none. After a match, byte 0 of `[m][i]` also holds the newspaper grade
    /// 1 (best)..6 of squad slot `i` of human manager `m` (`docs/re/logic/news.md` §3).
    pub cup_goal_minutes: [[[u8; 8]; CUP_ROW_CELLS]; 4],
    /// FAR:4bf0 (count), FAR:305c, FAR:0028: the matches shown in the live view.
    pub live_matches: Vec<LiveMatch>,
    /// FAR:90ca: newspaper match record of each human manager.
    pub news_records: [NewsRecord; MANAGER_SLOTS],
    /// FAR:2e98 (count), FAR:549c, FAR:4bd0, FAR:57a6, FAR:0170: the forfeits of the match day,
    /// built by `matchday_play` (1310:15db) and written by `match_write_forfeit_results`
    /// (1310:152e).
    pub forfeits: Vec<Forfeit>,
    /// FAR:0178 + 2 * m: yellow cards manager `m`'s team can still get in this match. Reset by
    /// `matchday_play`, set by 2a58:20b2, used by 1310:2ee5.
    pub yellow_cards_left: [u8; MANAGER_SLOTS],
    /// FAR:0179 + 2 * m: a red card is still possible for manager `m`'s team. Reset by
    /// `matchday_play`, set by 2a58:20b2, used and cleared by 1310:2ee5.
    pub red_card_possible: [u8; MANAGER_SLOTS],
    /// MOD2026: the cards and injuries of the computer club in manager `m`'s match (PRD R14).
    /// Reset by `matchday_play`, set at kick-off with the manager's card limits. Not part of
    /// the original.
    pub opponent_match: [OpponentMatch; MANAGER_SLOTS],
    /// FAR:1d1c + 6 * m: squad indices of manager `m`'s booked players, [`NO_BOOKING`] =
    /// free. Filled with [`NO_BOOKING`] by 2a58:20b2, used by 1310:2ee5.
    pub booked_players: [[i8; 6]; MANAGER_SLOTS],
    /// FAR:4bec + m: the season goals already announced to manager `m` by
    /// `season_goal_messages` 212a:314d, bit `k` "lost" and bit `k + 3` "secured" for goal `k`
    /// (title, promotion or UEFA cup place, staying up). Not in the save; cleared at the season
    /// end (2a58:3bcf).
    pub goal_message_flags: [u8; MANAGER_SLOTS],
    /// DS:0664 + m: players manager `m`'s team may have on the pitch: 11 at kick-off (set by
    /// 2a58:20b2), one less per red card (2a58:0ca3). The substitution screen (2a58:1f75)
    /// passes it to `screen_squad_lineup` 2ecd:1560.
    pub players_on_pitch: [u8; MANAGER_SLOTS],
    /// FAR:5396 + 2 * m + k: substitutions manager `m` may still make, goalkeepers (`k` 0)
    /// and outfield players (`k` 1). Set to 1 and 2 by 2a58:20b2, counted down by
    /// `screen_squad_lineup` 2ecd:1560.
    pub substitutions_left: [[u8; 2]; MANAGER_SLOTS],
    /// MOD2026 (PRD R44): the squad records of manager `m` that were on the pitch in this
    /// match, bit `i` = record `i`. Cleared at kick-off, filled by
    /// [`crate::news::mark_players_used`]. Not part of the original.
    pub players_used: [u32; MANAGER_SLOTS],
    /// MOD2026 (PRD R46): the minute being played, for [`Runtime::match_log`]. Not part of the
    /// original.
    pub match_minute: u8,
    /// MOD2026 (PRD R46): what the newspaper's match report tells of manager `m`'s match
    /// besides [`Runtime::news_records`]. Cleared at kick-off. Not part of the original.
    pub match_log: [crate::match_report::MatchLog; MANAGER_SLOTS],
    /// MOD2026 (PRD R46): the texts the match reports used lately. Not part of the original.
    pub report_texts: crate::match_report::UsedTexts,
    /// MOD2026 (PRD R47): the photos the newspaper showed lately. Not part of the original.
    pub news_photos: Vec<u16>,
    /// FAR:1d14 + m: manager `m`'s team plays now. Set by 2a58:20b2, cleared by 27c2:1226
    /// (which also writes FAR:1d13 + r, i.e. index `r - 1`), read by 1310:2ee5.
    pub manager_plays_now: [u8; MANAGER_SLOTS],
    /// FAR:5710 + m / FAR:5778 + m: home / away chances of manager `m`'s match already played
    /// in this period. Reset by 1310:15db and 1310:2303, counted by 2a58:0ca3, read by
    /// 1310:347f.
    pub period_chances_used: [[u8; 2]; MANAGER_SLOTS],
    /// FAR:57dc: a relegation play-off leg is being played on cup row 1. Set and cleared by
    /// `matchday_relegation_match` (1310:02bf), read by `cup_round_complete` (27c2:16dc).
    pub relegation_mode: u8,
    /// FAR:2e74: used length of [`crate::state::GameState::euro_qualified_list`], set by
    /// `euro_cup_qualifiers_build` (27c2:0ef2).
    // TODO(re): not saved, so after loading a game no club counts as qualified until the next
    // season end rebuilds the list (cups.md §11.2).
    pub euro_qualified_count: u8,
    /// FAR:56f4: the game started in 1992 rather than 1963; set by the new-game options
    /// dialog, not saved.
    pub modern_start: bool,
    /// MOD2026: the game runs on Mod 2026 data; mirrors the selected
    /// [`crate::league_layout::layout`] like the `tier_*` fields. Not part of the original.
    pub mod2026: bool,
    /// MOD2026: the half of the mod's 64-club DFB-Pokal first round being played
    /// ([`crate::cups::MOD_DFB_FIRST_HALF`] or [`crate::cups::MOD_DFB_SECOND_HALF`]), 0 on
    /// any other match day. Not saved: both halves are played on the same day.
    pub dfb_first_round_half: u8,
    /// MOD2026: the 16 winners of the first half of the mod's 64-club first round, kept for
    /// the second half's [`crate::cups::cup_round_complete`]. Not saved.
    pub dfb_first_half_winners: [u8; 16],
    /// MOD2026: the half of the first round's field (1 = slots 0..31, 2 = slots 32..63)
    /// played first, and its rows ([`crate::cups::DfbRow`]) at the end of each period, then
    /// with `to` = [`crate::cups::MOD_DFB_FINAL`] after its match day: the second half's result
    /// screens show both halves. Not saved.
    pub dfb_first_played_half: u8,
    pub dfb_first_half_periods: Vec<crate::cups::DfbRow>,
    /// MOD2026: the match engine plays the pairings of a European league match day that the
    /// cup rows do not hold ([`crate::euro_league::play_extra_pairings`]). Not saved.
    pub euro_extra_pass: bool,
    /// MOD2026: those pairings of the current match day by cup row - 1, with their goals, for
    /// the day's result lists. Not saved.
    pub euro_extra: [[crate::euro_league::ExtraResult; crate::euro_league::EXTRA_PAIRINGS]; 3],
    /// MOD2026 (PRD R27): the results of the league match days played, for the lists of days
    /// that are over. Not part of the original's save; a mod save carries them after it.
    pub euro_results: crate::euro_league::DayResults,
    /// MOD2026 (PRD R33): the knock-out rounds of the season's cups that are over, for the
    /// cup lists' pages. Not part of the original's save; a mod save carries them after it.
    pub cup_history: crate::cup_history::CupHistory,
    /// MOD2026 (PRD R45, R50): the mails about news the managers want and the charge on a high
    /// balance, switched on the settings screen. Not part of the original's save; a mod save carries them after it.
    pub switches: crate::mod_mail::ModSwitches,
    /// MOD2026 (PRD R37): the archive of the seasons played and the players' all-time
    /// totals. Not part of the original's save; a mod save carries it after it.
    pub archive: crate::archive::Archive,
    /// MOD2026 (PRD R52): the account books of the human managers. Behind a cell, because the
    /// game books where it changes a balance, and many of those functions only read the
    /// runtime. Not part of the original.
    pub ledger: std::cell::RefCell<crate::ledger::Ledger>,
    /// FAR:513e / FAR:56ee: the lineup rules the office dispatcher (18bc:0b5f) last set,
    /// read by the weekly `auto_lineup` (2ecd:3360) of the season loop. Both bytes are 0 in
    /// the program image.
    pub lineup_rules: LineupRules,
    /// FAR:4cfe: the high-score candidate buffer. `highscore_build_entry` copies the names
    /// into it with `strcpy`, so the bytes after a name's NUL keep what an earlier entry
    /// left there, and the table sorts swap through it; both reach `HIGH.XY`. Zero in the
    /// program image.
    pub highscore_candidate: HighScoreEntry,
}

impl Default for Runtime {
    fn default() -> Self {
        let l = layout();
        Runtime {
            tier_bounds: [l.first_team[1] as i8, l.first_team[2] as i8],
            tier_team_count: l.team_count.map(|n| n as i8),
            tier_round_count: l.round_count.map(|n| n as i8),
            tier_club_ranges: [
                [l.first_team[0], l.last_team(0)],
                [l.first_team[1], l.last_team(1)],
                [l.first_team[2], l.last_team(2)],
                [l.league_club_count(), 255],
            ],
            lineup_change_count: [0; MANAGER_SLOTS],
            live_match_shown: 0,
            quick_sim_result: [0; 2],
            manager_last_score: [[0; 2]; MANAGER_SLOTS],
            league_goal_minutes: [[[0; 8]; 20]; 3],
            cup_goal_minutes: [[[0; 8]; CUP_ROW_CELLS]; 4],
            live_matches: Vec::new(),
            news_records: Layout::zeroed(),
            forfeits: Vec::new(),
            yellow_cards_left: [0; MANAGER_SLOTS],
            red_card_possible: [0; MANAGER_SLOTS],
            opponent_match: [OpponentMatch::default(); MANAGER_SLOTS],
            booked_players: [[NO_BOOKING; 6]; MANAGER_SLOTS],
            goal_message_flags: [0; MANAGER_SLOTS],
            players_on_pitch: [0; MANAGER_SLOTS],
            substitutions_left: [[0; 2]; MANAGER_SLOTS],
            players_used: [0; MANAGER_SLOTS],
            match_minute: 0,
            match_log: Default::default(),
            report_texts: Default::default(),
            news_photos: Vec::new(),
            manager_plays_now: [0; MANAGER_SLOTS],
            period_chances_used: [[0; 2]; MANAGER_SLOTS],
            relegation_mode: 0,
            euro_qualified_count: 0,
            modern_start: false,
            mod2026: is_mod2026(),
            dfb_first_round_half: 0,
            dfb_first_half_winners: [0; 16],
            dfb_first_played_half: 0,
            dfb_first_half_periods: Vec::new(),
            euro_extra_pass: false,
            euro_extra: Default::default(),
            euro_results: Default::default(),
            cup_history: Default::default(),
            switches: crate::mod_mail::ModSwitches::default(),
            archive: Default::default(),
            ledger: Default::default(),
            lineup_rules: LineupRules {
                suspended_allowed: false,
                max_lineup_slot: 0,
            },
            highscore_candidate: HighScoreEntry {
                manager: [0; 26],
                club: [0; 26],
                score: 0,
                extra: 0,
            },
        }
    }
}

impl Runtime {
    /// MOD2026 (PRD R52): books `amount` in manager `m`'s account book, after the game has
    /// put it on his balance ([`crate::ledger::Ledger::book`]). The original keeps no book.
    pub fn book(
        &self,
        state: &crate::state::GameState,
        m: usize,
        text: crate::ledger::Text,
        arg: u16,
        num: u32,
        amount: i32,
    ) {
        if self.mod2026 {
            self.ledger
                .borrow_mut()
                .book(state, m, text, arg, num, amount);
        }
    }

    /// MOD2026 (PRD R52): books what the managers' balances changed by since `before`
    /// ([`Runtime::balances`]) under one text, for a function of the original that changes
    /// them without the runtime at hand.
    pub fn book_since(
        &self,
        state: &crate::state::GameState,
        before: [i32; MANAGER_SLOTS],
        text: crate::ledger::Text,
        arg: u16,
        num: u32,
    ) {
        for (m, old) in before.into_iter().enumerate() {
            let amount = state.managers[m].balance.wrapping_sub(old);
            self.book(state, m, text, arg, num, amount);
        }
    }

    /// The managers' balances, for [`Runtime::book_since`].
    pub fn balances(state: &crate::state::GameState) -> [i32; MANAGER_SLOTS] {
        std::array::from_fn(|m| state.managers[m].balance)
    }

    /// League tier code of a club: 1 = Bundesliga, 2 = 2. Bundesliga, 4 = any other club
    /// (signed compares against [`Runtime::tier_bounds`]).
    ///
    /// Origin: BMMAIN.EXE 27c2:1bb5 (league_of_club)
    pub fn league_of_club(&self, club: u8) -> i16 {
        let club = i16::from(club);
        if club < i16::from(self.tier_bounds[0]) {
            1
        } else if club < i16::from(self.tier_bounds[1]) {
            2
        } else {
            4
        }
    }

    /// League tier of a club as an index: the first of [`Runtime::tier_club_ranges`] that holds
    /// it, 4 if none does.
    pub fn tier_of_club(&self, club: u8) -> u8 {
        self.tier_club_ranges
            .iter()
            .position(|&[lo, hi]| (lo..=hi).contains(&club))
            .unwrap_or(4) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_tables_start_as_in_the_original() {
        let rt = Runtime::default();
        assert_eq!(rt.tier_bounds, [18, 38]);
        assert_eq!(rt.tier_team_count, [18, 20, 20]);
        assert_eq!(rt.tier_round_count, [34, 38, 38]);
        assert_eq!(
            rt.tier_club_ranges,
            [[0, 17], [18, 37], [38, 57], [58, 255]]
        );
    }

    #[test]
    fn league_of_club_uses_the_tier_bounds() {
        let rt = Runtime::default();
        assert_eq!(rt.league_of_club(0), 1);
        assert_eq!(rt.league_of_club(17), 1);
        assert_eq!(rt.league_of_club(18), 2);
        assert_eq!(rt.league_of_club(37), 2);
        assert_eq!(rt.league_of_club(38), 4);
        assert_eq!(rt.league_of_club(255), 4);
    }
}

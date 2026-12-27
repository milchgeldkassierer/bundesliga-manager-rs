//! The league structure: which club ids form each league tier, how many rounds each tier plays,
//! how many clubs go down, the points for a win and the season calendar that schedules the
//! rounds.
//!
//! The original keeps these values as DGROUP tables (DS:225e..DS:2278, DS:2280) that its whole
//! program reads. The port reads them from the one [`LeagueLayout`] selected for the program run
//! ([`set_layout`], called once at start-up before any game state exists): code that has a
//! [`crate::runtime::Runtime`] reads its `tier_*` fields, the run-time mirror of the tables that
//! [`Runtime::default`](crate::runtime::Runtime) fills from [`layout`]; every other reader calls
//! [`layout`]. A `Runtime` or a
//! [`GameState::program_start`](crate::state::GameState::program_start) built before
//! [`set_layout`] carries the layout selected at that time.
//!
//! The selection is per thread, so tests that run a layout through `with_layout` stay isolated
//! from each other; every thread starts with [`ORIGINAL`].

use std::cell::Cell;
use std::ops::Range;

/// The values of the league structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeagueLayout {
    /// DS:226e: first club id of each league tier.
    pub first_team: [u8; 3],
    /// DS:225e: number of clubs per league tier.
    pub team_count: [u8; 3],
    /// DS:2262: number of rounds per league tier.
    pub round_count: [u8; 3],
    /// Clubs per league tier that go down without a play-off (DS:2266 without the play-off
    /// place).
    pub relegated_directly: [u8; 3],
    /// DS:226a: the league tier's last relegation place plays a play-off.
    pub relegation_playoff: [bool; 3],
    /// DS:2271: points for a win (a draw gives 1, a loss 0).
    pub points_per_win: u8,
    /// DS:2280 (save block 50) in the data segment image (`season.md` §1.4): the competitions
    /// of each half-week slot; bit `t` is a round of league tier `t`.
    pub week_competitions: [u8; 95],
}

/// Default indices retained for existing callers using the original profile.
pub const PLAYOFF_UPPER_POSITION: usize = 15;
/// The table index of the club that plays the tier above's play-off place: the 3rd.
pub const PLAYOFF_LOWER_POSITION: usize = 2;

impl LeagueLayout {
    /// Select the existing 18- or 20-club schedule independently for each tier.
    /// The cup and international dates never move.
    pub(crate) fn package(teams: [u8; 3], down: [u8; 3], playoffs: [bool; 3]) -> Self {
        let mut weeks = MOD2026.week_competitions;
        for mask in &mut weeks {
            if *mask == 0x10 && !playoffs[0] && !playoffs[1] {
                *mask = 0;
            } else if *mask & 7 != 0 {
                let template = *mask;
                *mask &= !7;
                for (tier, count) in teams.iter().enumerate() {
                    let source = if *count == 18 { 1 } else { 4 };
                    if template & source != 0 {
                        *mask |= 1 << tier;
                    }
                }
            }
        }
        Self {
            first_team: [0, teams[0], teams[0] + teams[1]],
            team_count: teams,
            round_count: teams.map(|n| 2 * (n - 1)),
            relegated_directly: down,
            relegation_playoff: playoffs,
            week_competitions: weeks,
            ..MOD2026
        }
    }

    pub fn playoff_positions(&self, tier: usize) -> (usize, usize) {
        let direct = usize::from(self.relegated_directly[tier]);
        (usize::from(self.team_count[tier]) - direct - 1, direct)
    }

    /// The club ids of league tier `tier` (the original also keeps them as a first/last table
    /// at DS:2272).
    pub fn team_ids(&self, tier: usize) -> Range<u8> {
        let first = self.first_team[tier];
        first..first + self.team_count[tier]
    }

    /// DS:2272 + 2 * `tier` + 1: the last club id of league tier `tier`.
    pub fn last_team(&self, tier: usize) -> u8 {
        self.first_team[tier] + self.team_count[tier] - 1
    }

    /// DS:2266: the relegation places of league tier `tier`, the play-off place included.
    pub fn relegation_places(&self, tier: usize) -> u8 {
        self.relegated_directly[tier] + u8::from(self.relegation_playoff[tier])
    }

    /// DS:2265 + `tier`: the promotion places of league tier `tier`, which are the relegation
    /// places of the tier above (0 for the top tier).
    pub fn promotion_places(&self, tier: usize) -> u8 {
        match tier {
            0 => 0,
            _ => self.relegation_places(tier - 1),
        }
    }

    /// MOD2026: whether the club at table index `position` of league tier `tier` plays a
    /// relegation play-off (the original has only the Bundesliga's).
    pub fn plays_relegation_playoff(&self, tier: usize, position: usize) -> bool {
        (tier < 3 && self.relegation_playoff[tier] && position == self.playoff_positions(tier).0)
            || ((1..3).contains(&tier)
                && self.relegation_playoff[tier - 1]
                && position == self.playoff_positions(tier - 1).1)
    }

    /// DS:2278: the number of clubs that play in a league tier.
    pub fn league_club_count(&self) -> u8 {
        self.team_count.iter().sum()
    }

    /// Points show as one number instead of `"for:against"`: the original's own branch for a
    /// win worth more than 2 (`"     ^6 "` is 22 px wide in the row font and fits under
    /// "PUNKTE", the original's `"^6:^4"` 23 px).
    pub fn single_points_column(&self) -> bool {
        self.points_per_win > 2
    }
}

/// The league structure of `BMMAIN.EXE`.
pub const ORIGINAL: LeagueLayout = LeagueLayout {
    first_team: [0, 18, 38],
    team_count: [18, 20, 20],
    round_count: [34, 38, 38],
    relegated_directly: [2, 4, 4],
    relegation_playoff: [true, false, false],
    points_per_win: 2,
    week_competitions: [
        0x07, 0x70, 0x07, 0x00, 0x07, 0x70, 0x07, 0x06, 0x08, 0x00, 0x07, 0x00, 0x07, 0x06, 0x07,
        0x70, 0x07, 0x07, 0x07, 0x70, 0x07, 0x00, 0x08, 0x01, 0x07, 0x06, 0x07, 0x00, 0x07, 0x06,
        0x08, 0x70, 0x07, 0x00, 0x07, 0x70, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07,
        0x07, 0x00, 0x07, 0x70, 0x08, 0x07, 0x07, 0x70, 0x07, 0x06, 0x07, 0x00, 0x07, 0x00, 0x07,
        0x00, 0x07, 0x70, 0x07, 0x00, 0x07, 0x70, 0x07, 0x00, 0x07, 0x00, 0x08, 0x00, 0x07, 0x00,
        0x07, 0x10, 0x10, 0x00, 0x00,
    ],
};

/// MOD2026: the club slots table of `docs/mod2026/PRD.md` R1: 18 / 18 / 20 clubs with the ids
/// 0..=17, 18..=35 and 36..=55, the pool 56..=63, 34 / 34 / 38 rounds, 2 / 2 / 4 clubs relegated
/// directly and a play-off place in the Bundesliga and the 2. Bundesliga: each tier's 16th plays
/// the 3rd of the tier below.
///
/// A win gives 3 points (PRD R1b).
pub const MOD2026: LeagueLayout = LeagueLayout {
    first_team: [0, 18, 36],
    team_count: [18, 18, 20],
    round_count: [34, 34, 38],
    relegated_directly: [2, 2, 4],
    relegation_playoff: [true, true, false],
    points_per_win: 3,
    week_competitions: mod_calendar(ORIGINAL.week_competitions),
};

/// MOD2026: the week of the DFB-Pokal's first round of 64 clubs (PRD R9), free in the
/// original's calendar.
pub const MOD_DFB_FIRST_ROUND_WEEK: usize = 3;

/// MOD2026: the week of the first leg of the European finals in the original's calendar. A
/// mod save from before the league phase (PRD R20) plays its knock-out season with this week
/// free and the final as one match on the day of the original's return leg (PRD R19).
pub const MOD_EURO_FREE_WEEK: usize = 77;

/// MOD2026: the weeks of the European cups with a league phase (PRD R20): eight match days
/// of the league phase from September to the winter break, of which the Conference League
/// plays the last six, then both legs of the play-offs, the round of 16, the quarter-finals and the
/// semi-finals, and the finals.
pub const MOD_EURO_LEAGUE_WEEKS: [usize; 8] = [11, 15, 19, 21, 27, 31, 33, 35];
pub const MOD_EURO_KNOCKOUT_WEEKS: [usize; 9] = [61, 63, 67, 71, 73, 75, 77, 81, 85];
/// MOD2026: the league match days that the Conference League (bit 0x20) does not play.
const MOD_EURO_TWO_CUP_DAYS: usize = 2;
/// MOD2026: a week of the league phase that is free in the original's calendar and in the
/// calendar of a mod save from before the league phase; its European day tells that a game
/// plays the league phase ([`crate::euro_league::active`]).
pub const MOD_EURO_LEAGUE_WEEK: usize = MOD_EURO_LEAGUE_WEEKS[0];

/// MOD2026: the original calendar with the 2. Bundesliga playing on the Bundesliga's days, so
/// that it plays 34 rounds: the week with only a Bundesliga round (0x01) gets a 2. Bundesliga
/// round, and the weeks with only rounds of the two lower tiers (0x06) keep only the round of
/// the lowest tier. The free week [`MOD_DFB_FIRST_ROUND_WEEK`] gets the DFB-Pokal's extra
/// first round (0x08). The European days (0x70) are those of the cups with a league phase
/// ([`MOD_EURO_LEAGUE_WEEKS`], [`MOD_EURO_KNOCKOUT_WEEKS`]): the original's ten and seven
/// weeks that are free in the original's calendar.
const fn mod_calendar(weeks: [u8; 95]) -> [u8; 95] {
    let mut weeks = mod_league_calendar(weeks);
    let mut i = 0;
    while i < weeks.len() {
        if weeks[i] == 0x70 {
            weeks[i] = 0;
        }
        i += 1;
    }
    let mut i = 0;
    while i < MOD_EURO_LEAGUE_WEEKS.len() {
        let week = MOD_EURO_LEAGUE_WEEKS[i];
        assert!(weeks[week] == 0);
        weeks[week] = if i < MOD_EURO_TWO_CUP_DAYS {
            0x50
        } else {
            0x70
        };
        i += 1;
    }
    let mut i = 0;
    while i < MOD_EURO_KNOCKOUT_WEEKS.len() {
        let week = MOD_EURO_KNOCKOUT_WEEKS[i];
        assert!(weeks[week] == 0);
        weeks[week] = 0x70;
        i += 1;
    }
    weeks
}

/// MOD2026: the league rounds and the DFB-Pokal days of the mod's calendar, with the
/// original's European days.
const fn mod_league_calendar(mut weeks: [u8; 95]) -> [u8; 95] {
    assert!(weeks[MOD_DFB_FIRST_ROUND_WEEK] == 0);
    weeks[MOD_DFB_FIRST_ROUND_WEEK] = 0x08;
    let mut i = 0;
    while i < weeks.len() {
        weeks[i] = match weeks[i] {
            0x01 => 0x03,
            0x06 => 0x04,
            w => w,
        };
        i += 1;
    }
    weeks
}

/// MOD2026: the calendar of a mod season from before the league phase of the European cups
/// (PRD R19): the original's European days without [`MOD_EURO_FREE_WEEK`]. A save of such a
/// season keeps it until the season ends.
pub const fn mod_knockout_calendar() -> [u8; 95] {
    let mut weeks = mod_league_calendar(ORIGINAL.week_competitions);
    assert!(weeks[MOD_EURO_FREE_WEEK] == 0x70);
    weeks[MOD_EURO_FREE_WEEK] = 0;
    weeks
}

thread_local! {
    static ACTIVE: Cell<&'static LeagueLayout> = const { Cell::new(&ORIGINAL) };
}

/// The league structure selected for this thread.
pub fn layout() -> &'static LeagueLayout {
    ACTIVE.get()
}

/// Selects the league structure of this thread.
pub fn set_layout(layout: &'static LeagueLayout) {
    ACTIVE.set(layout);
}

/// MOD2026: whether the selected league structure is the mod's.
pub fn is_mod2026() -> bool {
    layout().points_per_win == MOD2026.points_per_win
}

/// MOD2026: the known league structure that the saved tier rows (save block 32) were played
/// under: each tier's row holds exactly that structure's club ids of the tier, in table order.
/// Prefer the active package when slot counts coincide. Its save directory
/// records the rules that cannot be inferred from the rows alone.
pub fn saved_layout(league_teams: &[[u8; 20]; 3]) -> Option<&'static LeagueLayout> {
    [layout(), &ORIGINAL, &MOD2026].into_iter().find(|l| {
        league_teams.iter().enumerate().all(|(t, row)| {
            let mut ids = row[..usize::from(l.team_count[t])].to_vec();
            ids.sort_unstable();
            ids.into_iter().eq(l.team_ids(t))
        })
    })
}

/// Runs `f` with `layout` selected and selects the previous layout again afterwards.
#[cfg(test)]
pub fn with_layout<R>(layout: &'static LeagueLayout, f: impl FnOnce() -> R) -> R {
    struct Restore(&'static LeagueLayout);
    impl Drop for Restore {
        fn drop(&mut self) {
            set_layout(self.0);
        }
    }
    let _restore = Restore(ACTIVE.replace(layout));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::Runtime;
    use crate::state::{GERMAN_CLUBS, GameState};

    #[test]
    fn original_layout_mirrors_the_ds_tables() {
        let l = &ORIGINAL;
        assert_eq!(l.team_count, [18, 20, 20]);
        assert_eq!(l.round_count, [34, 38, 38]);
        assert_eq!(l.team_ids(0), 0..18);
        assert_eq!(l.team_ids(1), 18..38);
        assert_eq!(l.team_ids(2), 38..58);
        assert_eq!([0, 1, 2].map(|t| l.last_team(t)), [17, 37, 57]);
        assert_eq!([0, 1, 2].map(|t| l.relegation_places(t)), [3, 4, 4]);
        assert_eq!([0, 1, 2].map(|t| l.promotion_places(t)), [0, 3, 4]);
        assert_eq!(l.league_club_count(), 58);
        assert_eq!(l.league_club_count()..GERMAN_CLUBS as u8, 58..64);
        assert_eq!(l.points_per_win, 2);
        assert!(!l.single_points_column());
    }

    #[test]
    fn mod_predicate_follows_the_selected_layout() {
        assert!(!is_mod2026());
        assert!(with_layout(&MOD2026, is_mod2026));
        assert!(!with_layout(&ORIGINAL, is_mod2026));
    }

    #[test]
    fn mod_layout_matches_the_prd() {
        let l = &MOD2026;
        assert_eq!(l.team_count, [18, 18, 20]);
        assert_eq!(l.round_count, [34, 34, 38]);
        assert_eq!(l.relegated_directly, [2, 2, 4]);
        assert_eq!(l.relegation_playoff, [true, true, false]);
        assert_eq!(l.team_ids(0), 0..18);
        assert_eq!(l.team_ids(1), 18..36);
        assert_eq!(l.team_ids(2), 36..56);
        assert_eq!([0, 1, 2].map(|t| l.last_team(t)), [17, 35, 55]);
        assert_eq!([0, 1, 2].map(|t| l.relegation_places(t)), [3, 3, 4]);
        assert_eq!([0, 1, 2].map(|t| l.promotion_places(t)), [0, 3, 3]);
        assert_eq!(l.league_club_count()..GERMAN_CLUBS as u8, 56..64);
        assert_eq!(l.points_per_win, 3);
        assert!(l.single_points_column());
    }

    #[test]
    fn playoff_positions_follow_the_layout() {
        let playing = |l: &LeagueLayout| -> Vec<(usize, usize)> {
            (0..3)
                .flat_map(|t| (0..20).map(move |p| (t, p)))
                .filter(|&(t, p)| l.plays_relegation_playoff(t, p))
                .collect()
        };
        assert_eq!(playing(&ORIGINAL), [(0, 15), (1, 2)]);
        assert_eq!(playing(&MOD2026), [(0, 15), (1, 2), (1, 15), (2, 2)]);
    }

    #[test]
    fn calendars_give_each_tier_its_rounds() {
        for l in [&ORIGINAL, &MOD2026] {
            for t in 0..3 {
                let rounds = l
                    .week_competitions
                    .iter()
                    .filter(|&&w| w & 0x08 == 0 && w & (1 << t) != 0)
                    .count();
                assert_eq!(rounds, usize::from(l.round_count[t]), "tier {t}");
            }
        }
        let changed: Vec<usize> = (0..95)
            .filter(|&i| ORIGINAL.week_competitions[i] != MOD2026.week_competitions[i])
            .collect();
        assert_eq!(
            changed,
            [
                1, 3, 5, 7, 11, 13, 15, 21, 23, 25, 27, 29, 33, 61, 69, 71, 73, 75, 85
            ]
        );
        // The European cups: eight league match days (the Conference League plays six), four
        // rounds of two legs and one day for the finals.
        let days = |l: &LeagueLayout, bit: u8| {
            l.week_competitions
                .iter()
                .filter(|&&w| w & 0x70 != 0x10 && w & bit != 0)
                .count()
        };
        assert_eq!([0x10, 0x20, 0x40].map(|bit| days(&ORIGINAL, bit)), [10; 3]);
        assert_eq!(
            [0x10, 0x20, 0x40].map(|bit| days(&MOD2026, bit)),
            [17, 15, 17]
        );
        assert_eq!(MOD2026.week_competitions[MOD_EURO_LEAGUE_WEEK], 0x50);
        assert_eq!(ORIGINAL.week_competitions[MOD_EURO_LEAGUE_WEEK], 0);
        // The knock-out season of an older mod save: the original's days without the first
        // day of the finals.
        let old = mod_knockout_calendar();
        assert_eq!(old[MOD_EURO_LEAGUE_WEEK], 0);
        assert_eq!(old.iter().filter(|&&w| w == 0x70).count(), 9);
        assert_eq!(old[MOD_EURO_FREE_WEEK], 0);
    }

    #[test]
    fn saved_rows_tell_the_layout() {
        let rows = |l: &LeagueLayout| -> [[u8; 20]; 3] {
            let mut rows = [[0; 20]; 3];
            for (t, row) in rows.iter_mut().enumerate() {
                for (slot, id) in row.iter_mut().zip(l.team_ids(t).rev()) {
                    *slot = id;
                }
            }
            rows
        };
        assert_eq!(saved_layout(&rows(&ORIGINAL)), Some(&ORIGINAL));
        let mod_rows = rows(&MOD2026);
        assert_eq!(mod_rows[1][18..], [0, 0]);
        assert_eq!(saved_layout(&mod_rows), Some(&MOD2026));
        let mut twice = rows(&ORIGINAL);
        twice[2][0] = twice[2][1];
        assert_eq!(saved_layout(&twice), None);
    }

    #[test]
    fn runtime_and_program_start_follow_the_layout() {
        with_layout(&MOD2026, || {
            let rt = Runtime::default();
            assert_eq!(rt.tier_bounds, [18, 36]);
            assert_eq!(rt.tier_team_count, [18, 18, 20]);
            assert_eq!(rt.tier_round_count, [34, 34, 38]);
            assert_eq!(
                rt.tier_club_ranges,
                [[0, 17], [18, 35], [36, 55], [56, 255]]
            );
            let s = GameState::program_start();
            assert_eq!(s.week_competitions, MOD2026.week_competitions);
        });
        assert_eq!(layout(), &ORIGINAL);
        let rt = Runtime::default();
        assert_eq!(
            rt.tier_club_ranges,
            [[0, 17], [18, 37], [38, 57], [58, 255]]
        );
    }
}

//! MOD2026: the league statistics of the current season (PRD R10), computed from what the save
//! already holds: the results of every round of the three leagues
//! ([`GameState::league_results`]), the fixture list ([`league::round_pairings`]) and the
//! number of rounds played ([`GameState::competition_rounds`]). Nothing is stored; nothing
//! here draws random numbers. Not part of the original.
//!
//! The crowd table (PRD R13) adds the spectators of every home match: a human manager's
//! club has them in its season records, a computer club's are [`crate::crowd::home_crowd`].

use crate::crowd;
use crate::league;
use crate::league_layout::layout;
use crate::state::GameState;

/// Result byte of a match that was postponed and not played yet.
const NOT_PLAYED: u8 = 0x1e;
/// Matches of a club in the form table.
pub const FORM_MATCHES: usize = 6;

/// A played league match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    /// 1-based round.
    pub round: u8,
    pub home: u8,
    pub away: u8,
    /// Goals of the home and the away club.
    pub goals: [u8; 2],
}

impl Match {
    /// Goal difference from the home club's view.
    pub fn margin(&self) -> i16 {
        i16::from(self.goals[0]) - i16::from(self.goals[1])
    }

    /// Goals of both clubs.
    pub fn total(&self) -> u16 {
        u16::from(self.goals[0]) + u16::from(self.goals[1])
    }

    /// Goals of `team` and of its opponent, `None` when it did not play.
    fn score_of(&self, team: u8) -> Option<[u8; 2]> {
        if team == self.home {
            Some(self.goals)
        } else if team == self.away {
            Some([self.goals[1], self.goals[0]])
        } else {
            None
        }
    }
}

/// The club ids of `league`.
pub fn league_clubs(league: usize) -> std::ops::Range<u8> {
    let first = layout().first_team[league];
    first..first + layout().team_count[league]
}

/// The played matches of `league` in round order: the rounds before
/// [`GameState::competition_rounds`], without the postponed matches still to be played.
pub fn played_matches(state: &GameState, league: usize) -> Vec<Match> {
    let next = state.competition_rounds[league].min(layout().round_count[league] + 1);
    let mut matches = Vec::new();
    for round in 1..next {
        let goals = &state.league_results[league][usize::from(round) - 1];
        for (i, [home, away]) in league::round_pairings(league, round)
            .into_iter()
            .enumerate()
        {
            let g = [goals[2 * i], goals[2 * i + 1]];
            if g[0] == NOT_PLAYED || g[1] == NOT_PLAYED {
                continue;
            }
            matches.push(Match {
                round,
                home,
                away,
                goals: g,
            });
        }
    }
    matches
}

/// The matches a table counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableView {
    /// Every match of the season so far.
    Season,
    /// The first half of the season's rounds.
    FirstHalf,
    /// The second half.
    SecondHalf,
    /// Each club's last [`FORM_MATCHES`] matches.
    Form,
}

/// A row of a computed table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub team: u8,
    pub played: u8,
    pub won: u8,
    pub drawn: u8,
    pub lost: u8,
    pub goals_for: u16,
    pub goals_against: u16,
    pub points: u16,
    /// The results counted, oldest first: `b'S'` won, `b'U'` drawn, `b'N'` lost.
    pub results: Vec<u8>,
}

impl Row {
    pub fn goal_difference(&self) -> i16 {
        self.goals_for as i16 - self.goals_against as i16
    }
}

/// The table of `league` over the matches of `view`, ranked by points, goal difference, goals
/// scored and club id. The points per win are the layout's.
pub fn table(state: &GameState, league: usize, view: TableView) -> Vec<Row> {
    let matches = played_matches(state, league);
    let half = layout().round_count[league] / 2;
    let win = u16::from(layout().points_per_win);
    let mut rows: Vec<Row> = league_clubs(league)
        .map(|team| {
            let mut scores: Vec<[u8; 2]> = matches
                .iter()
                .filter(|m| match view {
                    TableView::FirstHalf => m.round <= half,
                    TableView::SecondHalf => m.round > half,
                    TableView::Season | TableView::Form => true,
                })
                .filter_map(|m| m.score_of(team))
                .collect();
            if view == TableView::Form {
                let skip = scores.len().saturating_sub(FORM_MATCHES);
                scores.drain(..skip);
            }
            let mut row = Row {
                team,
                played: 0,
                won: 0,
                drawn: 0,
                lost: 0,
                goals_for: 0,
                goals_against: 0,
                points: 0,
                results: Vec::new(),
            };
            for [own, other] in scores {
                row.played += 1;
                row.goals_for += u16::from(own);
                row.goals_against += u16::from(other);
                let result = match own.cmp(&other) {
                    std::cmp::Ordering::Greater => {
                        row.won += 1;
                        row.points += win;
                        b'S'
                    }
                    std::cmp::Ordering::Equal => {
                        row.drawn += 1;
                        row.points += 1;
                        b'U'
                    }
                    std::cmp::Ordering::Less => {
                        row.lost += 1;
                        b'N'
                    }
                };
                row.results.push(result);
            }
            row
        })
        .collect();
    rows.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
            .then(a.team.cmp(&b.team))
    });
    rows
}

/// The clubs of `league` in table order ([`GameState::league_teams`]).
pub fn table_order(state: &GameState, league: usize) -> Vec<u8> {
    let n = usize::from(layout().team_count[league]);
    let mut order: Vec<u8> = league_clubs(league).collect();
    order.sort_by_key(|&t| state.team_tables[usize::from(t)].table_position);
    order.truncate(n);
    order
}

/// The cells of a cross table: `[home row][away column]`, the result if played.
pub type CrossCells = Vec<Vec<Option<[u8; 2]>>>;

/// The cross table of `league`: the clubs in table order and, for the home club of row `i`
/// against the away club of column `j`, the result of their match if it was played.
pub fn cross_table(state: &GameState, league: usize) -> (Vec<u8>, CrossCells) {
    let order = table_order(state, league);
    let index = |t: u8| order.iter().position(|&o| o == t);
    let mut cells = vec![vec![None; order.len()]; order.len()];
    for m in played_matches(state, league) {
        if let (Some(i), Some(j)) = (index(m.home), index(m.away)) {
            cells[i][j] = Some(m.goals);
        }
    }
    (order, cells)
}

/// A club and a count of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClubCount {
    pub team: u8,
    pub count: u16,
}

/// The facts and records of `league`'s season so far.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Facts {
    pub matches: u16,
    pub goals: u16,
    pub home_wins: u16,
    pub draws: u16,
    pub away_wins: u16,
    /// Matches in which at least one club scored no goal.
    pub clean_sheets: u16,
    /// The home win with the widest margin (then the most goals, then the earliest).
    pub biggest_home_win: Option<Match>,
    /// The away win with the widest margin.
    pub biggest_away_win: Option<Match>,
    /// The match with the most goals.
    pub most_goals: Option<Match>,
    /// The round with the most goals and its goals.
    pub best_round: Option<(u8, u16)>,
    pub best_attack: Option<ClubCount>,
    pub best_defence: Option<ClubCount>,
    pub most_wins: Option<ClubCount>,
    pub most_draws: Option<ClubCount>,
}

/// The facts of `league` ([`Facts`]); ties go to the earlier match or the better-ranked club.
pub fn facts(state: &GameState, league: usize) -> Facts {
    let matches = played_matches(state, league);
    let mut f = Facts::default();
    let mut round_goals: Vec<(u8, u16)> = Vec::new();
    for m in &matches {
        f.matches += 1;
        f.goals += m.total();
        match m.goals[0].cmp(&m.goals[1]) {
            std::cmp::Ordering::Greater => f.home_wins += 1,
            std::cmp::Ordering::Equal => f.draws += 1,
            std::cmp::Ordering::Less => f.away_wins += 1,
        }
        if m.goals.contains(&0) {
            f.clean_sheets += 1;
        }
        let wider = |best: &Option<Match>, margin: i16| {
            best.is_none_or(|b| {
                let bm = b.margin().abs();
                margin > bm || (margin == bm && m.total() > b.total())
            })
        };
        if m.margin() > 0 && wider(&f.biggest_home_win, m.margin()) {
            f.biggest_home_win = Some(*m);
        }
        if m.margin() < 0 && wider(&f.biggest_away_win, -m.margin()) {
            f.biggest_away_win = Some(*m);
        }
        if f.most_goals.is_none_or(|b| m.total() > b.total()) {
            f.most_goals = Some(*m);
        }
        match round_goals.last_mut() {
            Some((r, g)) if *r == m.round => *g += m.total(),
            _ => round_goals.push((m.round, m.total())),
        }
    }
    f.best_round =
        round_goals
            .into_iter()
            .fold(None, |best: Option<(u8, u16)>, (r, g)| match best {
                Some((_, bg)) if bg >= g => best,
                _ => Some((r, g)),
            });
    if f.matches == 0 {
        return f;
    }
    // Ties go to the better-ranked club of the current table.
    let order = table_order(state, league);
    let mut all = table(state, league, TableView::Season);
    all.sort_by_key(|r| order.iter().position(|&t| t == r.team));
    let best = |key: &dyn Fn(&Row) -> u16, highest: bool| {
        let mut best: Option<ClubCount> = None;
        for r in &all {
            let v = key(r);
            if best.is_none_or(|b| if highest { v > b.count } else { v < b.count }) {
                best = Some(ClubCount {
                    team: r.team,
                    count: v,
                });
            }
        }
        best
    };
    f.best_attack = best(&|r| r.goals_for, true);
    f.best_defence = best(&|r| r.goals_against, false);
    f.most_wins = best(&|r| u16::from(r.won), true);
    f.most_draws = best(&|r| u16::from(r.drawn), true);
    f
}

/// A club's row of the crowd table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrowdRow {
    pub team: u8,
    /// Home matches played.
    pub matches: u16,
    /// Spectators of all home matches.
    pub total: i32,
    /// Capacity of the stadium: a human manager's own, a computer club's real one; 0 when
    /// unknown.
    pub capacity: i32,
}

impl CrowdRow {
    /// Spectators per home match, 0 before the first one.
    pub fn average(&self) -> i32 {
        self.total / i32::from(self.matches.max(1))
    }

    /// The average as a percentage of the capacity, 0 without a capacity.
    pub fn share(&self) -> i32 {
        if self.capacity <= 0 {
            return 0;
        }
        (i64::from(self.average()) * 100 / i64::from(self.capacity)) as i32
    }
}

/// The crowd table of `league`: every club's home matches of the season so far, ordered by
/// the average crowd, then by the club id. A human manager's club shows what the game booked
/// for its league home matches (the manager's season records) and the manager's stadium; a
/// computer club shows [`crowd::home_crowd`] of each played home match and its real stadium.
pub fn crowd_table(state: &GameState, league: usize) -> Vec<CrowdRow> {
    let managers = &state.managers[..usize::from(state.manager_count).min(4)];
    let matches = played_matches(state, league);
    let mut rows: Vec<CrowdRow> = league_clubs(league)
        .map(|team| {
            if let Some(m) = managers.iter().find(|m| m.team == team) {
                return CrowdRow {
                    team,
                    matches: u16::from(m.values_13a[0]),
                    total: m.records[0],
                    capacity: m.stadium[0][0].wrapping_add(m.stadium[1][0]),
                };
            }
            let mut row = CrowdRow {
                team,
                matches: 0,
                total: 0,
                capacity: crowd::stadium_capacity(state, team).unwrap_or(0),
            };
            for m in matches.iter().filter(|m| m.home == team) {
                row.matches += 1;
                row.total += crowd::home_crowd(state, m.home, m.away, m.round).unwrap_or(0);
            }
            row
        })
        .collect();
    rows.sort_by_key(|r| (std::cmp::Reverse(r.average()), r.team));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    #[test]
    fn the_crowd_table_ranks_the_average_home_crowds() {
        with_layout(&MOD2026, || {
            let mut s = played(4, |_, _| [1, 0]);
            for (c, club) in s.clubs[..64].iter_mut().enumerate() {
                club.crest = c as u8;
            }
            // A human manager runs club 5: two home matches with 30 000 and 20 000 spectators
            // in a stadium of 40 000.
            s.manager_count = 1;
            s.managers[0].team = 5;
            s.managers[0].values_13a[0] = 2;
            s.managers[0].records[0] = 50_000;
            s.managers[0].stadium[0][0] = 15_000;
            s.managers[0].stadium[1][0] = 25_000;
            let rows = crowd_table(&s, 0);
            assert_eq!(rows.len(), 18);
            assert!(rows.windows(2).all(|w| w[0].average() >= w[1].average()));
            // Every round is 9 home matches: 36 in 4 rounds, 2 of them the manager's.
            let computer: u16 = rows.iter().filter(|r| r.team != 5).map(|r| r.matches).sum();
            assert_eq!(computer + 2, 36);
            let human = rows.iter().find(|r| r.team == 5).unwrap();
            assert_eq!(
                (human.matches, human.total, human.capacity),
                (2, 50_000, 40_000)
            );
            assert_eq!((human.average(), human.share()), (25_000, 62));
            // Borussia Dortmund's stadium is the largest and always full enough to lead.
            assert_eq!(rows[0].team, 1);
            assert_eq!(rows[0].capacity, 81_365);
            let bayern = rows.iter().find(|r| r.team == 0).unwrap();
            assert_eq!(bayern.average(), 75_024);
            assert_eq!(bayern.share(), 100);
            // A computer club's total is the sum of its home matches.
            let total: i32 = played_matches(&s, 0)
                .iter()
                .filter(|m| m.home == 0)
                .map(|m| crowd::home_crowd(&s, m.home, m.away, m.round).unwrap())
                .sum();
            assert_eq!(bayern.total, total);
        });
    }

    #[test]
    fn the_crowd_table_is_empty_handed_before_the_first_round() {
        with_layout(&MOD2026, || {
            let s = played(0, |_, _| [0, 0]);
            let rows = crowd_table(&s, 0);
            assert_eq!(rows.len(), 18);
            assert!(rows.iter().all(|r| r.matches == 0 && r.average() == 0));
        });
    }

    /// A mod state whose Bundesliga has played `rounds` rounds with the results `result(round,
    /// pair)`; the table positions follow the club ids.
    fn played(rounds: u8, result: impl Fn(u8, usize) -> [u8; 2]) -> GameState {
        let mut s = GameState::zeroed();
        s.competition_rounds = [rounds + 1, 1, 1];
        for round in 1..=rounds {
            for i in 0..9 {
                let g = result(round, i);
                s.league_results[0][usize::from(round) - 1][2 * i..2 * i + 2].copy_from_slice(&g);
            }
        }
        for t in 0..18u8 {
            s.team_tables[usize::from(t)].table_position = t;
        }
        s
    }

    #[test]
    fn matches_follow_the_fixtures_and_skip_postponed_ones() {
        with_layout(&MOD2026, || {
            let mut s = played(2, |_, i| [i as u8 % 3, 1]);
            s.league_results[0][1][4] = NOT_PLAYED;
            let m = played_matches(&s, 0);
            assert_eq!(m.len(), 17);
            let pairs = league::round_pairings(0, 1);
            assert_eq!((m[0].home, m[0].away), (pairs[0][0], pairs[0][1]));
            assert_eq!(m[0].goals, [0, 1]);
            assert!(m.iter().all(|m| m.round <= 2));
        });
    }

    #[test]
    fn tables_count_three_points_and_rank_by_difference() {
        with_layout(&MOD2026, || {
            // Every home club wins 2:0 in round 1 and loses 0:1 in round 2.
            let s = played(2, |r, _| if r == 1 { [2, 0] } else { [0, 1] });
            let first = table(&s, 0, TableView::FirstHalf);
            assert_eq!(first.len(), 18);
            let top = &first[0];
            assert_eq!((top.played, top.points), (2, 6), "{top:?}");
            assert!(first.windows(2).all(|w| w[0].points >= w[1].points));
            assert!(first.iter().all(|r| r.played == 2));
            assert!(
                table(&s, 0, TableView::SecondHalf)
                    .iter()
                    .all(|r| r.played == 0)
            );
        });
    }

    #[test]
    fn the_form_table_keeps_the_last_six_matches() {
        with_layout(&MOD2026, || {
            let s = played(8, |r, _| if r <= 2 { [1, 1] } else { [3, 0] });
            for row in table(&s, 0, TableView::Form) {
                assert_eq!(row.played, 6);
                assert_eq!(row.results.len(), 6);
                assert!(!row.results.contains(&b'U'), "{row:?}");
            }
        });
    }

    #[test]
    fn the_cross_table_puts_each_result_once() {
        with_layout(&MOD2026, || {
            let s = played(3, |r, i| [r, i as u8]);
            let (order, cells) = cross_table(&s, 0);
            assert_eq!(order, (0..18).collect::<Vec<u8>>());
            let filled: usize = cells.iter().flatten().filter(|c| c.is_some()).count();
            assert_eq!(filled, 27);
            let [h, a] = league::round_pairings(0, 3)[4];
            assert_eq!(cells[usize::from(h)][usize::from(a)], Some([3, 4]));
            assert_eq!(cells[usize::from(a)][usize::from(h)], None);
        });
    }

    #[test]
    fn facts_find_the_records() {
        with_layout(&MOD2026, || {
            let s = played(2, |r, i| match (r, i) {
                (1, 0) => [6, 0],
                (2, 3) => [1, 5],
                (2, 4) => [4, 4],
                _ => [1, 1],
            });
            let f = facts(&s, 0);
            assert_eq!(f.matches, 18);
            assert_eq!((f.home_wins, f.draws, f.away_wins), (1, 16, 1));
            assert_eq!(f.goals, 6 + 6 + 8 + 15 * 2);
            assert_eq!(f.biggest_home_win.map(|m| m.goals), Some([6, 0]));
            assert_eq!(f.biggest_away_win.map(|m| m.goals), Some([1, 5]));
            assert_eq!(f.most_goals.map(|m| m.goals), Some([4, 4]));
            assert_eq!(f.best_round, Some((2, 6 + 8 + 7 * 2)));
            assert_eq!(f.clean_sheets, 1);
            let winner = league::round_pairings(0, 1)[0][0];
            assert_eq!(f.best_attack.map(|c| (c.team, c.count)), Some((winner, 7)));
        });
    }

    #[test]
    fn no_match_no_facts() {
        with_layout(&MOD2026, || {
            let s = played(0, |_, _| [0, 0]);
            assert_eq!(facts(&s, 0), Facts::default());
            assert!(cross_table(&s, 0).1.iter().flatten().all(Option::is_none));
        });
    }
}

//! MOD2026: the crowd of a league match at a computer club's ground (PRD R13).
//!
//! The original only counts the spectators of a human manager's home matches
//! ([`crate::ai::match_attendance_estimate`], from the manager's own stadium and prices); an
//! away match shows no number. A mod game knows the real stadium of every German club
//! ([`crate::mod2026::stadium_capacity`]) and fills a share of it that follows the league, the
//! reputation of both clubs ([`crate::reputation`]) and the round. The number is computed
//! from the state whenever it is shown: nothing is stored, no random number is drawn and no
//! money moves.

use crate::league_layout::layout;
use crate::reputation::{club_identity, reputation};
use crate::state::{GERMAN_CLUBS, GameState};

/// The tier index of a German club without a league (the pool).
const NO_LEAGUE: usize = 3;
/// The share of the stadium in percent that a club of its tier's usual standing fills against
/// a visitor of the same standing: Bundesliga, 2. Bundesliga, 3. Liga, no league.
const BASE_SHARE: [i32; 4] = [96, 78, 55, 30];
/// The usual reputation of a club of each tier; every point of the home club above or below
/// it moves the share by one percent, every [`VISITOR_POINTS`] points of the visitor too.
const TIER_REPUTATION: [i32; 4] = [80, 62, 45, 38];
/// Reputation points of the visitor for one percent of the stadium.
const VISITOR_POINTS: i32 = 4;
/// The lowest and the highest share in percent.
const SHARE_BOUNDS: [i32; 2] = [20, 100];
/// The share moves by up to this many percent from match to match.
const SWING: i32 = 4;

/// The league tier of club slot `club` (0..=2), [`NO_LEAGUE`] for any other club.
fn tier_of(club: u8) -> usize {
    (0..3)
        .find(|&t| {
            let first = layout().first_team[t];
            (first..first + layout().team_count[t]).contains(&club)
        })
        .unwrap_or(NO_LEAGUE)
}

/// The capacity of the real stadium of the German club in slot `club`; `None` for a foreign
/// club or one the mod's data does not hold.
pub fn stadium_capacity(state: &GameState, club: u8) -> Option<i32> {
    if usize::from(club) >= GERMAN_CLUBS {
        return None;
    }
    let capacity = crate::mod2026::stadium_capacity(club_identity(state, club))?;
    i32::try_from(capacity).ok()
}

/// The spectators of the match of `round` between the German club `home`, in its real
/// stadium, and `away`: the stadium's capacity times a share between [`SHARE_BOUNDS`] that
/// starts at [`BASE_SHARE`] of the home club's league, grows with the reputation of both clubs
/// and moves by up to [`SWING`] percent with the pairing and the round. `None` when the home
/// club has no stadium in the mod's data.
pub fn home_crowd(state: &GameState, home: u8, away: u8, round: u8) -> Option<i32> {
    let capacity = stadium_capacity(state, home)?;
    let tier = tier_of(home);
    let above = |club: u8| i32::from(reputation(state, club)) - TIER_REPUTATION[tier];
    let mut share = BASE_SHARE[tier] + above(home);
    if usize::from(away) < GERMAN_CLUBS {
        share += above(away) / VISITOR_POINTS;
    }
    let seed = i32::from(home) * 31 + i32::from(away) * 17 + i32::from(round) * 7;
    share += seed % (2 * SWING + 1) - SWING;
    let share = share.clamp(SHARE_BOUNDS[0], SHARE_BOUNDS[1]);
    Some((i64::from(capacity) * i64::from(share) / 100) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    /// A mod state whose club slots hold the clubs of `clubs.json` in order.
    fn mod_state() -> GameState {
        let mut s = GameState::zeroed();
        for (c, club) in s.clubs[..GERMAN_CLUBS].iter_mut().enumerate() {
            club.crest = c as u8;
        }
        s
    }

    #[test]
    fn the_tier_follows_the_league_layout() {
        with_layout(&MOD2026, || {
            assert_eq!(tier_of(0), 0);
            assert_eq!(tier_of(17), 0);
            assert_eq!(tier_of(18), 1);
            assert_eq!(tier_of(36), 2);
            assert_eq!(tier_of(55), 2);
            assert_eq!(tier_of(56), NO_LEAGUE);
            assert_eq!(tier_of(200), NO_LEAGUE);
        });
    }

    #[test]
    fn the_stadium_moves_with_the_club() {
        with_layout(&MOD2026, || {
            let mut s = mod_state();
            // FC Bayern München: Allianz Arena.
            assert_eq!(stadium_capacity(&s, 0), Some(75_024));
            assert_eq!(stadium_capacity(&s, GERMAN_CLUBS as u8), None);
            s.clubs.swap(0, 40);
            assert_eq!(stadium_capacity(&s, 40), Some(75_024));
            assert_eq!(stadium_capacity(&s, 0), Some(29_000));
        });
    }

    #[test]
    fn a_big_club_sells_out_and_a_small_one_does_not() {
        with_layout(&MOD2026, || {
            let s = mod_state();
            for round in 1..=34 {
                // FC Bayern München against anybody: full.
                assert_eq!(home_crowd(&s, 0, 9, round), Some(75_024));
                // SC Verl (3. Liga, 5 207 seats) against TSV Havelse: far from full.
                let verl = home_crowd(&s, 41, 49, round).unwrap();
                assert!((1_041..=2_604).contains(&verl), "{verl}");
            }
        });
    }

    #[test]
    fn the_crowd_stays_between_the_bounds_and_grows_with_the_visitor() {
        with_layout(&MOD2026, || {
            let s = mod_state();
            for home in 0..GERMAN_CLUBS as u8 {
                let capacity = stadium_capacity(&s, home).unwrap();
                for away in [0, 20, 49, 70] {
                    for round in [1, 17, 38] {
                        let crowd = home_crowd(&s, home, away, round).unwrap();
                        assert!(crowd <= capacity, "{home} {away} {round}");
                        assert!(crowd >= capacity / 5, "{home} {away} {round}");
                    }
                }
            }
            // VfL Wolfsburg: the mean over a season is higher against Borussia Dortmund than
            // against 1. FC Heidenheim.
            let mean = |away: u8| -> i32 {
                (1..=34)
                    .map(|round| home_crowd(&s, 18, away, round).unwrap())
                    .sum::<i32>()
                    / 34
            };
            assert!(mean(1) > mean(19), "{} {}", mean(1), mean(19));
        });
    }

    #[test]
    fn the_same_match_always_has_the_same_crowd() {
        with_layout(&MOD2026, || {
            let s = mod_state();
            assert_eq!(home_crowd(&s, 18, 9, 5), home_crowd(&s, 18, 9, 5));
            let crowds: std::collections::BTreeSet<i32> = (1..=34)
                .map(|round| home_crowd(&s, 18, 9, round).unwrap())
                .collect();
            assert!(crowds.len() > 3, "{crowds:?}");
        });
    }
}

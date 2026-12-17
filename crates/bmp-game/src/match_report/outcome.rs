//! MOD2026 (PRD R51): what the last match day of a league decided for a manager's club. The
//! newspaper of that day leads with it instead of the match.

use super::texts::Pool;
use crate::cups::{NO_QUALIFIER, euro_cup_qualifiers_build};
use crate::league_layout::{PLAYOFF_LOWER_POSITION, layout};
use crate::runtime::Runtime;
use crate::state::{GameState, RESCHEDULED_DAY, RESCHEDULED_ROUND, RESCHEDULED_TIER};

/// What a club has reached or lost with the final table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Champion of the Bundesliga.
    Champion,
    /// First of a lower league, which goes up.
    LowerChampion,
    /// Goes up without being first.
    Promoted,
    /// Plays in a European cup next season.
    ChampionsLeague,
    EuropaLeague,
    ConferenceLeague,
    /// Plays for a place in the league above.
    PlayoffUp,
    /// Plays for its place in the league.
    PlayoffDown,
    Relegated,
    /// Left the relegation places on the last match day.
    Saved,
}

impl Outcome {
    /// The pools of the headline, the opening sentence, the manager's comment and the fans.
    pub(super) fn pools(self) -> [Pool; 4] {
        match self {
            Outcome::Champion => [
                Pool::HeadEndChampion,
                Pool::EndChampion,
                Pool::QuoteEndTitle,
                Pool::FansEndTitle,
            ],
            Outcome::LowerChampion => [
                Pool::HeadEndLowerChampion,
                Pool::EndLowerChampion,
                Pool::QuoteEndPromoted,
                Pool::FansEndTitle,
            ],
            Outcome::Promoted => [
                Pool::HeadEndPromoted,
                Pool::EndPromoted,
                Pool::QuoteEndPromoted,
                Pool::FansEndJoy,
            ],
            Outcome::ChampionsLeague => [
                Pool::HeadEndChampionsLeague,
                Pool::EndChampionsLeague,
                Pool::QuoteEndEurope,
                Pool::FansEndJoy,
            ],
            Outcome::EuropaLeague => [
                Pool::HeadEndEuropaLeague,
                Pool::EndEuropaLeague,
                Pool::QuoteEndEurope,
                Pool::FansEndJoy,
            ],
            Outcome::ConferenceLeague => [
                Pool::HeadEndConferenceLeague,
                Pool::EndConferenceLeague,
                Pool::QuoteEndEurope,
                Pool::FansEndJoy,
            ],
            Outcome::PlayoffUp => [
                Pool::HeadEndPlayoffUp,
                Pool::EndPlayoffUp,
                Pool::QuoteEndPlayoff,
                Pool::FansEndPlayoff,
            ],
            Outcome::PlayoffDown => [
                Pool::HeadEndPlayoffDown,
                Pool::EndPlayoffDown,
                Pool::QuoteEndPlayoff,
                Pool::FansEndPlayoff,
            ],
            Outcome::Relegated => [
                Pool::HeadEndRelegated,
                Pool::EndRelegated,
                Pool::QuoteEndRelegated,
                Pool::FansEndRelegated,
            ],
            Outcome::Saved => [
                Pool::HeadEndSaved,
                Pool::EndSaved,
                Pool::QuoteEndSaved,
                Pool::FansEndJoy,
            ],
        }
    }

    /// Whether the club celebrates (`Some(true)`), mourns or still has to play.
    pub fn joy(self) -> Option<bool> {
        match self {
            Outcome::PlayoffUp | Outcome::PlayoffDown => None,
            Outcome::Relegated => Some(false),
            _ => Some(true),
        }
    }
}

/// The European cup row (0 Champions League, 1 Conference League, 2 Europa League) that `club`
/// enters next season if the season ended with this table. The season's end fills the rows the
/// same way ([`crate::season`]); all cups are decided before the leagues' last match day.
fn european_row(state: &GameState, club: u8) -> Option<usize> {
    let mut state = state.clone();
    let mut rt = Runtime {
        mod2026: true,
        ..Runtime::default()
    };
    if crate::euro_league::active(&state) {
        crate::euro_coeff::season_rollover(&mut state);
    }
    euro_cup_qualifiers_build(&mut state, &mut rt);
    debug_assert_ne!(club, NO_QUALIFIER);
    let cell = state.competition_slots.iter().position(|&c| c == club)?;
    Some(cell / 6)
}

/// What the league match just played decided for manager `m`'s club, or `None` before the
/// league's last match day and for a club that ends in between.
pub(super) fn of_last_match_day(state: &GameState, m: usize) -> Option<Outcome> {
    let manager = &state.managers[m];
    of_club(state, manager.team, &manager.position_history)
}

/// The same for any club; `history` holds its table indexes after every round.
pub(crate) fn of_club(state: &GameState, club: u8, history: &[u8; 38]) -> Option<Outcome> {
    let layout = layout();
    let tier = (0..3).find(|&t| layout.team_ids(t).contains(&club))?;
    let rounds = layout.round_count[tier];
    // A match made up for belongs to an earlier round.
    let open = |e: &[u8; 5]| {
        e[RESCHEDULED_DAY] != 0
            && e[RESCHEDULED_ROUND] != 0
            && usize::from(e[RESCHEDULED_TIER]) == tier
    };
    if state.competition_rounds[tier] != rounds || state.rescheduled_matches.iter().any(open) {
        return None;
    }
    let clubs = &state.league_teams[tier][..usize::from(layout.team_count[tier])];
    let place = clubs.iter().position(|&c| c == club)?;
    let safe = clubs.len() - usize::from(layout.relegated_directly[tier]);
    if place >= safe {
        return Some(Outcome::Relegated);
    }
    if place == 0 {
        return Some(if tier == 0 {
            Outcome::Champion
        } else {
            Outcome::LowerChampion
        });
    }
    if tier > 0 && place < usize::from(layout.relegated_directly[tier - 1]) {
        return Some(Outcome::Promoted);
    }
    if layout.plays_relegation_playoff(tier, place) {
        return Some(if place == PLAYOFF_LOWER_POSITION {
            Outcome::PlayoffUp
        } else {
            Outcome::PlayoffDown
        });
    }
    match european_row(state, club) {
        Some(0) => return Some(Outcome::ChampionsLeague),
        Some(1) => return Some(Outcome::ConferenceLeague),
        Some(_) => return Some(Outcome::EuropaLeague),
        None => {}
    }
    let before = history[usize::from(rounds) - 2];
    let danger = clubs.len() - usize::from(layout.relegation_places(tier));
    (usize::from(before) >= danger).then_some(Outcome::Saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    /// The league of `tier` after its last match day: manager 0's club stands at `place`,
    /// where it stood at `before` a match day earlier.
    fn ended(tier: usize, place: usize, before: u8) -> GameState {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        for t in 0..3 {
            for (i, club) in layout().team_ids(t).enumerate() {
                s.league_teams[t][i] = club;
                s.team_tables[usize::from(club)].table_position = i as u8;
            }
            s.competition_rounds[t] = layout().round_count[t];
        }
        s.managers[0].team = s.league_teams[tier][place];
        s.managers[0].league = tier as u8;
        s.managers[0].position_history[usize::from(layout().round_count[tier]) - 2] = before;
        s
    }

    #[test]
    fn every_place_of_the_final_tables() {
        use Outcome::*;
        with_layout(&MOD2026, || {
            let of = |tier, place| of_last_match_day(&ended(tier, place, place as u8), 0);
            // Germany has four places in the Champions League, two in the Europa League (the
            // cup winner's goes to the league here) and one in the Conference League.
            let first = [
                Some(Champion),
                Some(ChampionsLeague),
                Some(ChampionsLeague),
                Some(ChampionsLeague),
                Some(EuropaLeague),
                Some(EuropaLeague),
                Some(ConferenceLeague),
                None,
            ];
            for (place, want) in first.into_iter().enumerate() {
                assert_eq!(of(0, place), want, "{place}");
            }
            for tier in 0..2 {
                assert_eq!(of(tier, 14), None);
                assert_eq!(of(tier, 15), Some(PlayoffDown));
                assert_eq!(of(tier, 16), Some(Relegated));
                assert_eq!(of(tier, 17), Some(Relegated));
            }
            for tier in 1..3 {
                assert_eq!(of(tier, 0), Some(LowerChampion));
                assert_eq!(of(tier, 1), Some(Promoted));
                assert_eq!(of(tier, 2), Some(PlayoffUp));
                assert_eq!(of(tier, 3), None);
            }
            assert_eq!(of(2, 15), None);
            for place in 16..20 {
                assert_eq!(of(2, place), Some(Relegated));
            }
            assert_eq!(of_last_match_day(&ended(0, 14, 15), 0), Some(Saved));
            assert_eq!(of_last_match_day(&ended(0, 14, 14), 0), None);
            assert_eq!(of_last_match_day(&ended(2, 15, 16), 0), Some(Saved));
        });
    }

    #[test]
    fn the_cup_winner_plays_in_europe_from_any_place() {
        with_layout(&MOD2026, || {
            let mut s = ended(1, 8, 8);
            s.winner_07ac = s.managers[0].team + 1;
            assert_eq!(of_last_match_day(&s, 0), Some(Outcome::EuropaLeague));
            let mut s = ended(0, 17, 17);
            s.winner_07ac = s.managers[0].team + 1;
            assert_eq!(of_last_match_day(&s, 0), Some(Outcome::Relegated));
        });
    }

    #[test]
    fn only_the_last_match_day_decides() {
        with_layout(&MOD2026, || {
            let mut s = ended(0, 0, 0);
            s.competition_rounds[0] = 33;
            assert_eq!(of_last_match_day(&s, 0), None);
            s.competition_rounds[0] = 34;
            s.rescheduled_matches[3] = [0, 90, 20, 0, 4];
            assert_eq!(of_last_match_day(&s, 0), None);
            // Another league's match does not matter.
            s.rescheduled_matches[3][RESCHEDULED_TIER] = 2;
            assert_eq!(of_last_match_day(&s, 0), Some(Outcome::Champion));
        });
    }
}

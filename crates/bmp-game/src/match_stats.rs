//! MOD2026: the assists and the cards of the league season (PRD R15). Not part of the
//! original, which counts neither.
//!
//! **Cards** are counted per club, in league matches only (the original gives no cards in a
//! cup match): a manager's club gets them from its live match
//! ([`crate::season::match_ticker_events`]), the computer club it plays from its own events
//! ([`crate::opponent::minute_events`], PRD R14), and the two computer clubs of every other
//! league match draw the same events minute by minute when the round is booked
//! ([`matchday_computer_cards`]). These cards are statistics only: they do not change the
//! result of a match between two computer clubs.
//!
//! **Assists** are counted per player of the pool ([`GameState::players`]): a manager's
//! player gets one for a league goal he prepared ([`crate::season`], the assistant of the
//! ticker), a computer club's player for two of three goals of a team-mate ([`ai_assist`]).
//!
//! The scorer list ([`scorer_table`]) reads the league goals the original already counts.
//!
//! **Save format:** unchanged. A club's three card counters use bytes 1..=3 of the untraced
//! field of its table record ([`crate::state::TeamTable::unknown_22`]; byte 0 holds the
//! cup slot of PRD R9). A player's assists use the last byte of his name field
//! ([`ASSISTS_BYTE`]), behind the end of every name. Both are cleared at the season end
//! ([`season_reset`]). A save from before R15 holds 0 in all of them.

use crate::league::{NO_MATCH, NOT_PLAYED, round_results};
use crate::league_layout::layout;
use crate::opponent::{OpponentEventKind, OpponentMatch, minute_draws};
use crate::rng::Rng;
use crate::state::{GERMAN_CLUBS, GameState, PLAYER_COUNT, Player};

/// Byte of [`Player::name`] that holds the player's assists of the season: the last one, which
/// no name reaches (the longest name has 13 letters, the field 26 bytes).
pub const ASSISTS_BYTE: usize = 25;
/// Rows of the scorer and of the assist list.
pub const PLAYER_ROWS: usize = 20;
/// Minutes of a league match.
const MATCH_MINUTES: u8 = 90;
/// Fairness points of a yellow-red and of a red card; a yellow card counts 1.
const YELLOW_RED_POINTS: u16 = 3;
const RED_POINTS: u16 = 5;

/// True when the name leaves [`ASSISTS_BYTE`] free.
fn has_assists_byte(player: &Player) -> bool {
    player.name[..ASSISTS_BYTE].contains(&0)
}

/// The league assists of `player` this season.
pub fn assists(player: &Player) -> u8 {
    if has_assists_byte(player) {
        player.name[ASSISTS_BYTE]
    } else {
        0
    }
}

/// Counts one more assist for `player`.
pub fn add_assist(player: &mut Player) {
    if has_assists_byte(player) {
        player.name[ASSISTS_BYTE] = player.name[ASSISTS_BYTE].saturating_add(1);
    }
}

/// Clears the assists of `player` (a new season, or he joins a manager's club).
pub fn clear_assists(player: &mut Player) {
    if has_assists_byte(player) {
        player.name[ASSISTS_BYTE] = 0;
    }
}

/// A card of a league match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Yellow,
    /// The second yellow card of a booked player: it replaces his first one, as in the
    /// original's squad records.
    YellowRed,
    Red,
}

/// The card of a computer club's event, `None` for an injury.
pub fn card_of(kind: OpponentEventKind) -> Option<Card> {
    match kind {
        OpponentEventKind::YellowCard => Some(Card::Yellow),
        OpponentEventKind::YellowRedCard => Some(Card::YellowRed),
        OpponentEventKind::RedCard => Some(Card::Red),
        OpponentEventKind::Injury { .. } => None,
    }
}

/// The league cards of a club this season.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClubCards {
    pub yellow: u8,
    pub yellow_red: u8,
    pub red: u8,
}

impl ClubCards {
    /// Fairness points: 1 for a yellow, 3 for a yellow-red and 5 for a red card.
    pub fn points(&self) -> u16 {
        u16::from(self.yellow)
            + YELLOW_RED_POINTS * u16::from(self.yellow_red)
            + RED_POINTS * u16::from(self.red)
    }
}

/// The league cards of the club in slot `club` this season; none for a foreign club.
pub fn club_cards(state: &GameState, club: u8) -> ClubCards {
    let Some(t) = state.team_tables.get(usize::from(club)) else {
        return ClubCards::default();
    };
    let [_, yellow, yellow_red, red] = t.unknown_22;
    ClubCards {
        yellow,
        yellow_red,
        red,
    }
}

/// Counts `card` for the club in slot `club`.
pub fn add_card(state: &mut GameState, club: u8, card: Card) {
    if usize::from(club) >= GERMAN_CLUBS {
        return;
    }
    let Some(t) = state.team_tables.get_mut(usize::from(club)) else {
        return;
    };
    let [_, yellow, yellow_red, red] = &mut t.unknown_22;
    match card {
        Card::Yellow => *yellow = yellow.saturating_add(1),
        Card::YellowRed => {
            *yellow = yellow.saturating_sub(1);
            *yellow_red = yellow_red.saturating_add(1);
        }
        Card::Red => *red = red.saturating_add(1),
    }
}

/// Clears every club's cards and every player's assists: a new season starts.
pub fn season_reset(state: &mut GameState) {
    for t in &mut state.team_tables {
        t.unknown_22[1..].fill(0);
    }
    for p in &mut state.players {
        clear_assists(p);
    }
}

/// The cards of the round of `league` that was just played, for every match between two
/// computer clubs: each club plays the 90 minutes of [`minute_draws`], the draws of a
/// computer club in a manager's live match, and its cards are counted. The matches of a
/// manager's club are left out: both of their clubs got their cards in the live match.
///
/// Reads the round like [`crate::stats::matchday_assign_ai_scorers`], after which it is
/// called.
pub fn matchday_computer_cards(state: &mut GameState, rng: &mut Rng, league: usize) {
    let mut r = state.competition_rounds[league];
    if (layout().round_count[league] as i8 as i16) < r as i16 {
        r = 1;
    }
    let Some(results) = round_results(state, league, r.wrapping_sub(1) as i8) else {
        return;
    };
    let level = i16::from(state.level as i8);
    for i in (0..layout().team_count[league] as usize).step_by(2) {
        if results[i] == NO_MATCH {
            break;
        }
        if results[i] == NOT_PLAYED {
            continue;
        }
        let [home, away] = state.matchday_pairings[league][i / 2];
        if state.manager_index_of_team(home, away) != 0 {
            continue;
        }
        for club in [home, away] {
            let mut o = OpponentMatch::kick_off(true);
            let mut cards = Vec::new();
            for _ in 0..MATCH_MINUTES {
                minute_draws(level, &mut o, rng, &mut |kind, _, _| {
                    cards.extend(card_of(kind));
                });
            }
            for card in cards {
                add_card(state, club, card);
            }
        }
    }
}

/// The assist of a computer club's goal by pool player `scorer`: two of three goals have
/// one, by another of the club's `candidates` of the match
/// ([`crate::stats::match_assign_ai_scorers`], which has at least two).
pub fn ai_assist(state: &mut GameState, rng: &mut Rng, candidates: &[u8], scorer: u8) {
    if candidates.iter().all(|&c| c == scorer) || rng.random_range(0, 2) == 0 {
        return;
    }
    loop {
        let c = candidates[rng.random_range(0, candidates.len() as i16 - 1) as usize];
        if c != scorer {
            add_assist(&mut state.players[usize::from(c)]);
            return;
        }
    }
}

/// A row of the fairness table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardRow {
    pub team: u8,
    /// League matches played.
    pub matches: u8,
    pub cards: ClubCards,
}

/// The fairness table of `league`: its clubs with their cards, the fewest fairness points
/// first, then the fewer red and yellow-red cards, then the club's slot.
pub fn card_table(state: &GameState, league: usize) -> Vec<CardRow> {
    let mut rows: Vec<CardRow> = layout()
        .team_ids(league)
        .map(|team| {
            let t = &state.team_tables[usize::from(team)];
            CardRow {
                team,
                matches: t.played[0].wrapping_add(t.played[1]),
                cards: club_cards(state, team),
            }
        })
        .collect();
    rows.sort_by_key(|r| (r.cards.points(), r.cards.red, r.cards.yellow_red, r.team));
    rows
}

/// A row of a player list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    /// 1-based rank; players with the same value share it.
    pub rank: u8,
    /// Index into [`GameState::players`].
    pub player: u8,
}

/// The players of the clubs of `league` with a `value` above 0, the highest first and equal
/// ones in the order of `tie`, then of the pool index; at most [`PLAYER_ROWS`] rows.
fn player_table<K: Ord>(
    state: &GameState,
    league: usize,
    value: impl Fn(&Player) -> u8,
    tie: impl Fn(&Player) -> K,
) -> Vec<PlayerRow> {
    let teams = layout().team_ids(league);
    let mut players: Vec<usize> = (1..PLAYER_COUNT)
        .filter(|&p| {
            let player = &state.players[p];
            teams.contains(&player.team) && value(player) != 0
        })
        .collect();
    players.sort_by_key(|&p| {
        let player = &state.players[p];
        (std::cmp::Reverse(value(player)), tie(player), p)
    });
    let mut rows: Vec<PlayerRow> = Vec::new();
    for (i, &p) in players.iter().take(PLAYER_ROWS).enumerate() {
        let same = rows.last().filter(|last| {
            value(&state.players[usize::from(last.player)]) == value(&state.players[p])
        });
        let rank = same.map_or(i as u8 + 1, |last| last.rank);
        rows.push(PlayerRow {
            rank,
            player: p as u8,
        });
    }
    rows
}

/// The assist list of `league`: the players of its clubs with an assist, the most assists
/// first, then the more goals, the fewer games and the pool index.
pub fn assist_table(state: &GameState, league: usize) -> Vec<PlayerRow> {
    player_table(state, league, assists, |p| {
        (std::cmp::Reverse(p.counters[0]), p.counters[1])
    })
}

/// The scorer list of `league`: the players of its clubs with a league goal
/// ([`Player::counters`], which the original's top scorer list reads), the most goals first,
/// then the fewer games as in that list, the more assists and the pool index.
pub fn scorer_table(state: &GameState, league: usize) -> Vec<PlayerRow> {
    player_table(
        state,
        league,
        |p| p.counters[0],
        |p| (p.counters[1], std::cmp::Reverse(assists(p))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    fn named(state: &mut GameState, p: usize, name: &[u8], team: u8) {
        state.players[p].name[..name.len()].copy_from_slice(name);
        state.players[p].team = team;
    }

    #[test]
    fn assists_live_behind_the_name() {
        let mut s = GameState::zeroed();
        named(&mut s, 5, b"VAN DER SLOOT", 3);
        let p = &mut s.players[5];
        assert_eq!(assists(p), 0);
        add_assist(p);
        add_assist(p);
        assert_eq!(assists(p), 2);
        assert_eq!(p.name(), b"VAN DER SLOOT");
        assert_eq!(p.name[ASSISTS_BYTE], 2);
        clear_assists(p);
        assert_eq!(p.name, {
            let mut n = [0u8; 26];
            n[..13].copy_from_slice(b"VAN DER SLOOT");
            n
        });
        // A name that fills the field keeps its bytes.
        let p = &mut s.players[6];
        p.name = [b'A'; 26];
        add_assist(p);
        clear_assists(p);
        assert_eq!((assists(p), p.name), (0, [b'A'; 26]));
        // The counter stops at 255.
        let p = &mut s.players[7];
        p.name[ASSISTS_BYTE] = 255;
        add_assist(p);
        assert_eq!(assists(p), 255);
    }

    #[test]
    fn cards_use_the_spare_bytes_of_the_table_record() {
        let mut s = GameState::zeroed();
        s.team_tables[9].unknown_22[0] = 17; // the cup slot of R1c stays
        for card in [Card::Yellow, Card::Yellow, Card::Yellow, Card::Red] {
            add_card(&mut s, 9, card);
        }
        add_card(&mut s, 9, Card::YellowRed);
        let cards = club_cards(&s, 9);
        assert_eq!((cards.yellow, cards.yellow_red, cards.red), (2, 1, 1));
        assert_eq!(cards.points(), 2 + 3 + 5);
        assert_eq!(s.team_tables[9].unknown_22, [17, 2, 1, 1]);
        // A foreign club has no table record.
        add_card(&mut s, 70, Card::Red);
        assert_eq!(club_cards(&s, 70), ClubCards::default());
        assert_eq!(club_cards(&s, 250), ClubCards::default());
        // A yellow-red card without a counted yellow card.
        add_card(&mut s, 10, Card::YellowRed);
        assert_eq!(s.team_tables[10].unknown_22, [0, 0, 1, 0]);

        named(&mut s, 5, b"OTTO", 9);
        add_assist(&mut s.players[5]);
        season_reset(&mut s);
        assert_eq!(s.team_tables[9].unknown_22, [17, 0, 0, 0]);
        assert_eq!(s.team_tables[10].unknown_22, [0; 4]);
        assert_eq!(assists(&s.players[5]), 0);
        assert_eq!(s.players[5].name(), b"OTTO");
    }

    /// A mod season at round 1 of the Bundesliga: nine pairings of the clubs 0..18, all
    /// played 1:0.
    fn round_one(manager_team: Option<u8>) -> GameState {
        let mut s = GameState::zeroed();
        s.level = 2;
        s.competition_rounds[0] = 1;
        for i in 0..9 {
            s.matchday_pairings[0][i] = [2 * i as u8, 2 * i as u8 + 1];
            s.league_results[0][0][2 * i] = 1;
        }
        if let Some(team) = manager_team {
            s.manager_count = 1;
            s.managers[0].team = team;
        }
        s
    }

    #[test]
    fn computer_matches_of_a_round_get_cards() {
        with_layout(&MOD2026, || {
            let mut rng = Rng::default();
            let mut s = round_one(None);
            // 40 rounds on the same pairings: about one yellow card a club and match.
            for _ in 0..40 {
                matchday_computer_cards(&mut s, &mut rng, 0);
            }
            let mut sum = ClubCards::default();
            for club in 0..18 {
                let c = club_cards(&s, club);
                assert!((15..=70).contains(&c.yellow), "{club} {c:?}");
                assert!(c.yellow_red + c.red <= 40);
                sum.yellow_red += c.yellow_red;
                sum.red += c.red;
            }
            assert!(sum.red >= 5 && sum.yellow_red >= 5, "{sum:?}");
            // The other leagues and the clubs outside the round are untouched.
            assert!((18..64).all(|club| club_cards(&s, club) == ClubCards::default()));

            // A manager's match is left to the live match; a match not played has no cards.
            let mut s = round_one(Some(5));
            s.league_results[0][0][0] = NOT_PLAYED;
            for _ in 0..40 {
                matchday_computer_cards(&mut s, &mut rng, 0);
            }
            for club in [0, 1, 4, 5] {
                assert_eq!(club_cards(&s, club), ClubCards::default(), "{club}");
            }
            assert_ne!(club_cards(&s, 2), ClubCards::default());
        });
    }

    #[test]
    fn two_of_three_goals_of_a_computer_club_have_an_assist() {
        let mut s = GameState::zeroed();
        named(&mut s, 30, b"A", 9);
        named(&mut s, 31, b"B", 9);
        named(&mut s, 32, b"C", 9);
        let mut rng = Rng::default();
        for _ in 0..300 {
            ai_assist(&mut s, &mut rng, &[30, 31, 32], 30);
        }
        let got = [30, 31, 32].map(|p| u32::from(assists(&s.players[p])));
        assert_eq!(got[0], 0);
        assert!((160..=240).contains(&(got[1] + got[2])), "{got:?}");
        assert!(got[1] > 60 && got[2] > 60, "{got:?}");
        // Nobody else on the pitch: no assist, no draw.
        let start = rng;
        ai_assist(&mut s, &mut rng, &[30], 30);
        assert_eq!(rng, start);
    }

    #[test]
    fn the_tables_rank_the_league() {
        with_layout(&MOD2026, || {
            let mut s = GameState::zeroed();
            // Fairness: club 3 has no card, club 0 a red one, club 1 five yellow ones.
            add_card(&mut s, 0, Card::Red);
            for _ in 0..5 {
                add_card(&mut s, 1, Card::Yellow);
            }
            add_card(&mut s, 2, Card::Yellow);
            s.team_tables[1].played = [3, 2, 0, 0];
            let rows = card_table(&s, 0);
            assert_eq!(rows.len(), 18);
            assert_eq!(rows[0].team, 3);
            let order: Vec<u8> = rows[15..].iter().map(|r| r.team).collect();
            // 5 points each for clubs 0 and 1: the club without a red card is fairer.
            assert_eq!(order, [2, 1, 0]);
            assert_eq!(rows[16].matches, 5);
            assert!(card_table(&s, 1).iter().all(|r| r.cards.points() == 0));

            // Assists: players of the league's clubs only, shared ranks, goals break a tie.
            named(&mut s, 10, b"A", 0);
            named(&mut s, 11, b"B", 1);
            named(&mut s, 12, b"C", 2);
            named(&mut s, 13, b"D", 30);
            named(&mut s, 14, b"E", 0xff);
            for (p, n) in [(10, 2), (11, 4), (12, 2), (13, 9), (14, 9)] {
                for _ in 0..n {
                    add_assist(&mut s.players[p]);
                }
            }
            named(&mut s, 15, b"F", 5); // no assist
            s.players[12].counters = [3, 6];
            let rows = assist_table(&s, 0);
            let got: Vec<(u8, u8)> = rows.iter().map(|r| (r.rank, r.player)).collect();
            assert_eq!(got, [(1, 11), (2, 12), (2, 10)]);
            assert_eq!(assist_table(&s, 1).len(), 1);
            // At most 20 rows.
            for p in 40..70 {
                named(&mut s, p, b"X", 4);
                add_assist(&mut s.players[p]);
            }
            assert_eq!(assist_table(&s, 0).len(), PLAYER_ROWS);

            // Scorers: goals first, the fewer games and the more assists break a tie.
            let mut s = GameState::zeroed();
            for (p, team, goals, games, given) in [
                (10, 0, 4, 9, 0),
                (11, 1, 7, 9, 0),
                (12, 2, 4, 6, 0),
                (13, 3, 4, 6, 2),
                (14, 30, 9, 9, 0),
                (15, 5, 0, 9, 3),
            ] {
                named(&mut s, p, b"A", team);
                s.players[p].counters = [goals, games];
                for _ in 0..given {
                    add_assist(&mut s.players[p]);
                }
            }
            let got: Vec<(u8, u8)> = scorer_table(&s, 0)
                .iter()
                .map(|r| (r.rank, r.player))
                .collect();
            assert_eq!(got, [(1, 11), (2, 13), (2, 12), (2, 10)]);
            assert_eq!(scorer_table(&s, 1).len(), 1);
            assert!(scorer_table(&s, 2).is_empty());
        });
    }
}

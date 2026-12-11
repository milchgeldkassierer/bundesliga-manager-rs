//! MOD2026: cards and injuries of the computer club that plays a human manager's club
//! (PRD R14).
//!
//! The original books cards and injuries only for a manager's players
//! ([`crate::matchsim::match_minute_card_injury_events`]); a computer club always keeps
//! eleven. In a mod game the computer club of a manager's match draws the same three events
//! each minute with the manager's bounds for a fixed aggression: a red card (one a match), a
//! yellow card (up to six, the second one of a player is yellow-red) and an injury. A player
//! sent off leaves his club with one player fewer; an injured player is replaced while
//! substitutions are left. Each player fewer takes an eleventh of the club's strength in the
//! quick result and in every chance of the rest of the match ([`match_strength`]), and the
//! rest of the period is planned again.
//!
//! The players are the 20 MANA.DAT name slots of the club. Everything lives in
//! [`Runtime::opponent_match`] for the one match: nothing is saved, the club's own strength
//! values are not touched, and no ban or injury lasts beyond the match.

use bmp_formats::mana::PLAYERS_PER_CLUB;

use crate::rng::Rng;
use crate::runtime::Runtime;
use crate::state::{GERMAN_CLUBS, GameState};

/// Players of a full team.
pub const FULL_TEAM: u8 = 11;
/// Yellow cards a computer club can get in a league match, as a manager's club.
const YELLOW_CARDS: u8 = 6;
/// Substitutions of a computer club in a match.
const SUBSTITUTIONS: u8 = 3;
/// The computer club's `40 - aggression` in the bounds of
/// [`crate::matchsim::match_minute_card_injury_events`]: the middle of a manager's 0..=40.
const AGGRESSION_GAP: i16 = 20;

/// The cards and injuries of the computer club in manager `m`'s match
/// ([`Runtime::opponent_match`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpponentMatch {
    /// Yellow cards the club can still get.
    pub yellow_cards_left: u8,
    /// A red card is still possible.
    pub red_card_possible: bool,
    /// Substitutions left for injured players.
    pub substitutions_left: u8,
    /// Bit `k`: the player of name slot `k` is booked.
    pub booked: u32,
    /// Bit `k`: the player of name slot `k` left the pitch (sent off or injured).
    pub off: u32,
    /// Counters of the match: yellow cards, red and yellow-red cards, injured players.
    pub yellow_cards: u8,
    pub red_cards: u8,
    pub injured: u8,
    /// Players fewer than [`FULL_TEAM`] on the pitch.
    pub missing: u8,
}

impl OpponentMatch {
    /// The state at kick-off; `cards` is false in a cup match, where a manager's club gets
    /// no cards either.
    pub fn kick_off(cards: bool) -> Self {
        Self {
            yellow_cards_left: if cards { YELLOW_CARDS } else { 0 },
            red_card_possible: cards,
            substitutions_left: SUBSTITUTIONS,
            ..Self::default()
        }
    }

    /// Players on the pitch.
    pub fn players(&self) -> u8 {
        FULL_TEAM.saturating_sub(self.missing)
    }
}

/// What happened to a computer club's player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpponentEventKind {
    YellowCard,
    /// The second yellow card of a booked player.
    YellowRedCard,
    RedCard,
    /// An injury; `substituted` when a substitute came on.
    Injury {
        substituted: bool,
    },
}

/// A card or an injury of the computer club in a manager's match, for the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpponentEvent {
    pub kind: OpponentEventKind,
    /// The manager whose club plays the computer club.
    pub manager: u8,
    /// The computer club.
    pub club: u8,
    pub home: u8,
    pub away: u8,
    /// A cup match.
    pub cup: bool,
    /// MANA.DAT name slot of the player.
    pub player: u8,
}

/// A random player of the club who is still on the pitch.
fn pick_player(rng: &mut Rng, off: u32) -> u8 {
    loop {
        let player = rng.random_range(0, PLAYERS_PER_CLUB as i16 - 1) as u8;
        if off & (1 << player) == 0 {
            return player;
        }
    }
}

/// The card and injury draws of one minute of a computer club with the match record `o` at
/// difficulty `level`; `emit` gets every event, the player's name slot and the record after
/// it. Returns true when the club lost a player. Nothing is drawn for a club with fewer than
/// four players.
///
/// The bounds are the manager's with [`AGGRESSION_GAP`] as `x`: `(level + 5) * 50 + 70 * x`
/// times [`crate::matchsim::MOD_RED_CARD_RARITY`] (red, while one is possible), `5 * level + 2 * x + 37` (yellow, while cards are left) and
/// `55 * x + 60 * level + 200` (injury); an event happens when `random_range(0, bound)` is 0.
pub(crate) fn minute_draws(
    level: i16,
    o: &mut OpponentMatch,
    rng: &mut Rng,
    emit: &mut dyn FnMut(OpponentEventKind, u8, &OpponentMatch),
) -> bool {
    if o.players() < 4 {
        return false;
    }
    let x = AGGRESSION_GAP;
    let mut lost = false;

    // PRD R41: a straight red card is as rare as a manager's club's.
    let red = ((level + 5) * 50 + 70 * x) * crate::matchsim::MOD_RED_CARD_RARITY;
    if o.red_card_possible && rng.random_range(0, red) == 0 {
        let player = pick_player(rng, o.off);
        o.red_card_possible = false;
        o.off |= 1 << player;
        o.red_cards += 1;
        o.missing += 1;
        lost = true;
        emit(OpponentEventKind::RedCard, player, o);
    }
    if o.yellow_cards_left != 0 && rng.random_range(0, 5 * level + 2 * x + 37) == 0 {
        o.yellow_cards_left -= 1;
        // A booked player is only drawn again while a red card is possible.
        let (player, booked) = loop {
            let player = pick_player(rng, o.off);
            let booked = o.booked & (1 << player) != 0;
            if o.red_card_possible || !booked {
                break (player, booked);
            }
        };
        let kind = if booked {
            o.red_card_possible = false;
            o.off |= 1 << player;
            o.red_cards += 1;
            o.missing += 1;
            lost = true;
            OpponentEventKind::YellowRedCard
        } else {
            o.booked |= 1 << player;
            o.yellow_cards += 1;
            OpponentEventKind::YellowCard
        };
        emit(kind, player, o);
    }
    if rng.random_range(0, 55 * x + 60 * level + 200) == 0 {
        let player = pick_player(rng, o.off);
        o.off |= 1 << player;
        o.injured += 1;
        let substituted = o.substitutions_left != 0;
        if substituted {
            o.substitutions_left -= 1;
        } else {
            o.missing += 1;
            lost = true;
        }
        emit(OpponentEventKind::Injury { substituted }, player, o);
    }
    lost
}

/// The card and injury draws ([`minute_draws`]) of one minute for the German computer club
/// `club` in manager `m`'s match `home` against `away`; `report` gets every event after it
/// was applied. A card of a league match counts for the club's season
/// ([`crate::match_stats`], PRD R15). Returns true when the club lost a player, so the rest
/// of the period has to be planned again.
///
/// Nothing is drawn for a club with a manager or a foreign club.
#[allow(clippy::too_many_arguments)]
pub fn minute_events(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    m: u8,
    club: u8,
    home: u8,
    away: u8,
    cup: bool,
    report: &mut dyn FnMut(&GameState, &Runtime, &OpponentEvent),
) -> bool {
    let mi = usize::from(m);
    if usize::from(club) >= GERMAN_CLUBS || state.manager_index_of_team(club, 0xff) != 0 {
        return false;
    }
    let level = i16::from(state.level as i8);
    let mut o = rt.opponent_match[mi];
    let mut events: Vec<(OpponentEventKind, u8, OpponentMatch)> = Vec::new();
    let lost = minute_draws(level, &mut o, rng, &mut |kind, player, after| {
        events.push((kind, player, *after));
    });
    for (kind, player, after) in events {
        rt.opponent_match[mi] = after;
        if let Some(card) = crate::match_stats::card_of(kind).filter(|_| !cup) {
            crate::match_stats::add_card(state, club, card);
        }
        let event = OpponentEvent {
            kind,
            manager: m,
            club,
            home,
            away,
            cup,
            player,
        };
        report(state, rt, &event);
    }
    lost
}

/// Players fewer than eleven of the computer club `club` in its running match against the
/// manager's club `other`; 0 for any other pairing.
pub fn missing_players(state: &GameState, rt: &Runtime, club: u8, other: u8) -> u8 {
    if !rt.mod2026 || state.manager_index_of_team(club, 0xff) != 0 {
        return 0;
    }
    let n = state.active_managers().len();
    (0..n)
        .find(|&m| state.managers[m].team == other && rt.manager_plays_now[m] != 0)
        .map_or(0, |m| rt.opponent_match[m].missing)
}

/// The strength `value` ([`crate::matchsim::team_strength_value`]) of `club` in its match
/// against `other`: a computer club that lost players in a manager's match keeps an eleventh
/// of it for each player on the pitch.
pub fn match_strength(state: &GameState, rt: &Runtime, club: u8, other: u8, value: i16) -> i16 {
    let missing = i32::from(missing_players(state, rt, club, other).min(FULL_TEAM));
    if missing == 0 {
        return value;
    }
    let full = i32::from(FULL_TEAM);
    (i32::from(value) * (full - missing) / full) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    /// A mod match: manager 0 runs club 40 and plays the computer club 41 at home.
    fn live_match() -> (GameState, Runtime) {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 40;
        s.level = 2;
        let mut rt = Runtime::default();
        rt.manager_plays_now[0] = 1;
        rt.opponent_match[0] = OpponentMatch::kick_off(true);
        (s, rt)
    }

    /// Plays `minutes` minutes of the computer club's events; returns the events and whether
    /// a player was lost.
    fn play(
        s: &mut GameState,
        rt: &mut Runtime,
        rng: &mut Rng,
        minutes: u32,
    ) -> (Vec<OpponentEvent>, bool) {
        let mut events = Vec::new();
        let mut lost = false;
        for _ in 0..minutes {
            lost |= minute_events(s, rt, rng, 0, 41, 40, 41, false, &mut |_, _, e| {
                events.push(*e)
            });
        }
        (events, lost)
    }

    #[test]
    fn kick_off_allows_cards_in_the_league_only() {
        let league = OpponentMatch::kick_off(true);
        assert_eq!(
            (league.yellow_cards_left, league.red_card_possible),
            (6, true)
        );
        assert_eq!((league.substitutions_left, league.players()), (3, 11));
        let cup = OpponentMatch::kick_off(false);
        assert_eq!((cup.yellow_cards_left, cup.red_card_possible), (0, false));
        assert_eq!(cup.substitutions_left, 3);
    }

    #[test]
    fn the_counters_follow_the_events_of_many_matches() {
        with_layout(&MOD2026, || {
            let (mut s, _) = live_match();
            let mut rng = Rng::default();
            let (mut yellow, mut red, mut injured, mut matches_with_loss) = (0u32, 0u32, 0u32, 0);
            for _ in 0..400 {
                let mut rt = live_match().1;
                let (events, lost) = play(&mut s, &mut rt, &mut rng, 90);
                let o = rt.opponent_match[0];
                let count = |f: &dyn Fn(&OpponentEventKind) -> bool| {
                    events.iter().filter(|e| f(&e.kind)).count() as u8
                };
                assert_eq!(
                    o.yellow_cards,
                    count(&|k| *k == OpponentEventKind::YellowCard)
                );
                assert_eq!(
                    o.red_cards,
                    count(&|k| matches!(
                        k,
                        OpponentEventKind::RedCard | OpponentEventKind::YellowRedCard
                    ))
                );
                assert_eq!(
                    o.injured,
                    count(&|k| matches!(k, OpponentEventKind::Injury { .. }))
                );
                // One red or yellow-red card a match, six yellow cards at most.
                assert!(o.red_cards <= 1 && o.yellow_cards <= 6);
                let unreplaced = count(&|k| *k == OpponentEventKind::Injury { substituted: false });
                assert_eq!(o.missing, o.red_cards + unreplaced);
                assert_eq!(lost, o.missing != 0);
                assert_eq!(o.players(), 11 - o.missing);
                // Nobody who left the pitch is drawn again.
                let mut off = 0u32;
                for e in &events {
                    assert!(usize::from(e.player) < PLAYERS_PER_CLUB);
                    assert_eq!(off & (1 << e.player), 0, "{e:?}");
                    if e.kind != OpponentEventKind::YellowCard {
                        off |= 1 << e.player;
                    }
                    assert_eq!((e.manager, e.club, e.home, e.away), (0, 41, 40, 41));
                }
                assert_eq!(off, o.off);
                yellow += u32::from(o.yellow_cards);
                red += u32::from(o.red_cards);
                injured += u32::from(o.injured);
                matches_with_loss += u32::from(lost);
            }
            // Level 2: about one yellow card a match, a red card and an injury in a few
            // matches of a hundred.
            assert!((300..=500).contains(&yellow), "{yellow}");
            assert!((8..=60).contains(&red), "{red}");
            assert!((8..=50).contains(&injured), "{injured}");
            assert!(matches_with_loss >= 8, "{matches_with_loss}");
        });
    }

    #[test]
    fn a_cup_match_has_injuries_but_no_cards() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = live_match();
            rt.opponent_match[0] = OpponentMatch::kick_off(false);
            let mut rng = Rng::default();
            let (events, _) = play(&mut s, &mut rt, &mut rng, 20_000);
            assert!(!events.is_empty());
            assert!(
                events
                    .iter()
                    .all(|e| matches!(e.kind, OpponentEventKind::Injury { .. }))
            );
            // Three substitutes, then every injury costs a player, down to three players.
            let o = rt.opponent_match[0];
            assert_eq!(o.substitutions_left, 0);
            assert_eq!(o.players(), 3);
            assert_eq!(o.injured, 3 + 8);
        });
    }

    #[test]
    fn a_managers_club_and_a_foreign_club_draw_nothing() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = live_match();
            let mut rng = Rng::default();
            let start = rng;
            let mut none = |_: &GameState, _: &Runtime, _: &OpponentEvent| panic!("an event");
            // A foreign club.
            assert!(!minute_events(
                &mut s, &mut rt, &mut rng, 0, 70, 40, 70, false, &mut none
            ));
            // The other club has a manager too.
            s.manager_count = 2;
            s.managers[1].team = 41;
            assert!(!minute_events(
                &mut s, &mut rt, &mut rng, 0, 41, 40, 41, false, &mut none
            ));
            assert_eq!(rng, start);
            assert_eq!(rt.opponent_match[0], OpponentMatch::kick_off(true));
        });
    }

    #[test]
    fn a_club_with_fewer_players_scores_less() {
        use crate::ai::match_simulate_quick_result;
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = live_match();
            for club in [40, 41] {
                s.clubs[club].strength = [60; 3];
                s.clubs[club].base_strength = [60; 3];
                s.clubs[club].morale = 0x2c;
            }
            // Cup row 0, slot 0: 300 quick results of a whole match each.
            let mut goals = |rt: &mut Runtime| -> [u32; 2] {
                let mut rng = Rng::default();
                let mut sum = [0u32; 2];
                for _ in 0..300 {
                    let score = match_simulate_quick_result(
                        &mut s, rt, &mut rng, 10, 0, 40, 41, 0, 90, false,
                    )
                    .unwrap();
                    sum[0] += u32::from(score[0]);
                    sum[1] += u32::from(score[1]);
                }
                sum
            };
            let full = goals(&mut rt);
            rt.opponent_match[0].missing = 2;
            let short = goals(&mut rt);
            assert!(short[1] < full[1], "{short:?} {full:?}");
            assert!(short[0] > full[0], "{short:?} {full:?}");
        });
    }

    #[test]
    fn a_missing_player_costs_an_eleventh_of_the_strength() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = live_match();
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 110);
            rt.opponent_match[0].missing = 1;
            assert_eq!(missing_players(&s, &rt, 41, 40), 1);
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 100);
            rt.opponent_match[0].missing = 3;
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 80);
            // Only the computer club of the manager's running match.
            assert_eq!(match_strength(&s, &rt, 40, 41, 110), 110);
            assert_eq!(match_strength(&s, &rt, 41, 39, 110), 110);
            rt.manager_plays_now[0] = 0;
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 110);
            rt.manager_plays_now[0] = 1;
            // A club with a manager fields its own squad.
            s.manager_count = 2;
            s.managers[1].team = 41;
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 110);
            // The original data never has a handicap.
            s.manager_count = 1;
            rt.mod2026 = false;
            assert_eq!(match_strength(&s, &rt, 41, 40, 110), 110);
        });
    }
}

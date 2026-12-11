//! MOD2026 (PRD R33): the knock-out rounds of the season's cups that are over. The game's
//! state holds a cup's current round only; the next draw overwrites it. The cup lists page
//! back through the rounds played, so each round is kept here when its last match day ends:
//! the ties with their goals and, in a European cup, the first legs.
//!
//! The rounds live in [`Runtime::cup_history`]; a mod save carries them after the original
//! format's last byte ([`crate::mod_save`]). The original's game keeps nothing.

use crate::cups::{MOD_DFB_FIRST_HALF, MOD_DFB_SECOND_HALF, round_slots};
use crate::euro_league;
use crate::matchsim::{CUP_ROW_CELLS, cup_row};
use crate::runtime::Runtime;
use crate::state::GameState;

/// The home club of a tie that was not kept.
const NO_CLUB: u8 = 0xff;
/// Bytes of a kept tie: home club, away club, their goals as the cup row has them (the home
/// goals with the marks of extra time and penalties) and the first leg's goals in the order
/// of the return leg.
const TIE_BYTES: usize = 6;
type Tie = [u8; TIE_BYTES];
const NO_TIE: Tie = [NO_CLUB, NO_CLUB, 0, 0, 0, 0];

/// The DFB-Pokal's kept rounds: the two halves of the 64-club first round, then the rounds
/// with the round counters 1 (second round) to 4 (semi-finals). A final has no round after
/// it to page back from.
pub const DFB_ROUNDS: usize = 6;
/// A European cup's kept rounds: play-offs, round of 16, quarter-finals, semi-finals.
pub const EURO_ROUNDS: usize = 4;
/// Ties of the largest kept round of the DFB-Pokal and of a European cup.
const DFB_TIES: usize = CUP_ROW_CELLS / 2;
const EURO_TIES: usize = 8;
/// Bytes of a [`CupHistory`] in a save.
pub(crate) const HISTORY_LEN: usize =
    (DFB_ROUNDS * DFB_TIES + 3 * EURO_ROUNDS * EURO_TIES) * TIE_BYTES;

/// The round counter of the round of 16, which the play-offs share, and of a final.
const ROUND_OF_16: u8 = 2;
const FINAL: u8 = 5;

/// The kept rounds of the four cups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CupHistory {
    dfb: [[Tie; DFB_TIES]; DFB_ROUNDS],
    euro: [[[Tie; EURO_TIES]; EURO_ROUNDS]; 3],
}

impl Default for CupHistory {
    fn default() -> Self {
        Self {
            dfb: [[NO_TIE; DFB_TIES]; DFB_ROUNDS],
            euro: [[[NO_TIE; EURO_TIES]; EURO_ROUNDS]; 3],
        }
    }
}

impl CupHistory {
    /// The ties of kept round `index` of cup row `cup`; empty for a round outside the store.
    fn round(&self, cup: u8, index: usize) -> &[Tie] {
        let round = match cup {
            0 => self.dfb.get(index).map(|r| &r[..]),
            _ => self.euro[usize::from(cup) - 1].get(index).map(|r| &r[..]),
        };
        round.unwrap_or(&[])
    }

    fn round_mut(&mut self, cup: u8, index: usize) -> &mut [Tie] {
        match cup {
            0 => &mut self.dfb[index],
            _ => &mut self.euro[usize::from(cup) - 1][index],
        }
    }

    /// The kept ties of round `index` of cup row `cup`: home club, away club, their goals
    /// and the first leg's.
    #[cfg(test)]
    pub(crate) fn ties(&self, cup: u8, index: usize) -> Vec<[u8; TIE_BYTES]> {
        let kept = self.round(cup, index).iter();
        kept.take_while(|t| t[0] != NO_CLUB).copied().collect()
    }

    /// Whether round `index` of cup row `cup` was kept.
    pub fn has(&self, cup: u8, index: usize) -> bool {
        self.round(cup, index)
            .first()
            .is_some_and(|t| t[0] != NO_CLUB)
    }

    /// The store as it stands in a save.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut out = self.dfb.as_flattened().as_flattened().to_vec();
        out.extend_from_slice(self.euro.as_flattened().as_flattened().as_flattened());
        out
    }

    /// The store of the [`HISTORY_LEN`] bytes of a save.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Self {
        let mut kept = Self::default();
        let (dfb, euro) = bytes.split_at(DFB_ROUNDS * DFB_TIES * TIE_BYTES);
        kept.dfb
            .as_flattened_mut()
            .as_flattened_mut()
            .copy_from_slice(dfb);
        kept.euro
            .as_flattened_mut()
            .as_flattened_mut()
            .as_flattened_mut()
            .copy_from_slice(euro);
        kept
    }
}

/// The place of the DFB-Pokal's round among its rounds, the index of a kept one in the
/// store: the half of the first round's field that is being played (the game may play the
/// second one first), else the round counter + 1.
fn dfb_index(state: &GameState, rt: &Runtime) -> usize {
    let played_first = usize::from(rt.dfb_first_played_half == MOD_DFB_SECOND_HALF);
    match rt.dfb_first_round_half {
        MOD_DFB_FIRST_HALF => played_first,
        MOD_DFB_SECOND_HALF => 1 - played_first,
        _ => usize::from(state.event_state[0]) + 1,
    }
}

/// The place of European cup `cup`'s round among its knock-out rounds, the index of a kept
/// one in the store: 0 the play-offs, 1 the round of 16 and so on. `None` in the league
/// phase and in a game without one.
fn euro_index(state: &GameState, cup: u8) -> Option<usize> {
    if !euro_league::active(state) || euro_league::in_league_phase(state, cup) {
        return None;
    }
    if euro_league::in_playoffs(state, cup) {
        return Some(0);
    }
    let round = state.event_state[usize::from(cup)];
    (ROUND_OF_16..=FINAL)
        .contains(&round)
        .then(|| usize::from(round - ROUND_OF_16) + 1)
}

/// Keeps the knock-out rounds that the match day of the cups of `cup_mask` (bit `c` for cup
/// row `c`) decided: the DFB-Pokal's round, and a European cup's round after its return
/// leg. Called after the day's last period and its result screens, before the round is
/// completed and the next one drawn. A round that is kept takes the later ones out of the
/// store: they are an earlier season's.
pub(crate) fn remember_round(state: &GameState, rt: &mut Runtime, cup_mask: u8) {
    if !rt.mod2026 || rt.euro_extra_pass || rt.relegation_mode != 0 {
        return;
    }
    for cup in 0..4u8 {
        if cup_mask >> cup & 1 == 0 {
            continue;
        }
        let (index, rounds) = if cup == 0 {
            (Some(dfb_index(state, rt)), DFB_ROUNDS)
        } else if state.euro_second_leg_pending[usize::from(cup) - 1] == 0 {
            // A first leg: the tie is open.
            (None, EURO_ROUNDS)
        } else {
            (euro_index(state, cup), EURO_ROUNDS)
        };
        let Some(index) = index.filter(|&i| i < rounds) else {
            continue;
        };
        // Of the first round's halves the one played first opens the season; the other one
        // leaves it in the store.
        let stale = match rt.dfb_first_round_half {
            MOD_DFB_FIRST_HALF if cup == 0 => 0,
            MOD_DFB_SECOND_HALF if cup == 0 => 2,
            _ => index + 1,
        };
        for i in stale..rounds {
            rt.cup_history.round_mut(cup, i).fill(NO_TIE);
        }
        let ties = usize::from(round_slots(state.event_state[usize::from(cup)])) / 2;
        let clubs = &state.cup_pairings.as_flattened()[cup_row(cup)];
        let goals = &state.cup_results.as_flattened()[cup_row(cup)];
        let kept = rt.cup_history.round_mut(cup, index);
        kept.fill(NO_TIE);
        for (j, tie) in kept.iter_mut().enumerate().take(ties) {
            let s = 2 * j;
            let first = if cup == 0 {
                [0, 0]
            } else {
                let at = (usize::from(cup) - 1) * CUP_ROW_CELLS + s;
                [
                    state.cup_first_leg_goals[at],
                    state.cup_first_leg_goals[at + 1],
                ]
            };
            *tie = [
                clubs[s],
                clubs[s + 1],
                goals[s],
                goals[s + 1],
                first[0],
                first[1],
            ];
        }
    }
}

/// The kept rounds of cup row `cup` that this season has behind it, oldest first, as
/// indices of the store: every round before the current one that was kept. None before the
/// DFB-Pokal's first round is over and before a European cup's round of 16.
pub fn rounds_over(state: &GameState, history: &CupHistory, cup: u8) -> Vec<usize> {
    let before = if cup == 0 {
        match state.event_state[0] {
            0 => 0,
            round => usize::from(round) + 1,
        }
    } else {
        // The play-offs have no round before them.
        euro_index(state, cup).unwrap_or(0)
    };
    (0..before.min(if cup == 0 { DFB_ROUNDS } else { EURO_ROUNDS }))
        .filter(|&i| history.has(cup, i))
        .collect()
}

/// The page of two that kept round `index` of the DFB-Pokal is: the halves of the first
/// round.
pub fn dfb_half(index: usize) -> Option<u8> {
    (index < 2).then_some(index as u8 + 1)
}

/// A copy of `state` whose cup row `cup` holds kept round `index` as it stood when it was
/// over: the cup lists show the round from it.
pub fn with_round(
    state: &GameState,
    history: &CupHistory,
    cup: u8,
    index: usize,
) -> Box<GameState> {
    let mut shown = Box::new(state.clone());
    let c = usize::from(cup);
    let round = if cup == 0 {
        index.saturating_sub(1) as u8
    } else {
        euro_league::set_phase(
            &mut shown,
            cup,
            if index == 0 {
                euro_league::PHASE_PLAYOFF
            } else {
                euro_league::PHASE_KNOCKOUT
            },
        );
        ROUND_OF_16 + index.saturating_sub(1) as u8
    };
    shown.event_state[c] = round;
    if cup != 0 {
        // The lists count a European round's ties by the first European cup's counter.
        shown.event_state[1] = round;
    }
    shown.cup_pairings.as_flattened_mut()[cup_row(cup)].fill(0);
    shown.cup_results.as_flattened_mut()[cup_row(cup)].fill(0);
    for (j, tie) in history.round(cup, index).iter().enumerate() {
        if tie[0] == NO_CLUB {
            break;
        }
        let s = cup_row(cup).start + 2 * j;
        shown.cup_pairings.as_flattened_mut()[s..s + 2].copy_from_slice(&tie[..2]);
        shown.cup_results.as_flattened_mut()[s..s + 2].copy_from_slice(&tie[2..4]);
        if cup != 0 {
            let at = (c - 1) * CUP_ROW_CELLS + 2 * j;
            shown.cup_first_leg_goals[at..at + 2].copy_from_slice(&tie[4..]);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};

    fn mod_runtime() -> Runtime {
        Runtime {
            mod2026: true,
            ..Runtime::default()
        }
    }

    fn clubs(state: &GameState, cup: u8) -> &[u8] {
        &state.cup_pairings.as_flattened()[cup_row(cup)]
    }

    fn goals(state: &GameState, cup: u8) -> &[u8] {
        &state.cup_results.as_flattened()[cup_row(cup)]
    }

    /// Fills `ties` ties of cup row `cup` with the clubs `first..`, the home club of tie
    /// `j` with `j` goals and the away club with one.
    fn fill(state: &mut GameState, cup: u8, ties: usize, first: u8) {
        let at = cup_row(cup).start;
        for s in 0..2 * ties {
            state.cup_pairings.as_flattened_mut()[at + s] = first + s as u8;
            state.cup_results.as_flattened_mut()[at + s] = if s % 2 == 0 { s as u8 / 2 } else { 1 };
        }
    }

    /// A state in DFB-Pokal round `round` whose row holds `ties` ties of the clubs `first..`.
    fn dfb_round(round: u8, ties: usize, first: u8) -> GameState {
        let mut s = GameState::zeroed();
        s.event_state[0] = round;
        fill(&mut s, 0, ties, first);
        s
    }

    #[test]
    fn the_dfb_pokal_keeps_its_rounds_and_the_halves_of_the_first() {
        let mut rt = mod_runtime();
        // A round of an earlier season.
        remember_round(&dfb_round(3, 4, 90), &mut rt, 1);
        assert!(rt.cup_history.has(0, 4));
        // The halves of the first round, the field's second one played first.
        rt.dfb_first_played_half = MOD_DFB_SECOND_HALF;
        rt.dfb_first_round_half = MOD_DFB_FIRST_HALF;
        remember_round(&dfb_round(0, 16, 32), &mut rt, 1);
        assert!(rt.cup_history.has(0, 1) && !rt.cup_history.has(0, 0));
        // The first round of the season takes the earlier season's rounds out.
        assert!(!rt.cup_history.has(0, 4));
        let first = dfb_round(0, 16, 0);
        rt.dfb_first_round_half = MOD_DFB_SECOND_HALF;
        remember_round(&first, &mut rt, 1);
        rt.dfb_first_round_half = 0;
        assert!(rt.cup_history.has(0, 0) && rt.cup_history.has(0, 1));
        // Nothing is behind the cup while the first round stands.
        assert_eq!(rounds_over(&first, &rt.cup_history, 0), Vec::<usize>::new());

        // The second round: 16 ties, the last one after penalties.
        let mut round_2 = dfb_round(1, 16, 0);
        round_2.cup_results.as_flattened_mut()[30] = 0x15;
        assert_eq!(rounds_over(&round_2, &rt.cup_history, 0), [0, 1]);
        remember_round(&round_2, &mut rt, 1);
        // A European day keeps nothing of the DFB-Pokal.
        let before = rt.cup_history.clone();
        remember_round(&dfb_round(2, 8, 0), &mut rt, 0x0e);
        assert_eq!(rt.cup_history, before);
        let round_of_16 = dfb_round(2, 8, 0);
        assert_eq!(rounds_over(&round_of_16, &rt.cup_history, 0), [0, 1, 2]);
        assert_eq!(
            (dfb_half(0), dfb_half(1), dfb_half(2)),
            (Some(1), Some(2), None)
        );

        // The copies show what was played.
        let shown = with_round(&round_of_16, &rt.cup_history, 0, 1);
        assert_eq!(shown.event_state[0], 0);
        assert_eq!(clubs(&shown, 0)[..4], [32, 33, 34, 35]);
        assert_eq!(goals(&shown, 0)[2..4], [1, 1]);
        let shown = with_round(&round_of_16, &rt.cup_history, 0, 2);
        assert_eq!(shown.event_state[0], 1);
        assert_eq!(clubs(&shown, 0), clubs(&round_2, 0));
        assert_eq!(goals(&shown, 0), goals(&round_2, 0));
        // The state itself is untouched.
        assert_eq!(round_of_16.event_state[0], 2);

        // A semi-final keeps its two ties and nothing of the row behind them; the final
        // has all the rounds behind it and is not kept itself.
        let semi = dfb_round(4, 16, 0);
        remember_round(&semi, &mut rt, 1);
        let shown = with_round(&semi, &rt.cup_history, 0, 5);
        assert_eq!(shown.event_state[0], 4);
        assert_eq!(clubs(&shown, 0)[..6], [0, 1, 2, 3, 0, 0]);
        let last = dfb_round(5, 1, 0);
        let before = rt.cup_history.clone();
        remember_round(&last, &mut rt, 1);
        assert_eq!(rt.cup_history, before);
        assert_eq!(rounds_over(&last, &rt.cup_history, 0), [0, 1, 2, 5]);

        // The original's game and the relegation matches keep nothing.
        let mut plain = Runtime::default();
        remember_round(&round_2, &mut plain, 1);
        assert_eq!(plain.cup_history, CupHistory::default());
        let mut relegation = mod_runtime();
        relegation.relegation_mode = 1;
        remember_round(&round_2, &mut relegation, 1);
        assert_eq!(relegation.cup_history, CupHistory::default());
    }

    #[test]
    fn a_european_cup_keeps_a_round_after_its_return_leg() {
        with_layout(&MOD2026, || {
            let mut s = GameState::program_start();
            assert!(euro_league::active(&s));
            let mut rt = mod_runtime();
            let first_legs = |s: &mut GameState, cup: u8, ties: usize| {
                let at = (usize::from(cup) - 1) * CUP_ROW_CELLS;
                for j in 0..ties {
                    s.cup_first_leg_goals[at + 2 * j] = 1;
                    s.cup_first_leg_goals[at + 2 * j + 1] = 3;
                }
            };
            // The league phase keeps nothing.
            for cup in 1..4u8 {
                euro_league::set_phase(&mut s, cup, 3);
                s.event_state[usize::from(cup)] = 1;
            }
            s.euro_second_leg_pending = [1; 3];
            remember_round(&s, &mut rt, 0x0e);
            assert_eq!(rt.cup_history, CupHistory::default());

            // The play-offs: nothing after the first leg, the ties after the return leg.
            for cup in 1..4u8 {
                euro_league::set_phase(&mut s, cup, euro_league::PHASE_PLAYOFF);
                s.event_state[usize::from(cup)] = ROUND_OF_16;
                fill(&mut s, cup, 8, 64);
                first_legs(&mut s, cup, 8);
            }
            s.euro_second_leg_pending = [0; 3];
            remember_round(&s, &mut rt, 0x0e);
            assert_eq!(rt.cup_history, CupHistory::default());
            s.euro_second_leg_pending = [1; 3];
            // Only the cups of the day.
            remember_round(&s, &mut rt, 0x04);
            assert!(rt.cup_history.has(2, 0) && !rt.cup_history.has(1, 0));
            remember_round(&s, &mut rt, 0x0e);
            assert_eq!(rounds_over(&s, &rt.cup_history, 1), Vec::<usize>::new());

            // The quarter-finals have the play-offs and the round of 16 behind them.
            for cup in 1..4u8 {
                euro_league::set_phase(&mut s, cup, euro_league::PHASE_KNOCKOUT);
            }
            assert_eq!(rounds_over(&s, &rt.cup_history, 1), [0]);
            remember_round(&s, &mut rt, 0x0e);
            for cup in 1..4u8 {
                s.event_state[usize::from(cup)] = 3;
            }
            assert_eq!(rounds_over(&s, &rt.cup_history, 3), [0, 1]);

            let shown = with_round(&s, &rt.cup_history, 3, 0);
            assert!(euro_league::in_playoffs(&shown, 3));
            assert_eq!((shown.event_state[3], shown.event_state[1]), (2, 2));
            assert_eq!(clubs(&shown, 3)[..4], [64, 65, 66, 67]);
            assert_eq!(goals(&shown, 3)[2..4], [1, 1]);
            assert_eq!(shown.cup_first_leg_goals[2 * CUP_ROW_CELLS..][..2], [1, 3]);
            let shown = with_round(&s, &rt.cup_history, 3, 1);
            assert!(!euro_league::in_playoffs(&shown, 3));
            assert_eq!(shown.event_state[3], 2);
            // The state itself is untouched.
            assert_eq!(s.event_state[3], 3);

            // The final has every round behind it and is not kept; the next season's
            // play-offs take the rounds out.
            for cup in 1..4u8 {
                s.event_state[usize::from(cup)] = FINAL;
            }
            let before = rt.cup_history.clone();
            remember_round(&s, &mut rt, 0x0e);
            assert_eq!(rt.cup_history, before);
            assert_eq!(rounds_over(&s, &rt.cup_history, 1), [0, 1]);
            for cup in 1..4u8 {
                euro_league::set_phase(&mut s, cup, euro_league::PHASE_PLAYOFF);
                s.event_state[usize::from(cup)] = ROUND_OF_16;
            }
            remember_round(&s, &mut rt, 0x02);
            assert!(rt.cup_history.has(1, 0) && !rt.cup_history.has(1, 1));
            assert!(rt.cup_history.has(3, 1));

            // The store survives its way through a save.
            let bytes = rt.cup_history.bytes();
            assert_eq!(bytes.len(), HISTORY_LEN);
            assert_eq!(CupHistory::from_bytes(&bytes), rt.cup_history);
        });
    }
}

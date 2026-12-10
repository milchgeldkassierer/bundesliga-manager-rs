//! MOD2026: the player pool of the computer clubs at a season end (PRD R17). Not part of the
//! original.
//!
//! The original spreads the pool over the league tiers by the tiers of the human managers
//! ([`crate::season::season_rebalance_player_clubs`]): with one manager in the third tier
//! nearly every pool player of the two tiers above is moved to a random club of the third
//! one. Its 5 to 15 moves of a reshuffle take a club that suits a value read from the wrong
//! record ([`crate::stats::player_pool_season_shuffle`]). And a pool player who retires comes
//! back young under the same name.
//!
//! A mod game keeps the pool where its players belong:
//!
//! - **Transfers** ([`season_end`]): the two reshuffles of a season end only move the skills.
//!   Then as many players as the original's two reshuffles move (twice 5 to 15) change the
//!   club ([`transfer`]): of [`MOVER_DRAWS`] random pool players of computer clubs the one
//!   whose level ([`level`]) is furthest from his club's standing moves to a computer club
//!   whose reputation ([`crate::reputation::reputation`]) is within [`LEVEL_WINDOW`] of his
//!   level. No club gives its last pool player away, none takes more than
//!   [`MAX_CLUB_PLAYERS`].
//! - **New players** ([`new_identity`]): a pool player who retires is replaced by a player of
//!   the mod's squads nobody in the pool is named after, of the club the retired one played
//!   for.
//!
//! **Save format:** unchanged; only names, clubs, ages and skills of pool records change.

use crate::mod2026::{market_skill, real_age, squad_name};
use crate::newgame::{MARKET_SKILL_SPREAD, NAME_SLOT_BOUNDS, POOL_GROUP_BOUNDS};
use crate::reputation::{club_identity, reputation};
use crate::rng::Rng;
use crate::state::{GERMAN_CLUBS, GameState, NO_OWNER, PLAYER_COUNT, Player};
use crate::stats::player_pool_shuffle;

/// The pool players a computer club holds at most after a transfer or a new player.
pub const MAX_CLUB_PLAYERS: usize = 4;
/// How far a club's reputation may lie from the level of the player it takes; without such a
/// club the window grows by its own size until one is found.
pub const LEVEL_WINDOW: i16 = 6;
/// The random pool players a transfer picks its mover from.
pub const MOVER_DRAWS: usize = 3;
/// The oldest real age a new player takes over with his market value's skill; an older
/// player of the squads gives only his name.
pub const NEW_PLAYER_MAX_AGE: u8 = 25;

/// "No club" of [`Player::team`].
const NO_CLUB: u8 = 0xff;

/// A transfer between two computer clubs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transfer {
    /// The pool record.
    pub player: u8,
    pub from: u8,
    pub to: u8,
}

/// The level of a pool player: the mean of his two playing skills, on the scale of the
/// clubs' reputation.
pub fn level(player: &Player) -> u8 {
    ((u16::from(player.skills[0]) + u16::from(player.skills[1])) / 2) as u8
}

/// The standing of club `club` on the same scale: a German club's reputation, a foreign
/// club's mean strength.
fn club_level(state: &GameState, club: u8) -> i16 {
    if usize::from(club) < GERMAN_CLUBS {
        i16::from(reputation(state, club))
    } else {
        let s = state.clubs[usize::from(club)].strength.map(i16::from);
        (s[0] + s[1] + s[2]) / 3
    }
}

/// True when no human manager runs club `club`.
fn computer_club(state: &GameState, club: u8) -> bool {
    state.manager_index_of_team(club, NO_CLUB) == 0
}

/// The pool players of club `club` that no human manager owns.
pub fn club_players(state: &GameState, club: u8) -> usize {
    state.players[1..]
        .iter()
        .filter(|p| p.team == club && p.owner_manager == NO_OWNER)
        .count()
}

/// True when pool record `p` may change his club: nobody owns him, a computer club has him,
/// and a German club keeps at least one pool player.
fn movable(state: &GameState, p: usize) -> bool {
    let player = &state.players[p];
    player.owner_manager == NO_OWNER
        && player.team != NO_CLUB
        && computer_club(state, player.team)
        && (usize::from(player.team) >= GERMAN_CLUBS || club_players(state, player.team) > 1)
}

/// The German computer clubs other than `from` with room for a pool player whose standing
/// is within `window` of `level`.
fn suited_clubs(state: &GameState, from: u8, level: i16, window: i16) -> Vec<u8> {
    (0..GERMAN_CLUBS as u8)
        .filter(|&club| {
            club != from
                && computer_club(state, club)
                && club_players(state, club) < MAX_CLUB_PLAYERS
                && (club_level(state, club) - level).abs() <= window
        })
        .collect()
}

/// A German computer club for a player of `level` who leaves `from`: a random one of the
/// suited clubs, the window growing until there is one. `None` when no club has room.
fn pick_club(state: &GameState, rng: &mut Rng, from: u8, level: i16) -> Option<u8> {
    let mut window = LEVEL_WINDOW;
    loop {
        let clubs = suited_clubs(state, from, level, window);
        if !clubs.is_empty() {
            return Some(clubs[rng.random_range(0, clubs.len() as i16 - 1) as usize]);
        }
        if window > 100 {
            return None;
        }
        window += LEVEL_WINDOW;
    }
}

/// One transfer between computer clubs: of [`MOVER_DRAWS`] random movable pool players the
/// one whose level is furthest from his club's standing (the first on a tie) goes to a club
/// that suits him ([`pick_club`]). `None` when nobody can move.
///
/// RNG: [`MOVER_DRAWS`] draws for the player, one for the club.
pub fn transfer(state: &mut GameState, rng: &mut Rng) -> Option<Transfer> {
    let movers: Vec<usize> = (1..PLAYER_COUNT).filter(|&p| movable(state, p)).collect();
    if movers.is_empty() {
        return None;
    }
    let mut pick = (-1, 0);
    for _ in 0..MOVER_DRAWS {
        let p = movers[rng.random_range(0, movers.len() as i16 - 1) as usize];
        let player = &state.players[p];
        let gap = (i16::from(level(player)) - club_level(state, player.team)).abs();
        if gap > pick.0 {
            pick = (gap, p);
        }
    }
    let p = pick.1;
    let from = state.players[p].team;
    let to = pick_club(state, rng, from, i16::from(level(&state.players[p])))?;
    state.players[p].team = to;
    Some(Transfer {
        player: p as u8,
        from,
        to,
    })
}

/// The pool's season end of a mod game, in place of the original's spread over the tiers:
/// two reshuffles without moves (the skills drift twice, as in the original), then the
/// transfers, as many as the original's two reshuffles move players.
///
/// RNG: the two reshuffles, two draws `random_range(5, 15)`, then the transfers.
pub fn season_end(state: &mut GameState, rng: &mut Rng) -> Vec<Transfer> {
    player_pool_shuffle(state, rng, false);
    player_pool_shuffle(state, rng, false);
    let count = rng.random_range(5, 15) + rng.random_range(5, 15);
    (0..count).filter_map(|_| transfer(state, rng)).collect()
}

/// The position group 0..=3 of pool record `p` ([`POOL_GROUP_BOUNDS`]).
fn position_group(p: usize) -> usize {
    (0..3)
        .find(|&k| p < usize::from(POOL_GROUP_BOUNDS[k + 1]))
        .unwrap_or(3)
}

/// The club a new player of pool record `p` joins: the record's club when it is a German
/// computer club with room, else a random German computer club with room (the record's club
/// when there is none).
fn new_player_club(state: &GameState, rng: &mut Rng, p: usize) -> u8 {
    let team = state.players[p].team;
    let room =
        |club: u8| computer_club(state, club) && club_players(state, club) < MAX_CLUB_PLAYERS;
    // The record itself still counts as a player of its club.
    if usize::from(team) < GERMAN_CLUBS
        && computer_club(state, team)
        && club_players(state, team) <= MAX_CLUB_PLAYERS
    {
        return team;
    }
    let clubs: Vec<u8> = (0..GERMAN_CLUBS as u8).filter(|&club| room(club)).collect();
    if clubs.is_empty() {
        return team;
    }
    clubs[rng.random_range(0, clubs.len() as i16 - 1) as usize]
}

/// The name slot of the squad of the club with crest number `identity` that a new player of
/// position group `group` takes: the youngest player nobody in the pool is named after,
/// first of the group's name slots, then of all slots (the lower slot on a tie).
fn free_name_slot(state: &GameState, identity: u8, group: usize) -> Option<usize> {
    let free = |slot: &usize| {
        squad_name(identity, *slot)
            .is_some_and(|name| !state.players[1..].iter().any(|p| p.name() == name))
    };
    let age = |slot: &usize| real_age(identity, *slot).unwrap_or(u8::MAX);
    let group_slots =
        usize::from(NAME_SLOT_BOUNDS[group])..usize::from(NAME_SLOT_BOUNDS[group + 1]);
    let all_slots = 0..usize::from(NAME_SLOT_BOUNDS[4]);
    group_slots
        .filter(free)
        .min_by_key(age)
        .or_else(|| all_slots.filter(free).min_by_key(age))
}

/// Makes pool record `p`, whose player retired and who got the original's new age and skills,
/// a player of the mod's squads: he joins a computer club ([`new_player_club`]) under the
/// name of a squad player of it nobody in the pool is named after ([`free_name_slot`]). When
/// that player is at most [`NEW_PLAYER_MAX_AGE`] years old in the squads, the record also
/// takes his age and the skill of his market value, as a pool player of a new game does. A
/// club without a free name leaves the record as the original made it.
///
/// RNG: one draw when the record's club has no room; two draws for the market value's skill.
pub fn new_identity(state: &mut GameState, rng: &mut Rng, p: usize) {
    let club = new_player_club(state, rng, p);
    if usize::from(club) >= GERMAN_CLUBS {
        return;
    }
    let identity = club_identity(state, club);
    let Some(slot) = free_name_slot(state, identity, position_group(p)) else {
        return;
    };
    let Some(name) = squad_name(identity, slot) else {
        return;
    };
    let player = &mut state.players[p];
    player.name = [0; 26];
    player.name[..name.len()].copy_from_slice(name);
    player.team = club;
    let Some(age) = real_age(identity, slot).filter(|&age| age <= NEW_PLAYER_MAX_AGE) else {
        return;
    };
    player.age = age;
    if let Some(skill) = market_skill(identity, slot) {
        for j in [1, 0] {
            let v = i16::from(skill) + rng.random_range(-MARKET_SKILL_SPREAD, MARKET_SKILL_SPREAD);
            player.skills[j] = v.clamp(1, 99) as u8;
        }
        player.average_skill = (player.skills.iter().map(|&s| u16::from(s)).sum::<u16>() / 3) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 64 German clubs with the mod's crest numbers (so the reputation is the base value of
    /// the club's identity) and two free pool players each, of the club's level.
    fn pool_state() -> GameState {
        let mut s = GameState::zeroed();
        for club in 0..GERMAN_CLUBS {
            s.clubs[club].crest = club as u8;
        }
        for p in 1..PLAYER_COUNT {
            let club = ((p - 1) % GERMAN_CLUBS) as u8;
            let level = reputation(&s, club);
            let player = &mut s.players[p];
            player.name[..4].copy_from_slice(format!("N{p:03}").as_bytes());
            player.team = club;
            player.owner_manager = NO_OWNER;
            player.skills = [level, level, 50];
        }
        s
    }

    fn counts(s: &GameState) -> Vec<usize> {
        (0..GERMAN_CLUBS as u8)
            .map(|c| club_players(s, c))
            .collect()
    }

    #[test]
    fn a_transfer_takes_the_player_to_a_club_of_his_level() {
        let mut s = pool_state();
        // A star at a small club and a weak player at the best one.
        let small = (0..GERMAN_CLUBS as u8)
            .min_by_key(|&c| reputation(&s, c))
            .unwrap();
        let big = (0..GERMAN_CLUBS as u8)
            .max_by_key(|&c| reputation(&s, c))
            .unwrap();
        let star = (1..PLAYER_COUNT)
            .find(|&p| s.players[p].team == small)
            .unwrap();
        let weak = (1..PLAYER_COUNT)
            .find(|&p| s.players[p].team == big)
            .unwrap();
        s.players[star].skills = [90, 90, 50];
        s.players[weak].skills = [35, 35, 50];
        let mut rng = Rng::new(3);
        let mut moved = std::collections::BTreeSet::new();
        for _ in 0..400 {
            let before = counts(&s);
            let Some(t) = transfer(&mut s, &mut rng) else {
                panic!("nobody can move");
            };
            let player = &s.players[usize::from(t.player)];
            assert_eq!(player.team, t.to);
            assert_ne!(t.from, t.to);
            let gap = (i16::from(level(player)) - i16::from(reputation(&s, t.to))).abs();
            assert!(gap <= 2 * LEVEL_WINDOW, "{t:?}: gap {gap}");
            assert!(
                before[usize::from(t.from)] > 1,
                "{t:?} took the last player"
            );
            assert!(before[usize::from(t.to)] < MAX_CLUB_PLAYERS, "{t:?}");
            moved.insert(t.player);
        }
        assert!(moved.contains(&(star as u8)) && moved.contains(&(weak as u8)));
        assert!(i16::from(reputation(&s, s.players[star].team)) >= 90 - 2 * LEVEL_WINDOW);
        assert!(i16::from(reputation(&s, s.players[weak].team)) <= 35 + 2 * LEVEL_WINDOW);
        assert!(
            counts(&s)
                .iter()
                .all(|&n| (1..=MAX_CLUB_PLAYERS).contains(&n))
        );
    }

    #[test]
    fn a_humans_club_and_players_stay_out_of_the_transfers() {
        let mut s = pool_state();
        s.manager_count = 1;
        s.managers[0].team = 5;
        for p in 1..PLAYER_COUNT {
            if s.players[p].team == 5 {
                s.players[p].owner_manager = 0;
            }
        }
        // A free pool record that still names the human's club.
        s.players[150].team = 5;
        s.players[150].owner_manager = NO_OWNER;
        let mut rng = Rng::new(9);
        for _ in 0..300 {
            let t = transfer(&mut s, &mut rng).unwrap();
            assert!(t.from != 5 && t.to != 5, "{t:?}");
            assert_eq!(s.players[usize::from(t.player)].owner_manager, NO_OWNER);
        }
        assert_eq!(s.players[150].team, 5);
    }

    #[test]
    fn the_season_end_moves_few_players_and_keeps_the_levels() {
        let mut s = pool_state();
        let before: Vec<u8> = s.players.iter().map(|p| p.team).collect();
        let transfers = season_end(&mut s, &mut Rng::new(1));
        assert!((10..=30).contains(&transfers.len()), "{}", transfers.len());
        let moved = (1..PLAYER_COUNT)
            .filter(|&p| s.players[p].team != before[p])
            .count();
        assert!(moved <= transfers.len());
        // Nobody left his club's level by more than the window (plus the skill drift).
        for p in 1..PLAYER_COUNT {
            let player = &s.players[p];
            let gap = (i16::from(level(player)) - i16::from(reputation(&s, player.team))).abs();
            assert!(gap <= LEVEL_WINDOW + 6, "record {p}: gap {gap}");
        }
    }

    #[test]
    fn a_new_player_takes_a_free_name_of_his_clubs_squad() {
        let mut s = pool_state();
        // Record 30 is a defender (group 1) of club 29.
        let p = 30;
        let club = s.players[p].team;
        let identity = club_identity(&s, club);
        s.players[p].age = 20;
        s.players[p].skills = [40, 40, 40];
        // The squad's youngest defender is taken by another record.
        let slots = usize::from(NAME_SLOT_BOUNDS[1])..usize::from(NAME_SLOT_BOUNDS[2]);
        let youngest = slots
            .clone()
            .min_by_key(|&k| real_age(identity, k).unwrap())
            .unwrap();
        let taken = squad_name(identity, youngest).unwrap();
        s.players[1].name = [0; 26];
        s.players[1].name[..taken.len()].copy_from_slice(taken);
        new_identity(&mut s, &mut Rng::new(4), p);
        let player = &s.players[p];
        assert_eq!(player.team, club);
        let slot = slots
            .clone()
            .find(|&k| squad_name(identity, k) == Some(player.name()))
            .expect("a defender of the club's squad");
        assert_ne!(slot, youngest);
        let expected = slots
            .filter(|&k| k != youngest)
            .min_by_key(|&k| real_age(identity, k).unwrap())
            .unwrap();
        assert_eq!(slot, expected);
        match real_age(identity, slot) {
            Some(age) if age <= NEW_PLAYER_MAX_AGE => {
                assert_eq!(player.age, age);
                let skill = i16::from(market_skill(identity, slot).unwrap());
                for j in [0, 1] {
                    assert!((i16::from(player.skills[j]) - skill).abs() <= MARKET_SKILL_SPREAD);
                }
            }
            _ => assert_eq!((player.age, player.skills), (20, [40, 40, 40])),
        }
    }

    #[test]
    fn a_new_player_of_a_humans_club_joins_a_computer_club() {
        let mut s = pool_state();
        s.manager_count = 1;
        s.managers[0].team = 7;
        let p = (1..PLAYER_COUNT).find(|&p| s.players[p].team == 7).unwrap();
        new_identity(&mut s, &mut Rng::new(2), p);
        let player = &s.players[p];
        assert_ne!(player.team, 7);
        assert!(usize::from(player.team) < GERMAN_CLUBS);
        let identity = club_identity(&s, player.team);
        assert!((0..20).any(|k| squad_name(identity, k) == Some(player.name())));
        assert!(club_players(&s, player.team) <= MAX_CLUB_PLAYERS);
    }
}

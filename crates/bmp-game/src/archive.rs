//! MOD2026 (PRD R37): the archive of the seasons played and the players' all-time totals.
//! Not part of the original, which keeps a manager's own places and cup stages only
//! ([`crate::state::Manager::round_log`]).
//!
//! The archive only records: it reads the game's state at fixed moments, changes nothing
//! in it and draws no random number.
//!
//! - **Seasons** ([`Season`], [`Archive::close_season`]): when the first manager's season is
//!   logged, before anything is cleared, the season's final tables, crowd tables, scorer and
//!   assist lists, the knock-out rounds of the four cups with their finals, the tables of the
//!   European cups' league phases and the season's transfers are kept. At most
//!   [`MAX_SEASONS`] seasons, the oldest one goes first.
//! - **Careers** ([`Career`], [`Archive::before_matches`], [`Archive::after_matches`]): every
//!   record of the player pool ([`GameState::players`]) is a person with a career. The game
//!   counts a player's league goals, league games and assists of the season in his pool
//!   record, and a manager's player's cup goals, cup games and cards in his squad record;
//!   all of them are cleared at the season end and when he joins a manager's club. So the
//!   archive looks at the counters around every match day: before it only to see what was
//!   cleared, after it to add what the day counted to the career. A pool record whose name
//!   changed, or whose player got younger without playing on for a manager, is a new person
//!   (a retired player's successor, a youth player) and starts a new career.
//! - **Transfers** ([`Transfer`]): a player whose club is another one than at the last look
//!   has changed clubs. Clubs are compared by name, since promotion and relegation move a
//!   club to another slot. The fee is known for a manager's purchases and sales
//!   ([`Archive::transfer_paid`]).
//!
//! Clubs are kept by name ([`Archive::club_name`]): a club's slot is not a lasting identity.
//!
//! The archive lives in [`Runtime::archive`]; a mod save carries it after the original
//! format's last byte ([`crate::mod_save`], block version 3).

use crate::cup_history::CupHistory;
use crate::league_layout::layout;
use crate::match_stats::{self, PlayerRow as ListRow};
use crate::matchsim::cup_row;
use crate::runtime::Runtime;
use crate::squad::find_player_by_id;
use crate::state::{GameState, MANAGER_SLOTS, PLAYER_COUNT, TRANSFER_LIST};
use crate::{euro_league, league_stats};

/// The seasons the archive keeps; the game's own season log holds as many.
pub const MAX_SEASONS: usize = 50;
/// The careers the archive keeps. A new person then takes the place of a retired one that
/// no kept season names, the one with the fewest league games first.
pub const MAX_CAREERS: usize = 1000;
/// The club names the archive keeps (the game has 200 clubs).
const MAX_CLUBS: usize = 255;
/// The transfers kept of one season.
const MAX_TRANSFERS: usize = 400;
/// "No club" among the archive's clubs.
pub const NO_CLUB: u8 = 0xff;
/// "No career" among the archive's careers.
pub const NO_CAREER: u16 = 0xffff;
/// A transfer without a known fee.
pub const NO_FEE: i32 = -1;
/// The round counter of a cup's final.
const FINAL_ROUND: u8 = 5;
/// The DFB-Pokal's rounds of a season: the two halves of the first round, the second
/// round, the round of 16, the quarter-finals, the semi-finals and the final.
pub const DFB_ROUNDS: usize = crate::cup_history::DFB_ROUNDS + 1;
/// A European cup's knock-out rounds of a season: play-offs to final.
pub const EURO_ROUNDS: usize = crate::cup_history::EURO_ROUNDS + 1;

/// The numbers a career adds up, as indices of [`Career::totals`].
pub const LEAGUE_GAMES: usize = 0;
pub const LEAGUE_GOALS: usize = 1;
pub const ASSISTS: usize = 2;
/// Games and goals in the DFB-Pokal and the European cups; counted for a manager's player
/// only.
pub const CUP_GAMES: usize = 3;
pub const CUP_GOALS: usize = 4;
/// Cards of league matches; counted for a manager's player only.
pub const YELLOW: usize = 5;
pub const YELLOW_RED: usize = 6;
pub const RED: usize = 7;
/// Numbers of a career.
pub const STATS: usize = 8;

/// A person of the player pool and what he added up in this game while he played for a
/// human manager's club: the all-time lists are those of the managers' own players (owner
/// remark 2026-12-12).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Career {
    pub name: Vec<u8>,
    /// His last club ([`Archive::club_name`]).
    pub club: u8,
    /// He played for a human manager's club: only there his numbers count.
    pub managed: bool,
    /// The start years of the first and the last season he was seen in.
    pub first_year: u16,
    pub last_year: u16,
    pub totals: [u16; STATS],
}

impl Career {
    /// League and cup games.
    pub fn games(&self) -> u32 {
        u32::from(self.totals[LEAGUE_GAMES]) + u32::from(self.totals[CUP_GAMES])
    }

    /// League and cup goals.
    pub fn goals(&self) -> u32 {
        u32::from(self.totals[LEAGUE_GOALS]) + u32::from(self.totals[CUP_GOALS])
    }

    pub fn assists(&self) -> u32 {
        u32::from(self.totals[ASSISTS])
    }

    /// Yellow, yellow-red and red cards.
    pub fn cards(&self) -> u32 {
        u32::from(self.totals[YELLOW])
            + u32::from(self.totals[YELLOW_RED])
            + u32::from(self.totals[RED])
    }

    /// Card points as in the fairness table: 1, 3 and 5 a card.
    pub fn card_points(&self) -> u32 {
        u32::from(self.totals[YELLOW])
            + 3 * u32::from(self.totals[YELLOW_RED])
            + 5 * u32::from(self.totals[RED])
    }
}

/// MOD2026 (PRD R45): what a player has reached a full hundred of for a manager's club.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feat {
    /// League and cup games.
    Games,
    /// League and cup goals.
    Goals,
    Assists,
    Yellow,
    Red,
}

impl Feat {
    const ALL: [Feat; 5] = [
        Feat::Games,
        Feat::Goals,
        Feat::Assists,
        Feat::Yellow,
        Feat::Red,
    ];

    /// The number of `career` the feat counts, as in the all-time lists.
    fn count(self, career: &Career) -> u32 {
        match self {
            Feat::Games => career.games(),
            Feat::Goals => career.goals(),
            Feat::Assists => career.assists(),
            Feat::Yellow => u32::from(career.totals[YELLOW]),
            Feat::Red => u32::from(career.totals[RED]),
        }
    }
}

/// A feat comes with every further of these.
pub const FEAT_STEP: u32 = 100;

/// MOD2026 (PRD R45): the player of pool record `player` reached `count`, a multiple of
/// [`FEAT_STEP`], of `feat` on this match day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Milestone {
    pub player: u8,
    pub feat: Feat,
    pub count: u32,
}

/// The order of an all-time list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllTime {
    Games,
    Goals,
    Assists,
    Cards,
}

/// What the archive saw of a pool record at its last look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    career: u16,
    /// The season counters ([`counters`]).
    seen: [u8; STATS],
    club: u8,
    age: u8,
    /// He had a squad record of a manager.
    managed: bool,
}

const NO_SLOT: Slot = Slot {
    career: NO_CAREER,
    seen: [0; STATS],
    club: NO_CLUB,
    age: 0,
    managed: false,
};

/// A tie of a knock-out round: the clubs ([`Archive::club_name`]), the goals as the cup row
/// had them (the home goals + 10 after extra time, + 20 after penalties) and the first
/// leg's goals in the order of the return leg (0:0 for a single match).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tie {
    pub home: u8,
    pub away: u8,
    pub goals: [u8; 2],
    pub first_leg: [u8; 2],
}

impl Tie {
    /// The winner of a tie played as one match (every DFB-Pokal tie, a European final):
    /// the away club with more goals, else the home club, as the game decides it.
    pub fn single_winner(&self) -> u8 {
        if self.goals[1] > self.goals[0] % 10 {
            self.away
        } else {
            self.home
        }
    }
}

/// A row of a final league table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableRow {
    pub club: u8,
    pub played: u8,
    pub won: u8,
    pub drawn: u8,
    pub lost: u8,
    pub goals_for: u8,
    pub goals_against: u8,
    pub points: u8,
}

/// A row of a season's crowd table ([`league_stats::CrowdRow`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrowdRow {
    pub club: u8,
    pub matches: u8,
    pub total: u32,
    pub capacity: u32,
}

impl CrowdRow {
    /// Spectators per home match.
    pub fn average(&self) -> u32 {
        self.total / u32::from(self.matches.max(1))
    }

    /// The average as a percentage of the capacity, 0 without one.
    pub fn share(&self) -> u32 {
        if self.capacity == 0 {
            return 0;
        }
        (u64::from(self.average()) * 100 / u64::from(self.capacity)) as u32
    }
}

/// A row of a season's scorer or assist list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerRow {
    pub career: u16,
    pub club: u8,
    pub goals: u8,
    pub assists: u8,
    pub games: u8,
}

/// A row of the final table of a European cup's league phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EuroRow {
    pub club: u8,
    pub played: u8,
    pub won: u8,
    pub drawn: u8,
    pub lost: u8,
    pub goal_diff: i8,
    pub points: u8,
}

/// A European cup of a season.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EuroCup {
    /// The league phase's final table; empty in a game without one.
    pub table: Vec<EuroRow>,
    /// Play-offs, round of 16, quarter-finals, semi-finals, final; empty when not kept.
    pub rounds: [Vec<Tie>; EURO_ROUNDS],
}

/// A player's change of clubs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub career: u16,
    pub from: u8,
    pub to: u8,
    /// What a manager paid or got, [`NO_FEE`] between computer clubs.
    pub fee: i32,
    pub loan: bool,
}

/// A season that is over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Season {
    /// The year the season started in.
    pub year: u16,
    /// The human managers' clubs, [`NO_CLUB`] for a free place.
    pub managers: [u8; MANAGER_SLOTS],
    /// The final tables of the three leagues, the champion first.
    pub tables: [Vec<TableRow>; 3],
    pub crowds: [Vec<CrowdRow>; 3],
    pub scorers: [Vec<PlayerRow>; 3],
    pub assists: [Vec<PlayerRow>; 3],
    /// The DFB-Pokal's rounds ([`DFB_ROUNDS`]); empty when not kept.
    pub dfb: [Vec<Tie>; DFB_ROUNDS],
    /// Champions League, Conference League, Europa League (the cup rows 1..=3).
    pub euro: [EuroCup; 3],
    pub transfers: Vec<Transfer>,
}

impl Season {
    /// The Bundesliga's champion.
    pub fn champion(&self) -> Option<u8> {
        self.tables[0].first().map(|r| r.club)
    }

    /// The winner of cup row `cup` (0 = DFB-Pokal), when its final was kept.
    pub fn cup_winner(&self, cup: usize) -> Option<u8> {
        let last = match cup {
            0 => self.dfb.last(),
            _ => self.euro.get(cup - 1)?.rounds.last(),
        };
        last?.first().map(Tie::single_winner)
    }

    /// Whether a human manager ran `club` in this season.
    pub fn managed(&self, club: u8) -> bool {
        club != NO_CLUB && self.managers.contains(&club)
    }
}

/// The archive of a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Archive {
    clubs: Vec<Vec<u8>>,
    careers: Vec<Career>,
    slots: [Slot; PLAYER_COUNT],
    /// The transfers of the running season.
    transfers: Vec<Transfer>,
    /// The finals of the running season's cups by cup row, in the state's club slots:
    /// home, away, goals; `[0xff; 4]` for none.
    finals: [[u8; 4]; 4],
    seasons: Vec<Season>,
}

const NO_FINAL: [u8; 4] = [0xff; 4];

impl Default for Archive {
    fn default() -> Self {
        Self {
            clubs: Vec::new(),
            careers: Vec::new(),
            slots: [NO_SLOT; PLAYER_COUNT],
            transfers: Vec::new(),
            finals: [NO_FINAL; 4],
            seasons: Vec::new(),
        }
    }
}

/// The season counters of pool record `p` in the order of [`Career::totals`], and whether
/// they include a manager's squad record.
fn counters(state: &GameState, p: usize) -> ([u8; STATS], bool) {
    let player = &state.players[p];
    let mut c = [0; STATS];
    c[LEAGUE_GAMES] = player.counters[1];
    c[LEAGUE_GOALS] = player.counters[0];
    c[ASSISTS] = match_stats::assists(player);
    let record = find_player_by_id(state, p as u8).filter(|&(group, _)| {
        // A player a club lists has a fresh record on the transfer list; a manager's
        // listed player took his own there.
        group != TRANSFER_LIST || usize::from(player.owner_manager) < MANAGER_SLOTS
    });
    if let Some((group, i)) = record {
        let r = &state.squads[group][i];
        c[CUP_GAMES] = r.appearances[1].saturating_add(r.appearances[2]);
        c[CUP_GOALS] = r.goals[1].saturating_add(r.goals[2]);
        c[YELLOW] = r.cards[1];
        c[YELLOW_RED] = r.cards[2];
        c[RED] = r.cards[0];
    }
    (c, record.is_some())
}

impl Archive {
    /// The seasons that are over, oldest first.
    pub fn seasons(&self) -> &[Season] {
        &self.seasons
    }

    /// The name of club `id` of the archive; empty for [`NO_CLUB`].
    pub fn club_name(&self, id: u8) -> &[u8] {
        self.clubs.get(usize::from(id)).map_or(b"", |n| &n[..])
    }

    /// Career `id`.
    pub fn career(&self, id: u16) -> Option<&Career> {
        self.careers.get(usize::from(id))
    }

    /// The pool record ([`GameState::players`]) of the person with career `id` while he
    /// plays.
    pub fn career_player(&self, id: u16) -> Option<usize> {
        if id == NO_CAREER {
            return None;
        }
        self.slots.iter().position(|s| s.career == id)
    }

    /// The transfers of the running season so far.
    pub fn running_transfers(&self) -> &[Transfer] {
        &self.transfers
    }

    /// The careers of the players who played for a manager with a number in `order`, the
    /// highest first: by games (then goals), by goals (then the fewer games), by assists
    /// (then goals and the fewer games) or by card points (then red cards); the older
    /// career first on a tie.
    pub fn all_time(&self, order: AllTime) -> Vec<u16> {
        use std::cmp::Reverse;
        let key = |c: &Career| match order {
            AllTime::Games => (c.games(), Reverse(c.goals()), Reverse(0)),
            AllTime::Goals => (c.goals(), Reverse(u32::MAX - c.games()), Reverse(0)),
            AllTime::Assists => (
                c.assists(),
                Reverse(c.goals()),
                Reverse(u32::MAX - c.games()),
            ),
            AllTime::Cards => (
                c.card_points(),
                Reverse(u32::from(c.totals[RED])),
                Reverse(0),
            ),
        };
        let mut ids: Vec<u16> = (0..self.careers.len() as u16)
            .filter(|&i| {
                let c = &self.careers[usize::from(i)];
                c.managed && key(c).0 != 0
            })
            .collect();
        ids.sort_by_key(|&i| {
            let (value, second, third) = key(&self.careers[usize::from(i)]);
            (Reverse(value), second, third, i)
        });
        ids
    }

    /// The archive's club of the club in slot `club` of `state`, by its name; a new name
    /// is added. [`NO_CLUB`] for no club and when the archive's clubs are full.
    fn club_id(&mut self, state: &GameState, club: u8) -> u8 {
        let Some(name) = state.clubs.get(usize::from(club)).map(|c| c.name()) else {
            return NO_CLUB;
        };
        if name.is_empty() {
            return NO_CLUB;
        }
        if let Some(i) = self.clubs.iter().position(|n| n == name) {
            return i as u8;
        }
        if self.clubs.len() >= MAX_CLUBS {
            return NO_CLUB;
        }
        self.clubs.push(name.to_vec());
        (self.clubs.len() - 1) as u8
    }

    /// A place for a new career: a new one, or with [`MAX_CAREERS`] careers that of the
    /// retired person with the fewest league games whom no kept season and no transfer
    /// names. [`NO_CAREER`] when there is none.
    fn new_career(&mut self, career: Career) -> u16 {
        if self.careers.len() < MAX_CAREERS {
            self.careers.push(career);
            return (self.careers.len() - 1) as u16;
        }
        let mut named = vec![false; self.careers.len()];
        let mut name = |id: u16| {
            if let Some(n) = named.get_mut(usize::from(id)) {
                *n = true;
            }
        };
        self.slots.iter().for_each(|s| name(s.career));
        self.transfers.iter().for_each(|t| name(t.career));
        for season in &self.seasons {
            season.transfers.iter().for_each(|t| name(t.career));
            let lists = season.scorers.iter().chain(&season.assists);
            lists.flatten().for_each(|r| name(r.career));
        }
        let free = (0..self.careers.len())
            .filter(|&i| !named[i])
            .min_by_key(|&i| self.careers[i].totals[LEAGUE_GAMES]);
        match free {
            Some(i) => {
                self.careers[i] = career;
                i as u16
            }
            None => NO_CAREER,
        }
    }

    /// Looks at every pool record: a new person starts a career with what he has counted, a
    /// known one who changed clubs gets a transfer (with `paid`: the pool record, the fee
    /// and whether it is a loan, for that record), and with `count` the changes of his
    /// counters since the last look go into his career, where he played for a manager at
    /// both looks. Returns the full hundreds the careers reached with that.
    fn look(
        &mut self,
        state: &GameState,
        count: bool,
        paid: Option<(u8, i32, bool)>,
    ) -> Vec<Milestone> {
        let mut reached = Vec::new();
        let year = state.start_year;
        for p in 1..PLAYER_COUNT {
            let player = &state.players[p];
            let name = player.name();
            if name.is_empty() {
                continue;
            }
            let (now, managed) = counters(state, p);
            let club = self.club_id(state, player.team);
            let slot = self.slots[p];
            // A younger player is another person, unless he plays on for a manager (the
            // automatic play gives a manager's players a random age every season).
            let same = self.career(slot.career).is_some_and(|c| c.name == name)
                && (player.age >= slot.age || (slot.managed && managed));
            if !same {
                // A manager's player brings what the season has counted for him so far.
                let mut totals = [0; STATS];
                if managed {
                    for (total, &v) in totals.iter_mut().zip(&now) {
                        *total = u16::from(v);
                    }
                }
                let career = self.new_career(Career {
                    name: name.to_vec(),
                    club,
                    managed,
                    first_year: year,
                    last_year: year,
                    totals,
                });
                self.slots[p] = Slot {
                    career,
                    seen: now,
                    club,
                    age: player.age,
                    managed,
                };
                continue;
            }
            if club != slot.club && self.transfers.len() < MAX_TRANSFERS {
                let (fee, loan) = paid
                    .filter(|&(record, _, _)| usize::from(record) == p)
                    .map_or((NO_FEE, false), |(_, fee, loan)| (fee, loan));
                self.transfers.push(Transfer {
                    career: slot.career,
                    from: slot.club,
                    to: club,
                    fee,
                    loan,
                });
            }
            let career = &mut self.careers[usize::from(slot.career)];
            if count && slot.managed && managed {
                let before = Feat::ALL.map(|feat| feat.count(career));
                for (total, (&new, &old)) in
                    career.totals.iter_mut().zip(now.iter().zip(&slot.seen))
                {
                    // A yellow card that became a yellow-red one counts down.
                    let change = i32::from(new) - i32::from(old);
                    *total = (i32::from(*total) + change).clamp(0, 0xffff) as u16;
                }
                for (feat, before) in Feat::ALL.into_iter().zip(before) {
                    let hundreds = feat.count(career) / FEAT_STEP;
                    if hundreds > before / FEAT_STEP {
                        reached.push(Milestone {
                            player: p as u8,
                            feat,
                            count: hundreds * FEAT_STEP,
                        });
                    }
                }
            }
            career.last_year = year;
            career.managed |= managed;
            if club != NO_CLUB {
                career.club = club;
            }
            self.slots[p] = Slot {
                career: slot.career,
                seen: now,
                club,
                age: player.age,
                managed,
            };
        }
        reached
    }

    /// The look before a match day (and after a season's end): counters the game cleared
    /// since the last match day start again from what they hold; new persons and transfers
    /// are noted.
    pub fn before_matches(&mut self, state: &GameState) {
        self.look(state, false, None);
    }

    /// The look after a match day: what it counted goes into the careers. Also the first
    /// look at a game whose save has no archive: the running season counts from its start.
    /// Returns the full hundreds the managers' players reached on the day.
    pub fn after_matches(&mut self, state: &GameState) -> Vec<Milestone> {
        self.look(state, true, None)
    }

    /// Pool record `player` changed clubs for `fee` in a manager's purchase or sale (`loan`:
    /// for a season): the transfer is noted at once with its fee.
    pub fn transfer_paid(&mut self, state: &GameState, player: u8, fee: i32, loan: bool) {
        self.look(state, false, Some((player, fee, loan)));
    }

    /// Keeps the final of cup row `cup` as the cup row has it after its last period.
    fn remember_final(&mut self, state: &GameState, cup: u8) {
        let clubs = &state.cup_pairings.as_flattened()[cup_row(cup)];
        let goals = &state.cup_results.as_flattened()[cup_row(cup)];
        self.finals[usize::from(cup)] = [clubs[0], clubs[1], goals[0], goals[1]];
    }

    /// The ties `kept` of a round of the state's cups as ties of the archive's clubs.
    fn ties(&mut self, state: &GameState, kept: &[[u8; 6]]) -> Vec<Tie> {
        kept.iter()
            .map(|&[home, away, g0, g1, f0, f1]| Tie {
                home: self.club_id(state, home),
                away: self.club_id(state, away),
                goals: [g0, g1],
                first_leg: [f0, f1],
            })
            .collect()
    }

    /// A row of a season's player list from a row of the running season's.
    fn player_row(&mut self, state: &GameState, row: &ListRow) -> PlayerRow {
        let player = &state.players[usize::from(row.player)];
        PlayerRow {
            career: self.slots[usize::from(row.player)].career,
            club: self.club_id(state, player.team),
            goals: player.counters[0],
            assists: match_stats::assists(player),
            games: player.counters[1],
        }
    }

    /// Keeps the season of `state`, which is played to its end and not yet cleared: the
    /// tables, lists and cups as they stand, the rounds of `history` and the transfers
    /// noted since the last season was kept. A season already kept is left alone, so every
    /// manager's season log may call this.
    pub fn close_season(&mut self, state: &GameState, history: &CupHistory) {
        if self.seasons.iter().any(|s| s.year == state.start_year) {
            return;
        }
        self.look(state, false, None);
        let mut season = Season {
            year: state.start_year,
            managers: [NO_CLUB; MANAGER_SLOTS],
            ..Season::default()
        };
        for (club, manager) in season.managers.iter_mut().zip(state.active_managers()) {
            *club = self.club_id(state, manager.team);
        }
        for league in 0..3 {
            let count = usize::from(layout().team_count[league]);
            for &team in &state.league_teams[league][..count] {
                let Some(t) = state.team_tables.get(usize::from(team)) else {
                    continue;
                };
                let sum = |v: [u8; 4]| v[0].wrapping_add(v[1]);
                let (played, won, lost) = (sum(t.played), sum(t.wins), sum(t.losses));
                season.tables[league].push(TableRow {
                    club: self.club_id(state, team),
                    played,
                    won,
                    drawn: played.wrapping_sub(won).wrapping_sub(lost),
                    lost,
                    goals_for: sum(t.goals_for),
                    goals_against: sum(t.goals_against),
                    points: sum(t.points),
                });
            }
            for r in league_stats::crowd_table(state, league) {
                season.crowds[league].push(CrowdRow {
                    club: self.club_id(state, r.team),
                    matches: r.matches.min(255) as u8,
                    total: r.total.max(0) as u32,
                    capacity: r.capacity.max(0) as u32,
                });
            }
            for r in match_stats::scorer_table(state, league) {
                let row = self.player_row(state, &r);
                season.scorers[league].push(row);
            }
            for r in match_stats::assist_table(state, league) {
                let row = self.player_row(state, &r);
                season.assists[league].push(row);
            }
        }
        let last = |finals: &[[u8; 4]; 4], cup: usize| -> Vec<[u8; 6]> {
            let [home, away, g0, g1] = finals[cup];
            if [home, away, g0, g1] == NO_FINAL {
                Vec::new()
            } else {
                vec![[home, away, g0, g1, 0, 0]]
            }
        };
        let finals = self.finals;
        for (index, round) in season.dfb.iter_mut().enumerate() {
            let kept = if index + 1 == DFB_ROUNDS {
                last(&finals, 0)
            } else {
                history.ties(0, index)
            };
            *round = self.ties(state, &kept);
        }
        for cup in 1..4u8 {
            let c = usize::from(cup);
            if euro_league::active(state) {
                for r in euro_league::table(state, cup) {
                    let row = EuroRow {
                        club: self.club_id(state, r.club),
                        played: r.played,
                        won: r.wins,
                        drawn: r.draws,
                        lost: r.losses,
                        goal_diff: r.goal_diff,
                        points: r.points,
                    };
                    season.euro[c - 1].table.push(row);
                }
            }
            for index in 0..EURO_ROUNDS {
                let kept = if index + 1 == EURO_ROUNDS {
                    last(&finals, c)
                } else {
                    history.ties(cup, index)
                };
                season.euro[c - 1].rounds[index] = self.ties(state, &kept);
            }
        }
        season.transfers = std::mem::take(&mut self.transfers);
        self.finals = [NO_FINAL; 4];
        if self.seasons.len() >= MAX_SEASONS {
            self.seasons.remove(0);
        }
        self.seasons.push(season);
    }
}

/// Keeps the finals that the match day of the cups of `cup_mask` (bit `c` for cup row `c`)
/// decided, with the marks of extra time and penalties that the round's completion takes
/// off. Called with [`crate::cup_history::remember_round`], which keeps the rounds before.
pub(crate) fn remember_final(state: &GameState, rt: &mut Runtime, cup_mask: u8) {
    for cup in 0..4 {
        if final_decided(state, rt, cup_mask, cup) {
            rt.archive.remember_final(state, cup);
        }
    }
}

/// Same decision for result presentation and the archive. Call after the last period.
pub fn final_decided(state: &GameState, rt: &Runtime, cup_mask: u8, cup: u8) -> bool {
    if cup >= 4
        || !rt.mod2026
        || rt.euro_extra_pass
        || rt.relegation_mode != 0
        || cup_mask >> cup & 1 == 0
        || state.event_state[usize::from(cup)] != FINAL_ROUND
    {
        return false;
    }
    if cup == 0 {
        rt.dfb_first_round_half == 0
    } else {
        state.euro_second_leg_pending[usize::from(cup) - 1] != 0
            && !(euro_league::active(state)
                && euro_league::phase(state, cup) < euro_league::PHASE_KNOCKOUT)
    }
}

impl Archive {
    /// The running season only. The previous holders are not evidence of a triple.
    pub fn current_winner(&self, cup: usize) -> Option<u8> {
        let &[home, away, h, a] = self.finals.get(cup)?;
        if home == 0xff || away == 0xff {
            return None;
        }
        Some(if a > h % 10 { away } else { home })
    }
}

/// The season of a mod game is over: the archive keeps it ([`Archive::close_season`]).
pub(crate) fn season_over(state: &GameState, rt: &mut Runtime) {
    if rt.mod2026 {
        rt.archive.close_season(state, &rt.cup_history);
    }
}

// ---- the archive in a save -------------------------------------------------------------

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_ties(out: &mut Vec<u8>, ties: &[Tie]) {
    out.push(ties.len() as u8);
    for t in ties {
        out.extend_from_slice(&[t.home, t.away]);
        out.extend_from_slice(&t.goals);
        out.extend_from_slice(&t.first_leg);
    }
}

fn put_players(out: &mut Vec<u8>, rows: &[PlayerRow]) {
    out.push(rows.len() as u8);
    for r in rows {
        put16(out, r.career);
        out.extend_from_slice(&[r.club, r.goals, r.assists, r.games]);
    }
}

fn put_transfers(out: &mut Vec<u8>, transfers: &[Transfer]) {
    put16(out, transfers.len() as u16);
    for t in transfers {
        put16(out, t.career);
        out.extend_from_slice(&[t.from, t.to]);
        put32(out, t.fee as u32);
        out.push(u8::from(t.loan));
    }
}

/// Reads the bytes of an archive in order; every read is `None` past the end.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[v]| v)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn text(&mut self) -> Option<Vec<u8>> {
        let len = usize::from(self.u8()?);
        let (text, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(text.to_vec())
    }

    /// `count` items read by `item`.
    fn list<T>(
        &mut self,
        count: usize,
        mut item: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        (0..count).map(|_| item(self)).collect()
    }

    fn ties(&mut self) -> Option<Vec<Tie>> {
        let count = usize::from(self.u8()?);
        self.list(count, |b| {
            let [home, away, g0, g1, f0, f1] = b.take()?;
            Some(Tie {
                home,
                away,
                goals: [g0, g1],
                first_leg: [f0, f1],
            })
        })
    }

    fn players(&mut self) -> Option<Vec<PlayerRow>> {
        let count = usize::from(self.u8()?);
        self.list(count, |b| {
            let career = b.u16()?;
            let [club, goals, assists, games] = b.take()?;
            Some(PlayerRow {
                career,
                club,
                goals,
                assists,
                games,
            })
        })
    }

    fn transfers(&mut self) -> Option<Vec<Transfer>> {
        let count = usize::from(self.u16()?);
        self.list(count, |b| {
            let career = b.u16()?;
            let [from, to] = b.take()?;
            let fee = b.u32()? as i32;
            let loan = b.u8()? != 0;
            Some(Transfer {
                career,
                from,
                to,
                fee,
                loan,
            })
        })
    }

    /// Three lists, one per league.
    fn leagues<T>(
        &mut self,
        mut list: impl FnMut(&mut Self) -> Option<Vec<T>>,
    ) -> Option<[Vec<T>; 3]> {
        Some([list(self)?, list(self)?, list(self)?])
    }

    fn season(&mut self) -> Option<Season> {
        let year = self.u16()?;
        let managers = self.take()?;
        let tables = self.leagues(|b| {
            let count = usize::from(b.u8()?);
            b.list(count, |b| {
                let [
                    club,
                    played,
                    won,
                    drawn,
                    lost,
                    goals_for,
                    goals_against,
                    points,
                ] = b.take()?;
                Some(TableRow {
                    club,
                    played,
                    won,
                    drawn,
                    lost,
                    goals_for,
                    goals_against,
                    points,
                })
            })
        })?;
        let crowds = self.leagues(|b| {
            let count = usize::from(b.u8()?);
            b.list(count, |b| {
                let [club, matches] = b.take()?;
                Some(CrowdRow {
                    club,
                    matches,
                    total: b.u32()?,
                    capacity: b.u32()?,
                })
            })
        })?;
        let scorers = self.leagues(Self::players)?;
        let assists = self.leagues(Self::players)?;
        let mut dfb: [Vec<Tie>; DFB_ROUNDS] = Default::default();
        for round in &mut dfb {
            *round = self.ties()?;
        }
        let mut euro: [EuroCup; 3] = Default::default();
        for cup in &mut euro {
            let count = usize::from(self.u8()?);
            cup.table = self.list(count, |b| {
                let [club, played, won, drawn, lost, goal_diff, points] = b.take()?;
                Some(EuroRow {
                    club,
                    played,
                    won,
                    drawn,
                    lost,
                    goal_diff: goal_diff as i8,
                    points,
                })
            })?;
            for round in &mut cup.rounds {
                *round = self.ties()?;
            }
        }
        Some(Season {
            year,
            managers,
            tables,
            crowds,
            scorers,
            assists,
            dfb,
            euro,
            transfers: self.transfers()?,
        })
    }
}

impl Archive {
    /// The archive as it stands in a save: the clubs' names, the careers, the pool records'
    /// last look, the running season's transfers and finals, then the seasons.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(self.clubs.len() as u8);
        for name in &self.clubs {
            out.push(name.len() as u8);
            out.extend_from_slice(name);
        }
        put16(&mut out, self.careers.len() as u16);
        for c in &self.careers {
            out.push(c.name.len() as u8);
            out.extend_from_slice(&c.name);
            out.extend_from_slice(&[c.club, u8::from(c.managed)]);
            put16(&mut out, c.first_year);
            put16(&mut out, c.last_year);
            for &total in &c.totals {
                put16(&mut out, total);
            }
        }
        for s in &self.slots[1..] {
            put16(&mut out, s.career);
            out.extend_from_slice(&s.seen);
            out.extend_from_slice(&[s.club, s.age, u8::from(s.managed)]);
        }
        put_transfers(&mut out, &self.transfers);
        out.extend_from_slice(self.finals.as_flattened());
        out.push(self.seasons.len() as u8);
        for s in &self.seasons {
            put16(&mut out, s.year);
            out.extend_from_slice(&s.managers);
            for rows in &s.tables {
                out.push(rows.len() as u8);
                for r in rows {
                    out.extend_from_slice(&[
                        r.club,
                        r.played,
                        r.won,
                        r.drawn,
                        r.lost,
                        r.goals_for,
                        r.goals_against,
                        r.points,
                    ]);
                }
            }
            for rows in &s.crowds {
                out.push(rows.len() as u8);
                for r in rows {
                    out.extend_from_slice(&[r.club, r.matches]);
                    put32(&mut out, r.total);
                    put32(&mut out, r.capacity);
                }
            }
            for rows in s.scorers.iter().chain(&s.assists) {
                put_players(&mut out, rows);
            }
            for round in &s.dfb {
                put_ties(&mut out, round);
            }
            for cup in &s.euro {
                out.push(cup.table.len() as u8);
                for r in &cup.table {
                    out.extend_from_slice(&[
                        r.club,
                        r.played,
                        r.won,
                        r.drawn,
                        r.lost,
                        r.goal_diff as u8,
                        r.points,
                    ]);
                }
                for round in &cup.rounds {
                    put_ties(&mut out, round);
                }
            }
            put_transfers(&mut out, &s.transfers);
        }
        out
    }

    /// The archive of the bytes of a save; `None` when they are not a whole archive.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut b = Bytes(bytes);
        let count = usize::from(b.u8()?);
        let clubs = b.list(count, Bytes::text)?;
        let count = usize::from(b.u16()?);
        let careers = b.list(count, |b| {
            let name = b.text()?;
            let [club, managed] = b.take()?;
            let (first_year, last_year) = (b.u16()?, b.u16()?);
            let mut totals = [0; STATS];
            for total in &mut totals {
                *total = b.u16()?;
            }
            Some(Career {
                name,
                club,
                managed: managed != 0,
                first_year,
                last_year,
                totals,
            })
        })?;
        let mut slots = [NO_SLOT; PLAYER_COUNT];
        for slot in &mut slots[1..] {
            let career = b.u16()?;
            let seen = b.take()?;
            let [club, age, managed] = b.take()?;
            *slot = Slot {
                career,
                seen,
                club,
                age,
                managed: managed != 0,
            };
        }
        let transfers = b.transfers()?;
        let mut finals = [NO_FINAL; 4];
        for f in &mut finals {
            *f = b.take()?;
        }
        let count = usize::from(b.u8()?);
        let seasons = b.list(count, Bytes::season)?;
        b.0.is_empty().then_some(Self {
            clubs,
            careers,
            slots,
            transfers,
            finals,
            seasons,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};
    use crate::state::{Layout, NO_OWNER, SquadPlayer};

    /// A state with named clubs and pool players: player `p` plays for club `(p - 1) % 56`
    /// and is 20 years old; one manager runs club 40.
    fn world() -> GameState {
        let mut s = GameState::zeroed();
        for (c, club) in s.clubs.iter_mut().enumerate() {
            let name = format!("CLUB {c}");
            club.name[..name.len()].copy_from_slice(name.as_bytes());
            club.crest = c as u8 & 0x3f;
        }
        for p in 1..PLAYER_COUNT {
            let name = format!("PLAYER {p}");
            let player = &mut s.players[p];
            player.name[..name.len()].copy_from_slice(name.as_bytes());
            player.team = ((p - 1) % 56) as u8;
            player.owner_manager = NO_OWNER;
            player.age = 20;
        }
        s.manager_count = 1;
        s.managers[0].team = 40;
        s.start_year = 2026;
        for (l, row) in s.league_teams.iter_mut().enumerate() {
            for (i, team) in MOD2026.team_ids(l).enumerate() {
                row[i] = team;
            }
        }
        s
    }

    /// Lists pool record `p` in record `i` of the manager's squad and leaves him at his
    /// club: the archive takes him for a manager's player.
    fn enlist(s: &mut GameState, i: usize, p: usize) {
        s.squads[0][i] = SquadPlayer::zeroed();
        s.squads[0][i].player_id = p as u8;
    }

    /// Puts pool record `p` into record `i` of the manager's squad.
    fn sign(s: &mut GameState, i: usize, p: usize) -> &mut SquadPlayer {
        s.players[p].team = s.managers[0].team;
        s.players[p].owner_manager = 0;
        s.squads[0][i] = SquadPlayer::zeroed();
        s.squads[0][i].player_id = p as u8;
        &mut s.squads[0][i]
    }

    fn career_of(a: &Archive, p: usize) -> &Career {
        a.career(a.slots[p].career)
            .expect("the record has a career")
    }

    #[test]
    fn a_match_day_adds_what_it_counted() {
        let mut s = world();
        let mut a = Archive::default();
        enlist(&mut s, 0, 7);
        a.before_matches(&s);
        assert_eq!(a.careers.len(), PLAYER_COUNT - 1);
        assert_eq!(career_of(&a, 7).name, b"PLAYER 7");
        assert_eq!(career_of(&a, 7).totals, [0; STATS]);
        assert_eq!(a.club_name(career_of(&a, 7).club), b"CLUB 6");

        s.players[7].counters = [2, 1];
        match_stats::add_assist(&mut s.players[7]);
        // A player of a computer club counts nothing.
        s.players[8].counters = [4, 1];
        a.after_matches(&s);
        a.before_matches(&s);
        s.players[7].counters = [3, 2];
        s.players[8].counters = [5, 2];
        a.after_matches(&s);
        assert_eq!(career_of(&a, 8).totals, [0; STATS]);
        assert!(!career_of(&a, 8).managed);
        assert_eq!(a.all_time(AllTime::Goals), [a.slots[7].career]);
        let c = career_of(&a, 7);
        assert_eq!(
            (c.games(), c.goals(), c.assists(), c.cards()),
            (2, 3, 1, 0),
            "league goals, games and assists of two match days"
        );
        assert!(c.managed);
        // Nothing else was counted, and nobody changed clubs.
        assert_eq!(a.careers.iter().map(Career::games).sum::<u32>(), 2);
        assert!(a.running_transfers().is_empty());
    }

    #[test]
    fn cleared_counters_start_again() {
        let mut s = world();
        let mut a = Archive::default();
        enlist(&mut s, 0, 7);
        a.before_matches(&s);
        s.players[7].counters = [5, 9];
        a.after_matches(&s);
        // The season end (or a manager's purchase) clears them; the next match day counts
        // from there.
        s.players[7].counters = [0, 0];
        a.before_matches(&s);
        s.players[7].counters = [1, 1];
        a.after_matches(&s);
        let c = career_of(&a, 7);
        assert_eq!((c.goals(), c.games()), (6, 10));
        // A look that does not count leaves what the game set in between out.
        s.players[7].counters = [4, 4];
        a.before_matches(&s);
        assert_eq!(career_of(&a, 7).goals(), 6);
    }

    #[test]
    fn a_managers_player_counts_cups_and_cards() {
        let mut s = world();
        let mut a = Archive::default();
        sign(&mut s, 0, 9);
        a.before_matches(&s);
        let r = &mut s.squads[0][0];
        r.goals = [1, 2, 1];
        r.appearances = [3, 2, 2];
        r.cards = [0, 2, 0];
        s.players[9].counters = [1, 3];
        a.after_matches(&s);
        // His second yellow card of a match replaces a yellow one.
        a.before_matches(&s);
        let r = &mut s.squads[0][0];
        r.cards = [1, 1, 1];
        a.after_matches(&s);
        let c = career_of(&a, 9);
        assert!(c.managed);
        assert_eq!((c.games(), c.goals()), (3 + 4, 1 + 3));
        assert_eq!(
            [c.totals[YELLOW], c.totals[YELLOW_RED], c.totals[RED]],
            [1, 1, 1]
        );
        assert_eq!((c.cards(), c.card_points()), (3, 9));
        assert_eq!(a.all_time(AllTime::Cards), [a.slots[9].career]);
    }

    /// What a player counted for a computer club stays out: his numbers start with his
    /// first match for the manager and end with his last.
    #[test]
    fn only_the_time_at_a_managers_club_counts() {
        let mut s = world();
        let mut a = Archive::default();
        a.before_matches(&s);
        s.players[9].counters = [6, 10];
        a.after_matches(&s);
        assert!(a.all_time(AllTime::Games).is_empty());
        // The manager buys him.
        sign(&mut s, 0, 9);
        a.before_matches(&s);
        s.players[9].counters = [8, 11];
        a.after_matches(&s);
        let c = career_of(&a, 9);
        assert_eq!((c.goals(), c.games()), (2, 1));
        // And sells him: he stays in the lists with what he did.
        s.squads[0][0] = SquadPlayer::zeroed();
        s.players[9].owner_manager = NO_OWNER;
        s.players[9].team = 3;
        a.before_matches(&s);
        s.players[9].counters = [12, 14];
        a.after_matches(&s);
        let c = career_of(&a, 9);
        assert_eq!((c.goals(), c.games()), (2, 1));
        assert_eq!(a.all_time(AllTime::Games), [a.slots[9].career]);
    }

    #[test]
    fn a_new_name_or_a_younger_player_is_a_new_person() {
        let mut s = world();
        let mut a = Archive::default();
        sign(&mut s, 0, 9);
        a.before_matches(&s);
        s.players[7].counters = [5, 9];
        s.players[8].counters = [1, 9];
        s.players[9].counters = [2, 9];
        a.after_matches(&s);
        let old = [a.slots[7].career, a.slots[8].career, a.slots[9].career];

        // The season end: everyone is a year older, the counters are cleared; record 7
        // retired and got a new name, record 8 came back young under his name, and the
        // manager's player 9 got a random age in automatic play.
        for p in 1..PLAYER_COUNT {
            s.players[p].age += 1;
            s.players[p].counters = [0, 0];
        }
        s.players[7].name = [0; 26];
        s.players[7].name[..5].copy_from_slice(b"YOUNG");
        s.players[7].team = 3;
        s.players[8].age = 18;
        s.players[9].age = 18;
        a.before_matches(&s);
        assert_ne!(a.slots[7].career, old[0]);
        assert_ne!(a.slots[8].career, old[1]);
        assert_eq!(a.slots[9].career, old[2]);
        assert_eq!(a.careers.len(), PLAYER_COUNT - 1 + 2);
        // He played for no manager: nothing was counted for him.
        assert_eq!(a.career(old[0]).unwrap().goals(), 0);
        assert_eq!(a.career(old[2]).unwrap().goals(), 2);
        assert_eq!(a.career_player(old[0]), None, "he retired");
        assert_eq!(a.career_player(a.slots[7].career), Some(7));
        assert_eq!(career_of(&a, 7).name, b"YOUNG");
        assert_eq!(career_of(&a, 8).name, b"PLAYER 8");
        assert_eq!(career_of(&a, 8).totals, [0; STATS]);
        // A new person has no transfer behind him.
        assert!(a.running_transfers().is_empty());

        // A free player whom a manager signs as a youth player is a new person too.
        s.players[30].age = 17;
        sign(&mut s, 1, 30);
        let before = a.slots[30].career;
        a.before_matches(&s);
        assert_ne!(a.slots[30].career, before);
        assert!(a.running_transfers().is_empty());
    }

    #[test]
    fn a_change_of_clubs_is_a_transfer() {
        let mut s = world();
        let mut a = Archive::default();
        a.before_matches(&s);
        // Promotion and relegation swap the slots of clubs 17 and 18: the players follow
        // their clubs and nobody changed clubs.
        s.clubs.swap(17, 18);
        for p in 1..PLAYER_COUNT {
            let team = &mut s.players[p].team;
            *team = match *team {
                17 => 18,
                18 => 17,
                t => t,
            };
        }
        a.before_matches(&s);
        assert!(a.running_transfers().is_empty());

        // A computer club's player moves; a manager buys one and sells one.
        s.players[5].team = 30;
        a.before_matches(&s);
        sign(&mut s, 0, 6);
        a.transfer_paid(&s, 6, 750_000, false);
        sign(&mut s, 1, 12);
        a.transfer_paid(&s, 12, 90_000, true);
        let names = |a: &Archive, t: &Transfer| {
            (
                a.career(t.career).unwrap().name.clone(),
                a.club_name(t.from).to_vec(),
                a.club_name(t.to).to_vec(),
                t.fee,
                t.loan,
            )
        };
        let got: Vec<_> = a.running_transfers().iter().map(|t| names(&a, t)).collect();
        let row = |p: &str, from: &str, to: &str, fee, loan| {
            (
                p.as_bytes().to_vec(),
                from.as_bytes().to_vec(),
                to.as_bytes().to_vec(),
                fee,
                loan,
            )
        };
        assert_eq!(
            got,
            [
                row("PLAYER 5", "CLUB 4", "CLUB 30", NO_FEE, false),
                row("PLAYER 6", "CLUB 5", "CLUB 40", 750_000, false),
                row("PLAYER 12", "CLUB 11", "CLUB 40", 90_000, true),
            ]
        );
        assert_eq!(a.club_name(career_of(&a, 6).club), b"CLUB 40");
        // The look for a fee found the transfer; the next one finds nothing new.
        a.before_matches(&s);
        assert_eq!(a.running_transfers().len(), 3);
    }

    /// A season of [`world`] that is over: tables in the order of the clubs' slots, some
    /// goals, a final of the DFB-Pokal.
    fn played() -> (GameState, Runtime) {
        let mut s = world();
        for league in 0..3 {
            for (i, team) in MOD2026.team_ids(league).enumerate() {
                let t = &mut s.team_tables[usize::from(team)];
                let rounds = MOD2026.round_count[league];
                t.played = [rounds / 2, rounds / 2, 0, 0];
                t.wins = [10 - (i as u8).min(10), 5, 0, 0];
                t.losses = [2, i as u8 / 2, 0, 0];
                t.points = [3 * t.wins[0] + 5, 3 * t.wins[1] + 2, 0, 0];
                t.goals_for = [40 - i as u8, 20, 0, 0];
                t.goals_against = [10, 15 + i as u8, 0, 0];
                t.table_position = i as u8;
            }
        }
        s.players[1].counters = [20, 30];
        s.players[19].counters = [12, 30];
        match_stats::add_assist(&mut s.players[19]);
        let mut rt = Runtime {
            mod2026: true,
            ..Runtime::default()
        };
        // The final of the DFB-Pokal: club 3 wins 2:1 after extra time at club 0.
        s.event_state[0] = FINAL_ROUND;
        s.cup_pairings[0] = [0, 3];
        s.cup_results[0] = [11, 2];
        remember_final(&s, &mut rt, 1);
        (s, rt)
    }

    #[test]
    fn a_season_is_kept_once_as_it_ended() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = played();
            rt.archive.before_matches(&s);
            s.players[2].team = 9;
            season_over(&s, &mut rt);
            let a = &rt.archive;
            assert_eq!(a.seasons().len(), 1);
            let season = &a.seasons()[0];
            assert_eq!(season.year, 2026);
            assert_eq!(a.club_name(season.managers[0]), b"CLUB 40");
            assert_eq!(season.managers[1..], [NO_CLUB; 3]);
            assert!(season.managed(season.managers[0]) && !season.managed(NO_CLUB));
            assert_eq!(
                season.tables.each_ref().map(Vec::len),
                [18, 18, 20],
                "the mod's leagues"
            );
            let top = season.tables[0][0];
            assert_eq!(a.club_name(top.club), b"CLUB 0");
            assert_eq!(
                (top.played, top.won, top.drawn, top.lost, top.points),
                (34, 15, 17, 2, 52)
            );
            assert_eq!((top.goals_for, top.goals_against), (60, 25));
            assert_eq!(a.club_name(season.champion().unwrap()), b"CLUB 0");
            assert_eq!(a.club_name(season.tables[2][19].club), b"CLUB 55");
            assert_eq!(season.crowds.each_ref().map(Vec::len), [18, 18, 20]);
            // The scorers of the Bundesliga: records 1 and 19 play for clubs 0 and 0 + 18.
            let scorer = season.scorers[0][0];
            assert_eq!(a.career(scorer.career).unwrap().name, b"PLAYER 1");
            assert_eq!((scorer.goals, scorer.games), (20, 30));
            assert_eq!(season.scorers[0].len(), 1);
            assert_eq!(season.scorers[1].len(), 1);
            assert_eq!(season.assists[1][0].assists, 1);
            assert!(season.assists[0].is_empty());
            // The final was kept with its mark; the rounds before it are the history's.
            let last = season.dfb[DFB_ROUNDS - 1][0];
            assert_eq!(last.goals, [11, 2]);
            assert_eq!(a.club_name(last.single_winner()), b"CLUB 3");
            assert_eq!(a.club_name(season.cup_winner(0).unwrap()), b"CLUB 3");
            assert!(season.dfb[..DFB_ROUNDS - 1].iter().all(Vec::is_empty));
            assert_eq!(season.cup_winner(1), None);
            // The transfer seen at the season's end belongs to it.
            assert_eq!(season.transfers.len(), 1);
            assert!(a.running_transfers().is_empty());

            // The other managers' logs of the same season keep nothing more.
            season_over(&s, &mut rt);
            assert_eq!(rt.archive.seasons().len(), 1);
            // The next season is another one, without the final of the last.
            s.start_year += 1;
            season_over(&s, &mut rt);
            assert_eq!(rt.archive.seasons().len(), 2);
            assert!(rt.archive.seasons()[1].dfb[DFB_ROUNDS - 1].is_empty());

            // The original's game keeps nothing.
            let mut original = Runtime {
                mod2026: false,
                ..Runtime::default()
            };
            season_over(&s, &mut original);
            remember_final(&s, &mut original, 1);
            assert_eq!(original.archive, Archive::default());
        });
    }

    #[test]
    fn the_all_time_lists_add_the_seasons_up() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = played();
            enlist(&mut s, 0, 1);
            enlist(&mut s, 1, 19);
            // Two seasons: the look after the last match day, the kept season, the game's
            // clearing and the look after the season's end.
            let goals = [[20u8, 12], [9, 15]];
            for season in goals {
                rt.archive.before_matches(&s);
                s.players[1].counters = [season[0], 30];
                s.players[19].counters = [season[1], 28];
                rt.archive.after_matches(&s);
                season_over(&s, &mut rt);
                for p in 1..PLAYER_COUNT {
                    s.players[p].counters = [0, 0];
                    s.players[p].age += 1;
                }
                s.start_year += 1;
                rt.archive.before_matches(&s);
            }
            let a = &rt.archive;
            assert_eq!(a.seasons().len(), 2);
            let name = |id: u16| a.career(id).unwrap().name.clone();
            let by_goals = a.all_time(AllTime::Goals);
            assert_eq!(by_goals.len(), 2);
            assert_eq!(name(by_goals[0]), b"PLAYER 1");
            assert_eq!(a.career(by_goals[0]).unwrap().goals(), 29);
            assert_eq!(a.career(by_goals[1]).unwrap().goals(), 27);
            // Fewer games first among equal goals, more games first in the games list.
            let by_games = a.all_time(AllTime::Games);
            assert_eq!(name(by_games[0]), b"PLAYER 1");
            assert_eq!(a.career(by_games[0]).unwrap().games(), 60);
            assert_eq!(a.career(by_games[1]).unwrap().games(), 56);
            let c = a.career(by_goals[0]).unwrap();
            assert_eq!((c.first_year, c.last_year), (2026, 2028));
            // A season's own list keeps the season's numbers.
            assert_eq!(a.seasons()[1].scorers[0][0].goals, 9);
            assert_eq!(a.seasons()[1].scorers[1][0].goals, 15);
        });
    }

    #[test]
    fn the_archive_keeps_fifty_seasons_and_a_thousand_careers() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = played();
            for _ in 0..MAX_SEASONS + 3 {
                season_over(&s, &mut rt);
                s.start_year += 1;
            }
            let seasons = rt.archive.seasons();
            assert_eq!(seasons.len(), MAX_SEASONS);
            assert_eq!(seasons[0].year, 2029);
            assert_eq!(seasons[MAX_SEASONS - 1].year, s.start_year - 1);

            // Record 150 retires again and again: its careers fill the archive, then the
            // retired ones without a line in a kept season make room.
            let mut a = Archive::default();
            s.players[1].counters = [0, 0];
            s.players[19].counters = [0, 0];
            a.before_matches(&s);
            let star = a.slots[1].career;
            for i in 0..MAX_CAREERS + 20 {
                let name = format!("N{i}");
                s.players[150].name = [0; 26];
                s.players[150].name[..name.len()].copy_from_slice(name.as_bytes());
                s.players[150].counters = [0, (i % 200) as u8 + 1];
                a.after_matches(&s);
            }
            assert_eq!(a.careers.len(), MAX_CAREERS);
            assert_eq!(a.career(star).unwrap().name, b"PLAYER 1");
            let last = format!("N{}", MAX_CAREERS + 19);
            assert_eq!(career_of(&a, 150).name, last.as_bytes());
            // Everyone who plays kept his career.
            for p in 1..PLAYER_COUNT {
                assert_eq!(career_of(&a, p).name, s.players[p].name());
            }
        });
    }

    #[test]
    fn the_archive_comes_back_from_its_bytes() {
        with_layout(&MOD2026, || {
            let empty = Archive::default();
            assert_eq!(Archive::from_bytes(&empty.bytes()), Some(empty));

            let (mut s, mut rt) = played();
            rt.archive.before_matches(&s);
            s.players[2].team = 9;
            sign(&mut s, 0, 6);
            rt.archive.transfer_paid(&s, 6, -1_250_000, true);
            season_over(&s, &mut rt);
            s.start_year += 1;
            s.players[3].team = 70;
            rt.archive.after_matches(&s);
            remember_final(&s, &mut rt, 1);
            let a = &mut rt.archive;
            // Every kind of row of a season.
            let season = a.seasons.last_mut().unwrap();
            season.euro[1].table.push(EuroRow {
                club: 4,
                played: 8,
                won: 2,
                drawn: 1,
                lost: 5,
                goal_diff: -7,
                points: 7,
            });
            season.euro[2].rounds[0].push(Tie {
                home: 1,
                away: 2,
                goals: [21, 3],
                first_leg: [0, 4],
            });
            let bytes = a.bytes();
            let back = Archive::from_bytes(&bytes).expect("a whole archive");
            assert_eq!(&back, a);
            assert_eq!(back.seasons()[0].transfers[1].fee, -1_250_000);
            assert_eq!(back.running_transfers().len(), 1);
            // Cut or longer bytes are no archive.
            assert_eq!(Archive::from_bytes(&bytes[..bytes.len() - 1]), None);
            let mut longer = bytes.clone();
            longer.push(0);
            assert_eq!(Archive::from_bytes(&longer), None);
            assert_eq!(Archive::from_bytes(&[]), None);
            // An empty archive: the counts, a pool record's last look (13 bytes each) and
            // the four finals.
            assert_eq!(
                Archive::default().bytes().len(),
                1 + 2 + (PLAYER_COUNT - 1) * (2 + STATS + 3) + 2 + 16 + 1
            );
        });
    }
}

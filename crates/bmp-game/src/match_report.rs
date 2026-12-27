//! MOD2026 (PRD R46): the mod's match reports in the newspaper, which tell the course of the
//! match in the manner of a football magazine.
//!
//! The original's newspaper strings together general remarks that fit the result
//! ([`crate::news`]). The mod keeps its page, photo, grades and random numbers and replaces
//! the headline and the body: an opening sentence, the goals in their order with minute,
//! scorer, assistant and score, missed chances, the half-time score, sendings-off and
//! injuries, then a verdict from the chances of both sides, the manager's comment, the crowd
//! and the table.
//!
//! [`MatchLog`] holds what the original's match record does not: who started, the minute of a
//! sending-off and of an injury, and the opponent's scorers. Nothing of it is saved.
//!
//! On a league's last match day the report leads with what the season has brought the club
//! ([`Outcome`], PRD R51), if it is a title, a promotion, a European cup, a play-off or the
//! relegation.
//!
//! The texts are in [`texts`], in normal spelling; the page shows capitals ([`capitals`]) like
//! the original's. A report draws them with its own random generator, so the
//! game's random numbers stay those of the original's newspaper.

mod localized;
mod outcome;
mod texts;

use bmp_formats::font::encode_cp437;

use crate::league_layout::layout;
use crate::news::OPPONENT;
use crate::rng::{NumberFormat, Rng, format_long_thousands};
use crate::runtime::Runtime;
use crate::state::{GERMAN_CLUBS, GameState, MANAGER_SLOTS, NewsRecord};
pub use outcome::Outcome;
#[cfg(test)]
pub(crate) use outcome::of_club;
use texts::Pool;

/// From this minute on the last goal of a match is a late one.
const LATE: u8 = 83;
/// Goals up to this minute are early ones.
const EARLY: u8 = 10;
/// The last minute of the first half.
const HALF_TIME: u8 = 45;
/// Minutes between two goals that follow each other at once.
const AT_ONCE: u8 = 3;
/// Goals above which a side's successive ones are told in one sentence.
const MANY_GOALS: usize = 4;
/// League matches after which the table says something.
const TABLE_MATCHES: u8 = 4;
/// Goal and chance entries of the match record.
const RECORD_ENTRIES: usize = 20;

/// What happened to a player of the manager's club in a minute of the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerEvent {
    /// Squad index of the player.
    pub player: u8,
    /// Minute of the match.
    pub minute: u8,
}

/// What the mod notes of a manager's match besides the original's match record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatchLog {
    /// Bit `i`: squad record `i` was in the starting eleven.
    pub starters: u32,
    /// The player sent off, and whether it was his second yellow card.
    pub red: Option<(PlayerEvent, bool)>,
    /// Minute of the first sending-off of the computer club.
    pub opponent_red: Option<u8>,
    /// The injured players.
    pub injuries: Vec<PlayerEvent>,
    /// Pool players the computer club's goals were credited to, one entry a goal. A goal may
    /// have none.
    pub opponent_scorers: Vec<u8>,
}

/// The texts used lately, so that a text only comes back when the others of its pool have
/// been used. Not saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsedTexts(Vec<&'static str>);

impl UsedTexts {
    /// Draws one of `fitting` (texts of `pool`) and notes it.
    fn draw(&mut self, rng: &mut Rng, pool: Pool, fitting: &[&'static str]) -> &'static str {
        let mut fresh: Vec<&'static str> = fitting
            .iter()
            .copied()
            .filter(|t| !self.0.contains(t))
            .collect();
        if fresh.is_empty() {
            // Begin anew, but not with the text used last.
            let last = self.0.iter().rev().find(|t| fitting.contains(t)).copied();
            self.0.retain(|t| !pool.texts().contains(t));
            fresh.extend(fitting.iter().filter(|&&t| Some(t) != last));
            if fresh.is_empty() {
                fresh.extend(fitting);
            }
        }
        let text = fresh[usize::from(rng.random_range(0, fresh.len() as i16 - 1) as u16)];
        self.0.push(text);
        text
    }
}

/// One goal of the match.
#[derive(Clone, Debug)]
struct Goal {
    minute: u8,
    own: bool,
    scorer: Option<Vec<u8>>,
    assistant: Option<Vec<u8>>,
    /// The score after it: the manager's club, the opponent.
    score: [u8; 2],
    /// How many goals the scorer has now.
    nth: u8,
    /// The scorer came on as a substitute.
    joker: bool,
}

/// A missed chance.
#[derive(Clone, Debug)]
struct Miss {
    minute: u8,
    own: bool,
    player: Option<Vec<u8>>,
}

/// Everything a report can tell.
struct Facts<'a> {
    state: &'a GameState,
    record: &'a NewsRecord,
    log: &'a MatchLog,
    m: usize,
    fmt: NumberFormat,
    home: bool,
    goals: Vec<Goal>,
    misses: Vec<Miss>,
    /// > 0: the manager's club had more of the match, < 0: the opponent.
    dominance: i32,
    /// The clubs' names.
    own: Vec<u8>,
    opponent: Vec<u8>,
    /// 1-based table place and its league's last one that does not go down, once the table
    /// says something.
    place: Option<(u8, u8)>,
    /// What the manager's club and the opponent are besides their names.
    hosts: [&'static str; 2],
    /// What the league's last match day has decided for the manager's club.
    outcome: Option<Outcome>,
}

/// The values of the placeholders of one text.
type Values = Vec<(&'static str, Vec<u8>)>;

/// The name of squad record `i` of manager `m`.
fn squad_name(state: &GameState, m: usize, i: u8) -> Option<Vec<u8>> {
    let id = state.squads[m].get(usize::from(i))?.player_id;
    pool_name(state, id)
}

/// The name of pool player `id`.
fn pool_name(state: &GameState, id: u8) -> Option<Vec<u8>> {
    let name = state.players.get(usize::from(id))?.name();
    (id != 0 && !name.is_empty()).then(|| name.to_vec())
}

impl<'a> Facts<'a> {
    fn new(
        state: &'a GameState,
        record: &'a NewsRecord,
        log: &'a MatchLog,
        m: usize,
        fmt: NumberFormat,
        dominance: i32,
        rng: &mut Rng,
    ) -> Self {
        let home = record.spectators != 0;
        // Which of the opponent's goals had which of its scorers is not known: any order
        // agrees with the statistics.
        let mut credited: Vec<Option<u8>> =
            log.opponent_scorers.iter().copied().map(Some).collect();
        credited.resize(credited.len().max(usize::from(record.goals_opp)), None);
        for i in (1..credited.len()).rev() {
            credited.swap(i, usize::from(rng.random_range(0, i as i16) as u16));
        }
        let mut credited = credited.into_iter();
        let mut goals: Vec<Goal> = Vec::new();
        let mut score = [0u8; 2];
        for i in 0..usize::from(record.n_goals).min(RECORD_ENTRIES) {
            let player = record.goal_player[i];
            let own = player != OPPONENT;
            score[usize::from(!own)] = score[usize::from(!own)].wrapping_add(1);
            let scorer = if own {
                squad_name(state, m, player)
            } else {
                credited
                    .next()
                    .flatten()
                    .and_then(|id| pool_name(state, id))
            };
            let nth = 1 + goals
                .iter()
                .filter(|g| g.own == own && g.scorer.is_some() && g.scorer == scorer)
                .count() as u8;
            goals.push(Goal {
                minute: record.goal_minute[i],
                own,
                assistant: own
                    .then(|| squad_name(state, m, record.goal_arg4[i]))
                    .flatten()
                    .filter(|a| Some(a) != scorer.as_ref()),
                scorer,
                score,
                nth,
                joker: own && log.starters != 0 && player < 32 && log.starters >> player & 1 == 0,
            });
        }
        let misses = (0..usize::from(record.n_chances).min(RECORD_ENTRIES))
            .map(|i| Miss {
                minute: record.chance_minute[i],
                own: record.chance_player[i] != OPPONENT,
                player: squad_name(state, m, record.chance_player[i]),
            })
            .collect();
        let club = usize::from(record.club_a);
        let place = state
            .team_tables
            .get(club)
            .filter(|t| club < GERMAN_CLUBS && t.played[0] + t.played[1] >= TABLE_MATCHES)
            .and_then(|t| {
                let tier = (0..3).find(|&t| layout().team_ids(t).contains(&record.club_a))?;
                let safe = layout().team_count[tier] - layout().relegation_places(tier);
                Some((t.table_position + 1, safe))
            });
        const HOSTS: [&str; 3] = ["Gastgeber", "Hausherren", "Platzherren"];
        let hosts = HOSTS[usize::from(rng.random_range(0, 2) as u16)];
        Facts {
            state,
            record,
            log,
            m,
            fmt,
            home,
            goals,
            misses,
            dominance,
            own: state.clubs[club].name().to_vec(),
            opponent: state.clubs[usize::from(record.club_b)].name().to_vec(),
            place,
            hosts: if home {
                [hosts, "Gäste"]
            } else {
                ["Gäste", hosts]
            },
            outcome: outcome::of_last_match_day(state, m),
        }
    }

    fn number(&self, n: u8) -> Vec<u8> {
        format_long_thousands(i32::from(n), self.fmt)
    }

    fn colon(&self, a: u8, b: u8) -> Vec<u8> {
        [self.number(a), self.number(b)].join(&b':')
    }

    /// A score of the manager's club and the opponent as the stadium's board shows it.
    fn board(&self, score: [u8; 2]) -> Vec<u8> {
        if self.home {
            self.colon(score[0], score[1])
        } else {
            self.colon(score[1], score[0])
        }
    }

    /// Goal difference from the manager's side at the end.
    fn diff(&self) -> i16 {
        i16::from(self.record.goals_own) - i16::from(self.record.goals_opp)
    }

    /// The score after the goals up to `minute`.
    fn score_at(&self, minute: u8) -> [u8; 2] {
        self.goals
            .iter()
            .take_while(|g| g.minute <= minute)
            .last()
            .map_or([0, 0], |g| g.score)
    }

    /// The minute of a goal or a chance ("23.").
    fn minute(&self, minute: u8) -> Vec<u8> {
        let mut s = self.number(minute);
        s.push(b'.');
        s
    }

    /// What every text of the report can name.
    fn values(&self) -> Values {
        let dative = |who| match who {
            "Gastgeber" => "Gastgebern",
            "Gäste" => "Gästen",
            other => other,
        };
        let mut v: Values = vec![
            ("a", self.own.clone()),
            ("b", self.opponent.clone()),
            (
                "gb",
                [
                    if self.home {
                        b"GEGEN " as &[u8]
                    } else {
                        b"BEI "
                    },
                    &self.opponent,
                ]
                .concat(),
            ),
            (
                "spiel",
                [
                    capitals(if self.home {
                        "Heimspiel gegen "
                    } else {
                        "Auswärtsspiel bei "
                    }),
                    self.opponent.clone(),
                ]
                .concat(),
            ),
            (
                "heim",
                capitals(if self.home { "Heim" } else { "Auswärts" }),
            ),
            (
                "e",
                self.colon(self.record.goals_own, self.record.goals_opp),
            ),
            ("t", self.state.managers[self.m].name().to_vec()),
        ];
        for (names, who) in [
            (["we", "We", "wed", "weg"], self.hosts[0]),
            (["they", "They", "theyd", "theyg"], self.hosts[1]),
        ] {
            let texts = [
                format!("die {who}"),
                format!("Die {who}"),
                format!("den {}", dative(who)),
                format!("der {who}"),
            ];
            v.extend(names.into_iter().zip(texts.map(|t| capitals(&t))));
        }
        // The record's chances include neither side's goals.
        let own_chances = self.misses.iter().filter(|c| c.own).count() as u8;
        let chances = [
            own_chances + self.record.goals_own,
            self.misses.len() as u8 - own_chances + self.record.goals_opp,
        ];
        v.push(("ch", self.board(chances)));
        if self.home {
            v.push((
                "n",
                format_long_thousands(self.record.spectators % 200_000, self.fmt),
            ));
        }
        if let Some((place, _)) = self.place {
            v.push(("p", self.number(place)));
        }
        let yellow = ["drei", "vier", "fünf", "sechs"];
        if let Some(y) = usize::from(self.record.n_yellow)
            .checked_sub(3)
            .and_then(|i| yellow.get(i))
        {
            v.push(("y", capitals(y)));
        }
        if self.outcome.is_some() {
            v.extend(self.season_values());
        }
        v
    }

    /// What the texts about the end of the season can name.
    fn season_values(&self) -> Values {
        const LEAGUES: [&str; 4] = ["Bundesliga", "2. Liga", "3. Liga", "Regionalliga"];
        let club = usize::from(self.record.club_a);
        let tier = (0..3).find(|&t| layout().team_ids(t).contains(&self.record.club_a));
        let (Some(tier), Some(table)) = (tier, self.state.team_tables.get(club)) else {
            return Vec::new();
        };
        let mut v = vec![
            ("liga", capitals(LEAGUES[tier])),
            ("unten", capitals(LEAGUES[tier + 1])),
            ("pkt", self.number(table.points[0] + table.points[1])),
            ("tag", self.number(layout().round_count[tier])),
        ];
        if tier > 0 {
            v.push(("oben", capitals(LEAGUES[tier - 1])));
        }
        v
    }

    /// The values of a text about goal `i`.
    fn goal_values(&self, i: usize) -> Values {
        let goal = &self.goals[i];
        let mut v = vec![
            ("m", self.minute(goal.minute)),
            ("r", self.board(goal.score)),
            (
                "f",
                self.colon(
                    goal.score[0].max(goal.score[1]),
                    goal.score[0].min(goal.score[1]),
                ),
            ),
        ];
        if let Some(s) = &goal.scorer {
            v.push(("s", s.clone()));
        }
        if let Some(a) = &goal.assistant {
            v.push(("v", a.clone()));
        }
        if let Some(before) = i
            .checked_sub(1)
            .map(|j| goal.minute.saturating_sub(self.goals[j].minute))
        {
            let later = ["", "eine Minute", "zwei Minuten", "drei Minuten"];
            if let Some(&l) = later.get(usize::from(before)).filter(|l| !l.is_empty()) {
                v.push(("later", capitals(l)));
            }
        }
        let nth = ["dritten", "vierten", "fünften", "sechsten"];
        if let Some(k) = usize::from(goal.nth)
            .checked_sub(3)
            .and_then(|i| nth.get(i))
        {
            v.push(("k", capitals(k)));
        }
        v
    }
}

/// A text of the report in the page's capitals, as the original's newspaper; "ß" becomes "SS".
fn capitals(text: &str) -> Vec<u8> {
    encode_cp437(&text.to_uppercase())
}

/// Puts the values into a text; `None` when it names something unknown.
fn fill(text: &str, values: &[&Values]) -> Option<Vec<u8>> {
    fill_with(text, values, capitals)
}

fn fill_with(text: &str, values: &[&Values], encode: impl Fn(&str) -> Vec<u8>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.extend(encode(&rest[..open]));
        let close = open + rest[open..].find('}')?;
        let name = &rest[open + 1..close];
        let value = values
            .iter()
            .flat_map(|v| v.iter())
            .find(|(n, _)| *n == name)?;
        out.extend_from_slice(&value.1);
        rest = &rest[close + 1..];
    }
    out.extend(encode(rest));
    Some(out)
}

/// "A", "A und B", "A, B und C".
fn enumerate(parts: &[Vec<u8>]) -> Vec<u8> {
    match parts {
        [] => Vec::new(),
        [one] => one.clone(),
        [init @ .., last] => [init.join(&b", "[..]), last.clone()].join(&b" UND "[..]),
    }
}

/// The situation that goal `i` made.
fn goal_pool(f: &Facts<'_>, i: usize, used: &[Pool]) -> Pool {
    let g = &f.goals[i];
    let last = i + 1 == f.goals.len();
    let late = last && g.minute >= LATE;
    // From the side of the scoring team.
    let side = usize::from(!g.own);
    let lead = i16::from(g.score[side]) - i16::from(g.score[1 - side]);
    let won = if g.own { f.diff() > 0 } else { f.diff() < 0 };
    let pick = |own: Pool, opponent: Pool| if g.own { own } else { opponent };
    if late && lead == 1 {
        return pick(Pool::OwnLate, Pool::OppLate);
    }
    if late && lead == 0 {
        return pick(Pool::OwnEqualLate, Pool::OppEqualLate);
    }
    // Something special once a report, else the score decides.
    let special = |pool: Pool| !used.contains(&pool);
    if g.own && (3..=6).contains(&g.nth) && special(Pool::OwnThird) {
        return Pool::OwnThird;
    }
    if g.own && g.joker && special(Pool::OwnJoker) {
        return Pool::OwnJoker;
    }
    if let Some(before) = i.checked_sub(1).map(|j| &f.goals[j])
        && (1..=AT_ONCE).contains(&g.minute.saturating_sub(before.minute))
        && (before.minute > HALF_TIME) == (g.minute > HALF_TIME)
    {
        if before.own == g.own {
            let pool = pick(Pool::OwnQuick, Pool::OppQuick);
            if special(pool) {
                return pool;
            }
        } else {
            let pool = pick(Pool::OwnReply, Pool::OppReply);
            if special(pool) {
                return pool;
            }
        }
    }
    if g.own && g.nth == 2 && special(Pool::OwnSecond) {
        return Pool::OwnSecond;
    }
    match lead {
        1 if i == 0 && g.minute <= EARLY => pick(Pool::OwnOpenEarly, Pool::OppOpenEarly),
        1 if i == 0 => pick(Pool::OwnOpen, Pool::OppOpen),
        1 => pick(Pool::OwnLead, Pool::OppLead),
        0 => pick(Pool::OwnEqual, Pool::OppEqual),
        3.. if won => pick(Pool::OwnMore, Pool::OppMore),
        2.. => pick(Pool::OwnTwo, Pool::OppTwo),
        ..=-2 if last => pick(Pool::OwnConsole, Pool::OppConsole),
        _ => pick(Pool::OwnReduce, Pool::OppReduce),
    }
}

/// A sentence of the report, in the order of the story; the page takes those of the greatest
/// weight that fit.
struct Sentence {
    order: u16,
    weight: i16,
    text: Vec<u8>,
}

/// The place in the story of something that happened in `minute`.
fn order_at(minute: u8) -> u16 {
    100 + 4 * u16::from(minute)
}

/// Writes one report.
struct Writer<'a, 'b> {
    translation: Option<&'static bmp_i18n::Catalog>,
    facts: &'b Facts<'a>,
    rng: &'b mut Rng,
    used: &'b mut UsedTexts,
    values: Values,
    sentences: Vec<Sentence>,
}

impl Writer<'_, '_> {
    /// Draws a text of `pool` that the known values fill, with `prefer_named` one that names
    /// the scorer if there is one.
    fn draw(&mut self, pool: Pool, extra: &Values, prefer_named: bool) -> Option<Vec<u8>> {
        let values = [extra, &self.values];
        let mut fitting: Vec<&'static str> = pool
            .texts()
            .iter()
            .copied()
            .filter(|t| fill(t, &values).is_some())
            .collect();
        if prefer_named {
            let named = |t: &&str| t.contains("{s}") || t.contains("{list}");
            if fitting.iter().any(named) {
                fitting.retain(named);
            }
        }
        if fitting.is_empty() {
            return None;
        }
        let choice = self.used.draw(self.rng, pool, &fitting);
        if let Some(c) = self.translation {
            return localized::sentence(c, pool, extra, &self.values);
        }
        fill(choice, &values)
    }

    fn add(&mut self, order: u16, weight: i16, pool: Pool, extra: &Values) {
        let text = self.draw(pool, extra, false);
        self.sentences.extend(text.map(|text| Sentence {
            order,
            weight,
            text,
        }));
    }

    /// One or more goals of a side from `minute` on.
    fn add_goal(&mut self, minute: u8, own: bool, pool: Pool, extra: &Values) {
        let text = self.draw(pool, extra, own);
        if let Some(c) = self.translation
            && text.is_some()
            && !matches!(pool, Pool::OwnRun | Pool::OppRun)
            && extra.iter().any(|(k, _)| *k == "s")
            && let Some(text) = localized::detail(c, true, extra)
        {
            self.sentences.push(Sentence {
                order: order_at(minute) + 1,
                weight: 38,
                text,
            });
        }
        self.sentences.extend(text.map(|text| Sentence {
            order: order_at(minute),
            weight: 90,
            text,
        }));
    }

    /// Like [`Self::add`] with some luck in the weight, so that reports differ in what they
    /// tell besides the goals.
    fn add_extra(&mut self, order: u16, weight: i16, pool: Pool, extra: &Values) {
        let luck = self.rng.random_range(-12, 12);
        self.add(order, weight + luck, pool, extra);
    }

    /// The opening sentence.
    fn opening(&mut self) {
        let f = self.facts;
        let behind = f.record.min_diff < 0;
        let ahead = f.record.max_diff > 0;
        let pool = match f.diff() {
            1.. if behind => Pool::WinComeback,
            4.. => Pool::WinBig,
            2.. => Pool::WinClear,
            1 => Pool::WinNarrow,
            0 if f.goals.is_empty() => Pool::DrawNil,
            0 if f.goals.last().is_some_and(|g| g.own) => Pool::DrawComeback,
            0 => Pool::DrawBlown,
            _ if ahead => Pool::LossBlown,
            -1 => Pool::LossNarrow,
            -3.. => Pool::LossClear,
            _ => Pool::LossBig,
        };
        if let Some(outcome) = f.outcome {
            let [_, season, _, _] = outcome.pools();
            self.add(0, 120, season, &Vec::new());
        }
        self.add(0, 100, pool, &Vec::new());
        match opponent_place(f) {
            Some(Place::Top) => self.add_extra(1, 50, Pool::OpponentTop, &Vec::new()),
            Some(Place::Bottom) => self.add_extra(1, 40, Pool::OpponentBottom, &Vec::new()),
            None => {}
        }
    }

    /// The goals, each at its minute; in a match of many, a side's successive ones together.
    fn goals(&mut self) {
        let f = self.facts;
        let mut pools: Vec<Pool> = Vec::new();
        let mut i = 0;
        while i < f.goals.len() {
            let goal = &f.goals[i];
            // Goals that neither equalise nor turn the match: 0 for those.
            let kind = |g: &Goal| {
                let side = usize::from(!g.own);
                match i16::from(g.score[side]) - i16::from(g.score[1 - side]) {
                    2.. => 1,
                    0 | 1 => 0,
                    _ => -1,
                }
            };
            let half = goal.minute > HALF_TIME;
            let run = f.goals[i..]
                .iter()
                .take_while(|g| {
                    g.own == goal.own
                        && (g.minute > HALF_TIME) == half
                        && kind(g) != 0
                        && kind(g) == kind(goal)
                })
                .count();
            if f.goals.len() > MANY_GOALS && run > 1 {
                let goals = &f.goals[i..i + run];
                let mut values = self.facts.goal_values(i + run - 1);
                let minutes: Vec<Vec<u8>> = goals.iter().map(|g| f.minute(g.minute)).collect();
                let mut when = b"IN DER ".to_vec();
                when.extend(enumerate(&minutes));
                when.extend_from_slice(b" MINUTE");
                values.push(("when", when));
                // One man's goals would need a verb in the singular.
                let names: Option<Vec<&Vec<u8>>> =
                    goals.iter().map(|g| g.scorer.as_ref()).collect();
                if let Some(names) = names.filter(|n| n.iter().any(|s| *s != n[0])) {
                    let mut parts: Vec<(&Vec<u8>, Vec<Vec<u8>>)> = Vec::new();
                    for (name, minute) in names.into_iter().zip(minutes) {
                        match parts.iter_mut().find(|(n, _)| *n == name) {
                            Some((_, m)) => m.push(minute),
                            None => parts.push((name, vec![minute])),
                        }
                    }
                    let parts: Vec<Vec<u8>> = parts
                        .into_iter()
                        .map(|(n, m)| [n, &b" ("[..], &m.join(&b", "[..]), b")"].concat())
                        .collect();
                    values.push(("list", enumerate(&parts)));
                }
                let pool = if goal.own { Pool::OwnRun } else { Pool::OppRun };
                self.add_goal(goal.minute, goal.own, pool, &values);
                i += run;
                continue;
            }
            let pool = goal_pool(f, i, &pools);
            pools.push(pool);
            let values = f.goal_values(i);
            self.add_goal(goal.minute, goal.own, pool, &values);
            i += 1;
        }
        let first = f.goals.first().map_or(90, |g| g.minute);
        if first >= 30 {
            self.add_extra(
                50,
                if f.goals.is_empty() { 60 } else { 34 },
                Pool::QuietStart,
                &Vec::new(),
            );
        }
        // The half-time score.
        let half = f.score_at(HALF_TIME);
        let mut values = vec![
            ("hz", f.board(half)),
            ("hf", f.colon(half[0].max(half[1]), half[0].min(half[1]))),
        ];
        values.push(("hr", f.colon(half[0].min(half[1]), half[0].max(half[1]))));
        let pool = match half[0].cmp(&half[1]) {
            std::cmp::Ordering::Greater => Pool::HalfAhead,
            std::cmp::Ordering::Less => Pool::HalfBehind,
            std::cmp::Ordering::Equal if half[0] == 0 => Pool::HalfNil,
            std::cmp::Ordering::Equal => Pool::HalfLevel,
        };
        self.add_extra(order_at(HALF_TIME) + 3, 52, pool, &values);
    }

    /// Missed chances: the latest of the manager's club, another one of a goalless or
    /// low-scoring match, and one of the opponent.
    fn misses(&mut self) {
        let f = self.facts;
        let near = |minute: u8| f.goals.iter().any(|g| g.minute.abs_diff(minute) < 2);
        let mut own: Vec<&Miss> = f
            .misses
            .iter()
            .filter(|c| c.own && !near(c.minute))
            .collect();
        let quiet = f.goals.len() < 3;
        let mut weight = if quiet { 66 } else { 42 };
        for _ in 0..if quiet { 3 } else { 1 } {
            if own.is_empty() {
                break;
            }
            let k = usize::from(self.rng.random_range(0, own.len() as i16 - 1) as u16);
            let miss = own.remove(k);
            let score = f.score_at(miss.minute);
            let fitting = match score[0].cmp(&score[1]) {
                std::cmp::Ordering::Greater => Pool::OwnMissAhead,
                std::cmp::Ordering::Less => Pool::OwnMissBehind,
                std::cmp::Ordering::Equal => Pool::OwnMissLevel,
            };
            let pool = if self.rng.random_range(0, 1) == 0 {
                fitting
            } else {
                Pool::OwnMiss
            };
            let mut values = vec![("m", f.minute(miss.minute))];
            values.extend(miss.player.clone().map(|p| ("x", p)));
            self.add_extra(order_at(miss.minute), weight, pool, &values);
            weight -= 12;
        }
        let theirs: Vec<&Miss> = f
            .misses
            .iter()
            .filter(|c| !c.own && !near(c.minute))
            .collect();
        for k in 0..if quiet { 2 } else { 1 } {
            let Some(miss) = theirs.len().checked_sub(1 + 2 * k).map(|i| theirs[i]) else {
                break;
            };
            let values = vec![("m", f.minute(miss.minute))];
            self.add_extra(
                order_at(miss.minute),
                if quiet { 48 } else { 28 },
                Pool::OppMiss,
                &values,
            );
        }
    }

    /// Sendings-off and injuries at their minute.
    fn losses(&mut self) {
        let f = self.facts;
        let who = |e: PlayerEvent| -> Values {
            let mut v = vec![("m", f.minute(e.minute))];
            if e.minute > 1 {
                v.push(("mm", f.number(e.minute)));
            }
            v.extend(squad_name(f.state, f.m, e.player).map(|n| ("x", n)));
            v
        };
        let at = |minute: u8| order_at(minute) + 1;
        if let Some((e, second)) = f.log.red {
            let pool = if second {
                Pool::YellowRedOwn
            } else {
                Pool::RedOwn
            };
            let mut values = who(e);
            if f.log.opponent_red.is_none_or(|minute| minute > e.minute) {
                values.push(("unter", b"UNTERZAHL".to_vec()));
            }
            self.add(at(e.minute), 88, pool, &values);
        }
        if let Some(minute) = f.log.opponent_red {
            let mut values = vec![("m", f.minute(minute))];
            if f.log.red.is_none_or(|(e, _)| e.minute > minute) {
                values.push(("ueber", capitals("Überzahl")));
            }
            self.add(at(minute), 78, Pool::RedOpponent, &values);
        }
        if let Some(&e) = f.log.injuries.first() {
            self.add_extra(at(e.minute), 58, Pool::Injury, &who(e));
        }
    }

    /// Everything after the final whistle.
    fn aftermath(&mut self) {
        let f = self.facts;
        let none = Vec::new();
        let (diff, dominance) = (f.diff(), f.dominance);
        if let Some(c) = self.translation
            && let Some(text) = localized::detail(c, false, &self.values)
        {
            self.sentences.push(Sentence {
                order: 999,
                weight: 36,
                text,
            });
        }
        let verdict = match (diff, dominance) {
            (1.., 1..) => Some(Pool::WinDeserved),
            (1, 0) => Some(Pool::WinEven),
            (1, _) => Some(Pool::WinLucky),
            (2.., _) => None,
            (0, 1..) => Some(Pool::DrawAhead),
            (0, 0) => Some(Pool::DrawEven),
            (0, _) => Some(Pool::DrawBehind),
            (-3.., 1..) => Some(Pool::LossUnlucky),
            (-2.., 0) => Some(Pool::LossEven),
            _ => Some(Pool::LossDeserved),
        };
        if let Some(pool) = verdict {
            self.add_extra(1000, 62, pool, &none);
        }
        let player = |i: u8| -> Values {
            i.checked_sub(1)
                .and_then(|i| squad_name(f.state, f.m, i))
                .map(|n| ("x", n))
                .into_iter()
                .collect()
        };
        if diff > 0 && f.record.hero != 0 {
            self.add_extra(1010, 54, Pool::Hero, &player(f.record.hero));
        }
        if diff < 0 && f.record.loser != 0 {
            self.add_extra(1010, 50, Pool::Loser, &player(f.record.loser));
        }
        if f.record.n_yellow > 2 {
            self.add_extra(1020, 30, Pool::CardsHard, &none);
        } else if f.record.n_yellow == 0 && f.log.red.is_none() {
            self.add_extra(1020, 18, Pool::CardsFair, &none);
        }
        let quote = match diff {
            1 => Pool::QuoteNarrow,
            2.. => Pool::QuoteWin,
            0 if f.record.max_diff > 0 && f.goals.last().is_some_and(|g| !g.own) => {
                Pool::QuoteDrawAngry
            }
            0 => Pool::QuoteDraw,
            -3.. => Pool::QuoteLoss,
            _ => Pool::QuoteDebacle,
        };
        if let Some(outcome) = f.outcome {
            // The season's end leaves nothing to say about the match and its place in the table.
            let [_, _, quote, fans] = outcome.pools();
            self.add(1030, 110, quote, &none);
            self.add(1040, 95, fans, &none);
            return;
        }
        self.add_extra(1030, 60, quote, &none);
        let by_result = |win, draw, loss| match diff {
            1.. => win,
            0 => draw,
            _ => loss,
        };
        let crowd = if !f.home {
            by_result(Pool::AwayWin, Pool::AwayDraw, Pool::AwayLoss)
        } else if f.record.sold_out != 0 && self.rng.random_range(0, 1) == 0 {
            Pool::SoldOut
        } else {
            by_result(Pool::CrowdWin, Pool::CrowdDraw, Pool::CrowdLoss)
        };
        self.add_extra(1040, 40, crowd, &none);
        if let Some((place, safe)) = f.place {
            let pool = match place {
                1 => Pool::TableTop,
                2..=6 => Pool::TableHigh,
                _ if place > safe => Pool::TableLow,
                _ => Pool::TableMid,
            };
            let weight = match pool {
                Pool::TableTop | Pool::TableLow => 56,
                Pool::TableHigh => 40,
                _ => 30,
            };
            self.add_extra(1050, weight, pool, &none);
        }
    }

    /// The two lines of the headline. Every story of the match may give it, the special ones
    /// more often than the bare result.
    fn headline(&mut self, fits: &dyn Fn(&[u8]) -> bool) -> [Vec<u8>; 2] {
        let f = self.facts;
        let diff = f.diff();
        let last = f.goals.last();
        let late = last.filter(|g| g.minute >= LATE);
        let behind = f.record.min_diff < 0;
        let ahead = f.record.max_diff > 0;
        let star = f.goals.iter().filter(|g| g.own).max_by_key(|g| g.nth);
        let star = star.filter(|g| g.nth > 1);
        let sent_off = f
            .log
            .red
            .and_then(|(e, _)| squad_name(f.state, f.m, e.player));
        let top = f.place.is_some_and(|(p, _)| p == 1);
        let base = match diff {
            4.. => Pool::HeadWinBig,
            2.. => Pool::HeadWin,
            1 => Pool::HeadWinNarrow,
            0 if f.goals.is_empty() => Pool::HeadDrawNil,
            0 => Pool::HeadDraw,
            -1 => Pool::HeadLossNarrow,
            -3.. => Pool::HeadLoss,
            _ => Pool::HeadLossBig,
        };
        let opponent = opponent_place(f);
        let season = f.outcome.map(|o| o.pools()[0]);
        let stories = [
            (true, 3, base),
            (diff > 0 && behind, 5, Pool::HeadWinComeback),
            (
                diff == 1 && late.is_some_and(|g| g.own),
                7,
                Pool::HeadWinLate,
            ),
            (diff == 1 && f.dominance < 0, 3, Pool::HeadWinLucky),
            (
                diff > 0 && star.is_some_and(|g| g.nth > 2),
                9,
                Pool::HeadStar,
            ),
            (diff > 0 && star.is_some(), 3, Pool::HeadStar),
            (
                diff == 0 && last.is_some_and(|g| g.own),
                6,
                Pool::HeadDrawComeback,
            ),
            (
                diff == 0 && last.is_some_and(|g| !g.own),
                6,
                Pool::HeadDrawBlown,
            ),
            (diff < 0 && ahead, 5, Pool::HeadLossBlown),
            (
                diff == -1 && late.is_some_and(|g| !g.own),
                7,
                Pool::HeadLossLate,
            ),
            (
                diff < 0 && diff > -3 && f.dominance > 0,
                4,
                Pool::HeadLossUnlucky,
            ),
            (diff < 0 && sent_off.is_some(), 4, Pool::HeadLossRed),
            (diff >= 0 && sent_off.is_some(), 5, Pool::HeadHoldRed),
            (f.goals.len() > 5 && diff.abs() < 3, 5, Pool::HeadGoals),
            (
                diff > 0 && opponent == Some(Place::Top),
                6,
                Pool::HeadBeatTop,
            ),
            (
                diff < 0 && opponent == Some(Place::Bottom),
                4,
                Pool::HeadLoseBottom,
            ),
            (
                diff > 0 && f.home && f.record.sold_out != 0,
                2,
                Pool::HeadSoldOut,
            ),
            (diff > 0 && top, 3, Pool::HeadLeader),
        ];
        // The man of the headline: who decided the match or saved the point, else who scored
        // most.
        let decisive = last.filter(|g| g.own && (diff == 0 || (diff == 1 && g.minute >= LATE)));
        let mut common: Values = Vec::new();
        common.extend(late.map(|g| ("m", f.minute(g.minute))));
        common.extend(sent_off.map(|x| ("x", x)));
        if f.log.opponent_red.is_none() {
            common.push(("unter", b"UNTERZAHL".to_vec()));
        }
        let values_of = |pool: Pool| -> Values {
            let man = if pool == Pool::HeadStar {
                star
            } else {
                decisive
            };
            let name = man.and_then(|g| g.scorer.clone()).map(|s| ("s", s));
            name.into_iter().chain(common.iter().cloned()).collect()
        };
        let common_values = self.values.clone();
        let lines = |pool: Pool, text: &str| -> Option<[Vec<u8>; 2]> {
            let own = values_of(pool);
            let values = [&own, &common_values];
            let (first, second) = text.split_once('/')?;
            Some([fill(first, &values)?, fill(second, &values)?])
        };
        let mut left: Vec<(i16, Pool)> =
            stories.iter().filter(|s| s.0).map(|s| (s.1, s.2)).collect();
        if let Some(pool) = season {
            left = vec![(1, pool)];
        }
        while !left.is_empty() {
            let total: i16 = left.iter().map(|s| s.0).sum();
            let mut k = self.rng.random_range(1, total);
            let at = left.iter().position(|s| {
                k -= s.0;
                k <= 0
            });
            let (_, pool) = left.remove(at.unwrap_or(0));
            let fitting: Vec<&'static str> = pool
                .texts()
                .iter()
                .copied()
                .filter(|t| lines(pool, t).is_some_and(|l| l.iter().all(|l| fits(l))))
                .collect();
            if !fitting.is_empty() {
                let text = self.used.draw(self.rng, pool, &fitting);
                if let Some(c) = self.translation {
                    return localized::headline(c, pool, f, fits);
                }
                return lines(pool, text).expect("a fitting headline");
            }
        }
        // Only with club names wider than the page.
        if let Some(c) = self.translation {
            return localized::headline(c, season.unwrap_or(base), f, fits);
        }
        [self.facts.own.clone(), self.facts.opponent.clone()]
    }
}

/// An opponent's remarkable place in the table at kick-off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Top,
    Bottom,
}

/// The opponent's place at kick-off, when the table says something and the place is the first
/// or one of the last two.
fn opponent_place(f: &Facts<'_>) -> Option<Place> {
    f.place?;
    let tier = (0..3).find(|&t| layout().team_ids(t).contains(&f.record.club_b))?;
    match f.record.opponent_0efa {
        0 => Some(Place::Top),
        p if p + 2 >= layout().team_count[tier] => Some(Place::Bottom),
        _ => None,
    }
}

/// The headline and the sentences of a report.
pub struct Report {
    /// The two lines of the headline.
    pub headline: [Vec<u8>; 2],
    /// The body text.
    pub body: Vec<u8>,
    /// What the last match day of the season decided.
    pub outcome: Option<Outcome>,
}

/// Writes the report of manager `m`'s match. `dominance` is the original's match analysis
/// (> 0: the manager's club had more of it), `headline_fits` tells whether a line fits the
/// page's width and `body_fits` whether a body text fits its height. `rng` is the game's
/// generator after the original's newspaper; it only seeds the report's own.
#[allow(clippy::too_many_arguments)]
pub fn write(
    state: &GameState,
    rt: &mut Runtime,
    rng: &Rng,
    m: u8,
    fmt: NumberFormat,
    dominance: i32,
    headline_fits: &dyn Fn(&[u8]) -> bool,
    body_fits: &dyn Fn(&[u8]) -> bool,
) -> Report {
    let mi = usize::from(m);
    // A 0 is a digit in every text.
    let fmt = NumberFormat {
        pad_width: fmt.pad_width.max(1),
        ..fmt
    };
    let mut own_rng = Rng::from_state(rng.state() ^ 0x5bd1_e995);
    let mut used = std::mem::take(&mut rt.report_texts);
    let facts = Facts::new(
        state,
        &rt.news_records[mi],
        &rt.match_log[mi],
        mi,
        fmt,
        dominance,
        &mut own_rng,
    );
    let translation = bmp_i18n::catalog().filter(|c| matches!(c.code(), "en" | "it"));
    let original = bmp_i18n::with_language(None, || {
        let mut w = Writer {
            translation,
            facts: &facts,
            rng: &mut own_rng,
            used: &mut used,
            values: facts.values(),
            sentences: Vec::new(),
        };
        let headline = w.headline(headline_fits);
        w.opening();
        w.goals();
        w.misses();
        w.losses();
        w.aftermath();
        let mut candidates = w.sentences;
        candidates.sort_by_key(|s| -s.weight);
        let mut chosen: Vec<Sentence> = Vec::new();
        let body = |chosen: &[Sentence]| -> Vec<u8> {
            let texts: Vec<&[u8]> = chosen.iter().map(|s| &s.text[..]).collect();
            texts.join(&b' ')
        };
        for sentence in candidates {
            let at = chosen.partition_point(|s| s.order <= sentence.order);
            chosen.insert(at, sentence);
            if !body_fits(&body(&chosen)) {
                chosen.remove(at);
            }
        }
        let body = body(&chosen);
        let outcome = facts.outcome;
        Report {
            headline,
            body,
            outcome,
        }
    });
    rt.report_texts = used;
    original
}

/// The computer clubs of the managers' matches in league tier `tier` and the goals of their
/// players before [`crate::stats::matchday_assign_ai_scorers`].
pub(crate) fn opponent_goals(
    state: &GameState,
    rt: &Runtime,
    tier: usize,
) -> Vec<(usize, Vec<u8>)> {
    (0..usize::from(state.manager_count).min(MANAGER_SLOTS))
        .filter(|&m| {
            rt.manager_plays_now[m] != 0
                && layout().team_ids(tier).contains(&rt.news_records[m].club_b)
        })
        .map(|m| (m, state.players.iter().map(|p| p.counters[0]).collect()))
        .collect()
}

/// Notes the scorers of the managers' opponents: who has more goals than `before`.
pub(crate) fn note_opponent_scorers(
    state: &GameState,
    rt: &mut Runtime,
    before: &[(usize, Vec<u8>)],
) {
    for (m, goals) in before {
        let club = rt.news_records[*m].club_b;
        let scorers = &mut rt.match_log[*m].opponent_scorers;
        for (id, (p, &old)) in state.players.iter().zip(goals).enumerate() {
            if p.team == club {
                let new = p.counters[0].saturating_sub(old);
                scorers.extend(std::iter::repeat_n(id as u8, usize::from(new)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, with_layout};
    use crate::news::{EVENT_GOAL, news_record_match_event};
    use std::collections::HashSet;

    fn set_name(dst: &mut [u8], name: &str) {
        let name = encode_cp437(name);
        dst.fill(0);
        dst[..name.len()].copy_from_slice(&name);
    }

    /// A league match of manager "TRAINER": his club 1 "SG HIER" with the players "SPIELER0"
    /// ("ERSATZ11" and up on the bench) against club 2 "FC DORT" with "GEGNER30" and "GEGNER31".
    fn match_state(home: bool) -> (GameState, Runtime) {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        set_name(&mut s.managers[0].name, "TRAINER");
        s.managers[0].team = 1;
        set_name(&mut s.clubs[1].name, "SG HIER");
        set_name(&mut s.clubs[2].name, "FC DORT");
        for i in 0..16usize {
            let kind = if i < 11 { "SPIELER" } else { "ERSATZ" };
            set_name(&mut s.players[i + 1].name, &format!("{kind}{i}"));
            s.squads[0][i].player_id = i as u8 + 1;
        }
        for id in [30, 31] {
            set_name(&mut s.players[id].name, &format!("GEGNER{id}"));
            s.players[id].team = 2;
        }
        s.team_tables[1].played = [5, 5, 0, 0];
        s.team_tables[1].table_position = 8;
        let mut rt = Runtime::default();
        rt.manager_plays_now[0] = 1;
        let r = &mut rt.news_records[0];
        (r.club_a, r.club_b, r.opponent_0efa) = (1, 2, 9);
        r.spectators = if home { 23_456 } else { 0 };
        rt.match_log[0].starters = (1 << 11) - 1;
        (s, rt)
    }

    /// Plays events `(kind, player, assistant, minute)`.
    fn play(rt: &mut Runtime, events: &[(u8, u8, u8, u8)]) {
        for &(kind, player, assistant, minute) in events {
            news_record_match_event(rt, 0, kind, player, assistant, minute);
        }
    }

    const NOBODY: u8 = 0xfe;

    fn own(player: u8, minute: u8) -> (u8, u8, u8, u8) {
        (EVENT_GOAL, player, NOBODY, minute)
    }

    fn theirs(minute: u8) -> (u8, u8, u8, u8) {
        (EVENT_GOAL, OPPONENT, OPPONENT, minute)
    }

    fn text(bytes: &[u8]) -> String {
        bmp_formats::font::decode_cp437(bytes)
    }

    /// The report with room for about a page (headline lines of 46, a body of 700 letters).
    fn report(s: &GameState, rt: &mut Runtime, seed: u16, dominance: i32) -> (String, String) {
        let r = write(
            s,
            rt,
            &Rng::new(seed),
            0,
            NumberFormat::default(),
            dominance,
            &|l| l.len() <= 46,
            &|b| b.len() <= 700,
        );
        let headline = r.headline.map(|l| text(&l)).join(" / ");
        (headline, text(&r.body))
    }

    /// A random match: events in order of time, at most one a minute.
    fn random_match(rng: &mut Rng, home: bool) -> (GameState, Runtime, i32) {
        let (s, mut rt) = match_state(home);
        let mut balance = 0;
        let strength = rng.random_range(20, 80);
        for minute in 1..=90 {
            if rng.random_range(0, 99) >= 9 {
                continue;
            }
            let is_own = rng.random_range(0, 99) < strength;
            balance += if is_own { 1 } else { -1 };
            let kind = rng.random_range(0, 1) as u8;
            let event = if is_own {
                (
                    kind,
                    rng.random_range(0, 12) as u8,
                    rng.random_range(0, 10) as u8,
                    minute,
                )
            } else {
                (kind, OPPONENT, OPPONENT, minute)
            };
            play(&mut rt, &[event]);
        }
        let log = &mut rt.match_log[0];
        if rng.random_range(0, 4) == 0 {
            let e = PlayerEvent {
                player: 3,
                minute: 63,
            };
            log.red = Some((e, rng.random_range(0, 1) == 0));
        }
        if rng.random_range(0, 4) == 0 {
            log.opponent_red = Some(70);
        }
        if rng.random_range(0, 4) == 0 {
            log.injuries.push(PlayerEvent {
                player: 5,
                minute: 33,
            });
        }
        for _ in 0..rt.news_records[0].goals_opp {
            if rng.random_range(0, 2) != 0 {
                log.opponent_scorers.push(30 + rng.random_range(0, 1) as u8);
            }
        }
        let r = &mut rt.news_records[0];
        r.n_yellow = rng.random_range(0, 6) as u8;
        r.hero = rng.random_range(0, 3) as u8;
        r.loser = rng.random_range(0, 3) as u8;
        (s, rt, (balance / 2).clamp(-2, 2))
    }

    #[test]
    fn the_texts_are_three_times_the_originals() {
        let count = |head: bool| -> usize {
            Pool::ALL
                .iter()
                .filter(|p| format!("{p:?}").starts_with("Head") == head)
                .map(|p| p.texts().len())
                .sum()
        };
        // The original has 110 sentences and 69 headlines.
        assert!(count(false) >= 3 * 110, "{}", count(false));
        assert!(count(true) >= 3 * 69, "{}", count(true));
        let all: Vec<&str> = Pool::ALL.iter().flat_map(|p| p.texts()).copied().collect();
        let different: HashSet<&str> = all.iter().copied().collect();
        assert_eq!(all.len(), different.len(), "a text occurs twice");
    }

    /// Every text has only known placeholders and letters of the game's fonts, a headline two
    /// lines and a sentence an end.
    #[test]
    fn the_texts_are_well_formed() {
        const NAMES: &str = "a b gb spiel heim we We wed weg they They theyd theyg f hf hr e r \
            hz ch s v x m mm later list when k unter ueber t n p y liga oben unten pkt tag";
        let names: Vec<&str> = NAMES.split_whitespace().collect();
        for pool in Pool::ALL {
            for text in pool.texts() {
                for part in text.split('{').skip(1) {
                    let (name, _) = part.split_once('}').expect(text);
                    assert!(names.contains(&name), "{text}");
                }
                assert!(!encode_cp437(text).contains(&0x7f), "{text}");
                assert!(!text.contains("  ") && text.trim() == *text, "{text}");
                if format!("{pool:?}").starts_with("Head") {
                    assert_eq!(text.matches('/').count(), 1, "{text}");
                } else {
                    let end = text.trim_end_matches('\'');
                    assert!(end.ends_with(['.', '!', '?']), "{text}");
                    assert_eq!(text.matches('\'').count() % 2, 0, "{text}");
                }
            }
        }
    }

    /// A pool the report always needs has a text without any name but the clubs'.
    #[test]
    fn every_goal_can_be_told_without_names() {
        with_layout(&MOD2026, || {
            for home in [true, false] {
                let (s, mut rt) = match_state(home);
                // The own goals have no scorer, the opponent's nobody credited.
                let events = [
                    own(NOBODY, 5),
                    theirs(8),
                    own(NOBODY, 20),
                    own(NOBODY, 22),
                    theirs(30),
                    theirs(88),
                ];
                play(&mut rt, &events);
                for seed in 0..200 {
                    let body = report(&s, &mut rt, seed, 0).1;
                    for score in [[1, 0], [1, 1], [2, 1], [3, 1], [3, 2], [3, 3]] {
                        // "mit 2:1 in Führung" names the leader's goals first.
                        let texts = [score, [score[1], score[0]]];
                        let told = texts.map(|[a, b]| body.contains(&format!("{a}:{b}")));
                        assert!(told.contains(&true), "{score:?} in {body}");
                    }
                }
            }
        });
    }

    #[test]
    fn the_goals_come_in_order_with_minutes_and_names() {
        with_layout(&MOD2026, || {
            let (s, mut rt) = match_state(true);
            play(&mut rt, &[theirs(12), own(4, 40), own(12, 71)]);
            rt.match_log[0].opponent_scorers = vec![31];
            for seed in 0..200 {
                let (headline, body) = report(&s, &mut rt, seed, 1);
                assert!(headline.contains("SG HIER") || headline.contains("FC DORT"));
                let at = |what: &str| body.find(what).unwrap_or_else(|| panic!("{what}: {body}"));
                let order = [at("12."), at("40."), at("71.")];
                assert!(order.is_sorted(), "{body}");
                assert!(body.contains("1:1") && body.contains("2:1"), "{body}");
                assert!(
                    body.contains("SPIELER4") && body.contains("ERSATZ12"),
                    "{body}"
                );
            }
        });
    }

    /// In an away match the running score is the board's and the result the manager's.
    #[test]
    fn scores_of_an_away_match() {
        with_layout(&MOD2026, || {
            let (s, mut rt) = match_state(false);
            play(&mut rt, &[own(4, 60)]);
            for seed in 0..200 {
                let (headline, body) = report(&s, &mut rt, seed, 1);
                assert!(!headline.contains("0:1"), "{headline}");
                assert!(
                    !body.contains("0:1 IN F") && !body.contains("0:1 VORN"),
                    "{body}"
                );
                assert!(!body.contains("ZUSCHAUER"), "{body}");
            }
        });
    }

    #[test]
    fn translations_preserve_editorial_history_and_page_limits() {
        with_layout(&MOD2026, || {
            for (lang, po) in [
                ("en", include_str!("../../../translations/en.po")),
                ("it", include_str!("../../../translations/it.po")),
            ] {
                let cat = Box::leak(Box::new(bmp_i18n::Catalog::from_po(lang, &[po]).unwrap()));
                let mut rng = Rng::new(29);
                for k in 0..300u16 {
                    let (s, mut rt, dominance) = random_match(&mut rng, k % 2 == 0);
                    let mut before = rt.report_texts.clone();
                    report(&s, &mut rt, k, dominance);
                    std::mem::swap(&mut rt.report_texts, &mut before);
                    let r = bmp_i18n::with_language(Some(cat), || {
                        write(
                            &s,
                            &mut rt,
                            &Rng::new(k),
                            0,
                            NumberFormat::default(),
                            dominance,
                            &|l| l.len() <= 46,
                            &|b| b.len() <= 700,
                        )
                    });
                    assert_eq!(before, rt.report_texts);
                    assert!(r.headline.iter().all(|l| !l.is_empty() && l.len() <= 46));
                    assert!(!r.body.is_empty() && r.body.len() <= 700);
                    assert!(!r.body.iter().any(|b| matches!(*b, b'{' | b'}' | 127)));
                }
            }
        });
    }

    /// Random matches: the page is filled and not overfilled, no text twice in a report, and
    /// the texts of one report do not come back in the next.
    #[test]
    fn many_random_matches() {
        with_layout(&MOD2026, || {
            let mut rng = Rng::new(5);
            let mut used = UsedTexts::default();
            let mut headlines = HashSet::new();
            let mut missing = 0;
            for k in 0..3000u16 {
                let (s, mut rt, dominance) = random_match(&mut rng, k % 2 == 0);
                rt.report_texts = used;
                let before = (s.clone(), rt.news_records.clone());
                let (headline, body) = report(&s, &mut rt, k, dominance);
                assert_eq!((&s, &rt.news_records), (&before.0, &before.1));
                for t in [&headline, &body] {
                    assert!(!t.contains(['{', '}', '_', 'ß']), "{t}");
                    assert_eq!(*t, t.to_uppercase());
                }
                assert!(body.len() > 350, "{body}");
                let end = &body[body.len() - 2..];
                assert!(end.ends_with(['.', '\'', '!', '?']), "{body}");
                let r = &rt.news_records[0];
                let goals = r.goals_own + r.goals_opp;
                let last = if k % 2 == 0 {
                    format!("{}:{}", r.goals_own, r.goals_opp)
                } else {
                    format!("{}:{}", r.goals_opp, r.goals_own)
                };
                missing += u32::from(goals > 0 && !body.contains(&last));
                headlines.insert(headline);
                used = rt.report_texts;
            }
            // Only a match with very many goals may lose one to the page's end.
            assert!(missing < 15, "{missing}");
            assert!(headlines.len() > 400, "{}", headlines.len());
        });
    }

    #[test]
    fn a_text_only_comes_back_after_the_others() {
        let mut used = UsedTexts::default();
        let mut rng = Rng::new(1);
        let pool = Pool::HalfNil;
        let n = pool.texts().len();
        let drawn: Vec<&str> = (0..4 * n)
            .map(|_| used.draw(&mut rng, pool, pool.texts()))
            .collect();
        for pair in drawn.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
        let first: HashSet<&&str> = drawn[..n].iter().collect();
        assert_eq!(first.len(), n);
    }

    /// PRD R51: on the last match day the headline and the first sentence tell what the season
    /// has brought, whatever the result, and the headlines differ from season to season.
    #[test]
    fn the_last_match_day_leads_with_the_season() {
        with_layout(&MOD2026, || {
            let of_place = |place: usize| {
                let (mut s, rt) = match_state(true);
                for (i, club) in layout().team_ids(0).enumerate() {
                    s.league_teams[0][i] = club;
                }
                s.league_teams[0].swap(1, place);
                s.competition_rounds[0] = 34;
                s.team_tables[1].table_position = place as u8;
                s.team_tables[1].points = [40, 31, 0, 0];
                (s, rt)
            };
            for (place, words) in [
                (
                    0,
                    &["MEISTER", "TITEL", "SCHALE", "GANZ DEUTSCHLAND", "NUMMER 1"][..],
                ),
                (3, &["CHAMPIONS LEAGUE", "KÖNIGSKLASSE", "EUROPAS"][..]),
                (5, &["EUROP"][..]),
                (6, &["EUROP", "CONFERENCE LEAGUE"][..]),
                (15, &["RELEGATION"][..]),
                (17, &["STEIGT AB", "ABSTIEG", "ABGESTIEGEN"][..]),
            ] {
                let mut headlines = HashSet::new();
                let (s, mut rt) = of_place(place);
                for (k, events) in [vec![own(4, 40)], vec![theirs(12)], vec![]]
                    .iter()
                    .cycle()
                    .take(30)
                    .enumerate()
                {
                    rt.news_records[0].n_goals = 0;
                    (rt.news_records[0].goals_own, rt.news_records[0].goals_opp) = (0, 0);
                    play(&mut rt, events);
                    let (headline, body) = report(&s, &mut rt, k as u16, 0);
                    assert!(words.iter().any(|w| headline.contains(w)), "{headline}");
                    assert!(body.contains("TRAINER"), "{body}");
                    assert!(
                        body.contains("SAISON") || body.contains("34") || body.contains("SG HIER")
                    );
                    assert!(!body.contains("TABELLENFÜHRER NACH"), "{body}");
                    headlines.insert(headline);
                }
                assert!(headlines.len() >= 6, "{place}: {headlines:?}");
            }
        });
    }

    #[test]
    fn superior_numbers_need_a_complete_side() {
        with_layout(&MOD2026, || {
            let (s, mut rt) = match_state(true);
            play(&mut rt, &[own(4, 60)]);
            let e = PlayerEvent {
                player: 3,
                minute: 70,
            };
            rt.match_log[0].red = Some((e, false));
            rt.match_log[0].opponent_red = Some(65);
            for seed in 0..100 {
                let (headline, body) = report(&s, &mut rt, seed, 0);
                assert!(!headline.contains("UNTERZAHL") && !body.contains("UNTERZAHL"));
                assert!(body.contains("SPIELER3"), "{body}");
            }
        });
    }

    #[test]
    fn the_opponents_scorers_are_those_of_the_statistics() {
        with_layout(&MOD2026, || {
            let (mut s, mut rt) = match_state(true);
            let before = opponent_goals(&s, &rt, 0);
            assert_eq!(before.len(), 1);
            s.players[30].counters[0] += 2;
            s.players[5].counters[0] += 1;
            note_opponent_scorers(&s, &mut rt, &before);
            assert_eq!(rt.match_log[0].opponent_scorers, [30, 30]);
            assert!(opponent_goals(&s, &rt, 1).is_empty());
        });
    }
}

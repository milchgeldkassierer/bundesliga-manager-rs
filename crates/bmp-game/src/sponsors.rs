//! MOD2026: modern advertising contracts (`docs/mod2026/PRD.md` R8,
//! `docs/mod2026/CHANGES.md` "Advertising contracts").
//!
//! Not part of the original program. With the mod switch on, the advertisers rate the club by a
//! *brand value* (the stadium without the original's drop at 50, the table position and the
//! advertising expenses) instead of the stadium alone, pay a fixed amount plus success bonuses, adjust
//! their contracts on promotion and relegation, offer to extend an expiring contract and can be
//! haggled with; a mail tells a manager of new offers for his free slots (PRD R39). Without
//! the switch none of this runs and the game is v1.0.0's.
//!
//! The changes keep the save format: every value lives in the original's fields (the fans
//! `Manager::fans`, the contract countdowns `far_0000` / `far_4b9a`, the monthly amounts
//! `manager_contracts`, the offers `far_002e` / `far_2ec2`). The game's random numbers stay
//! v1.0.0's: the offer generator still draws the original's offers from the game's generator
//! and draws the mod's from a copy of it, and the monthly fan growth makes the original's
//! draws. Only haggling draws one more number from the session's generator; the mail about
//! new offers draws its date from a copy of the game's generator.

use crate::finance::message_queue_add;
use crate::league_layout::layout;
use crate::mod2026::currency;
use crate::news::{NO_FREE_SLOT, team_slot_free_index};
use crate::rng::{NumberFormat, Rng, format_long_thousands, ldiv, lmul};
use crate::runtime::Runtime;
use crate::state::{GameState, OFFERS_PER_KIND};
use crate::stats::stadium_attraction;

/// Most points the table position adds or takes (the leader +5, the last club -5).
pub const TABLE_POINTS: i32 = 5;
/// Most points the advertising expenses add.
pub const ADVERTISING_POINTS: i32 = 5;
/// Advertising expenses per month that add one point (at most [`ADVERTISING_POINTS`]).
const ADVERTISING_PER_POINT: i32 = 10_000;
/// League games a club must have played before its table position counts; before that (and in
/// the summer break) the table adds nothing.
const TABLE_MIN_GAMES: u8 = 4;
/// Fans above this get the original's stadium bonus (`km > 29`).
const STADIUM_BONUS_FANS: u16 = 29;

/// The offers pay this share (percent) of the original's formula as a fixed amount; the rest
/// comes back as the success bonuses of [`season_bonus_months`]. Calibrated against the
/// original's expected income (`docs/mod2026/CHANGES.md`, "Advertising contracts").
pub const FIXED_SHARE: i32 = 95;

/// Advertising expenses per month that add one fan to the original's monthly growth draw.
const ADVERTISING_PER_FAN: i32 = 10_000;

/// Raise (percent) of the running contracts on promotion.
pub const PROMOTION_RAISE: i32 = 20;
/// Cut (percent) of the running contracts on relegation.
pub const RELEGATION_CUT: i32 = 25;

/// Length in years of an extension offer.
pub const RENEWAL_YEARS: u8 = 2;
/// Loyalty raise (percent) of an extension offer.
pub const RENEWAL_RAISE: i32 = 10;

/// The current manager's brand value and its parts. The total takes the place of the
/// original's stadium attraction in the offer generator; the fans keep the original's factor
/// on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandValue {
    /// The stadium attraction with the original's bonus for clubs with more than 29 fans,
    /// smoothed ([`stadium_points`]), 0..=100.
    pub stadium: i32,
    /// The table position, -[`TABLE_POINTS`]..=[`TABLE_POINTS`].
    pub table: i32,
    /// The advertising expenses, 0..=[`ADVERTISING_POINTS`].
    pub advertising: i32,
    /// The fans (shown; they act through the original's fan factor).
    pub fans: u16,
}

impl BrandValue {
    /// The brand value, 0..=100.
    pub fn total(&self) -> i32 {
        (self.stadium + self.table + self.advertising).clamp(0, 100)
    }
}

/// The stadium part of the brand value. The original adds 20 to an attraction below 50 when
/// the club has more than 29 fans, so that an attraction of 49 gives 69 and 50 gives 50; the
/// mod keeps the bonus up to 30 and lets it fade out by 70, so that every stadium expansion
/// pays.
pub fn stadium_points(attraction: i32, fans: u16) -> i32 {
    if fans <= STADIUM_BONUS_FANS {
        attraction
    } else if attraction <= 30 {
        attraction + 20
    } else if attraction < 70 {
        attraction + (70 - attraction) / 2
    } else {
        attraction
    }
}

/// The brand value of the current manager's club: the stadium, the table position (once
/// enough games are played) and the advertising expenses.
pub fn brand_value(state: &GameState) -> BrandValue {
    let Some(m) = state.current() else {
        return BrandValue {
            stadium: 0,
            table: 0,
            advertising: 0,
            fans: 0,
        };
    };
    let stadium = stadium_points(stadium_attraction(state).clamp(0, 100), m.fans);
    let table = table_points(state, m.team, m.league);
    let expenses = state
        .current_index()
        .map_or(0, |i| state.manager_contracts[i][8]);
    let advertising = (expenses / ADVERTISING_PER_POINT).clamp(0, ADVERTISING_POINTS);
    BrandValue {
        stadium,
        table,
        advertising,
        fans: m.fans,
    }
}

/// The table part of the brand value: +[`TABLE_POINTS`] for the leader down to
/// -[`TABLE_POINTS`] for the last club of the tier (rounded), 0 while fewer than
/// [`TABLE_MIN_GAMES`] games are played.
fn table_points(state: &GameState, team: u8, tier: u8) -> i32 {
    let Some(t) = state.team_tables.get(usize::from(team)) else {
        return 0;
    };
    let played = t.played[0].wrapping_add(t.played[1]);
    let count = layout()
        .team_count
        .get(usize::from(tier))
        .map_or(0, |&c| i32::from(c));
    if played < TABLE_MIN_GAMES || count < 2 {
        return 0;
    }
    let pos = i32::from(t.table_position).min(count - 1);
    let num = (count - 1 - 2 * pos) * TABLE_POINTS;
    let den = count - 1;
    // Rounded to the nearest point, halves away from zero.
    (2 * num + num.signum() * den) / (2 * den)
}

/// The range of the base amount draw of offer `i` (the original's `rand(q*11 + 58,
/// q*12 + 62)` with `q = base / 5 + 2i`): the mod keeps `q` in tenths, so the amount grows
/// smoothly with `base` instead of in steps of 5.
pub fn base_amount_range(base: i32, i: i16) -> (i16, i16) {
    let q10 = base * 2 + 20 * i32::from(i);
    let lo = q10 * 11 / 10 + 58;
    let hi = q10 * 12 / 10 + 62;
    (lo as i16, hi as i16)
}

/// The fixed share of an offer amount ([`FIXED_SHARE`]).
pub fn fixed_share(amount: i32) -> i32 {
    ldiv(lmul(amount, FIXED_SHARE), 100)
}

/// The fans a successful monthly growth draw adds: the original's `rand(1, 3)` (`draw`) plus
/// one per [`ADVERTISING_PER_FAN`] of advertising expenses.
pub fn fan_gain(draw: i16, expenses: i32) -> u16 {
    let extra = (expenses / ADVERTISING_PER_FAN).clamp(0, 5);
    (i32::from(draw) + extra) as u16
}

/// An advertising slot: the shirt or one of the six boards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The shirt sponsor (`manager_contracts[m][0]`, `far_0000[2m]`).
    Shirt,
    /// Board `0..6` (`manager_contracts[m][1 + i]`, `far_4b9a[2(6m + i)]`).
    Board(u8),
}

impl Slot {
    /// All seven slots, shirt first.
    pub const ALL: [Slot; 7] = [
        Slot::Shirt,
        Slot::Board(0),
        Slot::Board(1),
        Slot::Board(2),
        Slot::Board(3),
        Slot::Board(4),
        Slot::Board(5),
    ];

    /// Index of the countdown byte (the logo byte follows) in `far_0000` (shirt) or
    /// `far_4b9a` (board) for manager `m`.
    fn countdown_index(self, m: usize) -> usize {
        match self {
            Slot::Shirt => 2 * m,
            Slot::Board(i) => 2 * (6 * m + usize::from(i)),
        }
    }

    /// Index into `manager_contracts[m]`.
    fn amount_index(self) -> usize {
        match self {
            Slot::Shirt => 0,
            Slot::Board(i) => 1 + usize::from(i),
        }
    }

    /// Months left of manager `m`'s contract in this slot (0 = free).
    pub fn months_left(self, state: &GameState, m: usize) -> u8 {
        let k = self.countdown_index(m);
        match self {
            Slot::Shirt => state.far_0000[k],
            Slot::Board(_) => state.far_4b9a[k],
        }
    }

    fn set_months_left(self, state: &mut GameState, m: usize, months: u8) {
        let k = self.countdown_index(m);
        match self {
            Slot::Shirt => state.far_0000[k] = months,
            Slot::Board(_) => state.far_4b9a[k] = months,
        }
    }

    /// The monthly amount of manager `m`'s contract in this slot.
    pub fn amount(self, state: &GameState, m: usize) -> i32 {
        state.manager_contracts[m][self.amount_index()]
    }

    fn set_amount(self, state: &mut GameState, m: usize, amount: i32) {
        state.manager_contracts[m][self.amount_index()] = amount;
    }
}

/// The extension a partner offers when the contract in `slot` runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenewalOffer {
    /// The slot.
    pub slot: Slot,
    /// The new length in years.
    pub years: u8,
    /// The new monthly amount.
    pub amount: i32,
}

/// The extension offer for a contract of `amount` per month that just ran out:
/// [`RENEWAL_YEARS`] years at [`RENEWAL_RAISE`] percent more. No random draw.
pub fn renewal_offer(slot: Slot, amount: i32) -> RenewalOffer {
    RenewalOffer {
        slot,
        years: RENEWAL_YEARS,
        amount: ldiv(lmul(amount, 100 + RENEWAL_RAISE), 100),
    }
}

/// The answer to an extension offer of manager `m`: accepted, the slot runs the new contract;
/// declined, the old partner pays a tenth from now on, as when a contract ends in the
/// original.
pub fn resolve_renewal(state: &mut GameState, m: usize, offer: &RenewalOffer, accepted: bool) {
    if accepted {
        offer
            .slot
            .set_months_left(state, m, offer.years.wrapping_mul(12));
        offer.slot.set_amount(state, m, offer.amount);
    } else {
        let a = offer.slot.amount(state, m);
        offer.slot.set_amount(state, m, ldiv(a, 10));
    }
}

/// The monthly amounts of manager `m`'s running contracts (shirt and boards).
pub fn running_contracts_sum(state: &GameState, m: usize) -> i32 {
    Slot::ALL
        .iter()
        .filter(|s| s.months_left(state, m) != 0)
        .fold(0i32, |acc, s| acc.wrapping_add(s.amount(state, m)))
}

/// Scales every running contract of manager `m` by `percent` (the free slots keep their
/// amount).
pub fn scale_running_contracts(state: &mut GameState, m: usize, percent: i32) {
    for s in Slot::ALL {
        if s.months_left(state, m) != 0 {
            let a = s.amount(state, m);
            s.set_amount(state, m, ldiv(lmul(a, percent), 100));
        }
    }
}

/// MOD2026 (PRD R40): after a promotion the partners of manager `m` allow him to cancel: every
/// running contract becomes free and goes on paying its amount until the manager signs a new
/// one for its slot, as in the original. Returns whether a contract was running.
pub fn release_contracts(state: &mut GameState, m: usize) -> bool {
    let mut released = false;
    for s in Slot::ALL {
        if s.months_left(state, m) != 0 {
            s.set_months_left(state, m, 0);
            released = true;
        }
    }
    released
}

/// How the season went, for the success bonuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeasonSuccess {
    /// Rank in the tier the season was played in, 1-based.
    pub rank: i32,
    /// The tier the season was played in.
    pub tier: u8,
    /// Promoted.
    pub promoted: bool,
    /// Qualified for a European cup.
    pub european_cup: bool,
}

/// The success bonus in monthly payments of the running contracts: the title of the
/// Bundesliga 2, of a lower tier 1, a promotion 1 and a European cup place 1 (they add up).
pub fn season_bonus_months(success: &SeasonSuccess) -> i32 {
    let mut months = 0;
    if success.rank == 1 {
        months += if success.tier == 0 { 2 } else { 1 };
    }
    if success.promoted {
        months += 1;
    }
    if success.european_cup {
        months += 1;
    }
    months
}

/// The outcome of asking an advertiser for more money ([`haggle_round`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haggle {
    /// The advertiser's offer now stands this many percent above the first one.
    Raise(i32),
    /// The advertiser walks away; the offer is gone until the next offers.
    WalkAway,
}

/// The range of the draw of [`haggle_round`].
pub const HAGGLE_RANGE: (i16, i16) = (0, 99);

/// How often an advertiser can be asked for more money before signing.
pub const HAGGLE_ROUNDS: usize = 3;

/// What every round an advertiser gives in adds, in percent of the first offer.
const HAGGLE_STEP: i32 = 4;

/// The chance in percent that the advertiser walks away in each round.
const HAGGLE_WALK_AWAY: [i16; HAGGLE_ROUNDS] = [30, 50, 70];

/// The advertiser's answer to "more money" in `round` (0..[`HAGGLE_ROUNDS`]), from one draw in
/// [`HAGGLE_RANGE`]: the offer rises by [`HAGGLE_STEP`] percent of the first offer (4, 8 and
/// 12 percent after the three rounds), or the advertiser walks away, with a chance of 30, 50
/// and 70 percent. Asking once keeps the offer in 70 of 100 cases, twice in 35, three times
/// in 10 to 11.
pub fn haggle_round(round: usize, draw: i16) -> Haggle {
    let round = round.min(HAGGLE_ROUNDS - 1);
    if draw < HAGGLE_WALK_AWAY[round] {
        Haggle::WalkAway
    } else {
        Haggle::Raise(HAGGLE_STEP * (round as i32 + 1))
    }
}

/// The kinds of advertising offers: 0 the shirt, 1 the boards (ten offers each per manager).
pub const OFFER_KINDS: usize = 2;

/// The amount of manager `m`'s offer `i` of `kind` (`far_002e`; 0 = no interest, used up or
/// gone).
fn offer_amount(state: &GameState, m: usize, kind: usize, i: usize) -> i32 {
    let o = 4 * ((2 * m + kind) * OFFERS_PER_KIND + i);
    state
        .far_002e
        .get(o..o + 4)
        .map_or(0, |b| i32::from_le_bytes(b.try_into().expect("4 bytes")))
}

/// MOD2026 (PRD R39): a manager's free advertising slots and the offers on the table for
/// them, per offer kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenOffers {
    /// The free slots of the kind (the shirt: 0 or 1, the boards: 0..=6).
    pub free: [u8; OFFER_KINDS],
    /// The highest offer of the kind that pays more than a free slot of it pays now (a slot
    /// whose contract ended keeps paying a tenth); 0 without a free slot or such an offer.
    pub best: [i32; OFFER_KINDS],
}

/// MOD2026 (PRD R39): manager `m`'s free slots and the best offers for them.
pub fn open_offers(state: &GameState, m: usize) -> OpenOffers {
    let mut open = OpenOffers::default();
    for (kind, slots) in [&Slot::ALL[..1], &Slot::ALL[1..]].into_iter().enumerate() {
        let free = slots.iter().filter(|s| s.months_left(state, m) == 0);
        open.free[kind] = free.clone().count() as u8;
        let Some(pays) = free.map(|s| s.amount(state, m)).min() else {
            continue;
        };
        let best = (0..OFFERS_PER_KIND)
            .map(|i| offer_amount(state, m, kind, i))
            .max()
            .unwrap_or(0);
        if best > pays.max(0) {
            open.best[kind] = best;
        }
    }
    open
}

/// MOD2026 (PRD R39): what a manager already knows about the offers for his free slots, so
/// that the mail about new offers ([`new_offers_mail`]) comes when there is news and not
/// with every new round of offers. Not saved: after loading a game it starts empty, and the
/// next round of offers for a free slot is news once more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OfferNotice {
    /// Per offer kind: the free slots the manager has had a mail about.
    pub told: [u8; OFFER_KINDS],
    /// Per offer kind: the best offer ([`OpenOffers::best`]) the manager has had on the
    /// table since a slot of the kind is free.
    pub best_seen: [i32; OFFER_KINDS],
}

/// MOD2026 (PRD R39): new offers for a slot the manager leaves free are news when the best
/// of them is more than this many percent above every offer he has let pass.
pub const BETTER_OFFER_PERCENT: i32 = 10;

impl OfferNotice {
    /// The offers were drawn anew: `before` and `after` are the manager's [`open_offers`]
    /// around the draw. Returns whether the new offers are news for the manager, and takes
    /// note of them. A kind with a free slot and an offer for it is news
    ///
    /// * the first time (more slots of it are free than the manager had a mail about; also
    ///   after [`OfferNotice::partner_walked_away`]),
    /// * when no offer was left on the table before (all signed, gone or without interest),
    ///   so that the manager could not have filled the slot,
    /// * or when the new best offer is more than [`BETTER_OFFER_PERCENT`] percent above every
    ///   offer the manager has let pass.
    ///
    /// A manager who leaves a slot empty on purpose therefore gets one mail and then only
    /// hears of clearly better offers.
    pub fn offers_redrawn(&mut self, before: &OpenOffers, after: &OpenOffers) -> bool {
        let mut news = false;
        for k in 0..OFFER_KINDS {
            self.told[k] = self.told[k].min(after.free[k]);
            if after.free[k] == 0 {
                self.best_seen[k] = 0;
                continue;
            }
            let seen = self.best_seen[k].max(before.best[k]);
            let better = i64::from(after.best[k]) * 100
                > i64::from(seen) * i64::from(100 + BETTER_OFFER_PERCENT);
            if after.best[k] > 0 && (after.free[k] > self.told[k] || before.best[k] == 0 || better)
            {
                news = true;
            }
            self.best_seen[k] = seen.max(after.best[k]);
        }
        if news {
            // The mail lists every kind with an offer.
            for k in 0..OFFER_KINDS {
                if after.best[k] > 0 {
                    self.told[k] = after.free[k];
                }
            }
        }
        news
    }

    /// A partner walked away in the haggle for an offer of `kind` (0 shirt, 1 boards): the
    /// manager wants a contract, so the next offers for the kind are news.
    pub fn partner_walked_away(&mut self, kind: usize) {
        if let Some(told) = self.told.get_mut(kind) {
            *told = 0;
        }
    }
}

/// MOD2026 (PRD R39): the first line of the mail about new offers.
pub const NEW_OFFERS_HEAD: &[u8] = b"Es gibt neue Werbeangebote:";
/// MOD2026 (PRD R39): the mail's line of the shirt, before the amount.
const NEW_OFFERS_SHIRT: &[u8] = b"Trikot frei: bis ";
/// MOD2026 (PRD R39): the mail's line of the boards after their number, for one board and
/// for several, before the amount.
const NEW_OFFERS_BOARDS: [&[u8]; 2] = [b" Bande frei: bis ", b" Banden frei: bis "];

/// MOD2026 (PRD R39): the three lines of the mail about new offers: the head line, then one
/// line per kind with a free slot and an offer for it ("Trikot frei: bis `<amount>`",
/// "`<n>` Banden frei: bis `<amount>`", the amounts in euros).
pub fn new_offers_mail_lines(open: &OpenOffers) -> [Vec<u8>; 3] {
    let fmt = NumberFormat {
        pad_width: 1,
        ..Default::default()
    };
    let amount = |v: i32| [format_long_thousands(v, fmt), currency(true).to_vec()].concat();
    let mut lines = [NEW_OFFERS_HEAD.to_vec(), Vec::new(), Vec::new()];
    let mut next = 1;
    if open.best[0] > 0 {
        lines[next] = [NEW_OFFERS_SHIRT, &amount(open.best[0])].concat();
        next += 1;
    }
    if open.best[1] > 0 {
        let count = format_long_thousands(i32::from(open.free[1]), fmt);
        let label = NEW_OFFERS_BOARDS[usize::from(open.free[1] > 1)];
        lines[next] = [&count[..], label, &amount(open.best[1])].concat();
    }
    lines
}

/// The rows of [`GameState::team_slots`] the mail about new offers may take a slot of: the
/// row of the finished stadium constructions first.
const NEW_OFFERS_MAIL_ROWS: [u8; 3] = [1, 2, 0];

/// MOD2026 (PRD R39): after the current manager's offers were drawn anew (`before`: his
/// [`open_offers`] before the draw), a mail tells him when he has free slots and the new
/// offers for them are news ([`OfferNotice::offers_redrawn`]). The mail goes to his inbox
/// like the original's mail about a finished stadium construction ([`message_queue_add`]:
/// the office opens the inbox at his next turn, and the mail is deleted after three
/// half-weeks). Returns whether it was posted.
///
/// Nothing else changes: the date of the mail is drawn from a copy of `rng`, the number
/// format is the mail's own and [`GameState::saved_manager`] is restored, so the game goes
/// on exactly as without the mail. Without a free message slot there is no mail and no
/// note is taken.
pub fn new_offers_mail(
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &Rng,
    before: &OpenOffers,
) -> bool {
    let Some(m) = state.current_index() else {
        return false;
    };
    let Some(mut noted) = rt.offer_notices.get(m).copied() else {
        return false;
    };
    let after = open_offers(state, m);
    if !noted.offers_redrawn(before, &after) {
        rt.offer_notices[m] = noted;
        return false;
    }
    let Some(row) = NEW_OFFERS_MAIL_ROWS
        .into_iter()
        .find(|&row| team_slot_free_index(state, row) != NO_FREE_SLOT)
    else {
        return false;
    };
    let lines = new_offers_mail_lines(&after);
    let saved = state.saved_manager;
    let mut date_rng = *rng;
    let mut fmt = NumberFormat {
        pad_width: 1,
        ..Default::default()
    };
    let lines = [&lines[0][..], &lines[1][..], &lines[2][..]];
    message_queue_add(state, &mut date_rng, &mut fmt, lines, row, 0);
    state.saved_manager = saved;
    rt.offer_notices[m] = noted;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_layout::{MOD2026, set_layout};

    fn state() -> Box<GameState> {
        set_layout(&MOD2026);
        let mut s = Box::new(GameState::zeroed());
        s.manager_count = 1;
        s.current_manager = 0;
        s.managers[0].team = 5;
        s.managers[0].league = 0;
        s
    }

    #[test]
    fn brand_value_adds_its_parts() {
        let mut s = state();
        // 12 000 standing places, comfort and condition 4: attraction 24.
        s.managers[0].stadium[1][0] = 12_000;
        s.managers[0].stadium[5][0] = 4;
        s.managers[0].stadium[6][0] = 4;
        s.managers[0].fans = 61;
        s.manager_contracts[0][8] = 25_000;
        let b = brand_value(&s);
        assert_eq!(
            b,
            BrandValue {
                stadium: 44,
                table: 0,
                advertising: 2,
                fans: 61,
            }
        );
        assert_eq!(b.total(), 46);
        // Without the fans the original's bonus is gone.
        s.managers[0].fans = 29;
        assert_eq!(brand_value(&s).stadium, 24);
    }

    #[test]
    fn the_stadium_bonus_fades_out_without_a_drop() {
        let points: Vec<_> = (0..=100).map(|a| stadium_points(a, 50)).collect();
        assert!(points.windows(2).all(|w| w[0] <= w[1]), "{points:?}");
        assert_eq!(stadium_points(30, 50), 50);
        assert_eq!(stadium_points(49, 50), 59);
        assert_eq!(stadium_points(50, 50), 60);
        assert_eq!(stadium_points(70, 50), 70);
        assert_eq!(stadium_points(49, 10), 49);
    }

    #[test]
    fn the_table_counts_after_four_games() {
        let mut s = state();
        s.team_tables[5].played = [2, 2, 0, 0];
        let table = |s: &mut GameState, pos| {
            s.team_tables[5].table_position = pos;
            brand_value(s).table
        };
        assert_eq!(table(&mut s, 0), TABLE_POINTS);
        assert_eq!(table(&mut s, 17), -TABLE_POINTS);
        assert_eq!(table(&mut s, 8), 0);
        assert_eq!(table(&mut s, 9), 0);
        assert_eq!(table(&mut s, 3), 3);
        assert_eq!(table(&mut s, 14), -3);
        s.team_tables[5].played = [2, 1, 0, 0];
        assert_eq!(table(&mut s, 0), 0);
    }

    #[test]
    fn brand_value_stays_within_0_and_100() {
        let mut s = state();
        for (k, v) in [(0, 80_000), (3, 3), (4, 3), (5, 6), (6, 6)] {
            s.managers[0].stadium[k][0] = v;
        }
        s.managers[0].fans = 200;
        s.manager_contracts[0][8] = 1_000_000;
        s.team_tables[5].played = [10, 10, 0, 0];
        assert_eq!(brand_value(&s).total(), 100);
        let mut s = state();
        s.team_tables[5].played = [10, 10, 0, 0];
        s.team_tables[5].table_position = 17;
        assert_eq!(brand_value(&s).total(), 0);
    }

    #[test]
    fn base_amount_grows_without_steps() {
        // The original's q = base / 5 + 2i stays at 14 from base 70 to 74; the mod's rises.
        let ranges: Vec<_> = (70..75).map(|b| base_amount_range(b, 0)).collect();
        assert!(ranges.windows(2).all(|w| w[0].0 < w[1].0));
        // At a multiple of 5 the mod's range is the original's.
        assert_eq!(base_amount_range(70, 1), (16 * 11 + 58, 16 * 12 + 62));
    }

    #[test]
    fn advertising_adds_fans() {
        assert_eq!(fan_gain(2, 2500), 2);
        assert_eq!(fan_gain(2, 10_000), 3);
        assert_eq!(fan_gain(1, 50_000), 6);
    }

    #[test]
    fn renewal_accepted_or_declined() {
        let mut s = state();
        s.manager_contracts[0][3] = 50_000;
        let offer = renewal_offer(Slot::Board(2), 50_000);
        assert_eq!(offer.amount, 55_000);
        let mut declined = s.clone();
        resolve_renewal(&mut s, 0, &offer, true);
        assert_eq!(s.far_4b9a[4], 24);
        assert_eq!(s.manager_contracts[0][3], 55_000);
        resolve_renewal(&mut declined, 0, &offer, false);
        assert_eq!(declined.far_4b9a[4], 0);
        assert_eq!(declined.manager_contracts[0][3], 5000);
    }

    #[test]
    fn running_contracts_scale_and_sum() {
        let mut s = state();
        s.manager_contracts[0] = [100_000, 40_000, 6000, 0, 0, 0, 0, 0, 5000];
        s.far_0000[0] = 12;
        s.far_4b9a[0] = 3;
        assert_eq!(running_contracts_sum(&s, 0), 140_000);
        scale_running_contracts(&mut s, 0, 120);
        assert_eq!(
            s.manager_contracts[0][..3],
            [120_000, 48_000, 6000],
            "a free slot keeps its tenth"
        );
    }

    #[test]
    fn bonus_months_add_up() {
        let s = |rank, tier, promoted, european_cup| SeasonSuccess {
            rank,
            tier,
            promoted,
            european_cup,
        };
        assert_eq!(season_bonus_months(&s(1, 0, false, true)), 3);
        assert_eq!(season_bonus_months(&s(1, 1, true, false)), 2);
        assert_eq!(season_bonus_months(&s(3, 1, true, false)), 1);
        assert_eq!(season_bonus_months(&s(5, 0, false, true)), 1);
        assert_eq!(season_bonus_months(&s(9, 0, false, false)), 0);
    }

    #[test]
    fn haggling_odds() {
        assert_eq!(haggle_round(0, 29), Haggle::WalkAway);
        assert_eq!(haggle_round(0, 30), Haggle::Raise(4));
        assert_eq!(haggle_round(1, 49), Haggle::WalkAway);
        assert_eq!(haggle_round(1, 50), Haggle::Raise(8));
        assert_eq!(haggle_round(2, 69), Haggle::WalkAway);
        assert_eq!(haggle_round(2, 70), Haggle::Raise(12));
        assert_eq!(haggle_round(2, 99), Haggle::Raise(12));
        // Every round is riskier than the one before and pays the same step.
        let (lo, hi) = HAGGLE_RANGE;
        let kept = |round| {
            (lo..=hi)
                .filter(|&d| haggle_round(round, d) != Haggle::WalkAway)
                .count()
        };
        assert_eq!([kept(0), kept(1), kept(2)], [70, 50, 30]);
    }

    /// `text` with the euro sign after it.
    fn euro(text: &[u8]) -> Vec<u8> {
        [text, currency(true)].concat()
    }

    /// Sets manager `m`'s offer `i` of `kind`.
    fn set_offer(s: &mut GameState, m: usize, kind: usize, i: usize, amount: i32) {
        let o = 4 * ((2 * m + kind) * OFFERS_PER_KIND + i);
        s.far_002e[o..o + 4].copy_from_slice(&amount.to_le_bytes());
    }

    /// Binds every slot of manager `m` for a year.
    fn bind_all(s: &mut GameState, m: usize) {
        for slot in Slot::ALL {
            slot.set_months_left(s, m, 12);
        }
    }

    #[test]
    fn open_offers_are_the_free_slots_and_the_best_offer_for_them() {
        let mut s = state();
        s.manager_count = 2;
        // Manager 1: nothing on the table.
        assert_eq!(
            open_offers(&s, 1),
            OpenOffers {
                free: [1, 6],
                best: [0, 0],
            }
        );
        set_offer(&mut s, 1, 0, 3, 90_000);
        set_offer(&mut s, 1, 0, 7, 120_000);
        set_offer(&mut s, 1, 1, 0, 30_000);
        set_offer(&mut s, 1, 1, 9, 21_000);
        // Manager 0's offers are his own.
        set_offer(&mut s, 0, 0, 0, 500_000);
        assert_eq!(open_offers(&s, 1).best, [120_000, 30_000]);
        assert_eq!(open_offers(&s, 0).best, [500_000, 0]);
        // Bound slots are not open; four boards stay free.
        Slot::Shirt.set_months_left(&mut s, 1, 24);
        Slot::Board(0).set_months_left(&mut s, 1, 12);
        Slot::Board(5).set_months_left(&mut s, 1, 1);
        assert_eq!(
            open_offers(&s, 1),
            OpenOffers {
                free: [0, 4],
                best: [0, 30_000],
            }
        );
        // A free slot whose old partner still pays more than the offers is no place for them;
        // the cheapest free slot counts.
        for i in 1..5 {
            Slot::Board(i).set_amount(&mut s, 1, 40_000);
        }
        assert_eq!(open_offers(&s, 1).best, [0, 0]);
        Slot::Board(2).set_amount(&mut s, 1, 4000);
        assert_eq!(open_offers(&s, 1).best, [0, 30_000]);
    }

    #[test]
    fn new_offers_are_news_once_and_then_only_when_better() {
        let open = |free: [u8; 2], best: [i32; 2]| OpenOffers { free, best };
        let mut n = OfferNotice::default();
        // Nothing free: never news.
        assert!(!n.offers_redrawn(&open([0, 0], [0, 0]), &open([0, 0], [0, 0])));
        // A free shirt without an offer for it: nothing to tell.
        assert!(!n.offers_redrawn(&open([1, 0], [0, 0]), &open([1, 0], [0, 0])));
        // The first offers for the free shirt, although others were on the table before.
        assert!(n.offers_redrawn(&open([1, 0], [80_000, 0]), &open([1, 0], [70_000, 0])));
        assert_eq!(n.told, [1, 0]);
        // Left empty on purpose: weaker offers and offers up to 10 percent above the best
        // one so far (80 000) are no news ...
        assert!(!n.offers_redrawn(&open([1, 0], [70_000, 0]), &open([1, 0], [75_000, 0])));
        assert!(!n.offers_redrawn(&open([1, 0], [75_000, 0]), &open([1, 0], [80_000, 0])));
        assert!(!n.offers_redrawn(&open([1, 0], [80_000, 0]), &open([1, 0], [88_000, 0])));
        // ... a clearly better one is: more than 10 percent above 88 000.
        assert!(n.offers_redrawn(&open([1, 0], [88_000, 0]), &open([1, 0], [96_801, 0])));
        // A board becomes free as well: its offers are news, the mail lists both kinds.
        assert!(n.offers_redrawn(
            &open([1, 1], [96_801, 20_000]),
            &open([1, 1], [60_000, 18_000])
        ));
        assert_eq!(n.told, [1, 1]);
        assert!(!n.offers_redrawn(
            &open([1, 1], [60_000, 18_000]),
            &open([1, 1], [60_000, 19_000])
        ));
        // A second board becomes free.
        assert!(n.offers_redrawn(
            &open([1, 2], [60_000, 19_000]),
            &open([1, 2], [60_000, 19_000])
        ));
        // Every board offer is signed or gone: the manager could not fill the other board,
        // so any new offer is news.
        assert!(n.offers_redrawn(&open([1, 1], [60_000, 0]), &open([1, 1], [60_000, 17_000])));
        // The partner walked away in the haggle for the shirt: the next offers are news.
        n.partner_walked_away(0);
        assert!(n.offers_redrawn(
            &open([1, 1], [50_000, 17_000]),
            &open([1, 1], [55_000, 16_000])
        ));
        // The shirt is signed: what was seen is forgotten, and a later vacancy starts anew.
        assert!(!n.offers_redrawn(&open([0, 1], [0, 16_000]), &open([0, 1], [0, 16_000])));
        assert_eq!((n.told, n.best_seen[0]), ([0, 1], 0));
        assert!(n.offers_redrawn(
            &open([1, 1], [40_000, 16_000]),
            &open([1, 1], [30_000, 16_000])
        ));
    }

    #[test]
    fn the_mail_lists_the_kinds_with_an_offer() {
        let lines = |free, best| new_offers_mail_lines(&OpenOffers { free, best });
        assert_eq!(
            lines([1, 3], [85_000, 21_500]),
            [
                NEW_OFFERS_HEAD.to_vec(),
                euro(b"Trikot frei: bis 85.000"),
                euro(b"3 Banden frei: bis 21.500"),
            ]
        );
        assert_eq!(
            lines([0, 1], [0, 1_234_567]),
            [
                NEW_OFFERS_HEAD.to_vec(),
                euro(b"1 Bande frei: bis 1.234.567"),
                Vec::new(),
            ]
        );
        // A free shirt without an offer is not listed.
        assert_eq!(
            lines([1, 6], [0, 20_000])[1..],
            [euro(b"6 Banden frei: bis 20.000"), Vec::new()]
        );
    }

    /// Two managers on 14 August 2026, the second one's turn.
    fn mail_state() -> Box<GameState> {
        let mut s = state();
        s.manager_count = 2;
        s.current_manager = 1;
        s.saved_manager = 0;
        (s.day_of_month, s.month, s.year) = (14, 7, 2026);
        s
    }

    #[test]
    fn the_mail_goes_to_the_current_manager_and_changes_nothing_else() {
        let mut s = mail_state();
        bind_all(&mut s, 0);
        set_offer(&mut s, 0, 0, 0, 99_000);
        Slot::Board(4).set_months_left(&mut s, 1, 12);
        let before = open_offers(&s, 1);
        set_offer(&mut s, 1, 0, 2, 85_000);
        set_offer(&mut s, 1, 1, 6, 21_000);
        let mut rt = Runtime::default();
        let rng = Rng::new(7);
        let old = s.clone();
        assert!(new_offers_mail(&mut s, &mut rt, &rng, &before));
        // One mail in manager 1's inbox, flagged as new, kept in a message slot of row 1.
        assert!(s.messages[0].is_empty());
        assert_eq!(s.message_counts, [0, 1, 0, 0]);
        assert_eq!(s.far_56e2, [0, 1, 0, 0]);
        let mail = &s.messages[1][0];
        let text = mail.bytes.strip_suffix(&[0]).unwrap();
        let lines: Vec<&[u8]> = text.split(|&c| c == b'^').collect();
        assert!(lines[0].ends_with(b". August 2026"), "{lines:?}");
        assert_eq!(lines[1], NEW_OFFERS_HEAD);
        assert_eq!(lines[2], euro(b"Trikot frei: bis 85.000"));
        // The third line ends with the template's blank.
        assert_eq!(
            lines[3],
            [euro(b"5 Banden frei: bis 21.000"), b" ".to_vec()].concat()
        );
        assert_eq!(s.team_slots[1][0], 3);
        assert_eq!(s.message_pointers[1][0], mail.old_pointer);
        assert_eq!(rt.offer_notices[1].told, [1, 5]);
        assert_eq!(rt.offer_notices[0], OfferNotice::default());
        // Nothing else moved.
        let mut want = old;
        want.messages = s.messages.clone();
        want.message_counts = s.message_counts;
        want.far_56e2 = s.far_56e2;
        want.team_slots = s.team_slots;
        want.message_pointers = s.message_pointers;
        assert!(*s == *want);
        // The same offers again are no news.
        let before = open_offers(&s, 1);
        assert!(!new_offers_mail(&mut s, &mut rt, &rng, &before));
        assert_eq!(s.message_counts, [0, 1, 0, 0]);
    }

    #[test]
    fn no_mail_without_a_free_slot_or_a_message_slot() {
        // Every slot runs a contract.
        let mut s = mail_state();
        bind_all(&mut s, 1);
        let before = open_offers(&s, 1);
        set_offer(&mut s, 1, 0, 2, 85_000);
        set_offer(&mut s, 1, 1, 6, 21_000);
        let mut rt = Runtime::default();
        let old = s.clone();
        assert!(!new_offers_mail(&mut s, &mut rt, &Rng::new(7), &before));
        assert!(*s == *old);
        // Free slots, but every message slot is taken: no mail now, and the offers are still
        // news when a slot is free again.
        let mut s = mail_state();
        let before = open_offers(&s, 1);
        set_offer(&mut s, 1, 0, 2, 85_000);
        s.team_slots = [[2; 10]; 3];
        let old = s.clone();
        assert!(!new_offers_mail(&mut s, &mut rt, &Rng::new(7), &before));
        assert!(*s == *old);
        assert_eq!(rt.offer_notices[1], OfferNotice::default());
        s.team_slots[2][9] = 0;
        let before = open_offers(&s, 1);
        assert!(new_offers_mail(&mut s, &mut rt, &Rng::new(7), &before));
        assert_eq!(s.team_slots[2][9], 3);
        assert_eq!(s.message_counts[1], 1);
    }
}

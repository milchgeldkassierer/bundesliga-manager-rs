//! MOD2026 (PRD R52): the account book of the human managers. The game's state holds a
//! manager's balance only; where the money came from and went to is gone with the booking.
//! The book keeps every booking of the running season with its day, what it was for and its
//! amount, and of the season before the sums by month and kind. The finance screens read it:
//! the season's balance sheet by month, a month's statement by kind and the account statement
//! with every single booking.
//!
//! The book only listens. The game changes a balance as ever and tells the book afterwards
//! ([`Ledger::book`]); nothing of the game reads the book back. A booking the game did not
//! tell of still enters the book: [`Ledger::settle`] compares the balance with what the
//! bookings add up to and books the difference as [`Text::Unexplained`], so the statement
//! always ends at the manager's balance.
//!
//! The book lives in [`crate::runtime::Runtime::ledger`]; a mod save carries it after the
//! original format's last byte ([`crate::mod_save`]). The original's game keeps nothing.

use crate::state::{GameState, MANAGER_SLOTS};

/// The columns of a season: the months from July to June. The season starts on 29 July, so
/// July has the three days to the first month end; the days from 1 July to the season's last
/// day, 28 July, count to June. Each column has exactly one month end.
pub const PERIODS: usize = 12;

/// The kinds of bookings, in the order the screens list them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Gate,
    Sponsors,
    Donations,
    Sales,
    Prizes,
    Interest,
    Wages,
    Administration,
    Stadium,
    Building,
    Training,
    Advertising,
    Purchases,
    Charges,
    Other,
    /// Loans taken and repaid: neither income nor expense.
    Credit,
}

/// Number of [`Kind`]s.
pub const KINDS: usize = 16;

impl Kind {
    /// The kinds of income.
    pub const INCOME: [Kind; 6] = [
        Kind::Gate,
        Kind::Sponsors,
        Kind::Donations,
        Kind::Sales,
        Kind::Prizes,
        Kind::Interest,
    ];
    /// The kinds of expenses.
    pub const EXPENSES: [Kind; 9] = [
        Kind::Wages,
        Kind::Administration,
        Kind::Stadium,
        Kind::Building,
        Kind::Training,
        Kind::Advertising,
        Kind::Purchases,
        Kind::Charges,
        Kind::Other,
    ];
    /// All kinds in the order of their numbers.
    pub const ALL: [Kind; KINDS] = [
        Kind::Gate,
        Kind::Sponsors,
        Kind::Donations,
        Kind::Sales,
        Kind::Prizes,
        Kind::Interest,
        Kind::Wages,
        Kind::Administration,
        Kind::Stadium,
        Kind::Building,
        Kind::Training,
        Kind::Advertising,
        Kind::Purchases,
        Kind::Charges,
        Kind::Other,
        Kind::Credit,
    ];
}

/// What a booking was for. The numbers are stored in saves: new ones go to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Text {
    /// A change of the balance the game did not tell the book of.
    Unexplained,
    /// Gate money of a league home match; `arg` the opponent, `num` the attendance.
    GateLeague,
    /// The home club's share of a DFB-Pokal match; `arg` the opponent, `num` the attendance.
    GateCup,
    /// The away club's share of a DFB-Pokal match; `arg` the home club, `num` the attendance.
    GateCupAway,
    /// Gate money of a European home match; `arg` the opponent, `num` the attendance.
    GateEurope,
    /// The fixed share of a match on neutral ground; `arg` the opponent.
    GateFinal,
    ShirtSponsor,
    /// The boards' contracts of a month; `num` the boards under contract.
    BoardSponsors,
    Television,
    /// The subsidy a sponsor offers a club in need.
    SponsorSubsidy,
    /// The sponsors' bonus for a successful season.
    SponsorBonus,
    Donations,
    /// A player sold; `arg` the player.
    PlayerSold,
    /// The fee for a player who left at the end of his contract; `arg` the player.
    PlayerLeft,
    /// The bonus for the season's result.
    SeasonBonus,
    TopScorer,
    /// The prize money of a final; `arg` the cup row.
    FinalPrize,
    /// Interest on a positive balance.
    CreditInterest,
    /// The interest the other managers paid on their loans.
    ManagersInterest,
    /// The salaries of a month; `num` the players paid.
    Wages,
    Administration,
    Travel,
    StadiumRunning,
    /// A stadium item ordered; `arg` the item.
    Building,
    TrainingRunning,
    /// A training camp; `arg` the camp.
    TrainingCamp,
    Advertising,
    /// A player bought; `arg` the player.
    PlayerBought,
    /// The interest of a loan on its payment day; `arg` the lender.
    LoanInterest,
    /// The interest of all loans in the month's settlement.
    LoanInterestMonth,
    Overdraft,
    WealthCharge,
    ChristmasBonus,
    Hooligans,
    ForfeitFine,
    /// The balance a manager starts with at a new club after his dismissal.
    Restart,
    /// The difference the original's clamp of a month's income or expenses to zero makes.
    Rounding,
    /// A loan taken; `arg` the lender.
    LoanTaken,
    /// A loan repaid; `arg` the lender.
    LoanRepaid,
    /// A loan given to another manager; `arg` the borrower.
    LoanGiven,
    /// A loan another manager repaid; `arg` the borrower.
    LoanReturned,
    /// The fee for a player on loan; `arg` the player.
    PlayerLoaned,
}

impl Text {
    /// All texts in the order of their numbers.
    pub const ALL: [Text; 42] = [
        Text::Unexplained,
        Text::GateLeague,
        Text::GateCup,
        Text::GateCupAway,
        Text::GateEurope,
        Text::GateFinal,
        Text::ShirtSponsor,
        Text::BoardSponsors,
        Text::Television,
        Text::SponsorSubsidy,
        Text::SponsorBonus,
        Text::Donations,
        Text::PlayerSold,
        Text::PlayerLeft,
        Text::SeasonBonus,
        Text::TopScorer,
        Text::FinalPrize,
        Text::CreditInterest,
        Text::ManagersInterest,
        Text::Wages,
        Text::Administration,
        Text::Travel,
        Text::StadiumRunning,
        Text::Building,
        Text::TrainingRunning,
        Text::TrainingCamp,
        Text::Advertising,
        Text::PlayerBought,
        Text::LoanInterest,
        Text::LoanInterestMonth,
        Text::Overdraft,
        Text::WealthCharge,
        Text::ChristmasBonus,
        Text::Hooligans,
        Text::ForfeitFine,
        Text::Restart,
        Text::Rounding,
        Text::LoanTaken,
        Text::LoanRepaid,
        Text::LoanGiven,
        Text::LoanReturned,
        Text::PlayerLoaned,
    ];

    /// The kind the screens count the booking to.
    pub fn kind(self) -> Kind {
        match self {
            Text::GateLeague
            | Text::GateCup
            | Text::GateCupAway
            | Text::GateEurope
            | Text::GateFinal => Kind::Gate,
            Text::ShirtSponsor
            | Text::BoardSponsors
            | Text::Television
            | Text::SponsorSubsidy
            | Text::SponsorBonus => Kind::Sponsors,
            Text::Donations => Kind::Donations,
            Text::PlayerSold | Text::PlayerLeft => Kind::Sales,
            Text::SeasonBonus | Text::TopScorer | Text::FinalPrize => Kind::Prizes,
            Text::CreditInterest | Text::ManagersInterest => Kind::Interest,
            Text::Wages => Kind::Wages,
            Text::Administration | Text::Travel => Kind::Administration,
            Text::StadiumRunning => Kind::Stadium,
            Text::Building => Kind::Building,
            Text::TrainingRunning | Text::TrainingCamp => Kind::Training,
            Text::Advertising => Kind::Advertising,
            Text::PlayerBought | Text::PlayerLoaned => Kind::Purchases,
            Text::LoanInterest | Text::LoanInterestMonth | Text::Overdraft | Text::WealthCharge => {
                Kind::Charges
            }
            Text::Unexplained
            | Text::ChristmasBonus
            | Text::Hooligans
            | Text::ForfeitFine
            | Text::Restart
            | Text::Rounding => Kind::Other,
            Text::LoanTaken | Text::LoanRepaid | Text::LoanGiven | Text::LoanReturned => {
                Kind::Credit
            }
        }
    }

    /// The text of a stored number; one a later version added reads as [`Text::Unexplained`].
    fn from_byte(byte: u8) -> Self {
        Self::ALL
            .get(usize::from(byte))
            .copied()
            .unwrap_or(Text::Unexplained)
    }
}

/// A booking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The season's day ([`GameState::day_counter`]).
    pub day: u16,
    pub text: Text,
    /// A club, player, lender or item the text names (see [`Text`]).
    pub arg: u16,
    /// A count the text names (see [`Text`]).
    pub num: u32,
    /// Positive: money received.
    pub amount: i32,
}

/// Bytes of an [`Entry`] in a save.
const ENTRY_BYTES: usize = 13;
/// Days of the months, as the game's calendar has them (no leap years).
const DAYS: [u16; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// The day of the year of a season's first day, 29 July, as the calendar counts it.
const FIRST_DAY: u16 = 0xd2;
/// The season's last day, 28 July.
const LAST_DAY: u16 = 364;

/// Month (0 = January) and day of the month of season day `day`, as
/// [`crate::season::calendar_compute_date`] has them.
pub fn date(day: u16) -> (u8, u8) {
    let mut left = (day % 365) + FIRST_DAY;
    if left > 365 {
        left -= 365;
    }
    let mut month = 0;
    while left > DAYS[month] {
        left -= DAYS[month];
        month += 1;
    }
    (month as u8, left as u8)
}

/// The column of the season that season day `day` counts to ([`PERIODS`]).
pub fn period(day: u16) -> usize {
    match date(day) {
        (6, 29..) => 0,
        (6, _) => PERIODS - 1,
        (month, _) => (usize::from(month) + 6) % 12,
    }
}

/// The calendar month (0 = January) of column `period`.
pub fn month_of(period: usize) -> usize {
    (period + 6) % 12
}

/// The sums of a season by column and kind.
pub type Sums = [[i32; KINDS]; PERIODS];

/// What the book keeps of the season before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    /// The balance the season started with.
    pub opening: i32,
    pub sums: Sums,
}

/// A manager's book.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    /// The balance before the first booking.
    pub opening: i32,
    /// The season's day the book starts with: 0 at a season's start, later in a game that
    /// was saved before the book existed.
    pub started: u16,
    /// The bookings of the running season in their order.
    pub entries: Vec<Entry>,
    /// What [`Book::opening`] and the bookings add up to.
    known: i32,
    /// The season before; `None` in a first season.
    pub previous: Option<Past>,
}

impl Book {
    fn push(&mut self, entry: Entry) {
        self.known = self.known.wrapping_add(entry.amount);
        self.entries.push(entry);
    }

    /// Books what `balance` differs from the bookings by.
    fn explain(&mut self, day: u16, balance: i32) -> bool {
        let amount = balance.wrapping_sub(self.known);
        if amount != 0 {
            self.push(Entry {
                day,
                text: Text::Unexplained,
                arg: 0,
                num: 0,
                amount,
            });
        }
        amount != 0
    }

    /// The bookings' sums by column and kind.
    pub fn sums(&self) -> Sums {
        let mut sums = [[0i32; KINDS]; PERIODS];
        for e in &self.entries {
            let cell = &mut sums[period(e.day)][e.text.kind() as usize];
            *cell = cell.wrapping_add(e.amount);
        }
        sums
    }

    /// The balance after the last booking of column `period`.
    pub fn closing(&self, period: usize) -> i32 {
        self.entries
            .iter()
            .filter(|e| self::period(e.day) <= period)
            .fold(self.opening, |sum, e| sum.wrapping_add(e.amount))
    }

    /// The balance the bookings add up to.
    pub fn balance(&self) -> i32 {
        self.known
    }
}

/// The books of the human managers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    /// [`GameState::start_year`] of the season the books hold; `None` before the first
    /// booking of a game.
    season: Option<u16>,
    books: [Book; MANAGER_SLOTS],
    /// How often [`Ledger::settle`] found a balance the bookings did not add up to, since
    /// the books began. Saved with them: the tests read it from a game's save.
    pub unexplained: u32,
}

fn clamp_day(state: &GameState) -> u16 {
    u16::try_from(state.day_counter.clamp(0, i32::from(LAST_DAY))).unwrap_or(0)
}

impl Ledger {
    /// Manager `m`'s book.
    pub fn of(&self, m: usize) -> &Book {
        &self.books[m]
    }

    /// Brings the books to the season of `state`: opens them in a game that has none, and
    /// at a new season closes the old one into [`Book::previous`]. `pending` is a manager
    /// and an amount the game has put on his balance but not booked yet.
    fn sync(&mut self, state: &GameState, pending: Option<(usize, i32)>) {
        if self.season == Some(state.start_year) {
            return;
        }
        let managers = state.active_managers().len();
        for (m, book) in self.books.iter_mut().enumerate() {
            let balance = if m < managers {
                state.managers[m].balance
            } else {
                0
            };
            let balance = match pending {
                Some((who, amount)) if who == m => balance.wrapping_sub(amount),
                _ => balance,
            };
            let previous = if self.season.is_some() && m < managers {
                if book.explain(LAST_DAY, balance) {
                    self.unexplained += 1;
                }
                Some(Past {
                    opening: book.opening,
                    sums: book.sums(),
                })
            } else {
                None
            };
            *book = Book {
                opening: balance,
                started: if self.season.is_some() {
                    0
                } else {
                    clamp_day(state)
                },
                entries: Vec::new(),
                known: balance,
                previous,
            };
        }
        self.season = Some(state.start_year);
    }

    /// Opens the books of a game that has none, and starts the next season's books when the
    /// season has changed. For the places that book several amounts after one change of the
    /// balance: they call it before the change.
    pub fn open(&mut self, state: &GameState) {
        self.sync(state, None);
    }

    /// Books `amount` for manager `m`, after the game has put it on his balance.
    pub fn book(
        &mut self,
        state: &GameState,
        m: usize,
        text: Text,
        arg: u16,
        num: u32,
        amount: i32,
    ) {
        if amount == 0 || m >= MANAGER_SLOTS {
            return;
        }
        self.sync(state, Some((m, amount)));
        self.books[m].push(Entry {
            day: clamp_day(state),
            text,
            arg,
            num,
            amount,
        });
    }

    /// Books every difference between a manager's balance and his book as
    /// [`Text::Unexplained`]. The screens and the save call it, so that a statement ends at
    /// the balance.
    pub fn settle(&mut self, state: &GameState) {
        self.sync(state, None);
        let day = clamp_day(state);
        for m in 0..state.active_managers().len().min(MANAGER_SLOTS) {
            if self.books[m].explain(day, state.managers[m].balance) {
                self.unexplained += 1;
            }
        }
    }

    /// The books as the bytes of a save.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![FORMAT];
        out.extend_from_slice(&self.season.unwrap_or(NO_SEASON).to_le_bytes());
        out.extend_from_slice(&self.unexplained.to_le_bytes());
        for book in &self.books {
            out.extend_from_slice(&book.opening.to_le_bytes());
            out.extend_from_slice(&book.started.to_le_bytes());
            out.push(u8::from(book.previous.is_some()));
            if let Some(past) = &book.previous {
                out.extend_from_slice(&past.opening.to_le_bytes());
                for sum in past.sums.iter().flatten() {
                    out.extend_from_slice(&sum.to_le_bytes());
                }
            }
            out.extend_from_slice(&(book.entries.len() as u32).to_le_bytes());
            for e in &book.entries {
                out.extend_from_slice(&e.day.to_le_bytes());
                out.push(e.text as u8);
                out.extend_from_slice(&e.arg.to_le_bytes());
                out.extend_from_slice(&e.num.to_le_bytes());
                out.extend_from_slice(&e.amount.to_le_bytes());
            }
        }
        out
    }

    /// The books of [`Ledger::bytes`]; `None` for bytes that are not complete books of this
    /// format.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut at = Reader(bytes);
        if at.byte()? != FORMAT {
            return None;
        }
        let season = at.u16()?;
        let mut ledger = Ledger {
            season: (season != NO_SEASON).then_some(season),
            unexplained: at.u32()?,
            ..Default::default()
        };
        for book in &mut ledger.books {
            book.opening = at.i32()?;
            book.started = at.u16()?;
            if at.byte()? != 0 {
                let opening = at.i32()?;
                let mut sums = [[0i32; KINDS]; PERIODS];
                for sum in sums.iter_mut().flatten() {
                    *sum = at.i32()?;
                }
                book.previous = Some(Past { opening, sums });
            }
            let count = usize::try_from(at.u32()?).ok()?;
            if count > at.0.len() / ENTRY_BYTES {
                return None;
            }
            book.known = book.opening;
            for _ in 0..count {
                let entry = Entry {
                    day: at.u16()?.min(LAST_DAY),
                    text: Text::from_byte(at.byte()?),
                    arg: at.u16()?,
                    num: at.u32()?,
                    amount: at.i32()?,
                };
                book.push(entry);
            }
        }
        at.0.is_empty().then_some(ledger)
    }
}

/// The first byte of [`Ledger::bytes`].
const FORMAT: u8 = 1;
/// The stored season of books that hold none.
const NO_SEASON: u16 = 0xffff;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::calendar_compute_date;

    fn game(balance: i32) -> GameState {
        let mut s = GameState::program_start();
        s.manager_count = 1;
        s.start_year = 2026;
        s.day_counter = 0;
        s.managers[0].balance = balance;
        s
    }

    /// The book's dates are the calendar's on every day of a season, and each of the twelve
    /// columns has exactly one month end.
    #[test]
    fn the_columns_follow_the_calendar() {
        let mut s = GameState::program_start();
        let mut month_ends = [0u8; PERIODS];
        for day in 0..=LAST_DAY {
            s.day_counter = i32::from(day);
            calendar_compute_date(&mut s, 0);
            let (month, dom) = date(day);
            assert_eq!(
                (i32::from(month), i32::from(dom)),
                (s.month, s.day_of_month)
            );
            if u16::from(dom) == DAYS[usize::from(month)] {
                month_ends[period(day)] += 1;
            }
        }
        assert_eq!(month_ends, [1; PERIODS]);
        assert_eq!((date(0), period(0)), ((6, 29), 0));
        assert_eq!((date(3), period(3)), ((7, 1), 1));
        assert_eq!((date(LAST_DAY), period(LAST_DAY)), ((6, 28), 11));
        assert_eq!(month_of(0), 6);
        assert_eq!(month_of(11), 5);
        // The columns never go back within a season.
        assert!((1..=LAST_DAY).all(|day| period(day) >= period(day - 1)));
    }

    /// A booking enters the book with its day; the sums and the balances by column follow.
    #[test]
    fn bookings_add_up_by_column_and_kind() {
        let mut s = game(1000);
        let mut ledger = Ledger::default();
        s.managers[0].balance += 500;
        ledger.book(&s, 0, Text::GateLeague, 7, 20_000, 500);
        s.day_counter = 40;
        s.managers[0].balance -= 300;
        ledger.book(&s, 0, Text::Wages, 0, 22, -300);
        ledger.book(&s, 0, Text::Wages, 0, 22, 0);
        let book = ledger.of(0);
        assert_eq!(
            (book.opening, book.started, book.entries.len()),
            (1000, 0, 2)
        );
        let sums = book.sums();
        assert_eq!(sums[0][Kind::Gate as usize], 500);
        assert_eq!(sums[period(40)][Kind::Wages as usize], -300);
        assert_eq!(book.closing(0), 1500);
        assert_eq!(book.closing(PERIODS - 1), 1200);
        assert_eq!(book.balance(), 1200);
        ledger.settle(&s);
        assert_eq!(ledger.unexplained, 0);
    }

    /// A change of the balance nobody booked enters the book when it is settled, once.
    #[test]
    fn an_unbooked_change_is_explained() {
        let mut s = game(1000);
        let mut ledger = Ledger::default();
        ledger.settle(&s);
        s.managers[0].balance = 99_999;
        s.day_counter = 5;
        ledger.settle(&s);
        ledger.settle(&s);
        let book = ledger.of(0);
        assert_eq!(book.entries.len(), 1);
        assert_eq!(
            book.entries[0],
            Entry {
                day: 5,
                text: Text::Unexplained,
                arg: 0,
                num: 0,
                amount: 98_999
            }
        );
        assert_eq!(ledger.unexplained, 1);
    }

    /// A game saved before the book existed starts it on the day it is loaded.
    #[test]
    fn a_book_opened_in_mid_season_tells_its_day() {
        let mut s = game(700);
        s.day_counter = 100;
        let mut ledger = Ledger::default();
        ledger.settle(&s);
        assert_eq!((ledger.of(0).opening, ledger.of(0).started), (700, 100));
        assert!(ledger.of(0).previous.is_none());
    }

    /// The next season starts an empty book with the balance of that day and keeps the sums
    /// of the season before; a booking that comes first belongs to the new season.
    #[test]
    fn a_new_season_keeps_the_sums_of_the_old_one() {
        let mut s = game(1000);
        let mut ledger = Ledger::default();
        s.managers[0].balance += 400;
        ledger.book(&s, 0, Text::Donations, 0, 0, 400);
        s.day_counter = 0;
        s.start_year += 1;
        s.managers[0].balance -= 150;
        ledger.book(&s, 0, Text::TrainingCamp, 2, 0, -150);
        let book = ledger.of(0);
        assert_eq!(
            (book.opening, book.started, book.entries.len()),
            (1400, 0, 1)
        );
        let past = book.previous.as_ref().unwrap();
        assert_eq!(past.opening, 1000);
        assert_eq!(past.sums[0][Kind::Donations as usize], 400);
        assert_eq!(ledger.unexplained, 0);
        ledger.settle(&s);
        assert_eq!(ledger.unexplained, 0);
        assert_eq!(ledger.of(0).balance(), 1250);
    }

    /// The bytes of a save give the same books; broken bytes give none, and a text of a
    /// later version reads as an unexplained booking of the same amount.
    #[test]
    fn the_books_survive_a_save() {
        let mut s = game(1000);
        s.manager_count = 2;
        s.managers[1].balance = -50;
        let mut ledger = Ledger::default();
        s.managers[0].balance += 400;
        ledger.book(&s, 0, Text::GateCup, 31, 45_000, 400);
        s.start_year += 1;
        s.managers[1].balance += 9;
        ledger.book(&s, 1, Text::LoanTaken, 4, 0, 9);
        // A change nobody named is counted, and the count stays with the books.
        s.managers[0].balance += 7;
        ledger.settle(&s);
        assert_eq!(ledger.unexplained, 1);
        let bytes = ledger.bytes();
        assert_eq!(Ledger::from_bytes(&bytes), Some(ledger.clone()));
        assert_eq!(Ledger::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(Ledger::from_bytes(&[bytes.as_slice(), &[0]].concat()), None);
        assert_eq!(Ledger::from_bytes(&[]), None);
        let empty = Ledger::default();
        assert_eq!(Ledger::from_bytes(&empty.bytes()), Some(empty));

        let mut later = bytes.clone();
        // The books of the two free manager slots follow, eleven bytes each.
        let text = later.len() - 2 * 11 - ENTRY_BYTES + 2;
        assert_eq!(later[text], Text::LoanTaken as u8);
        later[text] = 250;
        let read = Ledger::from_bytes(&later).unwrap();
        let entry = read.of(1).entries[0];
        assert_eq!((entry.text, entry.amount), (Text::Unexplained, 9));
        assert_eq!(read.of(1).balance(), s.managers[1].balance);
    }

    /// The texts' numbers are their places in the list, which a save relies on.
    #[test]
    fn the_numbers_of_texts_and_kinds_are_their_places() {
        for (i, text) in Text::ALL.into_iter().enumerate() {
            assert_eq!(text as usize, i);
            assert_eq!(Text::from_byte(i as u8), text);
        }
        for (i, kind) in Kind::ALL.into_iter().enumerate() {
            assert_eq!(kind as usize, i);
        }
        assert_eq!(Kind::INCOME.len() + Kind::EXPENSES.len() + 1, KINDS);
    }
}

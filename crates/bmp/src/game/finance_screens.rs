//! MOD2026 (PRD R52): the finance screens, Info entry 9 of the office in a mod game. Not
//! part of the original.
//!
//! - **Season** ([`season_draw`]): the months of the season with their income, expenses and
//!   balance beside the balance of the same month a year before, a chart of the months and
//!   the course of the account. A click on a month opens it.
//! - **Month** ([`month_draw`]): the month's income and expenses by kind, beside the same
//!   month a year before, the season so far and the season before up to that month. A click
//!   on a kind opens the statement with its bookings.
//! - **Statement** ([`statement_draw`]): every single booking of a month or of the season
//!   with its day, what it was for, its amount and the balance after it; a button filters
//!   by kind.
//!
//! Everything shown is what [`bmp_game::ledger`] kept.

use bmp_game::finance::{BANK, CreditField, credit_sum};
use bmp_game::ledger::{self, Book, Entry, KINDS, Kind, PERIODS, Sums, Text};
use bmp_game::rng::{NumberFormat, format_long_thousands};
use bmp_game::state::GameState;
use bmp_i18n::text;

use super::archive_screens::season_name;
use super::league_stats::fit;
use super::office::MONTHS;
use super::stats_screens::cup_names;
use super::tables::{cat, club_name, fill, icon, line, panel, text_at};
use super::widgets::{TextButtons, ui_wait_right_click_button};
use super::{Session, currency, office_show_cached_background, text_to_upper_de};
use crate::gfx::Ui;
use crate::host::{Host, LEFT_DOWN, Run};

/// The panel of the month and of the statement; the season has [`TABLE`] and [`CHART`].
const MAIN: (i16, i16, i16, i16) = (5, 4, 310, 186);
const TABLE: (i16, i16, i16, i16) = (5, 4, 224, 186);
const CHART: (i16, i16, i16, i16) = (233, 4, 82, 186);
/// The panel below with the status line and the text buttons.
const BAR: (i16, i16, i16, i16) = (5, 193, 258, 41);
/// The exit icon.
const EXIT: (i16, i16) = (0x10c, 0xc1);
/// Baselines: the title, the column heads and the first row; the row height.
const TITLE_Y: i16 = MAIN.1 + 10;
const HEAD_Y: i16 = MAIN.1 + 21;
const FIRST_Y: i16 = MAIN.1 + 31;
const ROW: i16 = 8;
/// Rows of a page of the statement.
const ROWS: usize = 19;
/// The left edge of the texts.
const LEFT: i16 = MAIN.0 + 6;
/// The status line's baseline and the text buttons: four columns in two rows.
const STATUS_Y: i16 = BAR.1 + 8;
const BUTTON_X: [i16; 4] = [8, 68, 128, 188];
const BUTTON_Y: [i16; 2] = [BAR.1 + 12, BAR.1 + 26];
/// Width and height of a text button's hit area ([`TextButtons`]).
const BUTTON_HIT: (i16, i16) = (0x39, 0xc);
/// Colours: text, quieter text, headings and the selected button, and two palette entries
/// of the balance gauge ([`super::stats_screens`]) that get the green of a gain and the red
/// of a loss ([`GAIN_RGB`], [`LOSS_RGB`]).
const TEXT: u8 = 1;
const QUIET: u8 = 2;
const GOLD: u8 = 0xb;
const GAIN: u8 = 0x1f;
const LOSS: u8 = 0x14;
/// The 6-bit shades of [`GAIN`] and [`LOSS`]: light enough to read as text on the panels.
const GAIN_RGB: [u8; 3] = [0x0c, 0x34, 0x10];
const LOSS_RGB: [u8; 3] = [0x3c, 0x12, 0x10];

/// Texts (font 1 titles in mixed case, font 2 in capitals; umlauts in the fonts' CP437).
const SEASON_TITLE: &[u8] = b"Saisonbilanz ";
const MONTH_TITLE: &[u8] = b"Monatsabschluss ";
const STATEMENT_TITLE: &[u8] = b"Kontoauszug ";
const WHOLE_SEASON: &[u8] = b"Saison ";
const TABS: [&[u8]; 3] = [b"SAISONBILANZ", b"MONAT", b"KONTOAUSZUG"];
const FILTER_BUTTON: &[u8] = b"POSTEN";
const STEP_BUTTONS: [&[u8]; 4] = [b"MONAT -", b"MONAT +", b"SEITE -", b"SEITE +"];
const INCOME: &[u8] = b"EINNAHMEN";
const EXPENSES: &[u8] = b"AUSGABEN";
const BALANCE: &[u8] = b"SALDO";
const LAST_YEAR: &[u8] = b"VORJAHR";
const SEASON: &[u8] = b"SAISON";
const SUM: &[u8] = b"SUMME";
const ACCOUNT: &[u8] = b"KONTOSTAND";
const DEBTS: &[u8] = b"SCHULDEN";
const NONE: &[u8] = b"-";
const RUNNING: &[u8] = b" *";
const RUNNING_NOTE: &[u8] = b"* LAUFENDER MONAT";
const CREDIT_NOTE: &[u8] = b"KREDITE Z\x8eHLEN NICHT ALS EINNAHME ODER AUSGABE";
const SEASON_HINT: &[u8] = b"MONAT ANKLICKEN: ABSCHLUSS NACH POSTEN";
const MONTH_HINT: &[u8] = b"POSTEN ANKLICKEN: BUCHUNGEN";
const LAST_SEASON: &[u8] = b"VORSAISON ";
const WHOLE: &[u8] = b" GESAMT";
const COURSE: &[u8] = b"Verlauf";
const MONTH_LETTERS: &[u8; PERIODS] = b"JASONDJFMAMJ";
const DATE: &[u8] = b"DATUM";
const BOOKING: &[u8] = b"BUCHUNG";
const KIND: &[u8] = b"POSTEN";
const AMOUNT: &[u8] = b"BETRAG";
const CARRIED: &[u8] = b"\x9aBERTRAG VOM VORMONAT";
const SEASON_START: &[u8] = b"ANFANGSSTAND DER SAISON";
const BOOK_START: &[u8] = b"STAND BEI BEGINN DER AUFZEICHNUNG";
const MONTH_END: &[u8] = b"KONTOSTAND AM MONATSENDE";
const TODAY: &[u8] = b"KONTOSTAND HEUTE";
const ALL_KINDS: &[u8] = b"ALLE";
const PAGE: &[u8] = b"SEITE ";
const OF: &[u8] = b" VON ";
const START: &[u8] = b"ANFANG ";
const END: &[u8] = b"ENDE ";
const CREDITS: &[u8] = b"KREDITE ";
const BANK_NAME: &[u8] = b"BANK";

/// The name of a kind in the month's list.
fn kind_name(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Gate => text!(b"ZUSCHAUER"),
        Kind::Sponsors => text!(b"SPONSOREN UND FERNSEHEN"),
        Kind::Donations => text!(b"SPENDEN"),
        Kind::Sales => text!(b"TRANSFERERL\x99SE"),
        Kind::Prizes => text!(b"PR\x8eMIEN"),
        Kind::Interest => text!(b"ZINSEN"),
        Kind::Wages => text!(b"GEH\x8eLTER"),
        Kind::Administration => text!(b"REISEKOSTEN UND VERWALTUNG"),
        Kind::Stadium => text!(b"STADIONBETRIEB"),
        Kind::Building => text!(b"STADIONAUSBAU"),
        Kind::Training => text!(b"TRAINING UND TRAININGSLAGER"),
        Kind::Advertising => text!(b"WERBUNG"),
        Kind::Purchases => text!(b"TRANSFERAUSGABEN"),
        Kind::Charges => text!(b"ZINSEN UND ABGABEN"),
        Kind::Other => text!(b"SONSTIGES"),
        Kind::Credit => text!(b"KREDITE"),
    }
}

/// The short name of a kind in the statement's column.
fn kind_short(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Gate => text!(b"ZUSCHAUER"),
        Kind::Sponsors => text!(b"SPONSOREN"),
        Kind::Donations => text!(b"SPENDEN"),
        Kind::Sales | Kind::Purchases => text!(b"TRANSFER"),
        Kind::Prizes => text!(b"PR\x8eMIEN"),
        Kind::Interest | Kind::Charges => text!(b"ZINSEN"),
        Kind::Wages => text!(b"GEH\x8eLTER"),
        Kind::Administration => text!(b"VERWALTUNG"),
        Kind::Stadium => text!(b"STADION"),
        Kind::Building => text!(b"AUSBAU"),
        Kind::Training => text!(b"TRAINING"),
        Kind::Advertising => text!(b"WERBUNG"),
        Kind::Other => text!(b"SONSTIGES"),
        Kind::Credit => text!(b"KREDIT"),
    }
}

/// The statement's short name of a booking's kind; the charge on a high balance is no
/// interest.
fn text_short(text: Text) -> &'static [u8] {
    match text {
        Text::WealthCharge => text!(b"ABGABE"),
        text => kind_short(text.kind()),
    }
}

/// The stadium items of [`Text::Building`].
const BUILDINGS: [&[u8]; 7] = [
    b"SITZPL\x8eTZE",
    b"STEHPL\x8eTZE",
    b"\x9aBERDACHUNG",
    b"FLUTLICHT",
    b"ANZEIGETAFEL",
    b"ZUSTAND",
    b"KOMFORT",
];

/// `value` with thousands separators and no padding.
fn number(fmt: NumberFormat, value: i32) -> Vec<u8> {
    let fmt = NumberFormat {
        no_separators: false,
        pad_width: 1,
        ..fmt
    };
    format_long_thousands(value, fmt)
}

/// An amount of a table: "-" for nothing, a minus for a loss and, with `plus`, a plus for a
/// gain.
fn amount(fmt: NumberFormat, value: i32, plus: bool) -> Vec<u8> {
    match value {
        0 => NONE.to_vec(),
        1.. if plus => [b"+".as_slice(), &number(fmt, value)].concat(),
        _ => number(fmt, value),
    }
}

/// The mark of an amount shown in thousands ([`amount_within`]).
const THOUSANDS: &[u8] = b" T";

/// [`amount`] for a column `width` pixels wide: an amount too wide for it is shown in
/// thousands, rounded and marked with [`THOUSANDS`].
fn amount_within(host: &Host, fmt: NumberFormat, value: i32, plus: bool, width: i16) -> Vec<u8> {
    let whole = amount(fmt, value, plus);
    if host.g.rastport_text_width(&host.rp, &whole) <= width {
        return whole;
    }
    [amount(fmt, thousands(value), plus).as_slice(), THOUSANDS].concat()
}

/// `value` in thousands, rounded half away from zero.
fn thousands(value: i32) -> i32 {
    ((i64::from(value) + i64::from(value.signum()) * 500) / 1000) as i32
}

/// `value` with the mod's currency.
fn money(fmt: NumberFormat, value: i32) -> Vec<u8> {
    [number(fmt, value).as_slice(), currency(true)].concat()
}

/// The sum of `kinds` in a column's sums.
fn total(row: &[i32; KINDS], kinds: &[Kind]) -> i32 {
    kinds
        .iter()
        .fold(0i32, |sum, &kind| sum.wrapping_add(row[kind as usize]))
}

/// A column's income, its expenses as a positive amount, and what is left.
fn result(row: &[i32; KINDS]) -> (i32, i32, i32) {
    let income = total(row, &Kind::INCOME);
    let expenses = total(row, &Kind::EXPENSES).wrapping_neg();
    (income, expenses, income.wrapping_sub(expenses))
}

/// The sums of the columns up to `last`.
fn so_far(sums: &Sums, last: usize) -> [i32; KINDS] {
    let mut all = [0i32; KINDS];
    for row in &sums[..=last.min(PERIODS - 1)] {
        for (sum, value) in all.iter_mut().zip(row) {
            *sum = sum.wrapping_add(*value);
        }
    }
    all
}

/// The months in capitals (font 2), January first.
const MONTHS_UPPER: [&[u8]; 12] = [
    b"JANUAR",
    b"FEBRUAR",
    b"M\x8eRZ",
    b"APRIL",
    b"MAI",
    b"JUNI",
    b"JULI",
    b"AUGUST",
    b"SEPTEMBER",
    b"OKTOBER",
    b"NOVEMBER",
    b"DEZEMBER",
];

/// A month's name in capitals.
fn month_name(period: usize) -> Vec<u8> {
    text!(MONTHS_UPPER[ledger::month_of(period)]).to_vec()
}

/// The first three letters of a month's name, for the season's table.
fn month_short(period: usize) -> Vec<u8> {
    // German names have three letters or more; a translation may be shorter.
    let name = text!(MONTHS_UPPER[ledger::month_of(period)]);
    name[..name.len().min(3)].to_vec()
}

/// The year column `period` of the season that started in `start_year` lies in.
fn year_of(period: usize, start_year: u16) -> u16 {
    start_year + u16::from(ledger::month_of(period) < 6)
}

/// "03.08." for a season's day.
fn date_text(day: u16) -> Vec<u8> {
    let (month, dom) = ledger::date(day);
    format!("{:02}.{:02}.", dom, month + 1).into_bytes()
}

/// A human manager's name or the bank, for the loans.
fn lender_name(state: &GameState, lender: u16) -> Vec<u8> {
    match state.managers.get(usize::from(lender)) {
        Some(manager) if usize::from(lender) != BANK => text_to_upper_de(manager.name()),
        _ => text!(BANK_NAME).to_vec(),
    }
}

/// What the statement says of a booking, in capitals.
fn entry_text(state: &GameState, fmt: NumberFormat, e: &Entry) -> Vec<u8> {
    let club = || text_to_upper_de(&club_name(state, e.arg as u8));
    let player = || match state.players.get(usize::from(e.arg)) {
        Some(player) => text_to_upper_de(player.name()),
        None => NONE.to_vec(),
    };
    let seen = || {
        if e.num == 0 {
            Vec::new()
        } else {
            let seen = number(fmt, i32::try_from(e.num).unwrap_or(i32::MAX));
            [b" (".as_slice(), &seen, b")"].concat()
        }
    };
    let with = |head: &[u8], tail: Vec<u8>| [head, &tail].concat();
    match e.text {
        Text::Unexplained => text!(b"SONSTIGE BUCHUNG").to_vec(),
        Text::GateLeague => with(text!(b"HEIMSPIEL "), [club(), seen()].concat()),
        Text::GateCup => with(
            crate::package::profile::caption(
                crate::package::profile::CupText::Home,
                text!(b"DFB-POKAL "),
            ),
            [club(), seen()].concat(),
        ),
        Text::GateCupAway => with(
            crate::package::profile::caption(
                crate::package::profile::CupText::Away,
                text!(b"DFB-POKAL BEI "),
            ),
            [club(), seen()].concat(),
        ),
        Text::GateEurope => with(text!(b"EUROPAPOKAL "), [club(), seen()].concat()),
        Text::GateFinal => with(text!(b"ENDSPIEL "), club()),
        Text::ShirtSponsor => text!(b"TRIKOTSPONSOR").to_vec(),
        Text::BoardSponsors => {
            let boards = number(fmt, i32::try_from(e.num).unwrap_or(0));
            let noun: &[u8] = if e.num == 1 {
                text!(b" BANDE)")
            } else {
                text!(b" BANDEN)")
            };
            [text!(b"BANDENWERBUNG ("), &boards, noun].concat()
        }
        Text::Television => text!(b"FERNSEHGELDER").to_vec(),
        Text::SponsorSubsidy => text!(b"SPONSOR-ZUSCHUSS").to_vec(),
        Text::SponsorBonus => text!(b"ERFOLGSPR\x8eMIE DER SPONSOREN").to_vec(),
        Text::Donations => text!(b"SPENDEN").to_vec(),
        Text::PlayerSold => with(text!(b"VERKAUF "), player()),
        Text::PlayerLeft => with(text!(b"ABL\x99SE "), player()),
        Text::SeasonBonus => text!(b"SAISONPR\x8eMIE").to_vec(),
        Text::TopScorer => text!(b"TORJ\x8eGERPR\x8eMIE").to_vec(),
        Text::FinalPrize => {
            let cup = text!(cup_names()[usize::from(e.arg).min(3)]);
            with(text!(b"FINALPR\x8eMIE "), text_to_upper_de(cup))
        }
        Text::CreditInterest => text!(b"GUTHABENZINSEN").to_vec(),
        Text::ManagersInterest => text!(b"ZINSEN DER MITSPIELER").to_vec(),
        Text::Wages => {
            let paid = number(fmt, i32::try_from(e.num).unwrap_or(0));
            [text!(b"GEH\x8eLTER ("), &paid, text!(b" SPIELER)")].concat()
        }
        Text::Administration => text!(b"VERWALTUNG").to_vec(),
        Text::Travel => text!(b"REISEKOSTEN").to_vec(),
        Text::StadiumRunning => text!(b"STADIONBETRIEB").to_vec(),
        Text::Building => {
            // i18n: asked BUILDINGS
            let item = BUILDINGS
                .get(usize::from(e.arg))
                .map_or(NONE, |&item| text!(item));
            with(text!(b"STADIONAUSBAU: "), item.to_vec())
        }
        Text::TrainingRunning => text!(b"TRAININGSBETRIEB").to_vec(),
        Text::TrainingCamp => {
            // The camp's name comes first: a narrow column keeps it and drops the bracket.
            let camp = text!(super::training::camp_name(usize::from(e.arg)));
            let camp = text_to_upper_de(camp);
            [camp.as_slice(), text!(b" (TRAININGSLAGER)")].concat()
        }
        Text::Advertising => text!(b"WERBUNG").to_vec(),
        Text::PlayerBought => with(text!(b"KAUF "), player()),
        Text::PlayerLoaned => with(text!(b"LEIHE "), player()),
        Text::LoanInterest => with(text!(b"KREDITZINSEN "), lender_name(state, e.arg)),
        Text::LoanInterestMonth => text!(b"KREDITZINSEN (MONATSABRECHNUNG)").to_vec(),
        Text::Overdraft => text!(b"\x9aBERZIEHUNGSZINSEN").to_vec(),
        Text::WealthCharge => text!(b"VERM\x99GENSABGABE").to_vec(),
        Text::ChristmasBonus => text!(b"WEIHNACHTSGELD").to_vec(),
        Text::Hooligans => text!(b"RANDALE: SCH\x8eDEN").to_vec(),
        Text::ForfeitFine => text!(b"STRAFE F\x9aR SPIELWERTUNG").to_vec(),
        Text::Restart => text!(b"NEUANFANG").to_vec(),
        Text::Rounding => text!(b"AUSGLEICH").to_vec(),
        Text::LoanTaken => with(text!(b"KREDIT VON "), lender_name(state, e.arg)),
        Text::LoanRepaid => with(text!(b"TILGUNG AN "), lender_name(state, e.arg)),
        Text::LoanGiven => with(text!(b"KREDIT AN "), lender_name(state, e.arg)),
        Text::LoanReturned => with(text!(b"TILGUNG VON "), lender_name(state, e.arg)),
    }
}

/// A line of the statement.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    /// The booking; `None` for the balance carried over, the sum or the balance at the end.
    entry: Option<Entry>,
    /// The text of a line without a booking.
    note: &'static [u8],
    amount: Option<i32>,
    balance: Option<i32>,
}

/// The lines of the statement of column `period` (`None`: the whole season), of all kinds
/// or of `filter`: the balance before, the bookings with the balance after each, and the
/// balance at the end. With a filter the balances make no sense: the lines end with the sum.
fn statement(book: &Book, period: Option<usize>, filter: Option<Kind>, now: usize) -> Vec<Line> {
    let shown = |e: &&Entry| period.is_none_or(|p| ledger::period(e.day) == p);
    let mut balance = match period {
        Some(p) if p > 0 => book.closing(p - 1),
        _ => book.opening,
    };
    let mut lines = Vec::new();
    if filter.is_none() {
        // A book begun in the middle of a season (a save from before the books) knows of
        // nothing before its first day.
        let begun = ledger::period(book.started);
        let note = if book.started > 0 && period.is_none_or(|p| p <= begun) {
            BOOK_START
        } else if period.is_none_or(|p| p == 0) {
            SEASON_START
        } else {
            CARRIED
        };
        lines.push(Line {
            entry: None,
            note,
            amount: None,
            balance: Some(balance),
        });
    }
    let mut sum = 0i32;
    for e in book.entries.iter().filter(shown) {
        balance = balance.wrapping_add(e.amount);
        if filter.is_some_and(|kind| e.text.kind() != kind) {
            continue;
        }
        sum = sum.wrapping_add(e.amount);
        lines.push(Line {
            entry: Some(*e),
            note: b"",
            amount: Some(e.amount),
            balance: filter.is_none().then_some(balance),
        });
    }
    lines.push(match filter {
        Some(_) => Line {
            entry: None,
            note: SUM,
            amount: Some(sum),
            balance: None,
        },
        None => Line {
            entry: None,
            note: if period.is_none_or(|p| p >= now) {
                TODAY
            } else {
                MONTH_END
            },
            amount: None,
            balance: Some(balance),
        },
    });
    lines
}

/// What the screens show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Season,
    Month,
    Statement,
}

/// Where the manager is in the screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct View {
    page: Page,
    /// The column of the month's page.
    month: usize,
    /// The column of the statement; `None`: the whole season.
    period: Option<usize>,
    /// The kind the statement shows; `None`: all.
    filter: Option<Kind>,
    /// The statement's page.
    sheet: usize,
}

/// The next choice of the statement's kind after `filter`: the kinds that have bookings in
/// their order, then all again.
fn next_filter(book: &Book, filter: Option<Kind>) -> Option<Kind> {
    let used = |kind: &Kind| book.entries.iter().any(|e| e.text.kind() == *kind);
    let from = filter.map_or(0, |kind| kind as usize + 1);
    Kind::ALL[from..].iter().copied().find(used)
}

/// The statement's column `steps` (1 or -1) after `period`: the months that have begun,
/// then the whole season.
fn step_period(period: Option<usize>, now: usize, steps: i32) -> Option<usize> {
    let count = now as i32 + 2;
    let at = period.map_or(now as i32 + 1, |p| p as i32);
    let next = (at + steps).rem_euclid(count);
    (next <= now as i32).then_some(next as usize)
}

/// `text` for a column of `width` pixels: whole when it fits, else without the bracket at its
/// end, else cut.
fn shortened(host: &Host, text: &[u8], width: i16) -> Vec<u8> {
    fit(
        host,
        without_bracket(text, |t| host.g.rastport_text_width(&host.rp, t) <= width),
        width,
    )
}

/// `text`, or without the bracket at its end when `fits` refuses it whole.
fn without_bracket(text: &[u8], fits: impl Fn(&[u8]) -> bool) -> &[u8] {
    let bracket = text
        .iter()
        .rposition(|&c| c == b'(')
        .filter(|_| text.ends_with(b")"));
    match bracket {
        Some(at) if !fits(text) => text[..at].trim_ascii_end(),
        _ => text,
    }
}

/// `text` ending at `right`.
fn right_text(host: &mut Host, text: &[u8], right: i16, y: i16, color: u8) {
    let width = host.g.rastport_text_width(&host.rp, text);
    text_at(host, text, right - width, y, color);
}

/// An amount of a table in the column that ends at `right` and is `width` pixels wide.
fn cell(host: &mut Host, value: i32, plus: bool, right: i16, width: i16, y: i16, color: u8) {
    let fmt = host.number_format();
    let text = amount_within(host, fmt, value, plus, width);
    right_text(host, &text, right, y, color);
}

/// A panel's title in font 1 with its line; font 2 is selected for the page.
fn title(host: &mut Host, text: &[u8], x: i16) {
    host.set_font(1);
    text_at(host, text, x, TITLE_Y, GOLD);
    let width = host.g.rastport_text_width(&host.rp, text);
    line(
        host,
        x,
        (TITLE_Y + 2) as u8,
        x + width,
        (TITLE_Y + 2) as u8,
        GOLD,
    );
    host.set_font(2);
}

/// A rule across a panel from `x0` to `x1`.
fn rule(host: &mut Host, x0: i16, x1: i16, y: i16) {
    line(host, x0, y as u8, x1, y as u8, QUIET);
}

/// The colour of a gain or a loss.
fn tone(value: i32) -> u8 {
    if value < 0 { LOSS } else { GAIN }
}

/// The text buttons of a page by button number: the three pages, the statement's filter,
/// and the steps through months and pages.
fn button_labels(view: &View, sheets: usize) -> [(&'static [u8], bool); 8] {
    let mut labels: [(&[u8], bool); 8] = [(b"", false); 8];
    // i18n: asked TABS
    for (i, tab) in TABS.into_iter().enumerate() {
        labels[i] = (text!(tab), view.page as usize == i);
    }
    match view.page {
        Page::Season => {}
        Page::Month => {
            labels[4].0 = text!(STEP_BUTTONS[0]);
            labels[5].0 = text!(STEP_BUTTONS[1]);
        }
        Page::Statement => {
            labels[3].0 = text!(FILTER_BUTTON);
            labels[4].0 = text!(STEP_BUTTONS[0]);
            labels[5].0 = text!(STEP_BUTTONS[1]);
            if sheets > 1 {
                labels[6].0 = text!(STEP_BUTTONS[2]);
                labels[7].0 = text!(STEP_BUTTONS[3]);
            }
        }
    }
    labels
}

fn button_xy(i: usize) -> (i16, i16) {
    (BUTTON_X[i % 4], BUTTON_Y[(i / 4) % 2])
}

/// The text button under the pointer.
fn button_hit(labels: &[(&[u8], bool); 8], mx: i16, my: i16) -> Option<usize> {
    (0..labels.len()).find(|&i| {
        let (x, y) = button_xy(i);
        !labels[i].0.is_empty()
            && x < mx
            && x + BUTTON_HIT.0 > mx
            && y < my
            && y + BUTTON_HIT.1 > my
    })
}

/// The panel below the page: `status` texts as `(x, text, colour)` and the buttons.
fn bar(host: &mut Host, status: &[(i16, Vec<u8>, u8)], labels: &[(&[u8], bool); 8]) {
    let (x, y, w, h) = BAR;
    panel(host, x, y, w, h, false);
    for (x, text, color) in status {
        text_at(host, text, *x, STATUS_Y, *color);
    }
    for (i, (label, selected)) in labels.iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        let (x, y) = button_xy(i);
        let color = if *selected { GOLD } else { TEXT };
        TextButtons::default().register(host, x, y, label, color);
    }
}

/// The row of a list under the pointer, for rows of [`ROW`] pixels with the first baseline
/// at `first`.
fn row_at(my: i16, first: i16) -> Option<usize> {
    let top = first - ROW + 2;
    (my >= top).then(|| usize::try_from((my - top) / ROW).unwrap_or(usize::MAX))
}

// ---- the season ------------------------------------------------------------------------

/// Right edges of the season's columns: income, expenses, balance, the year before; and
/// the width of each.
const SEASON_COLS: [i16; 4] = [84, 130, 177, 223];
const SEASON_COL_W: i16 = 43;
/// The chart: the left edge of the first month's bar, a month's width and a bar's, the
/// zero line of the bars and their height, the highest and the lowest line of the account's
/// course.
const BARS_X: i16 = CHART.0 + 5;
const MONTH_W: i16 = 6;
const BAR_W: i16 = 4;
const BARS_ZERO: i16 = CHART.1 + 71;
const BARS_H: i32 = 36;
const COURSE_TOP: i16 = CHART.1 + 141;
const COURSE_BOTTOM: i16 = CHART.1 + 172;

fn season_draw(host: &mut Host, state: &GameState, book: &Book, view: &View, now: usize) {
    let fmt = host.number_format();
    let (x, y, w, h) = TABLE;
    panel(host, x, y, w, h, false);
    let mut head = text!(SEASON_TITLE).to_vec();
    cat(&mut head, &season_name(state.start_year));
    title(host, &head, LEFT);
    text_at(host, text!(b"MONAT"), LEFT, HEAD_Y, GOLD);
    let heads = [
        text!(INCOME),
        text!(EXPENSES),
        text!(BALANCE),
        text!(LAST_YEAR),
    ];
    for (i, (head, right)) in heads.into_iter().zip(SEASON_COLS).enumerate() {
        right_text(host, head, right, HEAD_Y, if i == 3 { QUIET } else { GOLD });
    }
    rule(host, LEFT, TABLE.0 + TABLE.2 - 6, HEAD_Y + 2);

    let sums = book.sums();
    let past = book.previous.as_ref();
    let mut all = [0i32; 4];
    let [c0, c1, c2, c3] = SEASON_COLS;
    let w = SEASON_COL_W;
    for (period, month) in sums.iter().enumerate() {
        let y = FIRST_Y + period as i16 * ROW;
        let before = past.map(|p| result(&p.sums[period]).2);
        let mut name = month_short(period);
        if period > now {
            text_at(host, &name, LEFT, y, QUIET);
            for right in [c0, c1, c2] {
                right_text(host, NONE, right, y, QUIET);
            }
        } else {
            let (income, expenses, left) = result(month);
            let color = if period == now { GOLD } else { TEXT };
            if period == now {
                cat(&mut name, RUNNING);
            }
            text_at(host, &name, LEFT, y, color);
            cell(host, income, false, c0, w, y, color);
            cell(host, expenses, false, c1, w, y, color);
            cell(host, left, true, c2, w, y, tone(left));
            for (sum, value) in all.iter_mut().zip([income, expenses, left]) {
                *sum = sum.wrapping_add(value);
            }
            all[3] = all[3].wrapping_add(before.unwrap_or(0));
        }
        match before {
            Some(before) => cell(host, before, true, c3, w, y, QUIET),
            None => right_text(host, NONE, c3, y, QUIET),
        }
    }
    let y = FIRST_Y + PERIODS as i16 * ROW;
    rule(host, LEFT, TABLE.0 + TABLE.2 - 6, y - 5);
    text_at(host, text!(SUM), LEFT, y + 3, GOLD);
    cell(host, all[0], false, c0, w, y + 3, GOLD);
    cell(host, all[1], false, c1, w, y + 3, GOLD);
    cell(host, all[2], true, c2, w, y + 3, tone(all[2]));
    if let Some(past) = past {
        cell(host, all[3], true, c3, w, y + 3, QUIET);
        let mut label = text!(LAST_SEASON).to_vec();
        cat(&mut label, &season_name(state.start_year.wrapping_sub(1)));
        cat(&mut label, text!(WHOLE));
        text_at(host, &label, LEFT, y + 3 + ROW, QUIET);
        let whole = result(&so_far(&past.sums, PERIODS - 1)).2;
        cell(host, whole, true, c3, w, y + 3 + ROW, QUIET);
    }
    text_at(host, text!(RUNNING_NOTE), LEFT, y + 3 + 3 * ROW, QUIET);
    text_at(host, text!(CREDIT_NOTE), LEFT, y + 3 + 4 * ROW, QUIET);

    chart_draw(host, book, &sums, now);
    let debts = credit_sum(
        &state.managers[state.current_manager as usize],
        CreditField::Principal,
        None,
    );
    let status = [
        (8, [text!(ACCOUNT), b" "].concat(), TEXT),
        (56, money(fmt, book.balance()), GOLD),
        (128, [text!(DEBTS), b" "].concat(), TEXT),
        (168, money(fmt, debts), QUIET),
    ];
    let labels = button_labels(view, 1);
    bar(host, &status, &labels);
    text_at(host, text!(SEASON_HINT), 8, BUTTON_Y[1] + 8, QUIET);
}

/// The chart beside the season's table: a bar up for the income and one down for the
/// expenses of each month, with marks for the year before, and below the course of the
/// account, the year before in the quiet colour.
fn chart_draw(host: &mut Host, book: &Book, sums: &Sums, now: usize) {
    let (x, y, w, h) = CHART;
    panel(host, x, y, w, h, false);
    title(host, text!(COURSE), CHART.0 + 5);
    let past = book.previous.as_ref();
    let months: Vec<(i32, i32)> = (0..PERIODS)
        .map(|p| {
            let (income, expenses, _) = result(&sums[p]);
            (income, expenses)
        })
        .collect();
    let before: Vec<(i32, i32)> = (0..PERIODS)
        .map(|p| {
            past.map_or((0, 0), |past| {
                let (income, expenses, _) = result(&past.sums[p]);
                (income, expenses)
            })
        })
        .collect();
    let most = months
        .iter()
        .chain(&before)
        .flat_map(|&(a, b)| [a, b])
        .max()
        .unwrap_or(0)
        .max(1);
    let high = |value: i32| (i64::from(value.max(0)) * i64::from(BARS_H) / i64::from(most)) as i16;
    text_at(host, text!(INCOME), CHART.0 + 5, HEAD_Y, GAIN);
    // The first letters of the months, July first; a translation that is not one letter
    // per month is not used.
    let letters = match text!(MONTH_LETTERS) {
        letters if letters.len() == PERIODS => letters,
        _ => MONTH_LETTERS,
    };
    for (p, (&(income, expenses), &(income_before, expenses_before))) in
        months.iter().zip(&before).enumerate()
    {
        let x = BARS_X + p as i16 * MONTH_W;
        if p <= now {
            if high(income) > 0 {
                fill(
                    host,
                    x,
                    BARS_ZERO - high(income),
                    x + BAR_W - 1,
                    BARS_ZERO - 1,
                    GAIN,
                );
            }
            if high(expenses) > 0 {
                fill(
                    host,
                    x,
                    BARS_ZERO + 1,
                    x + BAR_W - 1,
                    BARS_ZERO + high(expenses),
                    LOSS,
                );
            }
        }
        if past.is_some() {
            let up = (BARS_ZERO - high(income_before)) as u8;
            let down = (BARS_ZERO + high(expenses_before)) as u8;
            line(host, x - 1, up, x + BAR_W, up, TEXT);
            line(host, x - 1, down, x + BAR_W, down, TEXT);
        }
        let letter = &letters[p..=p];
        let color = if p == now { GOLD } else { QUIET };
        text_at(host, letter, x, BARS_ZERO + BARS_H as i16 + 9, color);
    }
    let right = BARS_X + PERIODS as i16 * MONTH_W - 2;
    line(
        host,
        BARS_X - 1,
        BARS_ZERO as u8,
        right,
        BARS_ZERO as u8,
        TEXT,
    );
    text_at(
        host,
        text!(EXPENSES),
        CHART.0 + 5,
        BARS_ZERO + BARS_H as i16 + 19,
        LOSS,
    );

    // The course of the account: the balance at the end of each month, between the lowest
    // and the highest of them.
    let label_y = COURSE_TOP - 6;
    text_at(host, text!(ACCOUNT), CHART.0 + 5, label_y, GOLD);
    let course: Vec<i32> = (0..=now.min(PERIODS - 1))
        .map(|p| book.closing(p))
        .collect();
    let mut course_before = Vec::new();
    if let Some(past) = past {
        // The quiet line's name, below the chart.
        right_text(
            host,
            text!(LAST_YEAR),
            CHART.0 + CHART.2 - 4,
            COURSE_BOTTOM + 11,
            QUIET,
        );
        let mut balance = past.opening;
        for row in &past.sums {
            balance = balance.wrapping_add(total(row, &Kind::ALL));
            course_before.push(balance);
        }
    }
    let levels = course_levels(&[&course, &course_before]);
    let base = (COURSE_BOTTOM + 3) as u8;
    line(host, BARS_X - 1, base, right, base, TEXT);
    if let Some(zero) = levels(0) {
        line(host, BARS_X - 1, zero, right, zero, QUIET);
    }
    let middle = |p: usize| BARS_X + p as i16 * MONTH_W + BAR_W / 2;
    for (points, color) in [(&course_before, QUIET), (&course, GOLD)] {
        let at = |value: i32| levels(value).unwrap_or(COURSE_BOTTOM as u8);
        for (p, pair) in points.windows(2).enumerate() {
            line(
                host,
                middle(p),
                at(pair[0]),
                middle(p + 1),
                at(pair[1]),
                color,
            );
        }
        if let [only] = points[..] {
            line(
                host,
                middle(0) - 1,
                at(only),
                middle(0) + 1,
                at(only),
                color,
            );
        }
    }
}

/// The screen line of a balance in the chart of the account's course for the balances
/// `courses`: the lowest of them on [`COURSE_BOTTOM`], the highest on [`COURSE_TOP`], all on
/// the middle when they are the same. `None` for a balance outside of them.
fn course_levels(courses: &[&Vec<i32>]) -> impl Fn(i32) -> Option<u8> + use<> {
    let all = || courses.iter().flat_map(|c| c.iter().copied());
    let low = i64::from(all().min().unwrap_or(0));
    let high = i64::from(all().max().unwrap_or(0));
    let (top, bottom) = (i64::from(COURSE_TOP), i64::from(COURSE_BOTTOM));
    move |value: i32| {
        let value = i64::from(value);
        if value < low || value > high {
            None
        } else if high == low {
            Some(((top + bottom) / 2) as u8)
        } else {
            Some((bottom - (value - low) * (bottom - top) / (high - low)) as u8)
        }
    }
}

// ---- the month -------------------------------------------------------------------------

/// Right edges of the month's columns: the month, the same month a year before, the season
/// so far and the season before up to that month.
const MONTH_COLS: [i16; 4] = [170, 215, 263, 310];
/// The width of each of [`MONTH_COLS`].
const MONTH_COL_W: [i16; 4] = [43, 42, 45, 44];
/// The baselines of the month's page: the two heads and the balance; the kinds follow their
/// head row by row and the sum follows them.
const INCOME_HEAD_Y: i16 = HEAD_Y;
const EXPENSES_HEAD_Y: i16 = INCOME_HEAD_Y + (Kind::INCOME.len() as i16 + 2) * ROW + 4;
const RESULT_Y: i16 = EXPENSES_HEAD_Y + (Kind::EXPENSES.len() as i16 + 2) * ROW + 5;

/// The four amounts of a kind on the month's page ([`MONTH_COLS`]).
fn month_values(sums: &Sums, past: Option<&Sums>, month: usize, kind: Kind) -> [i32; 4] {
    let k = kind as usize;
    [
        sums[month][k],
        past.map_or(0, |p| p[month][k]),
        so_far(sums, month)[k],
        past.map_or(0, |p| so_far(p, month)[k]),
    ]
}

fn month_draw(host: &mut Host, state: &GameState, book: &Book, view: &View, now: usize) {
    let fmt = host.number_format();
    let (x, y, w, h) = MAIN;
    panel(host, x, y, w, h, false);
    let month = view.month;
    let mut head = text!(MONTH_TITLE).to_vec();
    cat(&mut head, text!(MONTHS[ledger::month_of(month)]));
    cat(
        &mut head,
        format!(" {}", year_of(month, state.start_year)).as_bytes(),
    );
    if month == now {
        cat(&mut head, RUNNING);
    }
    title(host, &head, LEFT);
    let sums = book.sums();
    let past = book.previous.as_ref().map(|p| &p.sums);
    let right = MAIN.0 + MAIN.2 - 6;
    let colors = [TEXT, QUIET, TEXT, QUIET];
    let mut left_over = [0i32; 4];
    for (name, head_y, kinds, sign) in [
        (text!(INCOME), INCOME_HEAD_Y, &Kind::INCOME[..], 1),
        (text!(EXPENSES), EXPENSES_HEAD_Y, &Kind::EXPENSES[..], -1),
    ] {
        text_at(host, name, LEFT, head_y, GOLD);
        let heads: [&[u8]; 4] = [
            &month_name(month),
            text!(LAST_YEAR),
            text!(SEASON),
            text!(LAST_YEAR),
        ];
        for (i, head) in heads.into_iter().enumerate() {
            let color = if i % 2 == 0 { GOLD } else { QUIET };
            right_text(host, head, MONTH_COLS[i], head_y, color);
        }
        rule(host, LEFT, right, head_y + 2);
        let mut all = [0i32; 4];
        for (i, &kind) in kinds.iter().enumerate() {
            let y = head_y + (i as i16 + 1) * ROW + 2;
            let values = month_values(&sums, past, month, kind).map(|v| v.wrapping_mul(sign));
            let empty = values.iter().all(|&v| v == 0);
            text_at(
                host,
                kind_name(kind),
                LEFT,
                y,
                if empty { QUIET } else { TEXT },
            );
            for (c, value) in values.into_iter().enumerate() {
                all[c] = all[c].wrapping_add(value);
                // An expense that brought money shows its sign.
                cell(
                    host,
                    value,
                    false,
                    MONTH_COLS[c],
                    MONTH_COL_W[c],
                    y,
                    colors[c],
                );
            }
        }
        let y = head_y + (kinds.len() as i16 + 1) * ROW + 2;
        text_at(host, &[text!(SUM), b" ", name].concat(), LEFT, y, GOLD);
        for (c, value) in all.into_iter().enumerate() {
            let color = if c % 2 == 0 { GOLD } else { QUIET };
            cell(host, value, false, MONTH_COLS[c], MONTH_COL_W[c], y, color);
            left_over[c] = left_over[c].wrapping_add(value.wrapping_mul(sign));
        }
    }
    rule(host, LEFT, right, RESULT_Y - 7);
    text_at(host, text!(BALANCE), LEFT, RESULT_Y, GOLD);
    for (c, value) in left_over.into_iter().enumerate() {
        let color = if c % 2 == 0 { tone(value) } else { QUIET };
        cell(
            host,
            value,
            true,
            MONTH_COLS[c],
            MONTH_COL_W[c],
            RESULT_Y,
            color,
        );
    }

    let opening = if month == 0 {
        book.opening
    } else {
        book.closing(month - 1)
    };
    let credits = sums[month][Kind::Credit as usize];
    let status = [
        (8, [text!(START), &money(fmt, opening)].concat(), TEXT),
        (
            98,
            [text!(CREDITS), &amount(fmt, credits, true)].concat(),
            QUIET,
        ),
        (
            176,
            [text!(END), &money(fmt, book.closing(month))].concat(),
            GOLD,
        ),
    ];
    let labels = button_labels(view, 1);
    bar(host, &status, &labels);
    text_at(host, text!(MONTH_HINT), BUTTON_X[2], BUTTON_Y[1] + 8, QUIET);
}

/// The kind of the month's page under the pointer.
fn month_kind_at(my: i16) -> Option<Kind> {
    for (head_y, kinds) in [
        (INCOME_HEAD_Y, &Kind::INCOME[..]),
        (EXPENSES_HEAD_Y, &Kind::EXPENSES[..]),
    ] {
        if let Some(row) = row_at(my, head_y + ROW + 2)
            && row < kinds.len()
        {
            return Some(kinds[row]);
        }
    }
    None
}

// ---- the statement ---------------------------------------------------------------------

/// The statement's columns: the day, the text, the kind, and the right edges of the amount
/// and of the balance.
const DAY_X: i16 = LEFT;
const TEXT_X: i16 = 37;
const KIND_X: i16 = 166;
const AMOUNT_RIGHT: i16 = 261;
const BALANCE_RIGHT: i16 = 310;

fn statement_draw(
    host: &mut Host,
    state: &GameState,
    book: &Book,
    view: &View,
    now: usize,
) -> usize {
    let fmt = host.number_format();
    let (x, y, w, h) = MAIN;
    panel(host, x, y, w, h, false);
    let mut head = text!(STATEMENT_TITLE).to_vec();
    match view.period {
        Some(p) => {
            cat(&mut head, text!(MONTHS[ledger::month_of(p)]));
            cat(
                &mut head,
                format!(" {}", year_of(p, state.start_year)).as_bytes(),
            );
        }
        None => {
            cat(&mut head, text!(WHOLE_SEASON));
            cat(&mut head, &season_name(state.start_year));
        }
    }
    title(host, &head, LEFT);
    text_at(host, text!(DATE), DAY_X, HEAD_Y, GOLD);
    text_at(host, text!(BOOKING), TEXT_X, HEAD_Y, GOLD);
    // A statement of one kind needs neither the kind's column nor the balance.
    let text_width = match view.filter {
        Some(_) => AMOUNT_RIGHT - 48 - TEXT_X,
        None => {
            text_at(host, text!(KIND), KIND_X, HEAD_Y, GOLD);
            right_text(host, text!(ACCOUNT), BALANCE_RIGHT, HEAD_Y, GOLD);
            KIND_X - TEXT_X - 3
        }
    };
    right_text(host, text!(AMOUNT), AMOUNT_RIGHT, HEAD_Y, GOLD);
    rule(host, LEFT, MAIN.0 + MAIN.2 - 6, HEAD_Y + 2);

    let lines = statement(book, view.period, view.filter, now);
    let sheets = lines.len().div_ceil(ROWS).max(1);
    let sheet = view.sheet.min(sheets - 1);
    for (i, line) in lines.iter().skip(sheet * ROWS).take(ROWS).enumerate() {
        let y = FIRST_Y + i as i16 * ROW;
        match &line.entry {
            Some(e) => {
                text_at(host, &date_text(e.day), DAY_X, y, QUIET);
                let text = shortened(host, &entry_text(state, fmt, e), text_width);
                text_at(host, &text, TEXT_X, y, TEXT);
                if view.filter.is_none() {
                    text_at(host, text_short(e.text), KIND_X, y, QUIET);
                }
            }
            None => {
                // The note is kept and compared in German and asked for here.
                // i18n: asked BOOK_START, SEASON_START, CARRIED, MONTH_END, TODAY
                let mut note = text!(line.note).to_vec();
                if let (Some(kind), true) = (view.filter, line.note == SUM) {
                    cat(&mut note, b" ");
                    cat(&mut note, kind_name(kind));
                }
                let color = if line.amount.is_none() && i + sheet * ROWS == 0 {
                    QUIET
                } else {
                    GOLD
                };
                text_at(host, &note, TEXT_X, y, color);
            }
        }
        if let Some(value) = line.amount {
            let color = if line.entry.is_some() {
                tone(value)
            } else {
                GOLD
            };
            right_text(host, &amount(fmt, value, true), AMOUNT_RIGHT, y, color);
        }
        if let Some(value) = line.balance {
            let color = match (&line.entry, value < 0) {
                (_, true) => LOSS,
                (Some(_), false) => TEXT,
                (None, false) if i + sheet * ROWS == 0 => QUIET,
                (None, false) => GOLD,
            };
            right_text(host, &number(fmt, value), BALANCE_RIGHT, y, color);
        }
    }

    let filter = view.filter.map_or(text!(ALL_KINDS), kind_name);
    let mut page = text!(PAGE).to_vec();
    cat(&mut page, &number(fmt, sheet as i32 + 1));
    // i18n: asked OF
    cat(&mut page, text!(OF));
    cat(&mut page, &number(fmt, sheets as i32));
    let status = [
        (8, [text!(KIND), b": ", filter].concat(), TEXT),
        (188, page, QUIET),
    ];
    let labels = button_labels(view, sheets);
    bar(host, &status, &labels);
    sheets
}

// ---- the screens -----------------------------------------------------------------------

/// Waits for a click: the exit icon (`None`, also in automatic play) or a left click at
/// the returned position.
fn wait_click(host: &mut Host, session: &Session, exit: [i16; 4]) -> Run<Option<(i16, i16)>> {
    loop {
        let ev = host.input_poll_mouse()?;
        let (mx, my) = host.mouse_xy();
        if Ui::hit_test_buttons(&[exit], 1, mx, my, Some(ev as i16)) == 1 || session.auto_play {
            ui_wait_right_click_button(host, EXIT.0, EXIT.1, session.auto_play)?;
            return Ok(None);
        }
        if ev == LEFT_DOWN {
            return Ok(Some((mx, my)));
        }
    }
}

/// The finances of the current manager: the season, from which the months and the
/// statement open. The exit icon leads back to the office.
pub fn screen_finance(host: &mut Host, session: &mut Session, state: &mut GameState) -> Run<()> {
    host.number_pad = 1;
    // The book ends at the balance, whatever the game did not tell it of.
    session.rt.ledger.borrow_mut().settle(state);
    let m = state.current_manager as usize;
    let book = session.rt.ledger.borrow().of(m).clone();
    let now = ledger::period(u16::try_from(state.day_counter.max(0)).unwrap_or(0));
    for (entry, [r, g, b]) in [(GAIN, GAIN_RGB), (LOSS, LOSS_RGB)] {
        host.g.palette_set_entry(entry, r, g, b);
    }
    let mut view = View {
        page: Page::Season,
        month: now,
        period: Some(now),
        filter: None,
        sheet: 0,
    };
    let mut first = true;
    loop {
        if !first {
            // The next page starts on the office's background like the first one.
            office_show_cached_background(host)?;
            host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
        }
        first = false;
        let exit = icon(host, EXIT.0, EXIT.1, 0x22);
        let mut sheets = 1;
        match view.page {
            Page::Season => season_draw(host, state, &book, &view, now),
            Page::Month => month_draw(host, state, &book, &view, now),
            Page::Statement => {
                sheets = statement_draw(host, state, &book, &view, now);
                view.sheet = view.sheet.min(sheets - 1);
            }
        }
        host.screen_fade(1)?;
        let labels = button_labels(&view, sheets);
        loop {
            let Some((mx, my)) = wait_click(host, session, exit)? else {
                return Ok(());
            };
            let before = view;
            match button_hit(&labels, mx, my) {
                Some(0) => view.page = Page::Season,
                Some(1) => view.page = Page::Month,
                Some(2) => {
                    view.page = Page::Statement;
                    if before.page != Page::Statement {
                        view.period = Some(view.month);
                        view.filter = None;
                        view.sheet = 0;
                    }
                }
                Some(3) => {
                    view.filter = next_filter(&book, view.filter);
                    view.sheet = 0;
                }
                Some(b @ (4 | 5)) => {
                    let steps = if b == 4 { -1 } else { 1 };
                    if view.page == Page::Month {
                        let count = now as i32 + 1;
                        view.month = (view.month as i32 + steps).rem_euclid(count) as usize;
                    } else {
                        view.period = step_period(view.period, now, steps);
                        view.sheet = 0;
                    }
                }
                Some(6) => view.sheet = (view.sheet + sheets - 1) % sheets,
                Some(7) => view.sheet = (view.sheet + 1) % sheets,
                Some(_) => {}
                None => {
                    let inside = mx > MAIN.0 && mx < MAIN.0 + MAIN.2;
                    match view.page {
                        // A click on a month that has begun opens it.
                        Page::Season if inside && mx < TABLE.0 + TABLE.2 => {
                            if let Some(row) = row_at(my, FIRST_Y)
                                && row <= now
                            {
                                view.month = row;
                                view.page = Page::Month;
                            }
                        }
                        // A click on a kind opens its bookings of the season.
                        Page::Month if inside => {
                            if let Some(kind) = month_kind_at(my) {
                                view.page = Page::Statement;
                                view.period = None;
                                view.filter = Some(kind);
                                view.sheet = 0;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if view != before {
                host.input_wait_release()?;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_game::ledger::Ledger;

    fn fmt() -> NumberFormat {
        NumberFormat::default()
    }

    /// A game with one manager and a book of three bookings in two months.
    fn game() -> (GameState, Book) {
        let mut s = GameState::program_start();
        s.manager_count = 1;
        s.start_year = 2026;
        s.day_counter = 0;
        s.managers[0].balance = 1000;
        let mut ledger = Ledger::default();
        ledger.settle(&s);
        for (day, text, value) in [
            (1, Text::Wages, -400),
            (10, Text::GateLeague, 900),
            (12, Text::LoanTaken, 250),
        ] {
            s.day_counter = day;
            s.managers[0].balance += value;
            ledger.book(&s, 0, text, 4, 22, value);
        }
        (s, ledger.of(0).clone())
    }

    /// Amounts: nothing is a dash, a loss has its minus, a gain a plus where it is asked for.
    #[test]
    fn amounts_show_their_sign() {
        assert_eq!(amount(fmt(), 0, true), b"-");
        assert_eq!(amount(fmt(), 1_234_567, false), b"1.234.567");
        assert_eq!(amount(fmt(), 1_234_567, true), b"+1.234.567");
        assert_eq!(amount(fmt(), -50_000, true), b"-50.000");
        assert_eq!(money(fmt(), 7), [b"7".as_slice(), currency(true)].concat());
        assert_eq!(thousands(123_456_499), 123_456);
        assert_eq!(thousands(123_456_500), 123_457);
        assert_eq!(thousands(-1_500), -2);
        assert_eq!(thousands(-1_499), -1);
        assert_eq!(thousands(i32::MAX), 2_147_484);
        assert_eq!(thousands(i32::MIN), -2_147_484);
        assert_eq!(month_short(0), b"JUL");
        assert_eq!(month_short(8), b"M\x8eR");
        assert_eq!(month_name(11), b"JUNI");
    }

    /// A column's result: loans are neither income nor expense.
    #[test]
    fn the_result_leaves_out_the_loans() {
        let (_, book) = game();
        let sums = book.sums();
        assert_eq!(result(&sums[0]), (0, 400, -400));
        assert_eq!(result(&sums[1]), (900, 0, 900));
        assert_eq!(sums[1][Kind::Credit as usize], 250);
        assert_eq!(result(&so_far(&sums, 1)), (900, 400, 500));
        assert_eq!(result(&so_far(&sums, PERIODS - 1)), (900, 400, 500));
    }

    /// The statement of a month starts with the balance carried over and ends at the balance
    /// after its last booking; with a filter it lists that kind and its sum.
    #[test]
    fn the_statement_carries_the_balance() {
        let (_, book) = game();
        let first = statement(&book, Some(0), None, 1);
        assert_eq!(first.len(), 3);
        assert_eq!(
            (first[0].note, first[0].balance),
            (SEASON_START, Some(1000))
        );
        assert_eq!((first[1].amount, first[1].balance), (Some(-400), Some(600)));
        assert_eq!((first[2].note, first[2].balance), (MONTH_END, Some(600)));
        let second = statement(&book, Some(1), None, 1);
        assert_eq!((second[0].note, second[0].balance), (CARRIED, Some(600)));
        assert_eq!(second[2].balance, Some(1750));
        assert_eq!((second[3].note, second[3].balance), (TODAY, Some(1750)));
        let whole = statement(&book, None, None, 1);
        assert_eq!(whole.len(), 5);
        assert_eq!(whole[4].balance, Some(book.balance()));
        // A book begun on a later day says so for its first month and for the season.
        let mut late = book.clone();
        // Day 40 is 7 September, the season's third month.
        late.started = 40;
        assert_eq!(ledger::period(late.started), 2);
        assert_eq!(statement(&late, Some(2), None, 3)[0].note, BOOK_START);
        assert_eq!(statement(&late, None, None, 3)[0].note, BOOK_START);
        assert_eq!(statement(&late, Some(3), None, 3)[0].note, CARRIED);
        let gate = statement(&book, None, Some(Kind::Gate), 1);
        assert_eq!(gate.len(), 2);
        assert_eq!((gate[0].amount, gate[0].balance), (Some(900), None));
        assert_eq!((gate[1].note, gate[1].amount), (SUM, Some(900)));
    }

    /// The filter steps through the kinds that have bookings, the months through those that
    /// have begun and the whole season.
    #[test]
    fn the_buttons_step_through_what_there_is() {
        let (_, book) = game();
        let mut filter = None;
        let mut seen = Vec::new();
        for _ in 0..4 {
            filter = next_filter(&book, filter);
            seen.push(filter);
        }
        assert_eq!(
            seen,
            [
                Some(Kind::Gate),
                Some(Kind::Wages),
                Some(Kind::Credit),
                None
            ]
        );
        assert_eq!(step_period(Some(0), 1, 1), Some(1));
        assert_eq!(step_period(Some(1), 1, 1), None);
        assert_eq!(step_period(None, 1, 1), Some(0));
        assert_eq!(step_period(Some(0), 1, -1), None);
        assert_eq!(step_period(None, 1, -1), Some(1));
    }

    /// The texts of the bookings name the opponent, the crowd and the lender.
    #[test]
    fn a_booking_says_what_it_was_for() {
        let (mut s, book) = game();
        s.clubs[4].name[..5].copy_from_slice(b"Verl\0");
        let texts: Vec<Vec<u8>> = book
            .entries
            .iter()
            .map(|e| entry_text(&s, fmt(), e))
            .collect();
        assert_eq!(texts[0], b"GEH\x8eLTER (22 SPIELER)");
        assert_eq!(texts[1], b"HEIMSPIEL VERL (22)");
        assert_eq!(texts[2], b"KREDIT VON BANK");
        // A text too long for its column loses the bracket first.
        assert_eq!(without_bracket(b"A B (12)", |_| true), b"A B (12)");
        assert_eq!(without_bracket(b"A B (12)", |_| false), b"A B");
        assert_eq!(without_bracket(b"A B", |_| false), b"A B");
        assert_eq!(text_short(Text::WealthCharge), b"ABGABE");
        assert_eq!(text_short(Text::Overdraft), b"ZINSEN");
        assert_eq!(date_text(0), b"29.07.");
        assert_eq!(date_text(3), b"01.08.");
        assert_eq!(year_of(0, 2026), 2026);
        assert_eq!(year_of(6, 2026), 2027);
        // Every text and kind has a name.
        for text in Text::ALL {
            let entry = Entry {
                day: 0,
                text,
                arg: 0,
                num: 1,
                amount: 1,
            };
            assert!(!entry_text(&s, fmt(), &entry).is_empty());
            assert!(!text_short(text).is_empty());
            assert!(!kind_name(text.kind()).is_empty());
        }
    }

    /// The course of the account spans the chart from its lowest to its highest balance.
    #[test]
    fn the_course_fills_its_chart() {
        let (course, before) = (vec![100, 300, 200], vec![-100]);
        let level = course_levels(&[&course, &before]);
        assert_eq!(level(-100), Some(COURSE_BOTTOM as u8));
        assert_eq!(level(300), Some(COURSE_TOP as u8));
        // Halfway between them, half of the chart's height above its lowest line.
        let half = (COURSE_BOTTOM - COURSE_TOP) / 2;
        assert_eq!(level(100), Some((COURSE_BOTTOM - half) as u8));
        assert_eq!(level(301), None);
        let flat = vec![7, 7];
        let level = course_levels(&[&flat]);
        assert_eq!(level(7), Some(((COURSE_TOP + COURSE_BOTTOM) / 2) as u8));
        // No balance of zero in a chart of balances above it: no zero line.
        assert_eq!(level(0), None);
    }

    /// The rows of the month's page are found again under the pointer.
    #[test]
    fn a_click_finds_the_row_it_hit() {
        assert_eq!(row_at(FIRST_Y, FIRST_Y), Some(0));
        assert_eq!(row_at(FIRST_Y - ROW + 2, FIRST_Y), Some(0));
        assert_eq!(row_at(FIRST_Y - ROW + 1, FIRST_Y), None);
        assert_eq!(row_at(FIRST_Y + 3, FIRST_Y), Some(1));
        let first = INCOME_HEAD_Y + ROW + 2;
        assert_eq!(month_kind_at(first), Some(Kind::Gate));
        assert_eq!(month_kind_at(first + 5 * ROW), Some(Kind::Interest));
        // The sum's row and the head of the expenses are no kind.
        assert_eq!(month_kind_at(first + 6 * ROW), None);
        assert_eq!(month_kind_at(EXPENSES_HEAD_Y), None);
        let first = EXPENSES_HEAD_Y + ROW + 2;
        assert_eq!(month_kind_at(first), Some(Kind::Wages));
        assert_eq!(month_kind_at(first + 8 * ROW), Some(Kind::Other));
        assert_eq!(month_kind_at(first + 9 * ROW), None);
        assert!(RESULT_Y < MAIN.1 + MAIN.3 - 2);
    }
}

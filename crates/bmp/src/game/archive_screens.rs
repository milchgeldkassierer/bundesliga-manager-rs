//! MOD2026 (PRD R37): the archive screens, Info entry 8 of the office in a mod game. Not
//! part of the original.
//!
//! - **Overview** ([`screen_archive`]): the seasons that are over with their champion, the
//!   DFB-Pokal's winner and the Champions League's. A click on a season opens it; buttons
//!   open the players' all-time lists and the transfers of the running season
//!   ([`running_screen`]), which no season holds yet.
//! - **Season** ([`season_screen`]): the final tables, crowd tables, scorer and assist lists
//!   of the three leagues, the transfers, and the rounds of the DFB-Pokal and of the three
//!   European cups (with the league phase's table). Buttons choose the page and the league,
//!   turn the pages of a list and go to the season before or after.
//! - **All-time lists** ([`all_time_screen`]): the managers' own players by their matches,
//!   goals, assists and cards for the manager's club.
//!
//! Everything shown is what [`bmp_game::archive`] kept; clubs are the archive's own names,
//! since a club's slot of the running game is not the slot it had in an old season.

use bmp_game::archive::{
    AllTime, Archive, CUP_GAMES, CUP_GOALS, Career, DFB_ROUNDS, EURO_ROUNDS, LEAGUE_GAMES,
    LEAGUE_GOALS, NO_FEE, PlayerRow, RED, Season, Tie, Transfer, YELLOW, YELLOW_RED,
};
use bmp_game::rng::NumberFormat;
use bmp_game::state::GameState;
use bmp_i18n::text;

use super::cup_screens::cup_result_text;
use super::league_stats::fit;
use super::stats_screens::cup_names;
use super::tables::{cat, centered, fill, icon, league_names, line, num, panel, text_at};
use super::widgets::{TextButtons, ui_wait_right_click_button};
use super::{Session, office_show_cached_background, text_to_upper_de};
use crate::gfx::Ui;
use crate::host::{Host, LEFT_DOWN, Run};

/// Panel of the three screens; the text buttons stand below it in four rows.
const PANEL: (i16, i16, i16, i16) = (1, 2, 0x13a, 0xad);
/// First text row of the panel, the row height (font 2) and the rows of a list page.
const TOP: i16 = 0x1c;
const ROW: i16 = 7;
const ROWS: usize = 20;
/// Text buttons: four columns and four rows, numbered row by row.
const BUTTON_X: [i16; 4] = [4, 0x40, 0x7c, 0xb8];
const BUTTON_Y: [i16; 4] = [0xb2, 0xc0, 0xce, 0xdc];
/// Width and height of a text button's hit area ([`TextButtons::hit`]).
const BUTTON_HIT: (i16, i16) = (0x39, 0xc);
/// The exit icon.
const EXIT: (i16, i16) = (0x10c, 0xc1);
/// Colours: normal text, the human managers' clubs and players, headings, the selected
/// button.
const TEXT: u8 = 1;
const HUMAN: u8 = 0xb;
const HEAD: u8 = 4;
const SELECTED: u8 = 0xb;
/// Bar colours of a European table's places: the round of 16, the play-offs, out (the
/// colours of [`super::cup_screens`]).
const ZONE_COLORS: [u8; 3] = [0x0f, 0x0c, 0x11];
/// Rows of a page of a European cup's table.
const EURO_TABLE_ROWS: usize = 18;
/// The most rows of an all-time list (five pages).
const ALL_TIME_ROWS: usize = 5 * ROWS;

/// Texts (font 1 titles in mixed case, font 2 in capitals; umlauts in the fonts' CP437).
const TITLE: &[u8] = b"Archiv der Saisons";
const ALL_TIME_TITLE: &[u8] = b"Ewige Liste der Spieler - ";
const NO_SEASON: &[u8] = b"NOCH KEINE SAISON BEENDET";
const OVERVIEW_HINT: &[u8] = b"SAISON ANKLICKEN: TABELLEN, LISTEN, TRANSFERS UND POKALE";
const NOT_KEPT: &[u8] = b"NICHT AUFGEZEICHNET";
const NO_TRANSFERS: &[u8] = b"KEINE TRANSFERS";
const NO_ENTRIES: &[u8] = b"NOCH KEINE EINTR\x8eGE";
const ALL_TIME_BUTTON: &[u8] = b"EWIGE LISTE";
const RUNNING_BUTTON: &[u8] = b"TRANSFERS";
const RUNNING_TITLE: &[u8] = b"Transfers der laufenden Saison ";
const PAGE_BACK: &[u8] = b"SEITE -";
const PAGE_ON: &[u8] = b"SEITE +";
const LOAN: &[u8] = b"LEIHE";
/// What the game counts for a human manager's players only, below the all-time lists.
const OWN_HINT: &[u8] = b"NUR EIGENE SPIELER, GEZ\x8eHLT F\x9aR DEN EIGENEN VEREIN";
const CARD_HINT: &[u8] = b"NUR EIGENE SPIELER; KARTEN Z\x8eHLT DAS SPIEL NUR IN LIGASPIELEN";
const NONE: &[u8] = b"-";

/// The season that started in `year`, as "2026/27".
pub(super) fn season_name(year: u16) -> Vec<u8> {
    format!("{}/{:02}", year, year.wrapping_add(1) % 100).into_bytes()
}

/// The position of text button `i`.
fn button_xy(i: usize) -> (i16, i16) {
    (BUTTON_X[i % 4], BUTTON_Y[(i / 4) % 4])
}

/// The text button of the first `count` under the pointer. The screens test their buttons
/// themselves: the original's widget ([`TextButtons`]) keeps only ten.
fn button_hit(count: usize, mx: i16, my: i16) -> Option<usize> {
    (0..count).find(|&i| {
        let (x, y) = button_xy(i);
        x < mx && x + BUTTON_HIT.0 > mx && y < my && y + BUTTON_HIT.1 > my
    })
}

/// The panel with `title` in its head; font 2 is selected for the page.
fn frame(host: &mut Host, title: &[u8]) {
    let (x, y, w, h) = PANEL;
    panel(host, x, y, w, h, false);
    fill(host, 6, 3, 0x13a, 0xd, 8);
    line(host, 3, 0xe, 0x139, 0xe, 0xb);
    host.set_font(1);
    centered(host, title, 6, 0x139, 0xb, 0xb, 7);
    host.set_font(2);
}

/// The text buttons below the panel: `(label, selected)` by button number, none for an
/// empty label.
fn buttons(host: &mut Host, labels: &[(&[u8], bool)]) {
    // Restore the office texture below the two-pixel panel shadow.
    host.g.vga_restore_rect_from_page(320, 240, 0, 178, 266, 62, 3);
    for (i, (label, selected)) in labels.iter().enumerate() {
        if label.is_empty() {
            continue;
        }
        let (x, y) = button_xy(i);
        let color = if *selected { SELECTED } else { TEXT };
        // Drawn one by one: the widget's own list is not used.
        TextButtons::default().register(host, x, y, label, color);
    }
}

/// `text` in the middle of the panel.
fn notice(host: &mut Host, text: &[u8]) {
    centered(host, text, PANEL.0, PANEL.0 + PANEL.2, 0x60, TEXT, 0xff);
}

/// `text` ending at `right`.
fn right_text(host: &mut Host, text: &[u8], right: i16, y: i16, color: u8) {
    let width = host.g.rastport_text_width(&host.rp, text);
    text_at(host, text, right - width, y, color);
}

/// The y of list row `i`.
fn row_y(i: usize) -> i16 {
    TOP + 3 + i as i16 * ROW
}

/// A club of the archive in capitals, cut to `width` pixels; "-" for none.
fn club_text(host: &Host, archive: &Archive, club: u8, width: i16) -> Vec<u8> {
    let name = archive.club_name(club);
    if name.is_empty() {
        return NONE.to_vec();
    }
    fit(host, &text_to_upper_de(name), width)
}

/// A career's name in capitals, cut to `width` pixels; "-" for a career the archive lost.
fn career_text(host: &Host, career: Option<&Career>, width: i16) -> Vec<u8> {
    match career {
        Some(c) => fit(host, &text_to_upper_de(&c.name), width),
        None => NONE.to_vec(),
    }
}

/// "n." at the left edge of row `y`.
fn place(host: &mut Host, fmt: NumberFormat, n: usize, y: i16, color: u8) {
    let mut label = num(fmt, n as i32);
    cat(&mut label, b".");
    text_at(host, &label, 4, y, color);
}

/// The number format with thousands separators.
fn separated(host: &Host) -> NumberFormat {
    NumberFormat {
        no_separators: false,
        ..host.number_format()
    }
}

/// What a screen of the archive ends with.
enum Next {
    /// Back to the office.
    Exit,
    /// The overview.
    Overview,
    /// The season with this index.
    Season(usize),
    /// The all-time lists.
    AllTime,
    /// The transfers of the running season.
    Running,
}

/// The archive of the seasons played: the overview, from which the seasons and the
/// all-time lists open; their exit icons lead back to it, the overview's to the office.
pub fn screen_archive(host: &mut Host, session: &mut Session, state: &mut GameState) -> Run<()> {
    host.number_pad = 1;
    let mut next = Next::Overview;
    loop {
        next = match next {
            Next::Exit => return Ok(()),
            Next::Overview => overview_screen(host, session)?,
            Next::Season(i) => season_screen(host, session, i)?,
            Next::AllTime => all_time_screen(host, session, state)?,
            Next::Running => running_screen(host, session, state)?,
        };
        if !matches!(next, Next::Exit) {
            // The next screen starts on the office's background like the first one.
            office_show_cached_background(host)?;
            host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
        }
    }
}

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

// ---- the overview ----------------------------------------------------------------------

/// Column x positions of the overview: season, champion, cup winner, Champions League.
const OVERVIEW_COLS: [i16; 4] = [6, 0x30, 0x8c, 0xe8];

/// The overview's buttons: the all-time lists, the running season's transfers, and the
/// pages when there is more than one.
fn overview_buttons(pages: usize) -> Vec<(&'static [u8], bool)> {
    let mut labels: Vec<(&[u8], bool)> = vec![
        (text!(ALL_TIME_BUTTON), false),
        (text!(RUNNING_BUTTON), false),
    ];
    if pages > 1 {
        labels.extend([(text!(PAGE_BACK), false), (text!(PAGE_ON), false)]);
    }
    labels
}

fn overview_screen(host: &mut Host, session: &mut Session) -> Run<Next> {
    let count = session.rt.archive.seasons().len();
    let pages = count.div_ceil(ROWS).max(1);
    // The newest seasons first shown.
    let mut page = pages - 1;
    let exit = icon(host, EXIT.0, EXIT.1, 0x22);
    loop {
        overview_draw(host, &session.rt.archive, page, pages);
        host.screen_fade(1)?;
        loop {
            let Some((mx, my)) = wait_click(host, session, exit)? else {
                return Ok(Next::Exit);
            };
            let labels = overview_buttons(pages);
            match button_hit(labels.len(), mx, my) {
                Some(b @ (0 | 1)) => {
                    host.input_wait_release()?;
                    return Ok(if b == 0 { Next::AllTime } else { Next::Running });
                }
                Some(2) => page = (page + pages - 1) % pages,
                Some(3) => page = (page + 1) % pages,
                Some(_) => continue,
                None => {
                    // A click on a season's row opens it.
                    let first = row_y(0) - ROW + 1;
                    let inside = mx > PANEL.0 && mx < PANEL.0 + PANEL.2 && my >= first;
                    let row = usize::try_from((my - first) / ROW).unwrap_or(ROWS);
                    let season = page * ROWS + row;
                    if inside && row < ROWS && season < count {
                        host.input_wait_release()?;
                        return Ok(Next::Season(season));
                    }
                    continue;
                }
            }
            host.input_wait_release()?;
            break;
        }
    }
}

fn overview_draw(host: &mut Host, archive: &Archive, page: usize, pages: usize) {
    let mut title = text!(TITLE).to_vec();
    if pages > 1 {
        cat(&mut title, format!("  ({}/{pages})", page + 1).as_bytes());
    }
    frame(host, &title);
    let cups = cup_names();
    let heads: [&[u8]; 4] = [
        text!(b"SAISON"),
        text!(b"MEISTER"),
        crate::package::profile::short_cup(text!(b"DFB-POKAL")),
        text!(cups[1]),
    ];
    for (x, head) in OVERVIEW_COLS.iter().zip(heads) {
        text_at(host, &text_to_upper_de(head), *x, TOP - 4, HEAD);
    }
    let seasons = archive.seasons();
    if seasons.is_empty() {
        notice(host, text!(NO_SEASON));
    } else {
        text_at(host, text!(OVERVIEW_HINT), 6, row_y(ROWS), HEAD);
    }
    for (i, season) in seasons.iter().skip(page * ROWS).take(ROWS).enumerate() {
        let y = row_y(i);
        text_at(host, &season_name(season.year), OVERVIEW_COLS[0], y, TEXT);
        let winners = [
            season.champion(),
            season.cup_winner(0),
            season.cup_winner(1),
        ];
        for (k, winner) in winners.into_iter().enumerate() {
            let x = OVERVIEW_COLS[k + 1];
            let right = OVERVIEW_COLS.get(k + 2).copied().unwrap_or(0x138);
            let Some(club) = winner else {
                text_at(host, NONE, x, y, TEXT);
                continue;
            };
            let color = if season.managed(club) { HUMAN } else { TEXT };
            let name = club_text(host, archive, club, right - x - 4);
            text_at(host, &name, x, y, color);
        }
    }
    buttons(host, &overview_buttons(pages));
}

// ---- a season --------------------------------------------------------------------------

/// The pages of a season, in the order of their buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Table,
    Crowd,
    Scorers,
    Assists,
    Transfers,
    /// Cup row 0.
    Dfb,
    /// Cup rows 1..=3: Champions League, Conference League, Europa League.
    Euro(usize),
}

/// What a text button of the season screen does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Show(Page),
    League(usize),
    /// A page of the list back or on.
    Turn(bool),
    /// The season before or after.
    Other(bool),
}

/// The season screen's buttons by number: the pages in the first three columns, the
/// leagues in the fourth, the list's pages and the seasons in the last row.
const SEASON_BUTTONS: [(&[u8], Button); 16] = [
    (b"TABELLE", Button::Show(Page::Table)),
    (b"ZUSCHAUER", Button::Show(Page::Crowd)),
    (b"TORJ\x8eGER", Button::Show(Page::Scorers)),
    (b"BUNDESLIGA", Button::League(0)),
    (b"VORLAGEN", Button::Show(Page::Assists)),
    (b"TRANSFERS", Button::Show(Page::Transfers)),
    (b"DFB-POKAL", Button::Show(Page::Dfb)),
    (b"2. LIGA", Button::League(1)),
    (b"CHAMP. L.", Button::Show(Page::Euro(1))),
    (b"CONF. L.", Button::Show(Page::Euro(2))),
    (b"EUROPA L.", Button::Show(Page::Euro(3))),
    (b"3. LIGA", Button::League(2)),
    (PAGE_BACK, Button::Turn(false)),
    (PAGE_ON, Button::Turn(true)),
    (b"SAISON -", Button::Other(false)),
    (b"SAISON +", Button::Other(true)),
];

/// The names of the DFB-Pokal's rounds ([`DFB_ROUNDS`]) and of a European cup's
/// ([`EURO_ROUNDS`]).
const DFB_ROUND_NAMES: [&[u8]; DFB_ROUNDS] = [
    b"1. Runde (1/2)",
    b"1. Runde (2/2)",
    b"2. Runde",
    b"Achtelfinale",
    b"Viertelfinale",
    b"Halbfinale",
    b"Finale",
];
const EURO_ROUND_NAMES: [&[u8]; EURO_ROUNDS] = [
    b"Play-offs",
    b"Achtelfinale",
    b"Viertelfinale",
    b"Halbfinale",
    b"Finale",
];

/// A part of a page that the page buttons turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// The whole page (a league's list).
    Whole,
    /// Rows from this one on (transfers, a European table).
    Rows(usize),
    /// A cup's round.
    Round(usize),
}

/// The parts of `page` of `season`, in the order the page buttons turn them; one at least.
fn parts(season: &Season, page: Page) -> Vec<Part> {
    let rounds = |rounds: &[Vec<Tie>]| -> Vec<Part> {
        let kept = (0..rounds.len()).filter(|&i| !rounds[i].is_empty());
        kept.map(Part::Round).collect()
    };
    let rows = |count: usize, page: usize| -> Vec<Part> {
        (0..count.div_ceil(page))
            .map(|i| Part::Rows(i * page))
            .collect()
    };
    let mut parts = match page {
        Page::Table | Page::Crowd | Page::Scorers | Page::Assists => vec![Part::Whole],
        Page::Transfers => rows(season.transfers.len(), ROWS),
        Page::Dfb => rounds(&season.dfb),
        Page::Euro(cup) => {
            let euro = &season.euro[cup - 1];
            let mut parts = rows(euro.table.len(), EURO_TABLE_ROWS);
            parts.extend(rounds(&euro.rounds));
            parts
        }
    };
    if parts.is_empty() {
        parts.push(Part::Whole);
    }
    parts
}

fn season_screen(host: &mut Host, session: &mut Session, first: usize) -> Run<Next> {
    let count = session.rt.archive.seasons().len();
    if count == 0 {
        return Ok(Next::Overview);
    }
    let mut index = first.min(count - 1);
    let mut page = Page::Table;
    let mut league = 0;
    let mut part = 0;
    let exit = icon(host, EXIT.0, EXIT.1, 0x22);
    loop {
        let season = &session.rt.archive.seasons()[index];
        let turns = parts(season, page).len();
        part %= turns;
        season_draw(host, &session.rt.archive, index, page, league, part);
        host.screen_fade(1)?;
        loop {
            let Some((mx, my)) = wait_click(host, session, exit)? else {
                return Ok(Next::Overview);
            };
            let Some(b) = button_hit(SEASON_BUTTONS.len(), mx, my) else {
                continue;
            };
            match SEASON_BUTTONS[b].1 {
                Button::Show(p) => {
                    // The button of the page shown turns its pages too.
                    part = if p == page { part + 1 } else { 0 };
                    page = p;
                }
                Button::League(l) => league = l,
                Button::Turn(on) => part = (part + if on { 1 } else { turns - 1 }) % turns,
                Button::Other(on) => {
                    index = (index + if on { 1 } else { count - 1 }) % count;
                }
            }
            host.input_wait_release()?;
            break;
        }
    }
}

/// The page's title after the season's name.
fn page_title(season: &Season, page: Page, league: usize, part: usize) -> Vec<u8> {
    let turns = parts(season, page);
    let counted = |title: &mut Vec<u8>| {
        if turns.len() > 1 {
            cat(title, format!(" ({}/{})", part + 1, turns.len()).as_bytes());
        }
    };
    let mut title = season_name(season.year);
    cat(&mut title, b" - ");
    match page {
        Page::Table | Page::Crowd | Page::Scorers | Page::Assists => {
            cat(&mut title, text!(league_names()[league]));
            cat(&mut title, b" - ");
            cat(
                &mut title,
                match page {
                    Page::Table => text!(b"Abschlusstabelle"),
                    Page::Crowd => text!(b"Zuschauer"),
                    Page::Scorers => text!(b"Torj\x84ger"),
                    _ => text!(b"Vorlagen"),
                },
            );
        }
        Page::Transfers => {
            cat(&mut title, text!(b"Transfers"));
            counted(&mut title);
        }
        Page::Dfb | Page::Euro(_) => {
            // i18n: asked DFB_ROUND_NAMES, EURO_ROUND_NAMES
            let (cup, names): (usize, &[&[u8]]) = match page {
                Page::Euro(cup) => (cup, &EURO_ROUND_NAMES),
                _ => (0, &DFB_ROUND_NAMES),
            };
            cat(&mut title, text!(cup_names()[cup]));
            match turns[part] {
                Part::Round(i) => {
                    cat(&mut title, b" - ");
                    cat(&mut title, text!(names[i]));
                }
                Part::Rows(first) => {
                    let pages = turns.iter().filter(|p| matches!(p, Part::Rows(_))).count();
                    let page = first / EURO_TABLE_ROWS + 1;
                    cat(&mut title, b" - ");
                    cat(&mut title, text!(b"Tabelle"));
                    cat(&mut title, format!(" ({page}/{pages})").as_bytes());
                }
                Part::Whole => {}
            }
        }
    }
    title
}

fn season_draw(
    host: &mut Host,
    archive: &Archive,
    index: usize,
    page: Page,
    league: usize,
    part: usize,
) {
    let season = &archive.seasons()[index];
    frame(host, &page_title(season, page, league, part));
    let shown = parts(season, page)[part];
    match (page, shown) {
        (Page::Table, _) => draw_table(host, archive, season, league),
        (Page::Crowd, _) => draw_crowd(host, archive, season, league),
        (Page::Scorers, _) => draw_players(host, archive, season, &season.scorers[league], true),
        (Page::Assists, _) => draw_players(host, archive, season, &season.assists[league], false),
        (Page::Transfers, Part::Rows(first)) => {
            let managed = |club: u8| season.managed(club);
            draw_transfers(host, archive, &season.transfers, &managed, first);
        }
        (Page::Transfers, _) => notice(host, text!(NO_TRANSFERS)),
        (Page::Dfb, Part::Round(i)) => draw_round(host, archive, season, &season.dfb[i], false),
        (Page::Euro(cup), Part::Round(i)) => {
            // Every round before the single final has a first leg.
            let legs = i + 1 < EURO_ROUNDS;
            draw_round(host, archive, season, &season.euro[cup - 1].rounds[i], legs);
        }
        (Page::Euro(cup), Part::Rows(first)) => draw_euro_table(host, archive, season, cup, first),
        (Page::Dfb | Page::Euro(_), _) => notice(host, text!(NOT_KEPT)),
    }
    let league_page = matches!(
        page,
        Page::Table | Page::Crowd | Page::Scorers | Page::Assists
    );
    // i18n: asked SEASON_BUTTONS
    let labels: Vec<(&[u8], bool)> = SEASON_BUTTONS
        .iter()
        .map(|&(label, button)| {
            let selected = match button {
                Button::Show(p) => p == page,
                Button::League(l) => league_page && l == league,
                Button::Turn(_) | Button::Other(_) => false,
            };
            let label = match button {
                Button::League(i) => crate::package::profile::short_league(i, text!(label)),
                Button::Show(Page::Dfb) => crate::package::profile::short_cup(text!(label)),
                _ => text!(label),
            };
            (label, selected)
        })
        .collect();
    buttons(host, &labels);
}

/// Column x positions of a table: played, won, drawn, lost, goals, difference, points.
const TABLE_COLS: [i16; 7] = [0x98, 0xaa, 0xb8, 0xc6, 0xd8, 0xfc, 0x118];
const TABLE_HEAD: &[u8] = b"PL. VEREIN";

/// The final table of `league`.
fn draw_table(host: &mut Host, archive: &Archive, season: &Season, league: usize) {
    text_at(host, text!(TABLE_HEAD), 4, TOP - 4, HEAD);
    let heads: [&[u8]; 7] = [
        text!(b"SP"),
        // i18n: ctx=won note="column head of a table: matches won (Siege)"
        text!("won", b"S"),
        // i18n: ctx=drawn note="column head of a table: matches drawn (Unentschieden)"
        text!("drawn", b"U"),
        // i18n: ctx=lost note="column head of a table: matches lost (Niederlagen)"
        text!("lost", b"N"),
        text!(b"TORE"),
        text!(b"DIFF"),
        text!(b"PKT"),
    ];
    for (x, head) in TABLE_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    let rows = &season.tables[league];
    if rows.is_empty() {
        notice(host, text!(NOT_KEPT));
        return;
    }
    let fmt = host.number_format();
    for (i, r) in rows.iter().enumerate() {
        let y = row_y(i);
        let color = if season.managed(r.club) { HUMAN } else { TEXT };
        place(host, fmt, i + 1, y, color);
        let name = club_text(host, archive, r.club, TABLE_COLS[0] - 0x1a);
        text_at(host, &name, 0x16, y, color);
        let values = [r.played, r.won, r.drawn, r.lost];
        for (x, v) in TABLE_COLS.iter().zip(values) {
            text_at(host, &num(fmt, i32::from(v)), *x, y, color);
        }
        let mut goals = num(fmt, i32::from(r.goals_for));
        cat(&mut goals, b":");
        cat(&mut goals, &num(fmt, i32::from(r.goals_against)));
        text_at(host, &goals, TABLE_COLS[4], y, color);
        let d = i32::from(r.goals_for) - i32::from(r.goals_against);
        let mut diff = if d > 0 { b"+".to_vec() } else { Vec::new() };
        cat(&mut diff, &num(fmt, d));
        text_at(host, &diff, TABLE_COLS[5], y, color);
        text_at(
            host,
            &num(fmt, i32::from(r.points)),
            TABLE_COLS[6],
            y,
            color,
        );
    }
}

/// Column x positions of the crowd table: home matches, average, total, stadium, share.
const CROWD_COLS: [i16; 5] = [0x98, 0xac, 0xd0, 0xfe, 0x122];

/// The crowd table of `league`: the clubs by their average home crowd.
fn draw_crowd(host: &mut Host, archive: &Archive, season: &Season, league: usize) {
    text_at(host, text!(TABLE_HEAD), 4, TOP - 4, HEAD);
    let heads: [&[u8]; 5] = [
        text!(b"SP"),
        text!(b"SCHNITT"),
        text!(b"GESAMT"),
        text!(b"STADION"),
        b"%",
    ];
    for (x, head) in CROWD_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    let rows = &season.crowds[league];
    if rows.is_empty() {
        notice(host, text!(NOT_KEPT));
        return;
    }
    let fmt = separated(host);
    for (i, r) in rows.iter().enumerate() {
        let y = row_y(i);
        let color = if season.managed(r.club) { HUMAN } else { TEXT };
        place(host, fmt, i + 1, y, color);
        let name = club_text(host, archive, r.club, CROWD_COLS[0] - 0x1a);
        text_at(host, &name, 0x16, y, color);
        let values = [
            u32::from(r.matches),
            r.average(),
            r.total,
            r.capacity,
            r.share(),
        ];
        for (x, v) in CROWD_COLS.iter().zip(values) {
            let v = i32::try_from(v).unwrap_or(i32::MAX);
            text_at(host, &num(fmt, v), *x, y, color);
        }
    }
}

/// Column x positions of the player lists: club and three numbers.
const PLAYER_COLS: [i16; 4] = [0x78, 0xe6, 0x106, 0x122];

/// A season's scorer list (`by_goals`) or assist list: rank, name and club of each row,
/// then the goals, assists and games with the list's own number first. Players with the
/// same number share a rank.
fn draw_players(
    host: &mut Host,
    archive: &Archive,
    season: &Season,
    rows: &[PlayerRow],
    by_goals: bool,
) {
    text_at(host, text!(b"PL. SPIELER"), 4, TOP - 4, HEAD);
    text_at(host, text!(b"VEREIN"), PLAYER_COLS[0], TOP - 4, HEAD);
    let heads: [&[u8]; 3] = if by_goals {
        [text!(b"TORE"), text!(b"VORL."), text!(b"SP")]
    } else {
        [text!(b"VORL."), text!(b"TORE"), text!(b"SP")]
    };
    for (x, head) in PLAYER_COLS[1..].iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    if rows.is_empty() {
        notice(host, text!(NOT_KEPT));
        return;
    }
    let fmt = host.number_format();
    let value = |r: &PlayerRow| if by_goals { r.goals } else { r.assists };
    let mut rank = 0;
    for (i, r) in rows.iter().take(ROWS).enumerate() {
        if i == 0 || value(&rows[i - 1]) != value(r) {
            rank = i + 1;
        }
        let y = row_y(i);
        let color = if season.managed(r.club) { HUMAN } else { TEXT };
        place(host, fmt, rank, y, color);
        let name = career_text(host, archive.career(r.career), PLAYER_COLS[0] - 0x1a);
        text_at(host, &name, 0x16, y, color);
        let width = PLAYER_COLS[1] - PLAYER_COLS[0] - 4;
        let club = club_text(host, archive, r.club, width);
        text_at(host, &club, PLAYER_COLS[0], y, color);
        let values = if by_goals {
            [r.goals, r.assists, r.games]
        } else {
            [r.assists, r.goals, r.games]
        };
        for (x, v) in PLAYER_COLS[1..].iter().zip(values) {
            text_at(host, &num(fmt, i32::from(v)), *x, y, color);
        }
    }
}

/// Column x positions of the transfers: player, old club, new club, and the right edge of
/// the fee.
const TRANSFER_COLS: [i16; 4] = [4, 0x54, 0xb2, 0x136];
/// Left edge of the fee's column.
const FEE_X: i16 = 0x110;

/// The `transfers` from row `first` on: the player, the club he left, the club he joined
/// and the fee in thousands when a manager paid or got one. `managed` tells a human
/// manager's club.
fn draw_transfers(
    host: &mut Host,
    archive: &Archive,
    transfers: &[Transfer],
    managed: &dyn Fn(u8) -> bool,
    first: usize,
) {
    let heads: [&[u8]; 3] = [text!(b"SPIELER"), text!(b"VON"), text!(b"NACH")];
    for (x, head) in TRANSFER_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    right_text(
        host,
        text!(b"ABL\x99SE (TSD.)"),
        TRANSFER_COLS[3],
        TOP - 4,
        HEAD,
    );
    let fmt = separated(host);
    for (i, t) in transfers.iter().skip(first).take(ROWS).enumerate() {
        let y = row_y(i);
        let color = if managed(t.from) || managed(t.to) {
            HUMAN
        } else {
            TEXT
        };
        let [name_x, from_x, to_x, right] = TRANSFER_COLS;
        let name = career_text(host, archive.career(t.career), from_x - name_x - 4);
        text_at(host, &name, name_x, y, color);
        let from = club_text(host, archive, t.from, to_x - from_x - 4);
        text_at(host, &from, from_x, y, color);
        let to = club_text(host, archive, t.to, FEE_X - to_x - 4);
        text_at(host, &to, to_x, y, color);
        let fee = if t.loan {
            text!(LOAN).to_vec()
        } else if t.fee == NO_FEE {
            NONE.to_vec()
        } else {
            num(fmt, t.fee / 1000)
        };
        right_text(host, &fee, right, y, color);
    }
}

/// The transfers of the running season, which the archive has noted since the last season
/// was kept: the summer's changes and the managers' purchases and sales so far.
fn running_screen(host: &mut Host, session: &mut Session, state: &GameState) -> Run<Next> {
    let mut page = 0;
    let exit = icon(host, EXIT.0, EXIT.1, 0x22);
    loop {
        let archive = &session.rt.archive;
        let transfers = archive.running_transfers();
        let pages = transfers.len().div_ceil(ROWS).max(1);
        page %= pages;
        let mut title = text!(RUNNING_TITLE).to_vec();
        cat(&mut title, &season_name(state.start_year));
        if pages > 1 {
            cat(&mut title, format!(" ({}/{pages})", page + 1).as_bytes());
        }
        frame(host, &title);
        // The managers' clubs by their names, as the archive knows its clubs.
        let managed = |club: u8| {
            let name = archive.club_name(club);
            let mut managers = state.active_managers().iter();
            !name.is_empty() && managers.any(|m| state.clubs[usize::from(m.team)].name() == name)
        };
        if transfers.is_empty() {
            notice(host, text!(NO_TRANSFERS));
        } else {
            draw_transfers(host, archive, transfers, &managed, page * ROWS);
        }
        buttons(host, &[(text!(PAGE_BACK), false), (text!(PAGE_ON), false)]);
        host.screen_fade(1)?;
        loop {
            let Some((mx, my)) = wait_click(host, session, exit)? else {
                return Ok(Next::Overview);
            };
            match button_hit(2, mx, my) {
                Some(0) => page = (page + pages - 1) % pages,
                Some(1) => page = (page + 1) % pages,
                _ => continue,
            }
            host.input_wait_release()?;
            break;
        }
    }
}

/// Column x positions of a cup round: home club, away club, result, first leg.
const ROUND_COLS: [i16; 4] = [8, 0x88, 0xfc, 0x11e];

/// The ties of a cup's round: the clubs, the result with the marks of extra time and
/// penalties, and with `legs` the first leg behind the return leg's result.
fn draw_round(host: &mut Host, archive: &Archive, season: &Season, ties: &[Tie], legs: bool) {
    let heads: [&[u8]; 4] = if legs {
        [
            text!(b"HEIM"),
            text!(b"GAST"),
            text!(b"R\x9aCKSP."),
            text!(b"HINSP."),
        ]
    } else {
        [text!(b"HEIM"), text!(b"GAST"), text!(b"ERGEBNIS"), b""]
    };
    for (x, head) in ROUND_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    let fmt = host.number_format();
    let [home_x, away_x, result_x, leg_x] = ROUND_COLS;
    for (i, tie) in ties.iter().take(ROWS).enumerate() {
        let y = row_y(i);
        let color = |club: u8| if season.managed(club) { HUMAN } else { TEXT };
        let home = club_text(host, archive, tie.home, away_x - home_x - 10);
        text_at(host, &home, home_x, y, color(tie.home));
        text_at(host, NONE, away_x - 8, y, TEXT);
        let away = club_text(host, archive, tie.away, result_x - away_x - 4);
        text_at(host, &away, away_x, y, color(tie.away));
        let result = cup_result_text(tie.goals[0], tie.goals[1], fmt);
        text_at(host, &result, result_x, y, TEXT);
        if legs {
            let mut first = b"(".to_vec();
            cat(&mut first, &num(fmt, i32::from(tie.first_leg[0])));
            cat(&mut first, b":");
            cat(&mut first, &num(fmt, i32::from(tie.first_leg[1])));
            cat(&mut first, b")");
            text_at(host, &first, leg_x, y, TEXT);
        }
    }
}

/// Column x positions of a European table: played, won, drawn, lost, difference, points.
const EURO_COLS: [i16; 6] = [0xb2, 0xc8, 0xd8, 0xe8, 0xf6, 0x118];

/// The final table of European cup `cup`'s league phase from row `first` on, with the
/// bars of the places that reached the round of 16, the play-offs and nothing.
fn draw_euro_table(host: &mut Host, archive: &Archive, season: &Season, cup: usize, first: usize) {
    text_at(host, text!(TABLE_HEAD), 4, TOP - 4, HEAD);
    let heads: [&[u8]; 6] = [
        text!(b"SP"),
        // i18n: ctx=won note="column head of a table: matches won (Siege)"
        text!("won", b"S"),
        // i18n: ctx=drawn note="column head of a table: matches drawn (Unentschieden)"
        text!("drawn", b"U"),
        // i18n: ctx=lost note="column head of a table: matches lost (Niederlagen)"
        text!("lost", b"N"),
        text!(b"DIFF"),
        text!(b"PKT"),
    ];
    for (x, head) in EURO_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    let fmt = host.number_format();
    let rows = &season.euro[cup - 1].table;
    for (i, r) in rows.iter().skip(first).take(EURO_TABLE_ROWS).enumerate() {
        let (y, n) = (row_y(i), first + i);
        let zone = if n < bmp_game::euro_league::DIRECT_PLACES {
            0
        } else if n < bmp_game::euro_league::PLAYOFF_PLACES {
            1
        } else {
            2
        };
        fill(host, 2, y - 5, 3, y, ZONE_COLORS[zone]);
        let color = if season.managed(r.club) { HUMAN } else { TEXT };
        place(host, fmt, n + 1, y, color);
        let name = club_text(host, archive, r.club, EURO_COLS[0] - 0x1a);
        text_at(host, &name, 0x16, y, color);
        let values = [r.played, r.won, r.drawn, r.lost];
        for (x, v) in EURO_COLS.iter().zip(values) {
            text_at(host, &num(fmt, i32::from(v)), *x, y, color);
        }
        let mut diff = if r.goal_diff > 0 {
            b"+".to_vec()
        } else {
            Vec::new()
        };
        cat(&mut diff, &num(fmt, i32::from(r.goal_diff)));
        text_at(host, &diff, EURO_COLS[4], y, color);
        text_at(host, &num(fmt, i32::from(r.points)), EURO_COLS[5], y, color);
    }
}

// ---- the all-time lists ----------------------------------------------------------------

/// An all-time list: its order, its button's label, its title and the heads of its four
/// number columns.
type AllTimeList = (AllTime, &'static [u8], &'static [u8], [&'static [u8]; 4]);
/// The all-time lists in the order of their buttons.
const ALL_TIME_LISTS: [AllTimeList; 4] = [
    (
        AllTime::Games,
        b"SPIELE",
        b"Spiele",
        [b"SP", b"LIGA", b"POK.", b"TORE"],
    ),
    (
        AllTime::Goals,
        b"TORE",
        b"Tore",
        [b"TORE", b"LIGA", b"POK.", b"SP"],
    ),
    (
        AllTime::Assists,
        b"VORLAGEN",
        b"Vorlagen",
        [b"VORL", b"TORE", b"SP", b""],
    ),
    (
        AllTime::Cards,
        b"KARTEN",
        b"Karten",
        [b"GELB", b"G-R", b"ROT", b"SP"],
    ),
];
/// Column x positions of an all-time list: name, club and four numbers.
const ALL_TIME_COLS: [i16; 6] = [0x16, 0x68, 0xcc, 0xe8, 0x104, 0x120];

/// The numbers of `career` in the columns of list `order`, and the one the list ranks by.
fn all_time_values(order: AllTime, career: &Career) -> ([u32; 4], u32) {
    let t = career.totals.map(u32::from);
    match order {
        AllTime::Games => (
            [
                career.games(),
                t[LEAGUE_GAMES],
                t[CUP_GAMES],
                career.goals(),
            ],
            career.games(),
        ),
        AllTime::Goals => (
            [
                career.goals(),
                t[LEAGUE_GOALS],
                t[CUP_GOALS],
                career.games(),
            ],
            career.goals(),
        ),
        AllTime::Assists => (
            [career.assists(), career.goals(), career.games(), 0],
            career.assists(),
        ),
        AllTime::Cards => (
            [t[YELLOW], t[YELLOW_RED], t[RED], career.games()],
            career.card_points(),
        ),
    }
}

fn all_time_screen(host: &mut Host, session: &mut Session, state: &GameState) -> Run<Next> {
    let mut list = 1;
    let mut page = 0;
    let exit = icon(host, EXIT.0, EXIT.1, 0x22);
    loop {
        let ids = session.rt.archive.all_time(ALL_TIME_LISTS[list].0);
        let pages = ids.len().min(ALL_TIME_ROWS).div_ceil(ROWS).max(1);
        page %= pages;
        all_time_draw(host, &session.rt.archive, state, list, &ids, page, pages);
        host.screen_fade(1)?;
        loop {
            let Some((mx, my)) = wait_click(host, session, exit)? else {
                return Ok(Next::Overview);
            };
            match button_hit(6, mx, my) {
                Some(4) => page = (page + pages - 1) % pages,
                Some(5) => page = (page + 1) % pages,
                Some(b) => {
                    list = b;
                    page = 0;
                }
                None => continue,
            }
            host.input_wait_release()?;
            break;
        }
    }
}

fn all_time_draw(
    host: &mut Host,
    archive: &Archive,
    state: &GameState,
    list: usize,
    ids: &[u16],
    page: usize,
    pages: usize,
) {
    // i18n: asked ALL_TIME_LISTS
    let (order, _, name, heads) = ALL_TIME_LISTS[list];
    let mut title = text!(ALL_TIME_TITLE).to_vec();
    cat(&mut title, text!(name));
    if pages > 1 {
        cat(&mut title, format!("  ({}/{pages})", page + 1).as_bytes());
    }
    frame(host, &title);
    text_at(host, text!(b"PL. SPIELER"), 4, TOP - 4, HEAD);
    text_at(host, text!(b"VEREIN"), ALL_TIME_COLS[1], TOP - 4, HEAD);
    for (i, (x, head)) in ALL_TIME_COLS[2..].iter().zip(heads).enumerate() {
        // The list's own number stands out.
        text_at(
            host,
            text!(head),
            *x,
            TOP - 4,
            if i == 0 { SELECTED } else { HEAD },
        );
    }
    if ids.is_empty() {
        notice(host, text!(NO_ENTRIES));
    }
    let hint = match order {
        AllTime::Games | AllTime::Goals | AllTime::Assists => text!(OWN_HINT),
        AllTime::Cards => text!(CARD_HINT),
    };
    text_at(host, hint, 6, row_y(ROWS), HEAD);
    let fmt = host.number_format();
    let ranked = |id: u16| archive.career(id).map(|c| all_time_values(order, c).1);
    let first = page * ROWS;
    let mut rank = 0;
    for (n, &id) in ids.iter().take(ALL_TIME_ROWS).enumerate() {
        if n == 0 || ranked(ids[n - 1]) != ranked(id) {
            rank = n + 1;
        }
        let Some(career) = archive
            .career(id)
            .filter(|_| n >= first && n < first + ROWS)
        else {
            continue;
        };
        let y = row_y(n - first);
        // A player of a human manager's club stands out, as in the season's lists.
        let own = archive.career_player(id).is_some_and(|p| {
            let team = state.players[p].team;
            state.manager_index_of_team(team, team) != 0
        });
        let color = if own { HUMAN } else { TEXT };
        place(host, fmt, rank, y, color);
        let [name_x, club_x, number_x, ..] = ALL_TIME_COLS;
        let name = career_text(host, Some(career), club_x - name_x - 4);
        text_at(host, &name, name_x, y, color);
        let club = club_text(host, archive, career.club, number_x - club_x - 4);
        text_at(host, &club, club_x, y, color);
        let (values, _) = all_time_values(order, career);
        for (k, (x, v)) in ALL_TIME_COLS[2..].iter().zip(values).enumerate() {
            if heads[k].is_empty() {
                continue;
            }
            let v = i32::try_from(v).unwrap_or(i32::MAX);
            text_at(host, &num(fmt, v), *x, y, color);
        }
    }
    let mut labels: Vec<(&[u8], bool)> = ALL_TIME_LISTS
        .iter()
        .enumerate()
        .map(|(i, &(_, label, _, _))| (text!(label), i == list))
        .collect();
    labels.extend([(text!(PAGE_BACK), false), (text!(PAGE_ON), false)]);
    buttons(host, &labels);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_game::archive::{EuroRow, NO_CLUB};

    #[test]
    fn seasons_are_named_by_both_years() {
        assert_eq!(season_name(2026), b"2026/27");
        assert_eq!(season_name(2099), b"2099/00");
    }

    #[test]
    fn the_buttons_stand_in_four_rows_below_the_panel() {
        let bottom = PANEL.1 + PANEL.3;
        for i in 0..16 {
            let (x, y) = button_xy(i);
            assert!(y > bottom + 2 && y + BUTTON_HIT.1 < 240, "button {i}");
            assert!(x + BUTTON_HIT.0 < EXIT.0, "button {i}");
            assert_eq!(button_hit(16, x + 5, y + 5), Some(i));
        }
        assert_eq!(button_hit(16, 0x100, 0xc8), None);
        assert_eq!(button_hit(3, BUTTON_X[3] + 5, BUTTON_Y[0] + 5), None);
        // Twenty rows and the overview's hint fit the panel.
        assert!(row_y(ROWS) < bottom);
        // Every page and every league has its button once.
        let shown = |p: Page| {
            let count = SEASON_BUTTONS.iter().filter(|b| b.1 == Button::Show(p));
            count.count()
        };
        for p in [
            Page::Table,
            Page::Crowd,
            Page::Scorers,
            Page::Assists,
            Page::Transfers,
            Page::Dfb,
            Page::Euro(1),
            Page::Euro(2),
            Page::Euro(3),
        ] {
            assert_eq!(shown(p), 1, "{p:?}");
        }
        for l in 0..3 {
            assert_eq!(SEASON_BUTTONS[4 * l + 3].1, Button::League(l));
        }
    }

    #[test]
    fn a_page_turns_through_what_the_season_kept() {
        let mut season = Season::default();
        // Nothing kept: one part each, which says so.
        for page in [Page::Table, Page::Transfers, Page::Dfb, Page::Euro(2)] {
            assert_eq!(parts(&season, page), [Part::Whole], "{page:?}");
        }
        let tie = Tie {
            home: 1,
            away: 2,
            goals: [1, 0],
            first_leg: [0, 0],
        };
        // The DFB-Pokal from the round of 16 on (a save from before the archive).
        for round in &mut season.dfb[3..] {
            round.push(tie);
        }
        assert_eq!(
            parts(&season, Page::Dfb),
            [3, 4, 5, 6].map(Part::Round),
            "the kept rounds"
        );
        assert_eq!(
            page_title(&season, Page::Dfb, 0, 0),
            b"0/01 - DfB-Pokal - Achtelfinale"
        );
        // A European cup: two pages of the table, then its rounds.
        season.year = 2026;
        let row = EuroRow {
            club: 1,
            played: 8,
            won: 1,
            drawn: 1,
            lost: 6,
            goal_diff: -9,
            points: 4,
        };
        season.euro[0].table = vec![row; 36];
        season.euro[0].rounds[0].push(tie);
        season.euro[0].rounds[4].push(tie);
        assert_eq!(
            parts(&season, Page::Euro(1)),
            [
                Part::Rows(0),
                Part::Rows(18),
                Part::Round(0),
                Part::Round(4)
            ]
        );
        assert!(page_title(&season, Page::Euro(1), 0, 1).ends_with(b"Tabelle (2/2)"));
        assert!(page_title(&season, Page::Euro(1), 0, 3).ends_with(b"- Finale"));
        // 45 transfers are three pages.
        let transfer = Transfer {
            career: 0,
            from: NO_CLUB,
            to: 1,
            fee: NO_FEE,
            loan: false,
        };
        season.transfers = vec![transfer; 45];
        assert_eq!(parts(&season, Page::Transfers), [0, 20, 40].map(Part::Rows));
        assert_eq!(
            page_title(&season, Page::Transfers, 0, 2),
            b"2026/27 - Transfers (3/3)"
        );
        assert_eq!(
            page_title(&season, Page::Scorers, 1, 0),
            b"2026/27 - Zweite Liga - Torj\x84ger"
        );
    }

    #[test]
    fn an_all_time_list_shows_its_own_number_first() {
        let career = Career {
            totals: [100, 40, 12, 9, 3, 7, 1, 2],
            managed: true,
            ..Career::default()
        };
        assert_eq!(
            all_time_values(AllTime::Games, &career),
            ([109, 100, 9, 43], 109)
        );
        assert_eq!(
            all_time_values(AllTime::Goals, &career),
            ([43, 40, 3, 109], 43)
        );
        assert_eq!(
            all_time_values(AllTime::Assists, &career),
            ([12, 43, 109, 0], 12)
        );
        assert_eq!(
            all_time_values(AllTime::Cards, &career),
            ([7, 1, 2, 109], 7 + 3 + 10)
        );
        // Each list has a button in the first row; the pages turn in the second.
        assert_eq!(ALL_TIME_LISTS.len(), 4);
    }
}

//! MOD2026: the league statistics screen (PRD R10), Info entry 7 of the office in a mod game:
//! the cross table, the tables of the first and the second half of the season, the form table,
//! the season's records and the crowd table (PRD R13) of each league, computed by
//! [`bmp_game::league_stats`] from the saved results, and the scorer list, the assist list
//! and the fairness table of [`bmp_game::match_stats`] (PRD R15). Not part of the original.

use bmp_game::league_layout::layout;
use bmp_game::league_stats::{
    ClubCount, FORM_MATCHES, Facts, Match, Row, TableView, cross_table, crowd_table, facts, table,
};
use bmp_game::match_stats::{PlayerRow, assist_table, assists, card_table, scorer_table};
use bmp_game::rng::NumberFormat;
use bmp_game::state::GameState;
use bmp_i18n::text;

use super::Session;
use super::tables::{
    cat, centered, club_name, fill, icon, league_names, line, num, panel, text_at,
};
use super::text_to_upper_de;
use super::widgets::{TextButtons, ui_wait_right_click_button};
use crate::gfx::Ui;
use crate::host::{Host, LEFT_DOWN, Run};

/// The pages of the screen, in the order of their buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Cross,
    FirstHalf,
    SecondHalf,
    Form,
    Records,
    Crowd,
    Scorers,
    Assists,
    Cards,
}

const PAGES: [Page; 9] = [
    Page::Cross,
    Page::FirstHalf,
    Page::SecondHalf,
    Page::Form,
    Page::Records,
    Page::Crowd,
    Page::Scorers,
    Page::Assists,
    Page::Cards,
];
/// Button labels of the pages (game font: `]` = Ü, `[` = Ä).
const PAGE_BUTTONS: [&[u8]; 9] = [
    b"KREUZTAB.",
    b"HINRUNDE",
    b"R]CKRUNDE",
    b"FORM",
    b"REKORDE",
    b"ZUSCHAUER",
    b"TORJ[GER",
    b"VORLAGEN",
    b"KARTEN",
];
/// Page titles.
const PAGE_TITLES: [&[u8]; 9] = [
    b"Kreuztabelle",
    b"Hinrunde",
    b"R}ckrunde",
    b"Formtabelle (letzte 6 Spiele)",
    b"Rekorde der Saison",
    b"Zuschauer der Heimspiele",
    b"Torj{ger",
    b"Vorlagen",
    b"Fairnesstabelle",
];
/// Button labels of the leagues.
const LEAGUE_BUTTONS: [&[u8]; 3] = [b"BUNDESLIGA", b"2. LIGA", b"3. LIGA"];
const NO_MATCHES: &[u8] = b"NOCH KEINE SPIELE";
const NO_ASSISTS: &[u8] = b"NOCH KEINE VORLAGEN";
const NO_GOALS: &[u8] = b"NOCH KEINE TORE";
const TABLE_HEAD: &[u8] = b"PL. VEREIN";

/// Panel of the screen.
const PANEL: (i16, i16, i16, i16) = (1, 2, 0x13a, 0xb9);
/// First text row of the panel and the row height (font 2).
const TOP: i16 = 0x1c;
const ROW: i16 = 7;
/// Text buttons: four columns from x 4, three rows at these y. The pages fill the first
/// three columns row by row, the leagues the fourth column.
const BUTTON_X: [i16; 4] = [4, 0x40, 0x7c, 0xb8];
const BUTTON_Y: [i16; 3] = [0xc2, 0xd0, 0xde];
/// Columns of the pages; the leagues stand in the column after them.
const PAGE_COLUMNS: usize = 3;
/// Width and height of a text button's hit area ([`TextButtons::hit`]).
const BUTTON_HIT: (i16, i16) = (0x39, 0xc);

/// The positions of the screen's text buttons in the order of their numbers: the pages
/// (1..=9), then the leagues (10..=12).
fn button_positions() -> Vec<(i16, i16)> {
    let pages = (0..PAGES.len()).map(|i| (BUTTON_X[i % PAGE_COLUMNS], BUTTON_Y[i / PAGE_COLUMNS]));
    let leagues = BUTTON_Y.iter().map(|&y| (BUTTON_X[PAGE_COLUMNS], y));
    pages.chain(leagues).collect()
}

/// The number of the text button under the pointer, or 0. The screen tests its buttons
/// itself: the original's widget ([`TextButtons`]) keeps only ten.
fn button_hit(mx: i16, my: i16) -> usize {
    button_positions()
        .iter()
        .position(|&(x, y)| x < mx && x + BUTTON_HIT.0 > mx && y < my && y + BUTTON_HIT.1 > my)
        .map_or(0, |i| i + 1)
}
/// Colours: normal text, the human managers' clubs, headings, the selected button.
const TEXT: u8 = 1;
const HUMAN: u8 = 0xb;
const HEAD: u8 = 4;
const SELECTED: u8 = 0xb;
/// Colour of the odd columns of the cross table.
const CROSS_ODD: u8 = HEAD;

/// True when one of the human managers runs club `t`.
fn is_human_team(state: &GameState, t: u8) -> bool {
    let n = usize::from(state.manager_count).min(4);
    state.managers[..n].iter().any(|m| m.team == t)
}

fn color_of(state: &GameState, t: u8) -> u8 {
    if is_human_team(state, t) { HUMAN } else { TEXT }
}

/// `text` cut to at most `width` pixels in the current font.
pub(super) fn fit(host: &Host, text: &[u8], width: i16) -> Vec<u8> {
    let mut t = text.to_vec();
    while !t.is_empty() && host.g.rastport_text_width(&host.rp, &t) > width {
        t.pop();
    }
    t
}

/// A club's name in capitals, cut to `width` pixels.
fn short_name(host: &Host, state: &GameState, t: u8, width: i16) -> Vec<u8> {
    fit(host, &text_to_upper_de(&club_name(state, t)), width)
}

/// The league statistics of the current manager's league; buttons switch the page and the
/// league, the exit icon closes the screen.
pub fn screen_league_stats(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
) -> Run<()> {
    let cur = (state.current_manager as usize).min(3);
    let mut league = usize::from(state.managers[cur].league).min(2);
    let mut page = Page::Cross;
    let exit = icon(host, 0x10c, 0xc1, 0x22);
    let rects = [exit];
    loop {
        draw(host, state, league, page);
        host.screen_fade(1)?;
        loop {
            let ev = host.input_poll_mouse()?;
            let (mx, my) = host.mouse_xy();
            if Ui::hit_test_buttons(&rects, 1, mx, my, Some(ev as i16)) == 1 || session.auto_play {
                ui_wait_right_click_button(host, 0x10c, 0xc1, session.auto_play)?;
                return Ok(());
            }
            if ev != LEFT_DOWN {
                continue;
            }
            match button_hit(mx, my) {
                0 => continue,
                b if b <= PAGES.len() => page = PAGES[b - 1],
                b => league = (b - PAGES.len() - 1).min(2),
            }
            host.input_wait_release()?;
            break;
        }
    }
}

/// Draws the panel, the page of `league` and the buttons ([`button_positions`]).
fn draw(host: &mut Host, state: &GameState, league: usize, page: Page) {
    let (x, y, w, h) = PANEL;
    panel(host, x, y, w, h, false);
    fill(host, 6, 3, 0x13a, 0xd, 8);
    line(host, 3, 0xe, 0x139, 0xe, 0xb);
    host.set_font(1);
    let p = PAGES.iter().position(|&q| q == page).unwrap_or(0);
    let mut head = text!(league_names()[league]).to_vec();
    cat(&mut head, b" - ");
    cat(&mut head, text!(PAGE_TITLES[p]));
    centered(host, &head, 6, 0x139, 0xb, 0xb, 7);
    host.set_font(2);
    match page {
        Page::Cross => draw_cross(host, state, league),
        Page::FirstHalf => draw_table(host, state, league, TableView::FirstHalf),
        Page::SecondHalf => draw_table(host, state, league, TableView::SecondHalf),
        Page::Form => draw_table(host, state, league, TableView::Form),
        Page::Records => draw_records(host, state, league),
        Page::Crowd => draw_crowd(host, state, league),
        Page::Scorers => draw_scorers(host, state, league),
        Page::Assists => draw_assists(host, state, league),
        Page::Cards => draw_cards(host, state, league),
    }
    // Restore the office texture behind the footer buttons in both renderers.
    host.g.vga_restore_rect_from_page(320, 240, 0, 192, 266, 48, 3);
    // i18n: asked PAGE_BUTTONS, LEAGUE_BUTTONS
    let labels = PAGE_BUTTONS.iter().chain(&LEAGUE_BUTTONS);
    for (i, (label, (x, y))) in labels.zip(button_positions()).enumerate() {
        let label = if i >= PAGES.len() {
            crate::package::profile::short_league(i - PAGES.len(), text!(*label))
        } else {
            text!(*label)
        };
        let selected = i == p || i == PAGES.len() + league;
        let color = if selected { SELECTED } else { TEXT };
        // Drawn one by one: the widget's own list is not used.
        TextButtons::default().register(host, x, y, label, color);
    }
}

/// Column x positions of the crowd table: home matches, average, total, stadium, share.
const CROWD_COLS: [i16; 5] = [0x98, 0xac, 0xd0, 0xfe, 0x122];

/// The crowd table: the clubs by their average home crowd.
fn draw_crowd(host: &mut Host, state: &GameState, league: usize) {
    let rows = crowd_table(state, league);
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
    if rows.iter().all(|r| r.matches == 0) {
        centered(
            host,
            text!(NO_MATCHES),
            PANEL.0,
            PANEL.0 + PANEL.2,
            0x60,
            TEXT,
            0xff,
        );
        return;
    }
    let fmt = NumberFormat {
        no_separators: false,
        ..host.number_format()
    };
    for (i, r) in rows.iter().enumerate() {
        let y = TOP + 3 + i as i16 * ROW;
        let color = color_of(state, r.team);
        let mut label = num(fmt, i as i32 + 1);
        cat(&mut label, b". ");
        text_at(host, &label, 4, y, color);
        let name = short_name(host, state, r.team, CROWD_COLS[0] - 0x16);
        text_at(host, &name, 0x12, y, color);
        let values = [
            i32::from(r.matches),
            r.average(),
            r.total,
            r.capacity,
            r.share(),
        ];
        for (x, v) in CROWD_COLS.iter().zip(values) {
            text_at(host, &num(fmt, v), *x, y, color);
        }
    }
}

/// "No entries yet" in the middle of the panel.
fn draw_empty(host: &mut Host, text: &[u8]) {
    centered(host, text, PANEL.0, PANEL.0 + PANEL.2, 0x60, TEXT, 0xff);
}

/// Column x positions of the player lists: club and three numbers.
const PLAYER_COLS: [i16; 4] = [0x78, 0xe6, 0x106, 0x122];

/// A player list: rank, name and club of each row and the three numbers of `values` under
/// `heads`; `empty` when there is no row.
fn draw_players(
    host: &mut Host,
    state: &GameState,
    rows: &[PlayerRow],
    heads: [&[u8]; 3],
    values: impl Fn(&bmp_game::state::Player) -> [u8; 3],
    empty: &[u8],
) {
    text_at(host, text!(b"PL. SPIELER"), 4, TOP - 4, HEAD);
    text_at(host, text!(b"VEREIN"), PLAYER_COLS[0], TOP - 4, HEAD);
    for (x, head) in PLAYER_COLS[1..].iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    if rows.is_empty() {
        draw_empty(host, empty);
        return;
    }
    let fmt = host.number_format();
    for (i, r) in rows.iter().enumerate() {
        let y = TOP + 3 + i as i16 * ROW;
        let player = &state.players[usize::from(r.player)];
        let color = color_of(state, player.team);
        let mut label = num(fmt, i32::from(r.rank));
        cat(&mut label, b". ");
        text_at(host, &label, 4, y, color);
        let name = fit(
            host,
            &text_to_upper_de(player.name()),
            PLAYER_COLS[0] - 0x16,
        );
        text_at(host, &name, 0x12, y, color);
        let width = PLAYER_COLS[1] - PLAYER_COLS[0] - 4;
        let club = short_name(host, state, player.team, width);
        text_at(host, &club, PLAYER_COLS[0], y, color);
        for (x, v) in PLAYER_COLS[1..].iter().zip(values(player)) {
            text_at(host, &num(fmt, i32::from(v)), *x, y, color);
        }
    }
}

/// The scorer list: the league's players by their league goals, with their assists and
/// games.
fn draw_scorers(host: &mut Host, state: &GameState, league: usize) {
    let rows = scorer_table(state, league);
    let heads: [&[u8]; 3] = [text!(b"TORE"), text!(b"VORL."), text!(b"SP")];
    let values = |p: &bmp_game::state::Player| [p.counters[0], assists(p), p.counters[1]];
    draw_players(host, state, &rows, heads, values, text!(NO_GOALS));
}

/// The assist list: the league's players by their assists, with their league goals and
/// games.
fn draw_assists(host: &mut Host, state: &GameState, league: usize) {
    let rows = assist_table(state, league);
    let heads: [&[u8]; 3] = [text!(b"VORL."), text!(b"TORE"), text!(b"SP")];
    let values = |p: &bmp_game::state::Player| [assists(p), p.counters[0], p.counters[1]];
    draw_players(host, state, &rows, heads, values, text!(NO_ASSISTS));
}

/// Column x positions of the fairness table: matches, yellow, yellow-red and red cards,
/// fairness points.
const CARD_COLS: [i16; 5] = [0x98, 0xb0, 0xd0, 0xfa, 0x116];

/// The fairness table: the clubs by their cards, the fairest first.
fn draw_cards(host: &mut Host, state: &GameState, league: usize) {
    let rows = card_table(state, league);
    text_at(host, text!(TABLE_HEAD), 4, TOP - 4, HEAD);
    let heads: [&[u8]; 5] = [
        text!(b"SP"),
        text!(b"GELB"),
        text!(b"GELB-ROT"),
        text!(b"ROT"),
        text!(b"PUNKTE"),
    ];
    for (x, head) in CARD_COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    if rows.iter().all(|r| r.matches == 0) {
        draw_empty(host, text!(NO_MATCHES));
        return;
    }
    let fmt = host.number_format();
    for (i, r) in rows.iter().enumerate() {
        let y = TOP + 3 + i as i16 * ROW;
        let color = color_of(state, r.team);
        let mut label = num(fmt, i as i32 + 1);
        cat(&mut label, b". ");
        text_at(host, &label, 4, y, color);
        let name = short_name(host, state, r.team, CARD_COLS[0] - 0x16);
        text_at(host, &name, 0x12, y, color);
        let values = [
            i32::from(r.matches),
            i32::from(r.cards.yellow),
            i32::from(r.cards.yellow_red),
            i32::from(r.cards.red),
            i32::from(r.cards.points()),
        ];
        for (x, v) in CARD_COLS.iter().zip(values) {
            text_at(host, &num(fmt, v), *x, y, color);
        }
    }
}

/// The cross table: a row per home club in table order, a column per away club.
fn draw_cross(host: &mut Host, state: &GameState, league: usize) {
    let (order, cells) = cross_table(state, league);
    let n = order.len() as i16;
    // "2:0" is 13 pixels wide in font 2: 14 per column for 20 clubs, 15 for 18.
    let cw: i16 = if n > 18 { 14 } else { 15 };
    let x0: i16 = 0x139 - n * cw;
    let fmt = host.number_format();
    for j in 0..n {
        centered(
            host,
            &num(fmt, i32::from(j) + 1),
            x0 + j * cw,
            x0 + (j + 1) * cw,
            TOP - 4,
            if j % 2 == 0 { TEXT } else { CROSS_ODD },
            0xff,
        );
    }
    for (i, &t) in order.iter().enumerate() {
        let y = TOP + 3 + i as i16 * ROW;
        let mut label = num(fmt, i as i32 + 1);
        cat(&mut label, b" ");
        let room = x0 - 6 - host.g.rastport_text_width(&host.rp, &label);
        cat(&mut label, &short_name(host, state, t, room));
        text_at(host, &label, 4, y, color_of(state, t));
        for (j, cell) in cells[i].iter().enumerate() {
            let (a, b) = (x0 + j as i16 * cw, x0 + (j as i16 + 1) * cw);
            let text = if i == j {
                b"-".to_vec()
            } else if let Some([h, g]) = cell {
                let mut s = num(fmt, i32::from(*h));
                cat(&mut s, b":");
                cat(&mut s, &num(fmt, i32::from(*g)));
                s
            } else {
                continue;
            };
            // Neighbouring columns differ in colour, so touching results stay apart.
            let color = if j % 2 == 0 { TEXT } else { CROSS_ODD };
            centered(host, &text, a, b, y, color, 0xff);
        }
    }
}

/// Column x positions of a table: played, won, drawn, lost (or the form), goals, difference,
/// points.
const COLS: [i16; 7] = [0x98, 0xaa, 0xb8, 0xc6, 0xd8, 0xfc, 0x118];

/// A table of the season part `view`.
fn draw_table(host: &mut Host, state: &GameState, league: usize, view: TableView) {
    let rows: Vec<Row> = table(state, league, view);
    let form = view == TableView::Form;
    text_at(host, text!(TABLE_HEAD), 4, TOP - 4, HEAD);
    let heads: [&[u8]; 7] = if form {
        [
            text!(b"SP"),
            text!(b"FORM"),
            b"",
            b"",
            text!(b"TORE"),
            text!(b"DIFF"),
            text!(b"PKT"),
        ]
    } else {
        [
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
        ]
    };
    for (x, head) in COLS.iter().zip(heads) {
        text_at(host, head, *x, TOP - 4, HEAD);
    }
    if rows.iter().all(|r| r.played == 0) {
        centered(
            host,
            text!(NO_MATCHES),
            PANEL.0,
            PANEL.0 + PANEL.2,
            0x60,
            TEXT,
            0xff,
        );
        return;
    }
    let fmt = host.number_format();
    for (i, r) in rows.iter().enumerate() {
        let y = TOP + 3 + i as i16 * ROW;
        let color = color_of(state, r.team);
        let mut label = num(fmt, i as i32 + 1);
        cat(&mut label, b". ");
        text_at(host, &label, 4, y, color);
        let name = short_name(host, state, r.team, COLS[0] - 0x16);
        text_at(host, &name, 0x12, y, color);
        text_at(host, &num(fmt, i32::from(r.played)), COLS[0], y, color);
        if form {
            text_at(host, &r.results, COLS[1], y, color);
        } else {
            text_at(host, &num(fmt, i32::from(r.won)), COLS[1], y, color);
            text_at(host, &num(fmt, i32::from(r.drawn)), COLS[2], y, color);
            text_at(host, &num(fmt, i32::from(r.lost)), COLS[3], y, color);
        }
        let mut goals = num(fmt, i32::from(r.goals_for));
        cat(&mut goals, b":");
        cat(&mut goals, &num(fmt, i32::from(r.goals_against)));
        text_at(host, &goals, COLS[4], y, color);
        let d = r.goal_difference();
        let mut diff = if d > 0 { b"+".to_vec() } else { Vec::new() };
        cat(&mut diff, &num(fmt, i32::from(d)));
        text_at(host, &diff, COLS[5], y, color);
        text_at(host, &num(fmt, i32::from(r.points)), COLS[6], y, color);
    }
    debug_assert!(
        rows.iter()
            .all(|r| !form || r.results.len() <= FORM_MATCHES)
    );
}

/// `"6:0 HEIM - GAST (12.)"`: a match with its round.
fn match_text(host: &Host, state: &GameState, m: &Match) -> Vec<u8> {
    let fmt = host.number_format();
    let mut s = num(fmt, i32::from(m.goals[0]));
    cat(&mut s, b":");
    cat(&mut s, &num(fmt, i32::from(m.goals[1])));
    cat(&mut s, b"  ");
    cat(&mut s, &short_name(host, state, m.home, 0x48));
    cat(&mut s, b" - ");
    cat(&mut s, &short_name(host, state, m.away, 0x48));
    cat(&mut s, b" (");
    cat(&mut s, &num(fmt, i32::from(m.round)));
    cat(&mut s, b".)");
    s
}

/// `"BAYERN MÜNCHEN (78)"`: a club with its count.
fn club_text(host: &Host, state: &GameState, c: &ClubCount) -> Vec<u8> {
    let mut s = short_name(host, state, c.team, 0x70);
    cat(&mut s, b" (");
    cat(&mut s, &num(host.number_format(), i32::from(c.count)));
    cat(&mut s, b")");
    s
}

/// `"70 (46 %)"`.
fn share(host: &Host, n: u16, of: u16) -> Vec<u8> {
    let fmt = host.number_format();
    let mut s = num(fmt, i32::from(n));
    cat(&mut s, b" (");
    cat(&mut s, &num(fmt, i32::from(n) * 100 / i32::from(of.max(1))));
    cat(&mut s, b" %)");
    s
}

/// The lines `(label, value)` of the records page.
fn record_lines(host: &Host, state: &GameState, f: &Facts) -> Vec<(&'static [u8], Vec<u8>)> {
    let fmt = host.number_format();
    let mut goals = num(fmt, i32::from(f.goals));
    let per = i32::from(f.goals) * 100 / i32::from(f.matches.max(1));
    cat(&mut goals, b" (");
    cat(&mut goals, &num(fmt, per / 100));
    cat(&mut goals, b",");
    let mut cents = num(fmt, per % 100);
    if cents.len() < 2 {
        cents.insert(0, b'0');
    }
    cat(&mut goals, &cents);
    cat(&mut goals, text!(b" PRO SPIEL)"));
    let opt_match = |m: &Option<Match>| {
        m.as_ref()
            .map_or(b"-".to_vec(), |m| match_text(host, state, m))
    };
    let opt_club = |c: &Option<ClubCount>| {
        c.as_ref()
            .map_or(b"-".to_vec(), |c| club_text(host, state, c))
    };
    let best_round = f.best_round.map_or(b"-".to_vec(), |(r, g)| {
        let mut s = num(fmt, i32::from(r));
        // i18n: ctx=ordinal-day note="mark after the number of the match day (what follows: ' SPIELTAG (')"
        super::append_ordinal(&mut s, r, text!("ordinal-day", b"."));
        cat(&mut s, text!(b" SPIELTAG ("));
        cat(&mut s, &num(fmt, i32::from(g)));
        cat(&mut s, text!(b" TORE)"));
        s
    });
    vec![
        (text!(b"SPIELE"), num(fmt, i32::from(f.matches))),
        (text!(b"TORE"), goals),
        (text!(b"HEIMSIEGE"), share(host, f.home_wins, f.matches)),
        (text!(b"UNENTSCHIEDEN"), share(host, f.draws, f.matches)),
        (text!(b"AUSW[RTSSIEGE"), share(host, f.away_wins, f.matches)),
        (
            text!(b"ZU-NULL-SPIELE"),
            share(host, f.clean_sheets, f.matches),
        ),
        (text!(b"H|CHSTER HEIMSIEG"), opt_match(&f.biggest_home_win)),
        (
            text!(b"H|CHSTER AUSW.-SIEG"),
            opt_match(&f.biggest_away_win),
        ),
        (text!(b"TORREICHSTES SPIEL"), opt_match(&f.most_goals)),
        (text!(b"TORREICHSTER SPIELTAG"), best_round),
        (text!(b"BESTER ANGRIFF"), opt_club(&f.best_attack)),
        (text!(b"BESTE ABWEHR"), opt_club(&f.best_defence)),
        (text!(b"MEISTE SIEGE"), opt_club(&f.most_wins)),
        (text!(b"MEISTE REMIS"), opt_club(&f.most_draws)),
    ]
}

/// The records of the season so far.
fn draw_records(host: &mut Host, state: &GameState, league: usize) {
    let f = facts(state, league);
    if f.matches == 0 {
        centered(
            host,
            text!(NO_MATCHES),
            PANEL.0,
            PANEL.0 + PANEL.2,
            0x60,
            TEXT,
            0xff,
        );
        return;
    }
    for (i, (label, value)) in record_lines(host, state, &f).into_iter().enumerate() {
        let y = TOP + 2 + i as i16 * 11;
        text_at(host, label, 8, y, HEAD);
        text_at(host, &value, 0x6c, y, TEXT);
    }
    debug_assert!(layout().team_count[league] >= 18);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every one of the twelve buttons answers a click on it with its own number (the
    /// original's widget would lose the eleventh and the twelfth).
    #[test]
    fn every_button_is_hit_by_its_own_number() {
        let positions = button_positions();
        assert_eq!(positions.len(), PAGES.len() + LEAGUE_BUTTONS.len());
        for (i, &(x, y)) in positions.iter().enumerate() {
            assert_eq!(button_hit(x + 0x1c, y + 6), i + 1);
            assert_eq!(button_hit(x + 1, y + 1), i + 1);
            assert_eq!(button_hit(x + 0x38, y + 0xb), i + 1);
        }
        // Between the buttons, on the panel and on the exit icon: nothing.
        assert_eq!(button_hit(0x3e, 0xc8), 0);
        assert_eq!(button_hit(0x20, 0xce), 0);
        assert_eq!(button_hit(0xa0, 0x60), 0);
        assert_eq!(button_hit(0x120, 0xd0), 0);
        // The leagues stand in the fourth column, top to bottom.
        assert_eq!(positions[9], (0xb8, 0xc2));
        assert_eq!(positions[11], (0xb8, 0xde));
    }
}

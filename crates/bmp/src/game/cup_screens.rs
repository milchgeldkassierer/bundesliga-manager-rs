//! The screens behind the office main icon "Pokal/Europa" (segment 27c2): the
//! pairings and results of the current round of the DFB-Pokal and of the three
//! European cups. A click on a club opens its info. Spec:
//! `docs/re/logic/cups.md` §6.
//!
//! The cup data (draws, results, rounds) is [`bmp_game::cups`]; this module
//! ports the list layout, its drawing and the input handling, and the draw
//! screen (§5): the question, the draw board with the labels rising out of the
//! drum and the new pairings ([`DrawBoard`], reached through
//! [`bmp_game::cups::CupDrawUi`] from the new game and the season loop).
//! `screen_title_winner` (§7) is [`super::live_match::screen_title_winner`].

use bmp_formats::vga::ICON_SHEET;
use bmp_game::cups::{
    CUP_ROUND_PAIRINGS, CupDrawUi, MOD_DFB_FIRST_HALF, MOD_DFB_SECOND_HALF,
    mod_dfb_first_played_row, mod_dfb_first_round, mod_dfb_load_half, mod_dfb_put_row,
};
use bmp_game::league_layout::is_mod2026;
use bmp_game::matchsim::CUP_ROW_CELLS;
use bmp_game::rng::NumberFormat;
use bmp_game::season::calendar_compute_date;
use bmp_game::state::GameState;
use bmp_game::{cup_history, euro_coeff, euro_league};
use bmp_i18n::text;

use super::stats_screens::{DFB_STAGES, cup_names, dfb_stage};
use super::tables::{
    cat, centered, club_name, fill, icon, league_names, league_tier_of_team, line, num, panel,
    screen_opponent_info, text_at,
};
use super::widgets::{dialog_two_choice, input_wait_click, ui_wait_right_click_button};
use super::{Session, append_ordinal, office_show_cached_background, text_to_upper_de};
use crate::gfx::{BitmapId, Gfx, RastPort, Ui, ui_draw_text_centered_shadow};
use crate::host::{Host, LEFT_DOWN, Quit, Run};

/// `DS:0654[1..6]`, `DS:065c[1..6]`: tier-pair categories `tierA + 8 * tierB` of
/// the DFB-Pokal groups (both orientations); index 0 is unused.
const PAIRING_CATEGORY: [u8; 7] = [0, 0x09, 0x0a, 0x0c, 0x12, 0x22, 0x24];
const PAIRING_CATEGORY_SWAPPED: [u8; 7] = [0, 0x09, 0x11, 0x21, 0x12, 0x14, 0x24];
/// `DS:537c[c != 0]`: last week index for which the next match date is shown.
const DATE_LAST_WEEK: [u8; 2] = [0x40, 0x40];
/// Day from which a cup list with a live minute is the relegation play-off.
const RELEGATION_DAY: i32 = 315;
/// First foreign club id (`0x40`): lower ids are German.
const FIRST_FOREIGN: u8 = 0x40;

/// `DS:25c4`, `DS:25d4`, `DS:26b0`, `DS:26b4`, `DS:26b8`, `DS:5371`.
const RELEGATION: &[u8] = b"Relegation";
const MINUTE: &[u8] = b"Minute";
const VERSUS: &[u8] = b"GEGEN";
const PENALTIES: &[u8] = b"n.E.";
const EXTRA_TIME: &[u8] = b"n.V.";
const NO_PAIRING: &[u8] = b"@@@@@@@@@";

/// One line of the cup list body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CupLine {
    /// DFB-Pokal group heading `k` (1..6, see [`cup_tier_pairing_label`]).
    Label { k: u8, y: u16 },
    /// Pairing `j` (0-based) of the cup row: home club, away club.
    Pair {
        y: u16,
        j: usize,
        home: u8,
        away: u8,
    },
    /// `"@@@@@@@@@"`: a DFB-Pokal group without a pairing.
    Empty { y: u16 },
}

/// Position and contents of the cup list of competition `c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CupMatchesLayout {
    /// Top of the layout; the panel starts at `top + 5`.
    pub top: u8,
    /// Panel height + 8.
    pub height: u8,
    pub lines: Vec<CupLine>,
}

fn cup_slot(state: &GameState, c: u8, s: usize) -> u8 {
    // Rounds before the first one read on into the next cup rows, like the
    // original's flat FAR:76ca array.
    state
        .cup_pairings
        .as_flattened()
        .get(usize::from(c) * CUP_ROW_CELLS + s)
        .copied()
        .unwrap_or(0)
}

fn cup_goal(state: &GameState, c: u8, s: usize) -> u8 {
    state
        .cup_results
        .as_flattened()
        .get(usize::from(c) * CUP_ROW_CELLS + s)
        .copied()
        .unwrap_or(0)
}

/// First-leg goals of slot `s` of European cup `c` (`FAR:21c2[c][s]`).
fn first_leg_goal(state: &GameState, c: u8, s: usize) -> u8 {
    state
        .cup_first_leg_goals
        .get((usize::from(c) - 1) * CUP_ROW_CELLS + s)
        .copied()
        .unwrap_or(0)
}

/// Pairings played in the current round of cup row `c` (the European cups
/// share the round counter of row 1); at least 1.
fn current_pairings(state: &GameState, c: u8) -> u8 {
    let round = usize::from(state.event_state[usize::from(c != 0)]);
    // DS:07d6 + 6 is the low byte of the day counter DS:07dc.
    let r = match round {
        // MOD2026: the 64-club first round shows the 16 ties of the row at a time.
        0 if is_mod2026() => CUP_ROW_CELLS as u8 / 2,
        0..=5 => CUP_ROUND_PAIRINGS[round],
        6 => state.day_counter as u8,
        _ => 0,
    };
    r.max(1)
}

/// Computes the panel position and the lines of the cup list: the DFB-Pokal
/// groups its pairings by the leagues of the two clubs (with a heading per
/// group and `"@@@@@@@@@"` for an empty one), the European cups list theirs
/// in draw order.
///
/// Origin: BMMAIN.EXE 27c2:1ccb (screen_cup_matches, layout)
pub fn cup_matches_layout(state: &GameState, c: u8) -> CupMatchesLayout {
    let euro = c != 0;
    let r = i16::from(current_pairings(state, c));
    // MOD2026 (PRD R20): a league match day lists the pairings outside the cup row too.
    let extra = if euro {
        euro_league::extra_pairings(state, c)
    } else {
        None
    };
    let listed = r + extra.map_or(0, |e| e.len() as i16);
    let mut rows: i16 = i16::from(euro) * listed + 1;
    // cat[j] for j = 1..rows-1 (DFB-Pokal only).
    let mut cats = vec![0u8];
    if !euro {
        for s in (0..2 * r as usize).step_by(2) {
            let a = league_tier_of_team(cup_slot(state, c, s));
            let b = league_tier_of_team(cup_slot(state, c, s + 1));
            cats.push((b << 3).wrapping_add(a));
            rows += 1;
        }
    }
    let matches = |k: usize, v: u8| v == PAIRING_CATEGORY[k] || v == PAIRING_CATEGORY_SWAPPED[k];
    let present = |k: usize| cats[1..].iter().any(|&v| matches(k, v));
    // MOD2026: the mod's DFB-Pokal field (every Bundesliga club, `cups::mod_dfb_pokal_field`)
    // leaves groups without a pairing; the list leaves them out instead of a "no pairing" line
    // each, which would push a 16-pairing list past the screen.
    let skip_empty = !euro && is_mod2026();
    let mut cnt = rows as u8;
    if euro {
        cnt = cnt.wrapping_sub(6);
    } else if skip_empty {
        cnt = cnt
            .wrapping_sub(6)
            .wrapping_add((1..7).filter(|&k| present(k)).count() as u8);
    } else {
        for k in 1..7 {
            if !present(k) {
                cnt = cnt.wrapping_add(1);
            }
        }
    }
    let height = cnt.wrapping_mul(7).wrapping_add(0x3a);
    let top = ((0xe9 - i16::from(height)) / 2 - 0x14) as u8;
    let mut y = u16::from(top) + (2 + u16::from(!euro)) * 8;
    let mut lines = Vec::new();
    for k in (if euro { 6 } else { 1 })..7usize {
        if skip_empty && !present(k) {
            continue;
        }
        if !euro {
            lines.push(CupLine::Label { k: k as u8, y });
        }
        y = y.wrapping_add(7);
        let y_head = y as u8;
        for j in 1..rows as usize {
            if !euro && !cats.get(j).is_some_and(|&v| matches(k, v)) {
                continue;
            }
            let s = 2 * (j - 1);
            let [home, away] = match extra {
                Some(e) if j > r as usize => e[j - 1 - r as usize],
                _ => [cup_slot(state, c, s), cup_slot(state, c, s + 1)],
            };
            lines.push(CupLine::Pair {
                y,
                j: j - 1,
                home,
                away,
            });
            y = y.wrapping_add(7);
        }
        if !euro && u16::from(y_head) == y {
            lines.push(CupLine::Empty { y });
            y = y.wrapping_add(7);
        }
    }
    CupMatchesLayout { top, height, lines }
}

/// The heading of a DFB-Pokal group `k` (1..6), e.g. `"BUNDESLIGA GEGEN
/// ZWEITE LIGA:"`.
///
/// Origin: BMMAIN.EXE 27c2:1bf0 (cup_tier_pairing_label)
pub fn cup_tier_pairing_label(k: u8) -> Vec<u8> {
    let a = if k < 4 {
        1
    } else if k < 6 {
        2
    } else {
        3
    };
    let b = match k {
        1 => 1,
        2 | 4 => 2,
        _ => 3,
    };
    let mut buf = text_to_upper_de(league_names()[a - 1]);
    cat(&mut buf, text!(b" GEGEN "));
    cat(&mut buf, &text_to_upper_de(league_names()[b - 1]));
    cat(&mut buf, b":");
    buf
}

/// The result text of a pairing: `"(g0:g1)"` plus `"n.V."` after extra time
/// (+10 on the home goals) or `"n.E."` after penalties (+20).
///
/// Origin: BMMAIN.EXE 27c2:1ccb (screen_cup_matches, 27c2:231e..2411)
pub fn cup_result_text(home: u8, away: u8, fmt: NumberFormat) -> Vec<u8> {
    let mut g = home;
    let mut pen = 0;
    if g > 9 {
        g -= 10;
        pen = 1;
        if g > 9 {
            g -= 10;
            pen = 2;
        }
    }
    let mut buf = b"(".to_vec();
    cat(&mut buf, &num(fmt, i32::from(g)));
    cat(&mut buf, b":");
    cat(&mut buf, &num(fmt, i32::from(away)));
    cat(&mut buf, b")");
    match pen {
        2 => cat(&mut buf, PENALTIES),
        1 => cat(&mut buf, EXTRA_TIME),
        _ => {}
    }
    buf
}

/// Week index of the next match of cup `c` from week `from` on: the first week
/// with a cup bit (`>= 8`) of the cup's mask (`c` 0: 1, else `2 * c`; for
/// c = 3 that is 6, the bits of cups 1 and 2, an original quirk without effect
/// since all European legs are 0x70). The original loop is unbounded; the port
/// stops at the end of the calendar.
///
/// Origin: BMMAIN.EXE 27c2:1ccb (screen_cup_matches, 27c2:203b..2082)
pub fn next_cup_week(week_competitions: &[u8; 95], c: u8, from: u8) -> u16 {
    let mask = if c == 0 { 1 } else { u16::from(c) << 1 };
    let mut w = usize::from(from);
    while w < week_competitions.len() {
        let v = week_competitions[w];
        if v >= 8 && u16::from(v >> 3) & mask != 0 {
            break;
        }
        w += 1;
    }
    w as u16
}

fn is_human_team(state: &GameState, t: u8) -> bool {
    let n = usize::from(state.manager_count).min(4);
    state.managers[..n].iter().any(|m| m.team == t)
}

/// Pairings and results of the current round of cup `c` (0 = DFB-Pokal,
/// 1..3 = European cups). `minute` is 0 before the matches (office, after a
/// draw), 120 after the match day or the live minute. A click on a club opens
/// its info, the OK icon closes the list.
///
/// MOD2026: before the 64-club first round of the DFB-Pokal the list has two pages, 16 ties
/// each; the arrow icons turn them (PRD R21).
///
/// Origin: BMMAIN.EXE 27c2:1ccb (screen_cup_matches)
pub fn screen_cup_matches(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
    c: u8,
    minute: u8,
) -> Run<()> {
    // MOD2026: during the 64-club first round both halves, the one played first as it stood
    // at the same minute.
    if c == 0
        && minute != 0
        && let Some((page, row)) = mod_dfb_first_played_row(state, &session.rt, minute)
    {
        let mut other = state.clone();
        mod_dfb_put_row(&mut other, &row);
        if page == MOD_DFB_FIRST_HALF {
            return cup_matches_page(host, session, &mut other, c, minute, Some(state));
        }
        return cup_matches_page(host, session, state, c, minute, Some(&mut other));
    }
    let first_round = if c == 0 && minute == 0 {
        mod_dfb_first_round(state, &session.rt)
    } else {
        None
    };
    let Some(field) = first_round else {
        return cup_matches_page(host, session, state, c, minute, None);
    };
    let mut second = state.clone();
    mod_dfb_load_half(&mut second, &field, MOD_DFB_SECOND_HALF);
    cup_matches_page(host, session, state, c, minute, Some(&mut second))
}

/// The list of [`screen_cup_matches`] from `state`; `second` is the state of the second of
/// two pages (MOD2026, the DFB-Pokal's first round), `None` for the original's single list.
///
/// MOD2026 (PRD R21): a list of two pages and, in the office, the list of a league phase
/// have the arrow icons of the league's fixtures. They turn the two pages or page through
/// the cup's match days. A day that was played shows its results (PRD R27).
///
/// MOD2026 (PRD R33): in the office the list of a knock-out round has the arrow icons too.
/// They page back through what the cup has behind it this season: a European cup's league
/// match days and the rounds played, the DFB-Pokal's rounds. Each page is the list as it
/// stood, with its own panel.
fn cup_matches_page(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
    c: u8,
    minute: u8,
    mut second: Option<&mut GameState>,
) -> Run<()> {
    let page = second.as_ref().map(|_| 1);
    let mut on_second = false;
    // The title "Pokalspiele"/"Relegationsspiel" (DS:26a8/26ac) is copied but
    // never drawn. copy_protection_penalty: the protection is treated as passed.
    let euro = c != 0;
    let browse = euro && minute == 0 && euro_league::in_league_phase(state, c);
    let today = if browse {
        euro_league::phase(state, c)
    } else {
        0
    };
    let mut day = today;
    // MOD2026 (PRD R33): what a knock-out round has behind it; the current list comes last.
    let past = if minute == 0 && !browse && second.is_none() {
        past_pages(state, session, c)
    } else {
        Vec::new()
    };
    let mut at = past.len();
    // The panel of two pages fits the longer one.
    let mut layout = cup_matches_layout(state, c);
    if let Some(other) = second.as_deref() {
        let other = cup_matches_layout(other, c);
        if other.height > layout.height {
            layout = other;
        }
    }
    let mut top = i16::from(layout.top);
    let mut rects = [[0i16; 4]; 4];
    let mut count = 2;
    rects[0] = panel(host, 5, top + 5, 0x134, i16::from(layout.height) - 8, false).1;
    rects[1] = icon(host, 0x10c, 0xc1, 0x22 + i16::from(minute != 0));
    // A new game draws its cups without the icon sheet (the original frees it before the
    // draws, and its OK icon is a picture of its own); the arrow icons are on the sheet.
    let arrows = browse || second.is_some() || !past.is_empty();
    let borrowed_icons = arrows && host.ui.icons.is_none();
    if borrowed_icons {
        let pad = host.number_pad;
        host.ui.icons = Some(host.picture(ICON_SHEET.into())?);
        host.number_pad = pad;
    }
    if arrows {
        rects[2] = icon(host, 1, 0xc1, 0x28);
        rects[3] = icon(host, 0x3b, 0xc1, 0x27);
        count = 4;
    }
    line(host, 7, (top + 0xf) as u8, 0x137, (top + 0xf) as u8, 0xb);
    let (mut row_y, mut clubs) = cup_list_draw(
        host,
        session,
        state,
        c,
        minute,
        ListPage {
            page,
            top,
            other: Other::No,
        },
    );
    host.screen_fade(1)?;
    loop {
        let ev = host.input_poll_mouse()?;
        let (mx, my) = host.mouse_xy();
        let hit = Ui::hit_test_buttons(&rects, count, mx, my, Some(ev as i16));
        if hit > 2 && !past.is_empty() {
            let x = if hit == 4 { 0x3b } else { 1 };
            let pages = past.len() + 1;
            at = (at + if hit == 4 { 1 } else { pages - 1 }) % pages;
            ui_wait_right_click_button(host, x, 0xc1, session.auto_play)?;
            // The page's own panel: the buttons go, which restores the marble below them.
            let shown = past.get(at).map(|&page| page.state(state, session, c));
            let page_state = shown.as_deref().unwrap_or(state);
            layout = cup_matches_layout(page_state, c);
            top = i16::from(layout.top);
            host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
            rects[0] = panel(host, 5, top + 5, 0x134, i16::from(layout.height) - 8, false).1;
            rects[1] = icon(host, 0x10c, 0xc1, 0x22);
            rects[2] = icon(host, 1, 0xc1, 0x28);
            rects[3] = icon(host, 0x3b, 0xc1, 0x27);
            line(host, 7, (top + 0xf) as u8, 0x137, (top + 0xf) as u8, 0xb);
            let view = ListPage {
                page: past.get(at).and_then(|page| page.half(c)),
                top,
                other: past.get(at).map_or(Other::No, |page| page.other()),
            };
            (row_y, clubs) = match shown {
                Some(mut shown) => cup_list_draw(host, session, &mut shown, c, minute, view),
                None => cup_list_draw(host, session, state, c, minute, view),
            };
        } else if hit > 2 {
            let x = if hit == 4 { 0x3b } else { 1 };
            if browse {
                let days = euro_league::match_days(c);
                let step = if hit == 4 { 1 } else { days - 1 };
                day = (day + step) % days;
            } else {
                on_second = !on_second;
            }
            ui_wait_right_click_button(host, x, 0xc1, session.auto_play)?;
            let bottom = top + i16::from(layout.height) - 5;
            fill(host, 7, top + 6, 0x138, top + 0xe, 8);
            fill(host, 7, top + 0x10, 0x138, bottom, 8);
            (row_y, clubs) = if let Some(other) = second.as_deref_mut().filter(|_| on_second) {
                cup_list_draw(
                    host,
                    session,
                    other,
                    c,
                    minute,
                    ListPage {
                        page: Some(2),
                        top,
                        other: Other::No,
                    },
                )
            } else if day == today {
                cup_list_draw(
                    host,
                    session,
                    state,
                    c,
                    minute,
                    ListPage {
                        page,
                        top,
                        other: Other::No,
                    },
                )
            } else {
                let mut shown = euro_league::with_day(state, c, day);
                let other = Other::LeagueDay {
                    played: day < today,
                };
                cup_list_draw(
                    host,
                    session,
                    &mut shown,
                    c,
                    minute,
                    ListPage { page, top, other },
                )
            };
        }
        if hit == 1 && my > top + 5 {
            let side = usize::from(mx > 0x82);
            let row = row_y
                .iter()
                .position(|&ry| i16::from(ry) - 6 < my && my <= i16::from(ry));
            if let Some(i) = row {
                screen_opponent_info(host, state, clubs[side][i], side as u8, false, 0)?;
            }
        }
        if hit == 2 || session.auto_play {
            break;
        }
    }
    ui_wait_right_click_button(host, 0x10c, 0xc1, session.auto_play)?;
    host.screen_fade(0)?;
    host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
    host.g.rastport_clear(&host.rp, 0);
    if borrowed_icons && let Some(icons) = host.ui.icons.take() {
        host.g.free(icons);
    }
    Ok(())
}

/// What [`cup_list_draw`] shows of a cup list: the page of two (`None` for a single list),
/// the top of the panel's layout and whether it is another list than the current one.
#[derive(Clone, Copy)]
struct ListPage {
    page: Option<u8>,
    top: i16,
    other: Other,
}

/// A cup list other than the current one (MOD2026).
#[derive(Clone, Copy, PartialEq)]
enum Other {
    /// The current list.
    No,
    /// Another match day of the league phase (PRD R21), `played` when it is over.
    LeagueDay { played: bool },
    /// A knock-out round that is over (PRD R33).
    Round,
}

/// MOD2026 (PRD R33): a page before the current list of a knock-out round.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PastPage {
    /// Match day `0..` of the European cup's league phase.
    LeagueDay(u8),
    /// Kept round `0..` of [`cup_history::CupHistory`].
    Round(usize),
}

impl PastPage {
    /// The state the list of the page is drawn from.
    fn state(self, state: &GameState, session: &Session, c: u8) -> Box<GameState> {
        match self {
            PastPage::LeagueDay(day) => euro_league::with_day(state, c, day),
            PastPage::Round(i) => cup_history::with_round(state, &session.rt.cup_history, c, i),
        }
    }

    fn other(self) -> Other {
        match self {
            PastPage::LeagueDay(_) => Other::LeagueDay { played: true },
            PastPage::Round(_) => Other::Round,
        }
    }

    /// The page of two in the head: the halves of the DFB-Pokal's first round.
    fn half(self, c: u8) -> Option<u8> {
        match self {
            PastPage::Round(i) if c == 0 => cup_history::dfb_half(i),
            _ => None,
        }
    }
}

/// MOD2026 (PRD R33): the pages before the current list of cup `c`, oldest first: the match
/// days of a European cup's league phase once it is over, then the knock-out rounds played
/// this season that the game kept. None in the original's game, in the league phase (its
/// days have pages of their own) and before a cup's first round is over.
fn past_pages(state: &GameState, session: &Session, c: u8) -> Vec<PastPage> {
    if !session.rt.mod2026 {
        return Vec::new();
    }
    let mut pages = Vec::new();
    if c != 0 && euro_league::has_table(state, c) && !euro_league::in_league_phase(state, c) {
        pages.extend((0..euro_league::match_days(c)).map(PastPage::LeagueDay));
    }
    let kept = cup_history::rounds_over(state, &session.rt.cup_history, c);
    pages.extend(kept.into_iter().map(PastPage::Round));
    pages
}

/// Draws the head and the lines of the cup list of `state` into its panel and returns the
/// rows' positions and clubs for the click handler (32 entries, unused = 0). `view.top` is the
/// top of the panel's layout, which may be that of a longer page. `view.other` is set for
/// another list than the current one (MOD2026): a match day of the league phase has that
/// day's date in its head (PRD R21) and, when it was played, its results from the runtime
/// (PRD R27); a knock-out round that is over has no date (PRD R33).
fn cup_list_draw(
    host: &mut Host,
    session: &Session,
    state: &mut GameState,
    c: u8,
    minute: u8,
    view: ListPage,
) -> ([u8; 32], [[u8; 32]; 2]) {
    let ListPage { page, top, other } = view;
    let league_day = matches!(other, Other::LeagueDay { .. });
    let euro = c != 0;
    let mut layout = cup_matches_layout(state, c);
    let shift = top - i16::from(layout.top);
    for l in &mut layout.lines {
        let (CupLine::Label { y, .. } | CupLine::Pair { y, .. } | CupLine::Empty { y }) = l;
        *y = y.wrapping_add_signed(shift);
    }
    host.set_font(1);
    let late = state.day_counter >= RELEGATION_DAY;
    let mut head;
    if !late || minute == 0 {
        let round = usize::from(state.event_state[usize::from(c)]);
        head = text!(if c == 0 {
            dfb_stage(round + 1)
        } else {
            DFB_STAGES.get(round + 1).copied().unwrap_or(b"")
        })
        .to_vec();
        // MOD2026 (PRD R20): the league phase counts its match days, and the play-offs have
        // the round counter of the round of 16.
        if euro && euro_league::in_league_phase(state, c) {
            let day = euro_league::phase(state, c) + 1;
            head = num(host.number_format(), i32::from(day));
            // i18n: ctx=ordinal-day note="mark after the number of the match day of a European cup's league phase (what follows directly, without a blank: 'Spieltag ' and the cup's name)"
            append_ordinal(&mut head, day, text!("ordinal-day", b"."));
            cat(&mut head, text!(LEAGUE_DAY));
        } else if euro && euro_league::in_playoffs(state, c) {
            head = text!(PLAYOFFS).to_vec();
        }
        cat(&mut head, text!(cup_names()[usize::from(c & 3)]));
    } else {
        head = text!(RELEGATION).to_vec();
    }
    if minute != 0 {
        cat(&mut head, b"    ");
        cat(
            &mut head,
            &num(host.number_format(), i32::from(minute as i8)),
        );
        // i18n: ctx=ordinal-minute note="mark after the number of the minute of the match (what follows directly, without a blank: 'Minute')"
        append_ordinal(&mut head, minute, text!("ordinal-minute", b"."));
        cat(&mut head, text!(MINUTE));
    } else if league_day
        || (other == Other::No && !late && DATE_LAST_WEEK[usize::from(euro)] >= state.season_week)
    {
        cat(&mut head, b"    ");
        let other_week = league_day
            .then(|| euro_league::day_week(c, euro_league::phase(state, c)))
            .flatten();
        let w = match other_week {
            Some(w) => w,
            None => next_cup_week(&state.week_competitions, c, state.season_week),
        };
        // Overwrites the date globals, like the original.
        calendar_compute_date(state, w);
        let fmt = host.number_format();
        cat(&mut head, &num(fmt, state.day_of_month));
        cat(&mut head, b".");
        cat(&mut head, &num(fmt, state.month + 1));
        cat(&mut head, b".");
    }
    if let Some(page) = page {
        cat(&mut head, b"  ");
        cat(&mut head, &num(host.number_format(), i32::from(page)));
        cat(&mut head, b"/2");
    }
    centered(host, &head, 5, 0x139, top + 0xd, 0xb, 7);
    host.set_font(2);
    // row_y[], list0[], list1[] of the click handler (32 entries, unused = 0).
    let mut row_y = [0u8; 32];
    let mut clubs = [[0u8; 32]; 2];
    let mut n = 0usize;
    let fmt = host.number_format();
    for l in &layout.lines {
        match *l {
            CupLine::Label { k, y } => {
                centered(host, &cup_tier_pairing_label(k), 0, 0x12b, y as i16, 2, 0);
            }
            CupLine::Empty { y } => centered(host, NO_PAIRING, 0, 0x118, y as i16, 2, 7),
            CupLine::Pair { y, j, home, away } => {
                let color = |t: u8| {
                    let own = if euro {
                        t < FIRST_FOREIGN
                    } else {
                        is_human_team(state, t)
                    };
                    if own { 0xb } else { 1 }
                };
                let yi = y as i16;
                if n < 32 {
                    row_y[n] = y as u8;
                    clubs[0][n] = home;
                    clubs[1][n] = away;
                }
                n += 1;
                let (ch, ca) = (color(home), color(away));
                centered(host, &club_name(state, home), 0, 0x82, yi, ch, 7);
                centered(host, text!(VERSUS), 0, 0x118, yi, 3, 0);
                centered(host, &club_name(state, away), 0x8c, 0x10e, yi, ca, 7);
                let s = 2 * j;
                // MOD2026 (PRD R20): the pairings outside the cup row have their goals in the
                // runtime.
                let goals = if euro && j >= usize::from(current_pairings(state, c)) {
                    extra_goals(session, c, [home, away], minute)
                } else {
                    [cup_goal(state, c, s), cup_goal(state, c, s + 1)]
                };
                // MOD2026 (PRD R27): a league match day that is over has its results in the
                // runtime; a day played before the game kept them shows none.
                let goals = if other == (Other::LeagueDay { played: true }) {
                    let day = euro_league::phase(state, c);
                    let kept = &session.rt.euro_results;
                    kept.of(state, c, day, [home, away])
                } else {
                    Some(goals)
                };
                if let Some(goals) = goals {
                    let res = cup_result_text(goals[0], goals[1], fmt);
                    text_at(host, &res, if euro { 0xf9 } else { 0x10c }, yi, 1);
                }
                // MOD2026: the single final has no first leg to show (PRD R19), nor has a
                // match day of the league phase (PRD R20).
                let single_final = is_mod2026() && !late && state.event_state[1] == 5;
                let league = euro && euro_league::in_league_phase(state, c);
                if euro && !single_final && !league {
                    let mut buf = b"(".to_vec();
                    cat(&mut buf, &num(fmt, i32::from(first_leg_goal(state, c, s))));
                    cat(&mut buf, b":");
                    cat(
                        &mut buf,
                        &num(fmt, i32::from(first_leg_goal(state, c, s + 1))),
                    );
                    cat(&mut buf, b")");
                    text_at(host, &buf, 0x11d, yi, 1);
                }
            }
        }
    }
    (row_y, clubs)
}

/// MOD2026 (PRD R20): the head of a league match day's list after its number, and of the
/// play-offs' list.
const LEAGUE_DAY: &[u8] = b"Spieltag ";
const PLAYOFFS: &[u8] = b"Play-offs ";

/// MOD2026 (PRD R20): the goals of pairing `pair` of a league match day's list, which is played
/// outside the cup row: none before the match day, those at half-time up to minute 89, then
/// the result.
fn extra_goals(session: &Session, c: u8, pair: [u8; 2], minute: u8) -> [u8; 2] {
    let extra = session.rt.euro_extra[usize::from(c) - 1]
        .iter()
        .find(|e| e.pair == pair);
    match extra {
        Some(e) if minute >= 90 => e.full,
        Some(e) if minute != 0 => e.half,
        _ => [0, 0],
    }
}

/// MOD2026 (PRD R20): rows of a table page of [`screen_euro_league_table`].
const TABLE_PAGE_ROWS: usize = 18;
/// The texts of [`screen_euro_league_table`].
const TABLE_TITLE: &[u8] = b"Tabelle ";
const TABLE_COLUMNS: [(&[u8], i16); 6] = [
    (b"SP.", 0xb2),
    (b"S", 0xc8),
    (b"U", 0xd8),
    (b"N", 0xe8),
    (b"DIFF.", 0xf6),
    (b"PKT.", 0x118),
];
/// Bar colours of the places that reach the round of 16, of the play-off places and of the
/// places that are out (the league tables' colours of the champion, the European places and
/// the relegation places).
const TABLE_ZONE_COLORS: [u8; 3] = [0x0f, 0x0c, 0x11];

/// MOD2026 (PRD R21): rows of a page of [`screen_five_year_ranking`].
const RANKING_PAGE_ROWS: usize = 20;
/// The texts of the five-year ranking: the title ("Fünfjahreswertung"), the heads of the
/// columns of the sum and of the places in the Champions League, the Europa League and the
/// Conference League.
const RANKING_TITLE: &[u8] = b"F\x81nfjahreswertung";
const RANKING_TOTAL: &[u8] = b"SUMME";
const RANKING_PLACES: &[u8] = b"PL\x8eTZE";
/// Instead of the places of a country without a sure one: its clubs only come in by the draw
/// that stands for the qualifying rounds.
const RANKING_NO_PLACES: &[u8] = b"QUALI";
/// Left edge of the first season column, the columns' width and the edges of the last two
/// columns.
const RANKING_SEASON_X: i16 = 0x6a;
const RANKING_SEASON_WIDTH: i16 = 0x1c;
const RANKING_TOTAL_X: (i16, i16) = (0xf6, 0x11a);
const RANKING_PLACES_X: (i16, i16) = (0x11a, 0x138);

/// MOD2026 (PRD R20): the table of the league phase of European cup `c` on two pages of
/// [`TABLE_PAGE_ROWS`] clubs (place, club, matches, wins, draws, losses, goal difference and
/// points). The arrow icons turn the pages, the OK icon closes (PRD R21). German clubs are
/// highlighted like in the cup lists; a click on a club opens its info. Not part of the
/// original.
pub fn screen_euro_league_table(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
    c: u8,
) -> Run<()> {
    let rows = euro_league::table(state, c);
    let pages = rows.len().div_ceil(TABLE_PAGE_ROWS);
    paged_screen(
        host,
        session,
        state,
        pages,
        &mut |host, state, page, click| {
            match click {
                None => table_page_draw(host, state, c, &rows, page, pages),
                Some(row) if row < TABLE_PAGE_ROWS => {
                    if let Some(r) = rows.get(page * TABLE_PAGE_ROWS + row) {
                        screen_opponent_info(host, state, r.club, 0, false, 0)?;
                    }
                }
                Some(_) => {}
            }
            Ok(())
        },
    )
}

/// MOD2026 (PRD R21): the five-year ranking of the countries on two pages of
/// [`RANKING_PAGE_ROWS`], the cup submenu's fifth entry. The arrow icons turn the pages, the
/// OK icon closes. Not part of the original.
pub fn screen_five_year_ranking(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
) -> Run<()> {
    let ranking = euro_coeff::ranking(state);
    let pages = ranking.len().div_ceil(RANKING_PAGE_ROWS);
    paged_screen(
        host,
        session,
        state,
        pages,
        &mut |host, state, page, click| {
            if click.is_none() {
                ranking_page_draw(host, state, &ranking, page, pages);
            }
            Ok(())
        },
    )
}

/// What [`paged_screen`] asks of its page: draw page `page` (no row), or answer a click on
/// row `row` of it.
type PageAction<'a> = dyn FnMut(&mut Host, &mut GameState, usize, Option<usize>) -> Run<()> + 'a;

/// A panel with `pages` pages of rows, the arrow icons of the league's fixtures to turn them
/// and the OK icon to close.
fn paged_screen(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
    pages: usize,
    action: &mut PageAction,
) -> Run<()> {
    let mut page = 0;
    let frame = panel(host, 5, 8, 0x134, 0xb4, false).1;
    let exit = icon(host, 0x10c, 0xc1, 0x22);
    let rects = [
        frame,
        exit,
        icon(host, 1, 0xc1, 0x28),
        icon(host, 0x3b, 0xc1, 0x27),
    ];
    let mut redraw = true;
    loop {
        if redraw {
            fill(host, 7, 9, 0x138, 0xba, 8);
            line(host, 7, 0x19, 0x137, 0x19, 1);
            action(host, state, page, None)?;
            redraw = false;
        }
        host.screen_fade(1)?;
        let ev = host.input_poll_mouse()?;
        let (mx, my) = host.mouse_xy();
        let hit = Ui::hit_test_buttons(&rects, 4, mx, my, Some(ev as i16));
        if hit > 2 {
            let x = if hit == 4 {
                page = (page + 1) % pages;
                0x3b
            } else {
                page = (page + pages - 1) % pages;
                1
            };
            ui_wait_right_click_button(host, x, 0xc1, session.auto_play)?;
            redraw = true;
        }
        if hit == 1 && my > 0x1a {
            action(host, state, page, Some(((my - 0x1a) / 7) as usize))?;
        }
        if hit == 2 || session.auto_play {
            break;
        }
    }
    ui_wait_right_click_button(host, 0x10c, 0xc1, session.auto_play)?;
    host.screen_fade(0)?;
    host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
    host.g.rastport_clear(&host.rp, 0);
    Ok(())
}

/// The title of a page of [`paged_screen`]: `title`, then "page/pages".
fn paged_title(host: &mut Host, mut title: Vec<u8>, page: usize, pages: usize) {
    host.set_font(1);
    host.number_pad = 1;
    let fmt = host.number_format();
    cat(&mut title, b"    ");
    cat(&mut title, &num(fmt, page as i32 + 1));
    cat(&mut title, b"/");
    cat(&mut title, &num(fmt, pages as i32));
    centered(host, &title, 5, 0x139, 0x10, 0xb, 7);
    host.set_font(2);
}

/// Where `text` starts in the selected font so that it ends at the right edge of a number of
/// `places` digits that starts at `x`.
fn right_aligned_x(host: &Host, text: &[u8], x: i16, places: usize) -> i16 {
    let width = |t: &[u8]| host.g.rastport_text_width(&host.rp, t);
    x + width(&b"0".repeat(places)) - width(text)
}

/// Page `page` of the table of European cup `c`.
fn table_page_draw(
    host: &mut Host,
    state: &GameState,
    c: u8,
    rows: &[euro_league::TableRow],
    page: usize,
    pages: usize,
) {
    let mut title = text!(TABLE_TITLE).to_vec();
    cat(&mut title, text!(cup_names()[usize::from(c & 3)]));
    paged_title(host, title, page, pages);
    // i18n: asked TABLE_COLUMNS
    for (head, x) in TABLE_COLUMNS {
        text_at(host, text!(head), x, 0x17, 1);
    }
    let first = page * TABLE_PAGE_ROWS;
    let shown = &rows[first..rows.len().min(first + TABLE_PAGE_ROWS)];
    for (i, r) in shown.iter().enumerate() {
        let place = first + i;
        let y = i as i16 * 7 + 0x21;
        let zone = if place < euro_league::DIRECT_PLACES {
            0
        } else if place < euro_league::PLAYOFF_PLACES {
            1
        } else {
            2
        };
        fill(host, 9, y - 5, 0x13, y + 1, TABLE_ZONE_COLORS[zone]);
        let color = if r.club < FIRST_FOREIGN { 0xb } else { 1 };
        host.number_pad = 2;
        let fmt = host.number_format();
        let mut pos = num(fmt, place as i32 + 1);
        cat(&mut pos, b".");
        text_at(host, &pos, 9, y, 0x1d);
        text_at(host, &club_name(state, r.club), 0x19, y, color);
        let values = [r.played, r.wins, r.draws, r.losses].map(i32::from);
        for (v, (_, x)) in values.into_iter().zip(TABLE_COLUMNS) {
            text_at(host, &num(fmt, v), x, y, color);
        }
        host.number_pad = 3;
        let fmt = host.number_format();
        // The number format pads no negative number, so the difference is set against the
        // right edge of its three places.
        let diff = num(fmt, i32::from(r.goal_diff));
        let x = right_aligned_x(host, &diff, TABLE_COLUMNS[4].1, 3);
        text_at(host, &diff, x, y, color);
        let points = num(fmt, i32::from(r.points));
        text_at(host, &points, TABLE_COLUMNS[5].1, y, color);
    }
    host.number_pad = 1;
}

/// A coefficient of `eighths` eighths of a point with `decimals` decimals (1 or 3).
fn coefficient_text(eighths: u16, decimals: u8) -> Vec<u8> {
    if decimals == 3 {
        format!("{}.{:03}", eighths / 8, eighths % 8 * 125).into_bytes()
    } else {
        let tenths = (u32::from(eighths) * 10 + 4) / 8;
        format!("{}.{}", tenths / 10, tenths % 10).into_bytes()
    }
}

/// The places of a country (by cup row) as the ranking shows them: Champions League, Europa
/// League, Conference League.
fn places_text(p: [u8; 3]) -> Vec<u8> {
    if p == [0; 3] {
        text!(RANKING_NO_PLACES).to_vec()
    } else {
        format!("{}-{}-{}", p[0], p[2], p[1]).into_bytes()
    }
}

/// Page `page` of the five-year ranking: rank, country, the coefficients of the five seasons,
/// their sum and the country's places in the Champions League, the Europa League and the
/// Conference League ("QUALI" without a sure one). The bars mark the first four countries and the countries with a sure
/// place in the Champions League; Germany is highlighted.
fn ranking_page_draw(
    host: &mut Host,
    state: &GameState,
    ranking: &[euro_coeff::RankRow],
    page: usize,
    pages: usize,
) {
    paged_title(host, text!(RANKING_TITLE).to_vec(), page, pages);
    let season_x = |i: usize| RANKING_SEASON_X + i as i16 * RANKING_SEASON_WIDTH;
    for i in 0..euro_coeff::SEASONS {
        // The seasons before the running one, as "21/22".
        let first = u32::from(state.start_year) + i as u32 - euro_coeff::SEASONS as u32;
        let label = format!("{:02}/{:02}", first % 100, (first + 1) % 100).into_bytes();
        centered(host, &label, season_x(i), season_x(i + 1), 0x17, 1, 0);
    }
    let (total, places) = (RANKING_TOTAL_X, RANKING_PLACES_X);
    centered(host, text!(RANKING_TOTAL), total.0, total.1, 0x17, 1, 0);
    centered(host, text!(RANKING_PLACES), places.0, places.1, 0x17, 1, 0);
    let first = page * RANKING_PAGE_ROWS;
    let shown = &ranking[first..ranking.len().min(first + RANKING_PAGE_ROWS)];
    for (i, r) in shown.iter().enumerate() {
        let rank = first + i;
        let y = i as i16 * 7 + 0x21;
        if r.places[0] != 0 {
            let zone = usize::from(rank >= 4);
            fill(host, 9, y - 5, 0x13, y + 1, TABLE_ZONE_COLORS[zone]);
        }
        let color = if r.country == euro_coeff::GERMANY {
            0xb
        } else {
            1
        };
        host.number_pad = 2;
        let mut pos = num(host.number_format(), rank as i32 + 1);
        cat(&mut pos, b".");
        text_at(host, &pos, 9, y, 0x1d);
        text_at(host, euro_coeff::country_name(r.country), 0x19, y, color);
        for (k, &v) in r.seasons.iter().enumerate() {
            let text = coefficient_text(u16::from(v), 1);
            centered(host, &text, season_x(k), season_x(k + 1), y, color, 0);
        }
        let sum = coefficient_text(r.total, 3);
        centered(host, &sum, total.0, total.1, y, color, 0);
        let text = places_text(r.places);
        centered(host, &text, places.0, places.1, y, color, 0);
    }
    host.number_pad = 1;
}

/// `DS:269c`, `DS:4da0`, `DS:4d7c[10]`, `DS:4d7c[26]`, `DS:4d7c[0x17]`, `DS:4ddc`, `DS:4de0`:
/// the draw question (`"]"` is Ü, `"|"` Ö in the game font).
const ASK_TITLE: &[u8] = b"An Alle:";
const ASK_LINE1: &[u8] = b"M|CHTEN SIE DEM UN]BERTROFFENEM";
const ASK_LINE2_DFB: &[u8] = b"SCHAUSPIEL EINER DFB-POKAL-";
const ASK_LINE2_EURO: &[u8] = b"SCHAUSPIEL EINER EUROPA-POKAL-";
const ASK_LINE3: &[u8] = b"AUSLOSUNG BEIWOHNEN ?";
const ASK_YES: &[u8] = b"ABER KLAR";
const ASK_NO: &[u8] = b"KEIN GEDANKE";
/// `DS:26a0`.
const PRESS_KEY: &[u8] = b"TASTE DR]CKEN";
/// `DS:5356`: label colour of a DFB-Pokal club by `league_tier_of_team >> 1`.
const TIER_COLORS: [u8; 3] = [0x00, 0x07, 0x1a];
/// Colour of a German club's label in a European draw.
const GERMAN_LABEL_COLOR: u8 = 0x12;
/// `DS:5348`, `DS:534c`: board x of the labels of even and odd slots.
const LABEL_X: [i16; 2] = [0x25, 0xa7];
/// Where a label leaves the drum.
const DRUM_X: i16 = 0x69;
const DRUM_Y: i16 = 0xd1;
/// Top left of the board backup `FAR:3058` on the screen.
const BOARD_X: i16 = 0x16;
const BOARD_Y: i16 = 0x1c;

/// The bitmaps of an open draw board (`FAR:3058`, `FAR:6db4`, `FAR:3062`, `FAR:2ebe`).
struct BoardBitmaps {
    /// `FAR:3058` / `FAR:a6d0`: the board as it was before the current label.
    backup: BitmapId,
    /// `FAR:6db4` / `FAR:5158`: `PIC\48.VGA`, the drum lamps.
    lamps: BitmapId,
    /// `FAR:3062` / `FAR:a6d4`: the moving label over the board.
    compose: BitmapId,
    /// `FAR:2ebe` / `FAR:0174`: the label of the drawn club.
    label: RastPort,
}

/// The draw screen of cup_draw_screen_open .. cup_draw_screen_close: `board` is
/// `FAR:6db4 != NULL` (the player wanted to watch), `phase` the lamp phase `FAR:570e`, `fast`
/// the click that places the remaining labels at once.
#[derive(Default)]
pub struct DrawBoard {
    board: Option<BoardBitmaps>,
    phase: i16,
    fast: bool,
    pointer_hidden: bool,
}

impl DrawBoard {
    /// The question of cup row `cup`'s draw over the office background with the cup name.
    /// On "ABER KLAR" the draw board is shown and `true` returned; otherwise the screen is
    /// cleared (`cup_draw_screen_close` with `FAR:57c8 = 0`).
    ///
    /// Origin: BMMAIN.EXE 27c2:0006 (cup_draw_screen_open)
    pub fn ask(&mut self, host: &mut Host, auto_play: bool, cup: u8) -> Run<bool> {
        self.free(host);
        self.fast = false;
        office_show_cached_background(host)?;
        host.set_font(3);
        centered(
            host,
            text!(cup_names()[usize::from(cup & 3)]),
            0,
            0x140,
            0x14,
            0x0b,
            0,
        );
        // copy_protection_penalty: the protection is treated as passed.
        host.screen_fade(1)?;
        // DS:2252 == 3 would take DS:4d7c[0x1a] as the third line of a European draw.
        let line2 = if cup != 0 {
            text!(ASK_LINE2_EURO)
        } else {
            crate::package::profile::caption(
                crate::package::profile::CupText::Draw,
                text!(ASK_LINE2_DFB),
            )
        };
        let yes = !auto_play
            && dialog_two_choice(
                host,
                auto_play,
                text!(ASK_TITLE),
                text!(ASK_LINE1),
                line2,
                text!(ASK_LINE3),
                text!(ASK_YES),
                text!(ASK_NO),
            )? == 1;
        if !yes {
            host.g.rastport_clear(&host.rp, 0);
            return Ok(false);
        }
        host.screen_fade(0)?;
        let board = host.picture(0x2f)?;
        let screen = host.screen();
        host.g
            .blit_bitmap(board, 0, 0, screen, 0x13, 0x1a, 0x11a, 0xcb);
        host.g.free(board);
        self.phase = 0;
        let backup = host.blank_bitmap(0x113, 0xc6, 0);
        let lamps = host.picture(0x30)?;
        let compose = host.blank_bitmap(0x78, 0x0e, 0);
        let mut label = RastPort::new(host.blank_bitmap(0x73, 9, 0));
        Host::set_rastport_font(&mut label, 2);
        Gfx::rastport_set_draw_mode(&mut label, 0);
        self.board = Some(BoardBitmaps {
            backup,
            lamps,
            compose,
            label,
        });
        host.screen_fade(1)?;
        Ok(true)
    }

    /// Club `team` drawn into slot `s`: its label rises out of the drum and moves to its
    /// place on the board, or (after a click) appears there at once.
    ///
    /// Origin: BMMAIN.EXE 27c2:0378 (cup_draw_animate_slot), with the mouse poll of the
    /// draw loops (27c2:09e0, 27c2:13a2)
    pub fn animate_slot(
        &mut self,
        host: &mut Host,
        state: &GameState,
        cup: u8,
        s: u8,
        team: u8,
    ) -> Run<()> {
        if !self.pointer_hidden {
            host.g.mouse_pointer_hide(0);
            self.pointer_hidden = true;
        }
        if host.input_poll_mouse()? == LEFT_DOWN {
            self.fast = true;
        }
        let r = CUP_ROUND_PAIRINGS
            .get(usize::from(state.event_state[usize::from(cup & 3)]))
            .copied()
            .unwrap_or(0);
        if cup == 0 && r < 4 {
            return Ok(());
        }
        if self.board.is_none() {
            return Ok(());
        }
        // MOD2026: the 64-club first round fills the board twice, 16 ties each.
        let mut s = s;
        if usize::from(s) >= CUP_ROW_CELLS {
            if usize::from(s) == CUP_ROW_CELLS {
                self.next_board(host)?;
            }
            s -= CUP_ROW_CELLS as u8;
        }
        let Some(b) = &self.board else {
            return Ok(());
        };
        let (backup, lamps, label) = (b.backup, b.lamps, b.label.bitmap);
        let screen = host.screen();
        host.g
            .blit_bitmap(screen, BOARD_X, BOARD_Y, backup, 0, 0, 0x113, 0xc6);
        let (text, color) = label_text(state, cup, team, host.number_format());
        let lrp = &mut self.board.as_mut().expect("board").label;
        host.g.rastport_clear(lrp, 0x0b);
        ui_draw_text_centered_shadow(&mut host.g, lrp, &text, 2, 0x70, 5, color, 0xff);
        let (tx, ty) = label_target(s, r);
        let (mut x, mut y) = (DRUM_X, DRUM_Y);
        if !self.fast {
            for i in 0..7i16 {
                self.phase += 2;
                if self.phase == 8 {
                    self.phase = 0;
                }
                crate::intro::wait_vretrace(host)?;
                host.g.blit_bitmap(label, 0, 0, screen, x, y, 0x72, i + 1);
                host.g
                    .blit_bitmap(lamps, self.phase, 0, screen, 0x60, 0xd3, 2, 9);
                host.g
                    .blit_bitmap(lamps, self.phase, 0, screen, 0xe5, 0xd3, 2, 9);
                host.delay_ticks(i32::from(12 - i))?;
                y -= 1;
            }
            let mut toggle = false;
            while !(y <= ty && x == tx) {
                if !toggle {
                    self.draw_label_at(host, x, y)?;
                }
                toggle = !toggle;
                x += (tx - x).signum();
                y += (ty - y).signum();
            }
        }
        self.draw_label_at(host, tx, ty)
    }

    /// MOD2026: "TASTE DRÜCKEN" under the full board and a click, then the empty board for
    /// the second half of the 64-club first round.
    fn next_board(&mut self, host: &mut Host) -> Run<()> {
        host.g.mouse_pointer_show();
        host.set_font(2);
        centered(host, text!(PRESS_KEY), 0x5a, 0xed, 0xd9, 0x1d, 0);
        input_wait_click(host, false)?;
        host.g.mouse_pointer_hide(0);
        let board = host.picture(0x2f)?;
        let screen = host.screen();
        host.g
            .blit_bitmap(board, 0, 0, screen, 0x13, 0x1a, 0x11a, 0xcb);
        host.g.free(board);
        self.fast = false;
        Ok(())
    }

    /// The label over the saved board at `(x, y)`, composed in VRAM page 1 and copied to
    /// the visible page after the retrace.
    ///
    /// Origin: BMMAIN.EXE 27c2:0378 (cup_draw_animate_slot, inner part)
    fn draw_label_at(&mut self, host: &mut Host, x: i16, y: i16) -> Run<()> {
        let Some(b) = &self.board else {
            return Ok(());
        };
        let (backup, compose, label) = (b.backup, b.compose, b.label.bitmap);
        host.g.blit_bitmap(
            backup,
            x - (BOARD_X + 2),
            y - BOARD_Y,
            compose,
            0,
            0,
            0x78,
            0x0e,
        );
        host.g.blit_bitmap(label, 0, 0, compose, 2, 0, 0x71, 7);
        host.g.vga_set_draw_page(2);
        let screen = host.screen();
        host.g
            .blit_bitmap(compose, 0, 0, screen, x - 2, y, 0x78, 0x0e);
        host.g.vga_set_draw_page(1);
        crate::intro::wait_vretrace(host)?;
        host.g
            .vga_restore_rect_from_page(0x140, 0xf0, x - 2, y, 0x78, 0x0e, 2);
        Ok(())
    }

    /// The end of a shown draw: "TASTE DRÜCKEN" and a click when the board was shown, then
    /// the pairings of the new round (dated one week later), then a black screen.
    ///
    /// Origin: BMMAIN.EXE 27c2:089a (cup_draw_screen_close)
    pub fn close(
        &mut self,
        host: &mut Host,
        session: &mut Session,
        state: &mut GameState,
        cup: u8,
    ) -> Run<()> {
        if self.pointer_hidden {
            host.g.mouse_pointer_show();
            self.pointer_hidden = false;
        }
        if self.board.is_some() {
            self.free(host);
            host.set_font(2);
            centered(host, text!(PRESS_KEY), 0x5a, 0xed, 0xd9, 0x1d, 0);
            input_wait_click(host, false)?;
        }
        office_show_cached_background(host)?;
        state.season_week = state.season_week.wrapping_add(1);
        let r = screen_cup_matches(host, session, state, cup, 0);
        state.season_week = state.season_week.wrapping_sub(1);
        r?;
        host.g.rastport_clear(&host.rp, 0);
        Ok(())
    }

    /// Frees the board bitmaps (`FAR:6db4 = NULL`).
    fn free(&mut self, host: &mut Host) {
        if let Some(b) = self.board.take() {
            for bm in [b.lamps, b.backup, b.compose, b.label.bitmap] {
                host.g.free(bm);
            }
        }
    }
}

/// Text and colour of the label of club `team` in cup row `cup`'s draw: DFB-Pokal clubs
/// carry their league `" (1)"`..`" (3)"` and its colour; in a European draw German clubs
/// are colour 0x12 and foreign clubs 2..8 by their mean strength ([`foreign_label_color`]).
///
/// Origin: BMMAIN.EXE 27c2:0378 (cup_draw_animate_slot)
pub fn label_text(state: &GameState, cup: u8, team: u8, fmt: NumberFormat) -> (Vec<u8>, u8) {
    let mut buf = club_name(state, team);
    let color = if cup == 0 {
        let tier = league_tier_of_team(team) >> 1;
        cat(&mut buf, b" (");
        cat(&mut buf, &num(fmt, i32::from(tier) + 1));
        cat(&mut buf, b")");
        TIER_COLORS[usize::from(tier)]
    } else if team < FIRST_FOREIGN {
        GERMAN_LABEL_COLOR
    } else {
        let st = state.clubs[usize::from(team)].strength.map(i16::from);
        foreign_label_color((st[0] + st[1] + st[2]) / 3, is_mod2026())
    };
    (buf, color)
}

/// The colour 2..=8 of a foreign club with mean strength `avg` in a European draw: the
/// original spreads the colours over 75..=92.
///
/// MOD2026: the mod's foreign clubs reach from 30 to 99 (PRD R16), so the colours spread
/// over 40..=92; the original's scale would show most of them in the palest colour.
fn foreign_label_color(avg: i16, mod2026: bool) -> u8 {
    let (from, span) = if mod2026 { (40, 60) } else { (0x4b, 20) };
    ((avg - from) * 7 / span + 2).clamp(2, 8) as u8
}

/// Board position of the label of slot `s` in a draw of `r` clubs: pairs top down, the
/// home club left, centred vertically on the board.
///
/// Origin: BMMAIN.EXE 27c2:0378 (cup_draw_animate_slot)
pub fn label_target(s: u8, r: u8) -> (i16, i16) {
    let x = LABEL_X[usize::from(s & 1)];
    let y = i16::from(s & 0xfe) * 5 - ((i16::from(r & 0xfe) * 5) >> 1) + 0x76;
    (x, y)
}

/// The cup draw screens outside the season loop (a new game): [`DrawBoard`] on the host;
/// a quit is kept in `quit` (the logic cannot stop) and the screens are skipped after it.
pub struct DrawScreens<'a> {
    pub host: &'a mut Host,
    pub session: &'a mut Session,
    pub board: DrawBoard,
    pub quit: Option<Quit>,
}

impl<'a> DrawScreens<'a> {
    pub fn new(host: &'a mut Host, session: &'a mut Session) -> Self {
        Self {
            host,
            session,
            board: DrawBoard::default(),
            quit: None,
        }
    }

    fn keep<T>(&mut self, r: Run<T>, default: T) -> T {
        r.unwrap_or_else(|q| {
            self.quit = Some(q);
            default
        })
    }
}

impl CupDrawUi for DrawScreens<'_> {
    fn ask(&mut self, cup: u8) -> bool {
        if self.quit.is_some() {
            return false;
        }
        let auto = self.session.auto_play;
        let r = self.board.ask(self.host, auto, cup);
        self.keep(r, false)
    }

    fn animate_slot(&mut self, state: &GameState, cup: u8, slot: u8, team: u8) {
        if self.quit.is_none() {
            let r = self.board.animate_slot(self.host, state, cup, slot, team);
            self.keep(r, ());
        }
    }

    fn close(&mut self, state: &mut GameState, cup: u8) {
        if self.quit.is_none() {
            let r = self.board.close(self.host, self.session, state, cup);
            self.keep(r, ());
        }
    }

    fn title_winner(&mut self, state: &GameState, m: u8, comp: u8) {
        if self.quit.is_none() {
            let auto = self.session.auto_play;
            let r = super::live_match::screen_title_winner(self.host, state, m, comp, auto);
            self.keep(r, ());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MOD2026 (PRD R21): a country without a sure place comes in by the qualifying rounds only.
    #[test]
    fn the_ranking_names_the_places_or_the_qualifying_rounds() {
        assert_eq!(places_text([4, 1, 2]), b"4-2-1");
        assert_eq!(places_text([0, 1, 1]), b"0-1-1");
        assert_eq!(places_text([1, 0, 0]), b"1-0-0");
        assert_eq!(places_text([0; 3]), b"QUALI");
    }

    /// MOD2026: the Champions League is no wider than the name it replaces in the fonts of the
    /// match list's title (1) and the draw's question (3), and the Conference and the Europa
    /// League fit the panel and the screen there (skipped without `BMP_DATA`).
    #[test]
    fn the_real_european_cup_names_fit_the_match_list_and_the_draw() {
        use crate::game::{FLOW, NEWBOLD, centered_fits, euro_gfx};
        use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};
        let Some(g) = euro_gfx() else {
            eprintln!("skipped: no BMP_DATA");
            return;
        };
        set_layout(&MOD2026);
        let modded = cup_names();
        set_layout(&ORIGINAL);
        let original = cup_names();
        for font in [FLOW, NEWBOLD] {
            assert!(g.text_width(font, modded[1]) <= g.text_width(font, original[1]));
        }
        for name in &modded[2..] {
            // The match list's title, centred on 5..0x139 in its panel: every stage, the
            // competition and the widest minute.
            for stage in &DFB_STAGES[2..7] {
                let mut head = stage.to_vec();
                head.extend_from_slice(name);
                head.extend_from_slice(b"    120.");
                head.extend_from_slice(MINUTE);
                let fits = centered_fits(&g, FLOW, &head, (5, 0x139), 6..=0x138);
                assert!(fits, "{:?}", String::from_utf8_lossy(&head));
            }
            // The draw's question, centred on the screen.
            assert!(centered_fits(&g, NEWBOLD, name, (0, 0x140), 0..=0x13f));
        }
    }

    #[test]
    fn draw_label_positions() {
        assert_eq!(label_target(0, 32), (0x25, 0x26));
        assert_eq!(label_target(31, 32), (0xa7, 0xbc));
        assert_eq!(label_target(3, 4), (0xa7, 0x76));
        assert_eq!(label_target(0, 16), (0x25, 0x4e));
    }

    #[test]
    fn draw_label_texts_and_colours() {
        let mut s = GameState::zeroed();
        s.clubs[3].name[..3].copy_from_slice(b"ABC");
        s.clubs[40].name[..3].copy_from_slice(b"XYZ");
        let (t, c) = label_text(&s, 0, 3, fmt());
        assert_eq!((t.as_slice(), c), (&b"ABC (1)"[..], 0));
        let (t, c) = label_text(&s, 0, 40, fmt());
        assert_eq!((t.as_slice(), c), (&b"XYZ (3)"[..], 0x1a));
        assert_eq!(label_text(&s, 1, 3, fmt()), (b"ABC".to_vec(), 0x12));
        for (strength, want) in [([75u8; 3], 2), ([80; 3], 3), ([100; 3], 8), ([10; 3], 2)] {
            s.clubs[70].strength = strength;
            assert_eq!(label_text(&s, 2, 70, fmt()).1, want, "{strength:?}");
        }
        // MOD2026: the colours spread over the mod's strengths.
        for (avg, want) in [
            (30, 2),
            (48, 2),
            (49, 3),
            (66, 5),
            (83, 7),
            (92, 8),
            (99, 8),
        ] {
            assert_eq!(foreign_label_color(avg, true), want, "{avg}");
        }
        assert_eq!(foreign_label_color(80, false), 3);
    }

    fn fmt() -> NumberFormat {
        NumberFormat {
            no_separators: true,
            comma_separator: false,
            pad_width: 1,
        }
    }

    /// The quarter-final of 07072019.MAN.
    fn quarter_final() -> GameState {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].team = 36;
        s.event_state = [3, 3, 3, 3, 0, 0, 0, 0];
        s.cup_pairings[..4].copy_from_slice(&[[8, 0], [4, 11], [16, 5], [17, 31]]);
        s.cup_pairings[16..20].copy_from_slice(&[[148, 152], [139, 151], [150, 132], [119, 81]]);
        s
    }

    /// MOD2026: the mod's DFB-Pokal fields leave groups empty; the list leaves them out and
    /// stays on the screen in every round.
    #[test]
    fn mod_dfb_list_fits_the_screen() {
        use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};
        use bmp_game::rng::Rng;
        use bmp_game::runtime::Runtime;
        set_layout(&MOD2026);
        {
            let rt = Runtime::default();
            for seed in 0..20 {
                let mut s = GameState::zeroed();
                s.manager_count = 1;
                s.managers[0].team = 40;
                let field = bmp_game::cups::mod_dfb_pokal_field(&rt, &mut Rng::new(seed));
                for (i, pair) in field.chunks(2).take(16).enumerate() {
                    s.cup_pairings[i] = [pair[0], pair[1]];
                }
                for round in 0..6 {
                    s.event_state[0] = round;
                    let l = cup_matches_layout(&s, 0);
                    let bottom = i16::from(l.top) + i16::from(l.height);
                    assert!(l.top < 0x80 && bottom <= 0xe9, "{seed}/{round}: {l:?}");
                    assert!(!l.lines.iter().any(|l| matches!(l, CupLine::Empty { .. })));
                    let pairs = l
                        .lines
                        .iter()
                        .filter(|l| matches!(l, CupLine::Pair { .. }))
                        .count();
                    let want = CUP_ROUND_PAIRINGS[usize::from(round)].min(16);
                    assert_eq!(pairs, usize::from(want), "{seed}/{round}");
                }
            }
        }
        set_layout(&ORIGINAL);
    }

    #[test]
    fn dfb_list_groups_the_pairings_by_league() {
        let l = cup_matches_layout(&quarter_final(), 0);
        // Five rows plus four empty groups: h = 7 * 9 + 0x3a.
        assert_eq!((l.top, l.height), (36, 121));
        use CupLine::*;
        assert_eq!(
            l.lines,
            vec![
                Label { k: 1, y: 60 },
                Pair {
                    y: 67,
                    j: 0,
                    home: 8,
                    away: 0
                },
                Pair {
                    y: 74,
                    j: 1,
                    home: 4,
                    away: 11
                },
                Pair {
                    y: 81,
                    j: 2,
                    home: 16,
                    away: 5
                },
                Label { k: 2, y: 88 },
                Pair {
                    y: 95,
                    j: 3,
                    home: 17,
                    away: 31
                },
                Label { k: 3, y: 102 },
                Empty { y: 109 },
                Label { k: 4, y: 116 },
                Empty { y: 123 },
                Label { k: 5, y: 130 },
                Empty { y: 137 },
                Label { k: 6, y: 144 },
                Empty { y: 151 },
            ]
        );
    }

    #[test]
    fn euro_list_keeps_the_draw_order() {
        let l = cup_matches_layout(&quarter_final(), 1);
        // cnt = 5 - 6 wraps to 0xff: h = (7 * 0xff + 0x3a) as u8 = 0x33.
        assert_eq!((l.top, l.height), (71, 0x33));
        let ys: Vec<_> = l
            .lines
            .iter()
            .map(|l| match l {
                CupLine::Pair { y, j, .. } => (*y, *j),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(ys, [(94, 0), (101, 1), (108, 2), (115, 3)]);
    }

    #[test]
    fn first_round_lists_sixteen_pairs() {
        let mut s = quarter_final();
        s.event_state = [1, 1, 1, 1, 0, 0, 0, 0];
        let l = cup_matches_layout(&s, 2);
        assert_eq!(l.lines.len(), 16);
        // cnt = 17 - 6 = 11: h = 7 * 11 + 0x3a, top = (0xe9 - 0x87) / 2 - 0x14.
        assert_eq!((l.top, l.height), (29, 0x87));
    }

    #[test]
    fn group_labels() {
        assert_eq!(cup_tier_pairing_label(1), b"BUNDESLIGA GEGEN BUNDESLIGA:");
        assert_eq!(cup_tier_pairing_label(2), b"BUNDESLIGA GEGEN ZWEITE LIGA:");
        assert_eq!(cup_tier_pairing_label(3), b"BUNDESLIGA GEGEN AM.-OBERLIGA:");
        assert_eq!(cup_tier_pairing_label(4), b"ZWEITE LIGA GEGEN ZWEITE LIGA:");
        assert_eq!(
            cup_tier_pairing_label(5),
            b"ZWEITE LIGA GEGEN AM.-OBERLIGA:"
        );
        assert_eq!(
            cup_tier_pairing_label(6),
            b"AM.-OBERLIGA GEGEN AM.-OBERLIGA:"
        );
    }

    #[test]
    fn group_labels_of_a_mod_game_name_the_3_liga() {
        use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};
        set_layout(&MOD2026);
        let labels = [3, 5, 6].map(cup_tier_pairing_label);
        set_layout(&ORIGINAL);
        assert_eq!(labels[0], b"BUNDESLIGA GEGEN 3. LIGA:");
        assert_eq!(labels[1], b"ZWEITE LIGA GEGEN 3. LIGA:");
        assert_eq!(labels[2], b"3. LIGA GEGEN 3. LIGA:");
        assert_eq!(cup_tier_pairing_label(3), b"BUNDESLIGA GEGEN AM.-OBERLIGA:");
    }

    #[test]
    fn result_markers() {
        assert_eq!(cup_result_text(2, 1, fmt()), b"(2:1)");
        assert_eq!(cup_result_text(13, 3, fmt()), b"(3:3)n.V.");
        assert_eq!(cup_result_text(24, 3, fmt()), b"(4:3)n.E.");
    }

    /// MOD2026 (PRD R21): coefficients are kept in eighths of a point.
    #[test]
    fn coefficients_show_one_or_three_decimals() {
        // Germany's 92.902 points of 2021/22 to 2025/26 are 743 eighths.
        assert_eq!(coefficient_text(743, 3), b"92.875");
        assert_eq!(coefficient_text(8, 3), b"1.000");
        assert_eq!(coefficient_text(130, 1), b"16.3");
        assert_eq!(coefficient_text(255, 1), b"31.9");
        assert_eq!(coefficient_text(0, 1), b"0.0");
    }

    #[test]
    fn next_cup_week_by_mask() {
        let mut wk = [0u8; 95];
        wk[30] = 8;
        wk[31] = 0x70;
        wk[0x5b] = 0x10;
        assert_eq!(next_cup_week(&wk, 0, 25), 30);
        assert_eq!(next_cup_week(&wk, 1, 25), 31);
        assert_eq!(next_cup_week(&wk, 3, 25), 31);
        // The relegation legs carry bit 4 only, which is mask 2 (cup 1).
        assert_eq!(next_cup_week(&wk, 1, 32), 0x5b);
        assert_eq!(next_cup_week(&wk, 0, 32), 95);
    }
}

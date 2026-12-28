//! The manager's office: header, desk panel with portrait, crest, the
//! competition of the day and the league-position curve, the date panel and the
//! six main icons with their 3x3 submenus. Spec: `docs/re/logic/flow.md` §6.

use bmp_formats::savegame::ONE_YEAR_SCENARIOS;
use bmp_formats::vga;
use bmp_game::cups::relegation_playoff_pairing;
use bmp_game::finance::season_goal_messages;
use bmp_game::league::{RoundMode, fixtures_build_round_pairings, league_apply_round_and_sort};
use bmp_game::league_layout::layout;
use bmp_game::matchsim::has_rescheduled_match_today;
use bmp_game::newgame::add_managers;
use bmp_game::rng::{NumberFormat, format_long_thousands};
use bmp_game::season::calendar_compute_date;
use bmp_game::squad::{LineupRules, auto_lineup};
use bmp_game::state::{GameState, Manager, RESCHEDULED_GAMES_DAY};
use bmp_i18n::text;

use super::archive_screens::screen_archive;
use super::contract::screen_manager_contract;
use super::credits::screen_credits;
use super::cup_screens::{screen_cup_matches, screen_euro_league_table, screen_five_year_ranking};
use super::disk::{
    HIGHSCORES_DISABLED, HighscoreMode, highscore_screen, quit_game_confirm, screen_save_game,
    screen_settings,
};
use super::finance_screens::screen_finance;
use super::league_stats::screen_league_stats;
use super::load_game::screen_load_game;
use super::messages::screen_messages_inbox;
use super::scorers::screen_top_scorers;
use super::squad_screen::screen_squad_lineup;
use super::stadium::screen_stadium;
use super::start_menu::{Pictures, start_menu_add_managers};
use super::stats_screens::{screen_eternal_table, screen_manager_history, screen_statistics};
use super::tables::{screen_fixtures, screen_league_table, screen_strength_table};
use super::training::{screen_training, screen_training_camp};
use super::transfer_screen::screen_transfer_market;
use super::widgets::{dialog_okay_auto, ui_dialog_box, ui_wait_right_click_button};
use super::{
    GAME_OPTION_A, GAME_OPTION_B, SEASON_START_DAY, Session, office_show_cached_background,
};
use crate::gfx::{BitmapId, Gfx, Ui, ui_draw_line, ui_draw_text_centered_shadow};
use crate::host::{Host, LEFT_DOWN, Quit, RIGHT_DOWN, Run};

/// Pictures of the office (`office_load_bitmaps`).
pub struct OfficeBitmaps {
    /// `PIC\4.VGA`, header bar (`FAR:0024`).
    pub header: BitmapId,
    /// `PIC\23.VGA`, desk / top panel (`FAR:2e9a`).
    pub desk: BitmapId,
}

impl OfficeBitmaps {
    /// Loads the header and the desk panel; modes other than 1 also reload the
    /// icon sheet `PIC\3.VGA`.
    ///
    /// Origin: BMMAIN.EXE 18bc:034d (office_load_bitmaps)
    pub fn load(host: &mut Host, mode: u8) -> Result<Self, String> {
        let header = host.load_picture(4)?;
        let desk = host.load_picture(0x17)?;
        if mode != 1 {
            let icons = host.load_picture(vga::ICON_SHEET.into())?;
            host.ui.icons = Some(icons);
        }
        Ok(Self { header, desk })
    }
}

/// `"SAISONENDE"`, `" Spieltag"`, ... (`DS:25b8..25d0`).
const SEASON_END: &[u8] = b"SAISONENDE";
const MATCHDAY: &[u8] = b" Spieltag";
const CUP: &[u8] = b"DFB-Pokal";
const RELEGATION: &[u8] = b"Relegation";
const EURO_CUP: &[u8] = b"Europapokal";
const RESCHEDULED: &[u8] = b"Nachholspiel";
const NO_MATCH_TODAY: &[u8] = b"Spielfrei";

/// Weekday and month names (`DS:242c`, `DS:23fc`).
pub(crate) const WEEKDAYS: [&[u8]; 7] = [
    b"Montag",
    b"Dienstag",
    b"Mittwoch",
    b"Donnerstag",
    b"Freitag",
    b"Samstag",
    b"Sonntag",
];
pub(crate) const MONTHS: [&[u8]; 12] = [
    b"Januar",
    b"Februar",
    b"M{rz",
    b"April",
    b"Mai",
    b"Juni",
    b"Juli",
    b"August",
    b"September",
    b"Oktober",
    b"November",
    b"Dezember",
];

/// Submenu base icon (`DS:0279 + si`) and icon count (`DS:027f + si`) per main
/// icon 1..6.
const SUB_BASE: [i16; 7] = [0, 0x00, 0x06, 0x0f, 0x15, 0x19, 0x00];
const SUB_COUNT: [i16; 7] = [0, 0x06, 0x09, 0x06, 0x04, 0x05, 0x00];

/// The icon count of main icon `si`'s submenu ([`SUB_COUNT`]); MOD2026: Info has a 7th entry,
/// the league statistics (PRD R10), an 8th, the archive of the seasons (PRD R37), and a 9th,
/// the finances (PRD R52); the cups have a 5th, the five-year ranking (PRD R21).
fn sub_count(si: i16, mod2026: bool) -> i16 {
    let own = match si {
        1 => 3,
        4 => 1,
        _ => 0,
    };
    SUB_COUNT[si as usize] + if mod2026 { own } else { 0 }
}

// This slot is separate from the five contiguous original disk actions.
// Column three, row one is directly to the right of the mixer.
fn graphics_slot(menu:i16,slot:i16,mod2026:bool)->bool {
    mod2026 && menu==5 && slot==7
}

// The HD button well extends one cell beyond the DOS sprite on all sides.
// Disabled actions keep the icon under the transparent silk in the centre.
fn menu_web(host: &mut Host, x: i16, y: i16, disabled: bool) {
    let screen = host.screen();
    let mut web = |u: i16, v: i16, w: i16, h: i16| {
        host.g.hd_region(screen, [x + 8 + u, y + 8 + v, w, h], |dx, dy| {
            crate::hd::Cell::asset(
                3,
                (u + dx) as usize,
                crate::hd::office_art::WEB_Y + (v + dy) as usize,
            )
        });
    };
    if disabled {
        web(0, 0, 34, 1);
        web(0, 1, 1, 23);
        web(33, 1, 1, 23);
        web(0, 24, 34, 1);
    } else {
        web(0, 0, 34, 25);
    }
}

/// MOD2026: the button code of entry `cnt` of main icon `si`'s submenu when it is one of the
/// mod's own entries. Their buttons are in an eighth row of the icon sheet; `rows` is the
/// number of rows the loaded sheet has. Mod data built before that row existed shows the
/// Tables' first button and the DFB-Pokal's instead, the manager's history button for the
/// archive ([`ARCHIVE_FALLBACK`]) and the bank's for the finances ([`FINANCE_FALLBACK`]).
fn mod_submenu_icon_code(si: i16, cnt: i16, rows: i16) -> Option<i16> {
    use bmp_game::mod2026::{ARCHIVE_CELL, FINANCE_CELL, RANKING_CELL, STATISTICS_CELL};
    let (cell, old) = match (si, cnt) {
        (1, 6) => (STATISTICS_CELL, submenu_icon_code(2, 0)),
        (1, 7) => (ARCHIVE_CELL, ARCHIVE_FALLBACK),
        (1, 8) => (FINANCE_CELL, FINANCE_FALLBACK),
        (4, 4) => (RANKING_CELL, submenu_icon_code(4, 0)),
        _ => return None,
    };
    Some(if cell / 6 < rows { cell } else { old })
}

/// MOD2026 (PRD R37): the button code shown for the archive when the icon sheet has no
/// picture in its cell: the Info submenu's third button, the manager's history.
const ARCHIVE_FALLBACK: i16 = 2 + 6;
/// MOD2026 (PRD R52): the button code shown for the finances when the icon sheet has no
/// picture in its cell: the Info submenu's fifth button, the bank.
const FINANCE_FALLBACK: i16 = 4 + 6;

/// MOD2026 (PRD R37): whether the loaded icon sheet has a picture in cell `cell`. Mod data
/// built before the archive has the eighth row with an empty cell there.
fn icon_cell_drawn(host: &Host, cell: i16) -> bool {
    let Some(icons) = host.ui.icons else {
        return false;
    };
    let sheet = host.g.bitmap(icons);
    let crate::gfx::Storage::Mem(pixels) = &sheet.storage else {
        return true;
    };
    let (left, top) = bmp_formats::vga::icon_origin(cell);
    let (w, h) = bmp_formats::vga::ICON_SIZE;
    let mut shown = (0..h).flat_map(|y| (0..w).map(move |x| (left + x, top + y)));
    let pixel = |(x, y): (i16, i16)| {
        let at = usize::try_from(i32::from(y) * i32::from(sheet.width) + i32::from(x)).ok()?;
        pixels.get(at).copied()
    };
    let first = pixel((left, top));
    first.is_some() && shown.any(|xy| pixel(xy) != first)
}

/// The button code of entry `cnt` (`0x63` = the empty slots after the last) of main icon
/// `si`'s submenu.
fn submenu_icon_code(si: i16, cnt: i16) -> i16 {
    let icon = if cnt == 0x63 {
        0x1023
    } else {
        cnt + SUB_BASE[si as usize]
    };
    let icon = match icon {
        0x1c => 0x5e,
        0x1d => 0x90,
        _ => icon,
    };
    icon + 6
}

/// The competition-of-the-day banner and what it implies for the lineup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Banner {
    pub text: Vec<u8>,
    /// `FAR:513e`: a cup match is played today.
    pub cup_day: bool,
    /// `FAR:56ee`: highest lineup slot (bench size).
    pub max_lineup_slot: i8,
}

/// Selects the banner text of the office (`arg == 0xff` forces the season end).
/// `rescheduled` is `has_rescheduled_match_today`, evaluated only where the
/// original calls it.
///
/// Origin: BMMAIN.EXE 18bc:0b5f (office_menu_dispatcher, banner block)
pub fn office_banner(
    state: &mut GameState,
    arg: u8,
    fmt: NumberFormat,
    rescheduled: impl FnOnce(&mut GameState) -> bool,
) -> Banner {
    let cur = state.current_manager as usize;
    let m = state.managers[cur.min(3)].clone();
    let tier = m.league as usize;
    let wk = state.week_competitions[state.season_week as usize % 95];
    let mut cup_day = false;
    let mut max_lineup_slot = 15 - 2 * i8::from(GAME_OPTION_A == 4);
    let text = if arg == 0xff
        || (i32::from(SEASON_START_DAY) + 0x14 == state.day_of_month && state.month == 5)
    {
        text!(SEASON_END).to_vec()
    } else if tier < 3 && (wk >> tier) & 1 != 0 {
        let round = state.competition_rounds[tier];
        let mut buf = format_long_thousands(i32::from(round as i8), fmt);
        // i18n: ctx=ordinal-day note="mark after the number of the match day (what follows: ' Spieltag')"
        super::append_ordinal(&mut buf, round, text!("ordinal-day", b"."));
        buf.extend_from_slice(text!(MATCHDAY));
        buf
    } else if state.event_state[0] == m.values_132[0] && wk == 8 {
        cup_day = true;
        crate::package::profile::cup(text!(CUP)).to_vec()
    } else if (0..2).any(|t| {
        // MOD2026: every play-off of the layout (the original's is the Bundesliga's).
        layout().relegation_playoff[t] && relegation_playoff_pairing(state, t).contains(&m.team)
    }) && wk == 0x10
    {
        text!(RELEGATION).to_vec()
    } else {
        // MOD2026 (PRD R20): with a league phase a day may leave a cup out, and the first
        // eight of a table have no match in the play-offs.
        let league = bmp_game::euro_league::active(state);
        let euro = (1..4).any(|i| {
            state.event_state[i] == m.values_132[i]
                && (!league
                    || (wk >> (3 + i) & 1 != 0
                        && bmp_game::euro_league::plays(state, i as u8, m.team)))
        });
        if euro && wk & 0x70 != 0 && wk != 0x10 {
            max_lineup_slot = 15;
            cup_day = true;
            text!(EURO_CUP).to_vec()
        } else if rescheduled(state) && wk & RESCHEDULED_GAMES_DAY != 0 {
            text!(RESCHEDULED).to_vec()
        } else {
            text!(NO_MATCH_TODAY).to_vec()
        }
    };
    Banner {
        text,
        cup_day,
        max_lineup_slot,
    }
}

/// `M[cur].b[0x10b + i]` for the bytes the curve reads (the position history and
/// the byte after it).
fn manager_byte_10b(m: &Manager, i: usize) -> u8 {
    match i {
        0..=37 => m.position_history[i],
        38 => m.value_131,
        _ => 0,
    }
}

/// One `ui_draw_line(rp, x0, y0, x1, y1, color)` call.
pub type Line = (i16, u8, i16, u8, u8);

/// The league-position curve: x 0x3f..0xb1, y = 0x40 + table position (0-based),
/// one point per `116 / (games - 1)` pixels, computed in single precision like
/// the 8087-emulator code. `history(i)` is `M[cur].b[0x10b + i]`.
///
/// Origin: BMMAIN.EXE 18bc:0b5f (office_menu_dispatcher, curve at 18bc:1297)
pub fn office_curve(games: i8, day_counter: i32, history: impl Fn(usize) -> u8) -> Vec<Line> {
    let step: f32 = if games > 1 {
        (116.0f64 / f64::from(games as i16 - 1)) as f32
    } else {
        116.0
    };
    let mut acc: f32 = 0.0;
    let mut px: i16 = 0x3f;
    let mut py: i16 = if games > 1 {
        i16::from(history(0)) + 0x40
    } else {
        0x4a
    };
    let mut k = 0usize;
    let mut lines = Vec::new();
    let next = |k: usize| i16::from(history(1 + k)) + 0x41;
    for i in 0..0x73i16 {
        if acc > step {
            acc = (f64::from(acc) - f64::from(step)) as f32;
            let y = next(k);
            lines.push((px, py as u8, i + 0x3e, y as u8, 0x0b));
            px = i + 0x3e;
            py = y;
            k += 1;
        }
        acc = (f64::from(acc) + 1.0) as f32;
    }
    if day_counter > 1 {
        lines.push((px, py as u8, 0x3e + 0x73, next(k) as u8, 0x0b));
    } else {
        lines.push((0x3f, 0x4a, 0xb1, 0x4a, 7));
    }
    lines
}

/// Weekday, month, year and the big day of month on the calendar sheet.
///
/// Origin: BMMAIN.EXE 1310:0fb6 (office_draw_date_panel)
pub fn office_draw_date_panel(host: &mut Host, state: &GameState) {
    host.number_no_separators = true;
    host.set_font(1);
    let weekday = text!(WEEKDAYS[(state.day_counter.wrapping_add(5)).rem_euclid(7) as usize]);
    let month = text!(MONTHS[state.month.rem_euclid(12) as usize]);
    let (g, rp) = (&mut host.g, &mut host.rp);
    ui_draw_text_centered_shadow(g, rp, weekday, 0xed, 0x138, 0x3c, 4, 7);
    ui_draw_text_centered_shadow(g, rp, month, 0xed, 0x138, 0x5a, 4, 7);
    host.number_pad = 1;
    let year = format_long_thousands(state.year, host.number_format());
    ui_draw_text_centered_shadow(&mut host.g, &mut host.rp, &year, 0xed, 0x138, 0x64, 4, 7);
    host.set_font(3);
    let mut day = format_long_thousands(state.day_of_month, host.number_format());
    if GAME_OPTION_B != 3 {
        // i18n: ctx=ordinal-date note="mark after the day of the month on the calendar sheet (nothing follows on the line; the month's name stands below it)"
        super::append_ordinal(
            &mut day,
            state.day_of_month as u8,
            text!("ordinal-date", b"."),
        );
    }
    ui_draw_text_centered_shadow(&mut host.g, &mut host.rp, &day, 0xf3, 0x130, 0x4f, 6, 8);
    let date = (state.day_of_month.clamp(1, 31) - 1) as usize;
    host.g
        .hd_region(host.rp.bitmap, [244, 64, 58, 18], |dx, dy| {
            crate::hd::Cell::asset(54, date % 4 * 58 + dx as usize, date / 4 * 18 + dy as usize)
        });
    host.set_font(1);
}

/// Keeps the lineup slots of the own squad within the bench size `limit`.
fn normalise_bench(state: &mut GameState, cur: usize, limit: i8) {
    let squad = &mut state.squads[cur];
    let n = squad[..24].iter().filter(|p| p.player_id != 0).count();
    let limit16 = i16::from(limit);
    let mut has_limit = false;
    let x = 0;
    for p in &squad[..n] {
        if i16::from(p.lineup_position) == limit16 {
            has_limit = true;
        }
    }
    for p in squad[..n].iter_mut() {
        if i16::from(p.lineup_position) - limit16 == 1 && !(x != 0 || has_limit) {
            p.lineup_position = limit as u8;
        }
    }
    for p in squad[..n].iter_mut() {
        if i16::from(p.lineup_position) > limit16 {
            p.lineup_position = 0;
        }
    }
}

/// Position of main icon `i` (0..5).
fn main_icon_xy(i: i16) -> (i16, i16) {
    (5 + 0x105 * i16::from(i > 2), 0x6e + 0x2b * (i % 3))
}

/// Draws main icon `i` (0..5) with the flags in `flags`.
fn draw_main_icon(host: &mut Host, i: i16, flags: u16) -> [i16; 4] {
    let (x, y) = main_icon_xy(i);
    host.ui
        .draw_button(
            &mut host.g,
            &mut host.rp,
            x,
            y,
            0,
            (i as u16 | flags) as i16,
            false,
            8,
        )
        .1
}

/// True when sub icon `si` (1-based) of main icon `sel` is disabled: the
/// training camp while its cooldown runs, the manager contract in the
/// one-year games ([`ONE_YEAR_SCENARIOS`]), the new game with four managers
/// (18bc:1605..1662, 18bc:17a4..17e9).
fn sub_icon_disabled(state: &GameState, cur: usize, sel: i16, si: i16) -> bool {
    (sel == 3 && si == 5 && state.managers[cur].camp_cooldown != 0)
        || (sel == 1 && si == 6 && ONE_YEAR_SCENARIOS.contains(&state.scenario))
        || (sel == 5 && si == 5 && state.manager_count == 4)
}

/// XOR key of the scrambled texts of [`matchday_info_panel`] (`string_xor_copy` 24a4:000a).
const INFO_PANEL_KEY: u8 = 0xc8;

/// `DS:50a4` (3 x 0x11 bytes): the left column of the panel's upper block, scrambled.
const INFO_PANEL_TOP_LABELS: [&[u8]; 3] = [
    b"\x98\xba\xa7\xaf\xba\xa9\xa5\xa5\xa1\xac\xad\xad",
    b"\x98\xba\xa7\xaf\xba\xa9\xa5\xa5\xa1\xad\xba\xbd\xa6\xaf",
    b"\x8c\xa1\xaf\xa1\xe5\x9b\xa7\xbd\xa6\xac\xbb\xe8\xbd\xe6\xa9\xe6",
];
/// `DS:50d8` (2 x 0x0d bytes): the right column of the upper block, scrambled.
const INFO_PANEL_TOP_NAMES: [&[u8]; 2] = [
    b"\x9f\xad\xba\xa6\xad\xba\xe8\x83\xba\xa9\xa0\xad",
    b"\x82\xad\xa6\xbb\xe8\x87\xa6\xa6\xad\xa6",
];
/// `DS:50f2` (6 x 0x0c bytes): the left column of the lower block, scrambled.
const INFO_PANEL_LABELS: [&[u8]; 6] = [
    b"\x8f\xba\xa9\xae\xa1\xa3",
    b"\x9c\xa1\xbc\xad\xa4\xa5\xbd\xbb\xa1\xa3",
    b"\x9c\xa7\xba\xbb\xb2\xad\xa6\xad\xa6",
    b"",
    b"\x9c\xad\xbb\xbc\xbb\xb8\xa1\xad\xa4\xad\xba",
    b"",
];
/// `DS:513a` (7 x 0x20 bytes): the right column of the lower block, scrambled.
const INFO_PANEL_NAMES: [&[u8]; 7] = [
    b"\x9c\xa7\xaa\xa1\xa9\xbb\xe8\x9a\xa1\xab\xa0\xbc\xad\xba\xe4\xe8\x9b\xe6\xe8\x8c\xa7\xbb\xab\xa0",
    b"\x9b\xbe\xad\xa6\xe8\x89\xb8\xb8\xad\xa4",
    b"\x82\xb5\xba\xaf\xad\xa6\xe8\x83\xba\xa9\xa0\xad\xe4\x9f\xad\xba\xa6\xad\xba\xe8\x83\xba\xa9\xa0\xad",
    b"\x85\xa9\xba\xa3\xbd\xbb\xe8\x8a\xad\xba\xaf\xa5\xa9\xa6\xa6",
    b"\x85\xa9\xba\xa3\xbd\xbb\xe8\x8a\xad\xba\xaf\xa5\xa9\xa6\xa6\xe4\x82\xb5\xba\xaf\xad\xa6\xe8\x83\xba\xa9\xa0\xad",
    b"\x87\xa4\xa9\xae\xe8\x8d\xba\xa6\xbb\xbc\xe4\x82\xe6\x84\xa9\xaf\xa9\xab\xe4\x85\xe6\x9b\xab\xa0\xa6\xad\xa1\xac\xad\xba",
    b"\x82\xe6\x80\xa9\xaa\xad\xba\xbb\xbc\xa7\xab\xa3\xe4\x82\xe6\x8a\xad\xab\xa3",
];
/// `DS:521a`: the line at the bottom of the panel, scrambled.
const INFO_PANEL_FOOTER: &[u8] = b"\x9f\x8d\x86\x86\xe8\x9b\x81\x8d\xe8\x9f\x87\x84\x84\x8d\x86\xe4\xe8\x83\xb4\x86\x86\x8d\x86\xe8\x9b\x81\x8d\xe8\x82\x8d\x9c\x92\x9c\xe8\x8c\x81\x8d\xe8\x85\x89\x9d\x9b\x9c\x89\x9b\x9c\x8d\xe8\x8c\x9a\x95\x8b\x83\x8d\x86\xe6\xe6\xe6";

/// Unscrambles a text of the program: every byte XOR `key`.
///
/// Origin: BMMAIN.EXE 24a4:000a (string_xor_copy)
pub fn string_xor_copy(text: &[u8], key: u8) -> Vec<u8> {
    text.iter().map(|&c| c ^ key).collect()
}

/// The panel behind a click on the office header: the authors of the game (the texts are
/// stored scrambled) beside `PIC\39.VGA`, under the header; it waits for a click.
///
/// Origin: BMMAIN.EXE 1cb5:2bf9 (matchday_info_panel)
fn matchday_info_panel(host: &mut Host, auto: bool) -> Run<()> {
    let (g, rp) = (&mut host.g, &mut host.rp);
    crate::gfx::ui_fill_rect(g, rp, 0, 0x2b, 0x13f, 0xef, 0);
    {
        let pic = host.picture(0x27)?;
        let screen = host.screen();
        host.g
            .blit_bitmap(pic, 0, 0, screen, 0xf3, 0x2d, 0x4c, 0x4c);
        host.g.free(pic);
    }
    host.set_font(1);
    let columns: [(&[&[u8]], i16, i16, i16); 4] = [
        (&INFO_PANEL_TOP_LABELS, 0, 0x51, 9),
        (&INFO_PANEL_TOP_NAMES, 0x7a, 0x55, 0x1d),
        (&INFO_PANEL_LABELS, 0, 0x91, 0x1a),
        (&INFO_PANEL_NAMES, 0x7a, 0x91, 0x19),
    ];
    // i18n: asked INFO_PANEL_TOP_LABELS, INFO_PANEL_TOP_NAMES, INFO_PANEL_LABELS, INFO_PANEL_NAMES
    for (texts, x, y0, color) in columns {
        for (i, t) in texts.iter().enumerate() {
            let text = string_xor_copy(t, INFO_PANEL_KEY);
            let text = bmp_i18n::tr_dyn(module_path!(), &text);
            let (g, rp) = (&mut host.g, &mut host.rp);
            crate::gfx::ui_draw_text_at(g, rp, &text, x, y0 + 10 * i as i16, color);
        }
    }
    host.set_font(2);
    // i18n: asked INFO_PANEL_FOOTER
    let footer = string_xor_copy(INFO_PANEL_FOOTER, INFO_PANEL_KEY);
    let footer = bmp_i18n::tr_dyn(module_path!(), &footer);
    ui_draw_text_centered_shadow(&mut host.g, &mut host.rp, &footer, 0, 0x13f, 0xee, 0x1a, 0);
    host.screen_fade(1)?;
    super::widgets::input_wait_click(host, auto)?;
    host.screen_fade(0)
}

// Desk origin is (0,41). Both views use the same logical hit rectangles.
#[derive(Debug, PartialEq, Eq)]
enum DeskLink {
    Fixtures,
    Table,
}

fn desk_link(x: i16, y: i16) -> Option<DeskLink> {
    match (x, y) {
        (67..=172, 48..=62) => Some(DeskLink::Fixtures),
        (61..=180, 65..=85) => Some(DeskLink::Table),
        _ => None,
    }
}

/// Handles a click that hit no icon: end of turn (calendar sheet or auto play),
/// header bar (match-day info), desk (mail). Returns 1 at the end of the turn, 2
/// when the office has to be redrawn, else 0. The pointer in the top left corner
/// switches automatic play: on with a click at (1, 1), off at (0, 0).
///
/// Origin: BMMAIN.EXE 18bc:08f2 (office_handle_free_click)
fn office_handle_free_click(
    host: &mut Host,
    session: &mut Session,
    state: &mut GameState,
    sel: i16,
) -> Run<u8> {
    let auto = session.auto_play;
    if host.button != LEFT_DOWN && !auto {
        return Ok(0);
    }
    let (mx, my) = host.mouse_xy();
    if my == 0 && mx == 0 && auto {
        ui_dialog_box(host, text!(b"Spiele nicht"), text!(b"alleine !"))?;
        session.auto_play = false;
        host.auto_play = false;
        return Ok(0);
    }
    if !session.save_disabled && (auto || (mx > 0xf2 && my > 0x31 && mx < 0x132 && my < 0x66)) {
        host.screen_fade(0)?;
        host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
        return Ok(1);
    }
    if my == 1 && mx == 1 && !auto {
        ui_dialog_box(host, text!(b"Spiele automatisch"), text!(b"weiter !"))?;
        session.auto_play = true;
        host.auto_play = true;
        state.match_options = 0x47;
        return Ok(0);
    }
    if host.mod2026 && !auto {
        let tier = state
            .managers
            .get(state.current_manager as usize)
            .map_or(usize::MAX, |m| m.league as usize);
        if tier < layout().team_count.len()
            && let Some(link) = desk_link(mx, my + i16::from(host.hd.modern))
        {
            host.input_wait_release()?;
            office_show_cached_background(host)?;
            host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
            if link == DeskLink::Table {
                screen_league_table(host, session, state, tier, 1)?;
            } else {
                screen_fixtures(host, session, state, tier, 0, 0, true)?;
            }
            host.screen_fade(0)?;
            host.g.palette_load_slot(0, 0x100);
            host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
            calendar_compute_date(state, 0);
            return Ok(2);
        }
    }
    if my < 0x2c {
        host.screen_fade(0)?;
        matchday_info_panel(host, session.auto_play)?;
        host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
        return Ok(2);
    }
    if sel == -1 && mx > 0x39 && my > 0x71 && mx < 0x108 && my < 0xfd {
        screen_messages_inbox(host, state, u8::MAX, auto)?;
    }
    Ok(0)
}

/// `DS:026b`: the name of the automatic save.
pub(crate) const AUTOSAVE_NAME: &[u8] = b"autosave.man";

/// The automatic save at the start of an office turn: when the month end
/// (`finance_daily_processing` 212a:0a6d) requested one (`DS:5256`), the game
/// is saved to `"autosave.man"` without the file selector, then the request
/// is cleared (after the save, so the flag is still set while it is written;
/// the flag itself is not part of the save).
///
/// Origin: BMMAIN.EXE 18bc:0b5f (office_menu_dispatcher, 18bc:0b74..0b8f)
///
/// MOD2026 (PRD R35): a mod game is also saved at the first office turn of every game day
/// (the original asks for a save every fourth month only), but not on the day the game was
/// started or loaded. The daily save draws its header numbers from a copy of the random
/// generator, so the game goes on exactly as without it.
fn office_autosave(host: &mut Host, session: &mut Session, state: &mut GameState) -> Run<()> {
    if state.autosave_pending != 0 {
        screen_save_game(host, session, state, AUTOSAVE_NAME)?;
        state.autosave_pending = 0;
    } else if host.mod2026 && session.autosave_day.is_some_and(|d| d != state.day_counter) {
        let rng = session.rng;
        screen_save_game(host, session, state, AUTOSAVE_NAME)?;
        session.rng = rng;
    }
    session.autosave_day = Some(state.day_counter);
    Ok(())
}

/// One office turn of the current manager. Returns when the turn ends.
///
/// Origin: BMMAIN.EXE 18bc:0b5f (office_menu_dispatcher)
pub fn office_menu_dispatcher(
    host: &mut Host,
    session: &mut Session,
    pics: &Pictures,
    bitmaps: &OfficeBitmaps,
    state: &mut GameState,
    arg: u8,
) -> Run<()> {
    let mut reopen: i16 = 0;
    let mut warned = false;
    office_autosave(host, session, state)?;
    state.saved_manager = state.current_manager;
    let mut day_saved = state.day_counter;
    host.screen_fade(0)?;
    host.number_no_separators = true;
    for (t, &rounds) in layout().round_count.iter().enumerate() {
        if (state.competition_rounds[t] as i8) < rounds as i8 {
            let round = state.competition_rounds[t];
            fixtures_build_round_pairings(state, t, round);
            // DS:224d == 0 in the shipped data: the games played are a sort key.
            league_apply_round_and_sort(state, &mut session.rng, t, RoundMode::Snapshot, 1, false);
        }
    }
    let mut ret: u8 = 0;
    'redraw: loop {
        let cur = (state.current_manager as usize).min(3);
        let team = state.managers[cur].team as usize;
        let games = state
            .team_tables
            .get(team)
            .map_or(0, |t| t.played[0].wrapping_add(t.played[1])) as i8;
        office_show_cached_background(host)?;
        let mut sel: i16 = -1;
        let screen = host.screen();
        Gfx::rastport_set_draw_mode(&mut host.rp, 0);
        host.g
            .blit_bitmap(bitmaps.header, 0, 0, screen, 0, -3, 0x140, 0x2c);
        host.g
            .blit_bitmap(bitmaps.desk, 0, 0, screen, 0, 0x29, 0x13f, 0x45);
        let c = cur as i16;
        host.g.blit_bitmap(
            pics.portraits,
            c * 0x29 + 1,
            0,
            screen,
            0x10,
            0x3b,
            0x27,
            0x28,
        );
        host.g.blit_bitmap(
            pics.crest_cache,
            c * 0x29,
            0,
            screen,
            0xbb,
            0x3c,
            0x26,
            0x26,
        );
        host.set_font(1);
        host.number_pad = 1;
        let week = state.season_week;
        let fmt = host.number_format();
        let banner = office_banner(state, arg, fmt, |s| has_rescheduled_match_today(s, week));
        normalise_bench(state, cur, banner.max_lineup_slot);
        let rules = LineupRules {
            suspended_allowed: banner.cup_day,
            max_lineup_slot: banner.max_lineup_slot,
        };
        session.rt.lineup_rules = rules;
        auto_lineup(state, rules);
        let name = state.managers[cur].name().to_vec();
        let (g, rp) = (&mut host.g, &mut host.rp);
        ui_draw_text_centered_shadow(g, rp, &banner.text, 0x4a, 0xa5, 0x3a, 0, 4);
        ui_draw_text_centered_shadow(g, rp, &name, 0x3e, 0xb2, 0x62, 0, 4);
        office_draw_date_panel(host, state);
        let mut main_rect = [[0i16; 4]; 6];
        for i in 0..3i16 {
            main_rect[i as usize] = draw_main_icon(host, i, 0);
            main_rect[i as usize + 3] = draw_main_icon(host, i + 3, 0);
        }
        state.day_counter = day_saved;
        let m = &state.managers[cur];
        let curve = office_curve(games, state.day_counter, |i| manager_byte_10b(m, i));
        for &(x0, y0, x1, y1, color) in &curve {
            ui_draw_line(&mut host.g, &mut host.rp, x0, y0, x1, y1, color);
        }
        crate::hd::charts::positions(&mut host.g, screen, &curve);
        if state.far_56e2[cur] != 0 {
            let new = std::mem::take(&mut state.far_56e2[cur]);
            // MOD2026 (PRD R45): only the new messages; the original shows the whole inbox,
            // whose older ones the manager has read.
            let limit = if host.mod2026 { new } else { u8::MAX };
            screen_messages_inbox(host, state, limit, session.auto_play)?;
        }
        if reopen == 0 {
            host.screen_fade(1)?;
        }
        if !warned {
            for [l1, l2, l3, l4] in season_goal_messages(state, &mut session.rt) {
                dialog_okay_auto(host, session.auto_play, &l1, &l2, &l3, &l4)?;
            }
            warned = true;
        }
        'main: loop {
            let si = if reopen != 0 {
                reopen
            } else {
                let ev = host.input_poll_mouse()?;
                let (mx, my) = host.mouse_xy();
                let si = Ui::hit_test_buttons(&main_rect, 6, mx, my, Some(ev as i16));
                if si == 0 {
                    if host.button == RIGHT_DOWN {
                        if Ui::hit_test_buttons(&main_rect, 6, mx, my, None) == 6 {
                            quit_game_confirm(host, session, state)?;
                        }
                    } else {
                        ret = office_handle_free_click(host, session, state, sel)?;
                    }
                    match ret {
                        1 => return Ok(()),
                        2 => continue 'redraw,
                        _ => continue 'main,
                    }
                }
                si
            };
            if si >= 6 || si == sel {
                continue;
            }
            let quick = reopen != 0 && sel != -1;
            // §6.4: open the submenu of main icon `si`.
            if sel >= 1 {
                draw_main_icon(host, sel - 1, 0x2000);
            }
            draw_main_icon(host, si - 1, 0xa000);
            let mut rects = [[0i16; 4]; 15];
            let mut cnt: i16 = 0;
            for col in 0..3i16 {
                for row in 0..3i16 {
                    let (x, y) = (col * 0x36 + 0x52, row * 0x2a + 0x70);
                    let sheet_rows = host.ui.icons.map_or(0, |icons| {
                        (host.g.bitmap(icons).height + 1) / bmp_formats::vga::ICON_CELL.1
                    });
                    let own = if host.mod2026 {
                        mod_submenu_icon_code(si, cnt, sheet_rows)
                    } else {
                        None
                    };
                    // MOD2026 (PRD R37): a sheet from before the archive has no picture
                    // in its cell.
                    // MOD2026 (PRD R52): nor has one from before the finances in theirs.
                    let own = own.map(|code| {
                        let old = match code {
                            bmp_game::mod2026::ARCHIVE_CELL => ARCHIVE_FALLBACK,
                            bmp_game::mod2026::FINANCE_CELL => FINANCE_FALLBACK,
                            _ => return code,
                        };
                        if icon_cell_drawn(host, code) {
                            code
                        } else {
                            old
                        }
                    });
                    let code = (i16::from(quick) << 14)
                        + own.unwrap_or_else(|| submenu_icon_code(si, cnt));
                    let r = host
                        .ui
                        .draw_button(&mut host.g, &mut host.rp, x, y, 0, code, false, 8)
                        .1;
                    if graphics_slot(si, col * 3 + row + 1, host.mod2026) {
                        super::graphics::icon(host, x + 9, y + 9);
                    } else if cnt == 0x63 {
                        menu_web(host, x, y, false);
                    }
                    rects[(col * 3 + row) as usize] = r;
                    if cnt != 0x63 && sub_icon_disabled(state, cur, si, cnt + 1) {
                        host.ui
                            .draw_button(&mut host.g, &mut host.rp, x, y, 0, 0x4029, false, 8);
                        menu_web(host, x, y, true);
                    }
                    if cnt != 0x63 && sub_count(si, host.mod2026) - 1 > cnt {
                        cnt += 1;
                    } else {
                        cnt = 0x63;
                    }
                }
            }
            sel = si;
            rects[9..].copy_from_slice(&main_rect);
            if reopen != 0 {
                host.screen_fade(1)?;
            }
            loop {
                let ev = host.input_poll_mouse()?;
                let (mx, my) = host.mouse_xy();
                let si = Ui::hit_test_buttons(&rects, 15, mx, my, Some(ev as i16));
                let valid = si != 0
                    && si - sel != 9
                    && (si >= 10 || si <= sub_count(sel, host.mod2026)
                        || graphics_slot(sel, si, host.mod2026))
                    && si != 15
                    && !sub_icon_disabled(state, cur, sel, si);
                if !valid {
                    if host.button == RIGHT_DOWN {
                        if Ui::hit_test_buttons(&rects, 15, mx, my, None) != 15 {
                            if let Some(work) = host.ui.work {
                                host.g.blit_bitmap_or_restore_page2(
                                    work, 0x39, 0x70, screen, 0x39, 0x70, 0xce, 0x89,
                                );
                            }
                            if sel >= 1 {
                                draw_main_icon(host, sel - 1, 0);
                            }
                            // 18bc:18cc: no main icon is selected any more, so the
                            // same icon opens its submenu again and a click on the
                            // desk opens the mail.
                            sel = -1;
                            reopen = 0;
                            continue 'main;
                        }
                        quit_game_confirm(host, session, state)?;
                    }
                    ret = office_handle_free_click(host, session, state, sel)?;
                    match ret {
                        1 => return Ok(()),
                        2 => continue 'redraw,
                        _ => continue,
                    }
                }
                reopen = 0;
                if si > 9 {
                    reopen = si - 9;
                    draw_main_icon(host, sel - 1, 0);
                    continue 'main;
                }
                let k = si - 1;
                ui_wait_right_click_button(
                    host,
                    k / 3 * 0x36 + 0x52,
                    k % 3 * 0x2a + 0x70,
                    session.auto_play,
                )?;
                host.input_wait_release()?;
                office_show_cached_background(host)?;
                host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
                match (sel, si) {
                    (1, 1) => screen_statistics(host, session, state)?,
                    (1, 2) => screen_eternal_table(host, session, state)?,
                    (1, 3) => screen_manager_history(host, session, state)?,
                    (1, 4) => screen_stadium(host, session, state)?,
                    (1, 5) => screen_credits(host, session, pics, state)?,
                    // office_free_bitmaps(3) / office_load_bitmaps(3) around the
                    // call only free memory; the port keeps the bitmaps.
                    (1, 6) => screen_manager_contract(host, session, state)?,
                    // MOD2026: the league statistics (PRD R10).
                    (1, 7) if host.mod2026 => screen_league_stats(host, session, state)?,
                    // MOD2026: the archive of the seasons played (PRD R37).
                    (1, 8) if host.mod2026 => screen_archive(host, session, state)?,
                    // MOD2026: the finances with the account book (PRD R52).
                    (1, 9) if host.mod2026 => screen_finance(host, session, state)?,
                    (2, 1..=3) => {
                        screen_league_table(host, session, state, (si - 1) as usize, 1)?;
                    }
                    (2, 4..=6) => {
                        screen_fixtures(host, session, state, (si - 4) as usize, 0, 0, true)?;
                    }
                    (2, 7..=9) => {
                        screen_strength_table(host, session, state, (si - 7) as usize)?;
                    }
                    (3, 1) => {
                        screen_squad_lineup(host, session, state, rules, 0, 0xff, None)?;
                    }
                    (3, 2) => {
                        screen_squad_lineup(host, session, state, rules, 0x63, 0xff, None)?;
                    }
                    (3, 3) => screen_transfer_market(host, session, state, rules)?,
                    (3, 4) => screen_training(host, session, state)?,
                    // office_free_bitmaps(3) / office_load_bitmaps(3) around the
                    // call only free memory.
                    (3, 5) => screen_training_camp(host, session, state)?,
                    (3, 6) => {
                        screen_top_scorers(host, session, state, false)?;
                    }
                    (4, 1..=4) => {
                        let cup = (si - 1) as u8;
                        screen_cup_matches(host, session, state, cup, 0)?;
                        // MOD2026 (PRD R20): the table of the cup's league phase follows.
                        if cup != 0 && bmp_game::euro_league::has_table(state, cup) {
                            office_show_cached_background(host)?;
                            screen_euro_league_table(host, session, state, cup)?;
                        }
                    }
                    // MOD2026: the five-year ranking of the countries (PRD R21).
                    (4, 5) if host.mod2026 => screen_five_year_ranking(host, session, state)?,
                    (5, 1) => {
                        let cur = (state.current_manager as usize).min(3);
                        let who = state.managers[cur].name().to_vec();
                        if let Some(loaded) = screen_load_game(host, session, pics, 0, &who)? {
                            *state = *loaded;
                        }
                        // Also after a load that was cancelled or failed (18bc:1b87..1b9a).
                        day_saved = state.day_counter;
                        warned = false;
                    }
                    (5, 2) if !session.save_disabled => {
                        screen_save_game(host, session, state, b"")?
                    }
                    (5, 3) if !HIGHSCORES_DISABLED => {
                        highscore_screen(host, session, state, HighscoreMode::Preview)?;
                    }
                    (5, 7) if host.mod2026 => super::graphics::screen(host,session)?,
                    (5, 4) => screen_settings(host, session, state)?,
                    // office_free_bitmaps(2) / office_load_bitmaps(2) around the call only
                    // free memory.
                    (5, 5) => {
                        let save = state.current_manager;
                        // Its only errors are picture loads, which record their fatal error.
                        let added = start_menu_add_managers(host, pics, state, session)
                            .unwrap_or(Err(Quit))?;
                        let mut rt = std::mem::take(&mut session.rt);
                        add_managers(state, &mut rt, &mut session.rng, &added, rules);
                        session.rt = rt;
                        state.current_manager = save;
                        state.saved_manager = save;
                    }
                    _ => {}
                }
                host.screen_fade(0)?;
                host.g.palette_load_slot(0, 0x100);
                host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
                if !(sel == 5 && si <= 2) {
                    reopen = sel;
                }
                calendar_compute_date(state, 0);
                state.current_manager = state.saved_manager;
                continue 'redraw;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MOD2026: the Info submenu has a 7th entry, the league statistics, and an 8th, the
    /// archive; the cup submenu has a 5th, the five-year ranking; the other submenus keep
    /// their counts. Their buttons are the mod's own cells of the icon sheet, or original
    /// ones when the sheet lacks them.
    #[test]
    fn mod_submenus_have_the_statistics_and_the_ranking() {
        use bmp_game::mod2026::{ARCHIVE_CELL, FINANCE_CELL, RANKING_CELL, STATISTICS_CELL};
        assert_eq!(sub_count(1, false), 6);
        assert_eq!(sub_count(1, true), 9);
        assert_eq!(mod_submenu_icon_code(1, 8, 8), Some(FINANCE_CELL));
        assert_eq!(mod_submenu_icon_code(1, 8, 7), Some(FINANCE_FALLBACK));
        // The fallback is the fifth button of the Info submenu, the bank.
        assert_eq!(FINANCE_FALLBACK, submenu_icon_code(1, 4));
        const { assert!(FINANCE_CELL / 6 == 7) };
        assert_eq!(mod_submenu_icon_code(1, 7, 8), Some(ARCHIVE_CELL));
        assert_eq!(mod_submenu_icon_code(1, 7, 7), Some(ARCHIVE_FALLBACK));
        // The fallback is the third button of the Info submenu.
        assert_eq!(ARCHIVE_FALLBACK, submenu_icon_code(1, 2));
        const { assert!(ARCHIVE_CELL / 6 == 7) };
        assert_eq!(sub_count(4, false), 4);
        assert_eq!(sub_count(4, true), 5);
        assert!(graphics_slot(5, 7, true));
        assert!(!graphics_slot(5, 6, true));
        assert!(!graphics_slot(5, 7, false));
        for si in [2, 3, 5] {
            assert_eq!(sub_count(si, true), sub_count(si, false));
        }
        assert_eq!(mod_submenu_icon_code(1, 6, 8), Some(STATISTICS_CELL));
        assert_eq!(mod_submenu_icon_code(4, 4, 8), Some(RANKING_CELL));
        assert_eq!(
            mod_submenu_icon_code(1, 6, 7),
            Some(submenu_icon_code(2, 0))
        );
        assert_eq!(
            mod_submenu_icon_code(4, 4, 7),
            Some(submenu_icon_code(4, 0))
        );
        assert_eq!(mod_submenu_icon_code(4, 3, 8), None);
        assert_eq!(mod_submenu_icon_code(2, 4, 8), None);
        // The cells are free in the original's sheet of seven rows.
        const { assert!(STATISTICS_CELL / 6 == 7 && RANKING_CELL / 6 == 7) };
    }

    /// The mod generator's caption cells are the tables submenu's second- and third-tier
    /// buttons: rows 1 and 2 of each column.
    #[test]
    fn the_mod_caption_cells_are_the_tables_submenus_lower_tiers() {
        const TABLES: i16 = 2;
        let cells: Vec<_> = (0..3)
            .map(|col| {
                let code = |row: i16| submenu_icon_code(TABLES, col * 3 + row);
                (code(1), code(2))
            })
            .collect();
        assert_eq!(cells, bmp_game::mod2026::CAPTION_CELLS);
    }

    /// The mod generator's cup caption cells are the cup submenu's buttons after the DFB-Pokal
    /// one: the European Cup, the Cup Winners' Cup and the UEFA Cup.
    #[test]
    fn the_mod_cup_caption_cells_are_the_cup_submenus_european_cups() {
        const CUPS: i16 = 4;
        assert_eq!(SUB_COUNT[CUPS as usize], 4);
        let cells = [1, 2, 3].map(|cnt| submenu_icon_code(CUPS, cnt));
        assert_eq!(cells, bmp_game::mod2026::CUP_CELLS);
    }

    #[test]
    fn the_info_panel_texts_unscramble_to_the_credits() {
        let plain = |t: &[u8]| string_xor_copy(t, INFO_PANEL_KEY);
        assert_eq!(plain(INFO_PANEL_TOP_LABELS[1]), b"Programmierung");
        assert_eq!(plain(INFO_PANEL_TOP_NAMES[0]), b"Werner Krahe");
        assert_eq!(plain(INFO_PANEL_LABELS[4]), b"Testspieler");
        assert_eq!(plain(INFO_PANEL_NAMES[2]), b"J}rgen Krahe,Werner Krahe");
        assert_eq!(
            plain(INFO_PANEL_FOOTER),
            b"WENN SIE WOLLEN, K|NNEN SIE JETZT DIE MAUSTASTE DR]CKEN..."
        );
        // The empty labels stay empty.
        assert!(plain(INFO_PANEL_LABELS[3]).is_empty());
    }

    /// The autosave requested by the month end is written as AUTOSAVE.MAN at the start of
    /// the office turn (no file selector, nothing to click) and the request is cleared;
    /// without a request nothing is written.
    #[cfg(unix)]
    #[test]
    fn a_pending_autosave_is_written_and_cleared() {
        use bmp_formats::savegame::SaveGame;
        use bmp_game::rng::Rng;
        let (Some(data), Some(save)) = (
            bmp_formats::data_dir(),
            bmp_formats::save_files().into_iter().next(),
        ) else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bmp-autosave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The game data, linked, except a shipped autosave (the copy must stay untouched).
        for e in std::fs::read_dir(&data).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.eq_ignore_ascii_case("autosave.man") {
                std::os::unix::fs::symlink(e.path(), dir.join(&name)).unwrap();
            }
        }
        let mut state =
            GameState::from_savegame(&SaveGame::parse(&std::fs::read(save).unwrap()).unwrap())
                .unwrap();
        let mut host = Host::with_script(&dir, Vec::new(), &dir, false).unwrap();
        let mut session = Session::new(Rng::new(1));
        let file = dir.join("AUTOSAVE.MAN");

        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let skipped = file.exists();
        state.autosave_pending = 1;
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let written = std::fs::read(&file).ok();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!skipped, "no request, no autosave");
        assert_eq!(state.autosave_pending, 0);
        let written = SaveGame::parse(&written.expect("AUTOSAVE.MAN written")).unwrap();
        let loaded = GameState::from_savegame(&written).unwrap();
        assert_eq!(loaded.managers[0].name(), state.managers[0].name());
        assert!(!session.save_disabled, "the autosave does not block saving");
    }

    /// MOD2026 (PRD R35): a mod game is saved at the first office turn of every game day
    /// after the one it was started or loaded on, without a draw from the game's random
    /// numbers; the original's game is not.
    #[cfg(unix)]
    #[test]
    fn a_mod_game_is_saved_every_game_day() {
        use bmp_formats::savegame::SaveGame;
        use bmp_game::rng::Rng;
        let (Some(data), Some(save)) = (
            bmp_formats::data_dir(),
            bmp_formats::save_files().into_iter().next(),
        ) else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bmp-autosave-day-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&data).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.eq_ignore_ascii_case("autosave.man") {
                std::os::unix::fs::symlink(e.path(), dir.join(&name)).unwrap();
            }
        }
        let mut state =
            GameState::from_savegame(&SaveGame::parse(&std::fs::read(save).unwrap()).unwrap())
                .unwrap();
        let mut host = Host::with_script(&dir, Vec::new(), &dir, false).unwrap();
        let mut session = Session::new(Rng::new(1));
        let file = dir.join("AUTOSAVE.MAN");
        let day = state.day_counter;

        // The original's game: a new day writes nothing.
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        state.day_counter = day + 1;
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let original = file.exists();

        host.mod2026 = true;
        session.autosave_day = None;
        state.day_counter = day;
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let first_day = file.exists();
        // A second manager's turn on the same day.
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let same_day = file.exists();
        state.day_counter = day + 1;
        let rng = session.rng;
        office_autosave(&mut host, &mut session, &mut state).unwrap();
        let written = std::fs::read(&file).ok();
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!original, "the original's game has no daily autosave");
        assert!(!first_day, "not on the day the game was started or loaded");
        assert!(!same_day, "once a day");
        let written = SaveGame::parse(&written.expect("AUTOSAVE.MAN written")).unwrap();
        let loaded = GameState::from_savegame(&written).unwrap();
        assert_eq!(loaded.day_counter, day + 1);
        assert_eq!(session.rng, rng, "the game's random numbers are untouched");
        assert_eq!(session.autosave_day, Some(day + 1));
    }

    fn fmt() -> NumberFormat {
        NumberFormat {
            no_separators: true,
            comma_separator: false,
            pad_width: 1,
        }
    }

    fn state_with(wk: u8, tier: u8) -> GameState {
        let mut s = GameState::zeroed();
        s.manager_count = 1;
        s.managers[0].league = tier;
        s.managers[0].team = 36;
        s.managers[0].values_132 = [1, 30, 30, 30, 0];
        s.event_state = [3, 3, 3, 3, 0, 0, 0, 0];
        s.season_week = 25;
        s.week_competitions[25] = wk;
        s.competition_rounds = [14, 15, 15];
        s.day_of_month = 25;
        s.month = 9;
        s.league_teams[0][15] = 99;
        s.league_teams[1][2] = 98;
        s
    }

    fn banner(s: &GameState, arg: u8, rescheduled: bool) -> Banner {
        office_banner(&mut s.clone(), arg, fmt(), |_| rescheduled)
    }

    #[test]
    fn banner_shows_the_league_round_of_the_own_tier() {
        // 07072019.MAN: week mask 6, second tier, round 15.
        let b = banner(&state_with(6, 1), 25, false);
        assert_eq!(b.text, b"15. Spieltag");
        assert!(!b.cup_day);
        assert_eq!(b.max_lineup_slot, 15);
        // The first tier does not play in this week.
        assert_eq!(banner(&state_with(6, 0), 25, false).text, b"Spielfrei");
    }

    #[test]
    fn banner_season_end_and_cups() {
        assert_eq!(banner(&state_with(6, 1), 0xff, false).text, b"SAISONENDE");
        let mut s = state_with(0, 1);
        s.day_of_month = 20;
        s.month = 5;
        assert_eq!(banner(&s, 0, false).text, b"SAISONENDE");
        let mut s = state_with(8, 1);
        s.event_state[0] = 1;
        let b = banner(&s, 0, false);
        assert_eq!((b.text.as_slice(), b.cup_day), (CUP, true));
        let mut s = state_with(0x10, 1);
        s.league_teams[1][2] = 36;
        assert_eq!(banner(&s, 0, false).text, RELEGATION);
        let mut s = state_with(0x70, 1);
        s.event_state[2] = 30;
        let b = banner(&s, 0, false);
        assert_eq!((b.text.as_slice(), b.cup_day), (EURO_CUP, true));
        assert_eq!(
            banner(&state_with(RESCHEDULED_GAMES_DAY, 1), 0, true).text,
            RESCHEDULED
        );
        assert_eq!(
            banner(&state_with(RESCHEDULED_GAMES_DAY, 1), 0, false).text,
            NO_MATCH_TODAY
        );
    }

    #[test]
    fn mod_banner_shows_the_second_play_off() {
        use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};
        let mut s = state_with(0x10, 1);
        s.league_teams[1][15] = 36;
        assert_eq!(banner(&s, 0, false).text, NO_MATCH_TODAY);
        set_layout(&MOD2026);
        let second_tier = banner(&s, 0, false).text;
        let mut s = state_with(0x10, 2);
        s.league_teams[2][2] = 36;
        let third_tier = banner(&s, 0, false).text;
        set_layout(&ORIGINAL);
        assert_eq!(
            (second_tier, third_tier),
            (RELEGATION.into(), RELEGATION.into())
        );
    }

    #[test]
    fn curve_spreads_the_games_over_116_pixels() {
        let hist = |i: usize| i as u8;
        let lines = office_curve(14, 88, hist);
        // 12 segments inside the loop plus the closing one.
        assert_eq!(lines.len(), 13);
        assert_eq!(lines[0], (0x3f, 0x40, 71, 0x42, 0x0b));
        for w in lines.windows(2) {
            assert_eq!(w[0].2, w[1].0, "segments are connected");
            assert_eq!(w[0].3, w[1].1);
        }
        assert_eq!(lines.last().unwrap().2, 0xb1);
        // Single precision: 116/13 accumulates exactly like the 8087 code.
        let xs: Vec<i16> = lines.iter().map(|l| l.2).collect();
        assert_eq!(
            xs,
            [71, 80, 89, 98, 107, 116, 125, 134, 143, 152, 161, 170, 177]
        );
    }

    #[test]
    fn desk_links_leave_the_frame_and_mail_free() {
        for (x, y) in [(67, 48), (172, 62), (116, 53)] {
            assert_eq!(desk_link(x, y), Some(DeskLink::Fixtures));
        }
        for (x, y) in [(61, 65), (180, 85), (107, 71)] {
            assert_eq!(desk_link(x, y), Some(DeskLink::Table));
        }
        for (x, y) in [(116, 63), (116, 64), (100, 86), (181, 71), (60, 71)] {
            assert_eq!(desk_link(x, y), None);
        }
    }

    #[test]
    fn curve_without_games() {
        assert_eq!(office_curve(0, 1, |_| 0), vec![(0x3f, 0x4a, 0xb1, 0x4a, 7)]);
        assert_eq!(
            office_curve(1, 5, |_| 2),
            vec![(0x3f, 0x4a, 0xb1, 0x43, 0x0b)]
        );
    }

    #[test]
    fn manager_contract_icon_is_disabled_only_in_the_one_year_games() {
        let mut s = GameState::zeroed();
        for (scenario, disabled) in [
            (0x7ac, true),
            (0x7c9, true),
            (0x7ae, false),
            (0x56ce, false),
        ] {
            s.scenario = scenario;
            assert_eq!(sub_icon_disabled(&s, 0, 1, 6), disabled, "{scenario:#x}");
        }
    }
}

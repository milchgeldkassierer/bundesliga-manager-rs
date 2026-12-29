//! The live match view of a match day (segments 1310 and 2a58): the title, the score panels
//! of the human clubs' matches, the time bar with the minute ticker, the event panel of
//! chances, goals, cards and injuries, and the result screens after each period. The match
//! itself is played by [`bmp_game::matchsim`]; these functions are its display hooks.
//! Spec: `docs/re/logic/match.md` §2 and `docs/re/logic/season.md` §3.7-3.10.

use bmp_formats::mana::ManaDat;
use bmp_game::crowd::{home_crowd, stadium_capacity};
use bmp_game::euro_league;
use bmp_game::league_layout::is_mod2026;
use bmp_game::matchsim::TickerEvent;
use bmp_game::newgame::mana_team_player_name_ptr;
use bmp_game::news::{EVENT_CHANCE, EVENT_GOAL, EVENT_RED_CARD, EVENT_YELLOW_CARD};
use bmp_game::opponent::{OpponentEvent, OpponentEventKind};
use bmp_game::rng::{NumberFormat, Rng, format_long_thousands};
use bmp_game::runtime::Runtime;
use bmp_game::squad::squad_count_starters;
use bmp_game::state::GameState;
use bmp_game::stats::INJURY_NAMES;
use bmp_i18n::text;

use super::cup_screens::{screen_cup_matches, screen_euro_league_table};
use super::season::ScreenSeason;
use super::squad_screen::{MatchSubs, screen_squad_lineup};
use super::stats_screens::cup_names;
use super::tables::{screen_fixtures, screen_league_table};
use super::widgets::dialog_okay_auto;
use super::{GAME_OPTION_A, GAME_OPTION_B, append_ordinal, office_show_cached_background};
use crate::gfx::{
    BitmapId, Gfx, ui_draw_frame, ui_draw_line, ui_draw_text_at, ui_draw_text_centered_shadow,
    ui_fill_rect,
};
use crate::host::{Host, LEFT_DOWN, RIGHT_DOWN, Run};

/// `DS:0632` / `DS:063c`: the origins of the four score panels.
const PANEL_X: [i16; 4] = [0, 0xa1, 0, 0xa1];
const PANEL_Y: [i16; 4] = [0, 0, 0x73, 0x73];
/// `DS:008a`: where the ball marker of the time bar starts in each half.
const BALL_START: [i16; 2] = [0x24, 0x11d];
/// `DS:00a2`: the frame lines of the time bar (`x0, y0, x1, y1`); the first four in colour 1,
/// the rest in colour 7.
const TIME_BAR_LINES: [(i16, u8, i16, u8); 8] = [
    (0x23, 0xea, 0x7d, 0xea),
    (0x23, 0xeb, 0x23, 0xed),
    (0xc2, 0xea, 0x11e, 0xea),
    (0xc2, 0xeb, 0xc2, 0xed),
    (0x7e, 0xea, 0x7e, 0xed),
    (0x24, 0xed, 0x7d, 0xed),
    (0x11f, 0xea, 0x11f, 0xed),
    (0xc3, 0xed, 0x11e, 0xed),
];
/// `DS:25d4`, `DS:26c8`.
const MINUTE: &[u8] = b"Minute";
const PENALTY: &[u8] = b"ELFMETER";
/// `DS:26dc`: the attendance of an away match.
const AWAY: &[u8] = b"(AUSW.)";
/// `DS:4bdc`, `DS:4be0`, `DS:4be4`, `DS:4be8`, `DS:4bec`, `DS:4bf0`.
const PENALTY_FOR: &[u8] = b"Elfmeter f]r ";
const CHANCE_FOR: &[u8] = b"Chance f]r ";
const SCORER: &[u8] = b"Torsch}tze: ";
const MISSED: &[u8] = b"Chance vergeben: ";
const OWN_GOAL: &[u8] = b"Eigentor !";
const ASSIST: &[u8] = b"nach Vorlage von ";
/// `DS:26e0`, `DS:26e4`, `DS:26e8`, `DS:26ec`.
const RED_CARD: &[u8] = b"Rote Karte: ";
const YELLOW_RED_CARD: &[u8] = b"Gelb-Rote Karte: ";
const YELLOW_CARD: &[u8] = b"Gelbe Karte: ";
const INJURED: &[u8] = b"Verletzt: ";
/// `DS:3911`, `DS:3921`, `DS:3934` (the pointers `DS:4e44..4e4c`): the first three lines of
/// the goal-scene author box of a right click in the live match.
const SCENE_AUTHOR: [&[u8]; 3] = [b"Der Erbauer der", b"letzten gespielten", b"Torszene war:"];
/// `DS:063a` values from which the minute waits are skipped.
const FAST_SPEED: u16 = 0x47;
/// [`TickerEvent::kind`] of an injury.
const EVENT_INJURY: u8 = 4;
/// The original's "nobody" for a scorer or an assistant.
const NOBODY: u8 = 0xfe;
/// MOD2026: the name of a computer club's player whom MANA.DAT does not hold.
const UNKNOWN_PLAYER: &[u8] = b"Ein Spieler";
/// MOD2026: appended to the injury text of a computer club's player who is replaced.
const SUBSTITUTED: &[u8] = b" (Wechsel)";
/// `DS:05fe[3 * L + k]`: the option rows of league tier `L` (half-time, full-time fixtures,
/// table), `DS:0608..060a` the cup and rescheduled-games rows.
const OPTION_HALF_TIME: usize = 0;
const OPTION_FULL_TIME: usize = 1;
const OPTION_TABLE: usize = 2;
const OPTION_DFB_CUP: usize = 10;
const OPTION_EURO_CUPS: usize = 11;
const OPTION_RESCHEDULED: usize = 12;

/// The live view's globals of one match day.
#[derive(Default)]
pub struct LiveView {
    /// `FAR:57c4`: `PIC\38.VGA`, the score panel with the digits.
    panel: Option<BitmapId>,
    /// `FAR:2e9e`: `PIC\8.VGA`, the pitch and the event sprites.
    sprites: Option<BitmapId>,
    /// `DS:05b4`: the 152x38 cache of the computer clubs' crests.
    badges: Option<BitmapId>,
    /// `FAR:4bf1`: the crest cache is filled.
    badges_valid: bool,
    /// `FAR:5140 + 6 m`: yellow, red, injured, players, chances (home side), chances (away side)
    /// of manager `m`'s panel.
    counters: [[u8; 6]; 4],
    /// `FAR:5350`: the home club of each score panel.
    slots: [u8; 4],
    /// `FAR:4c6c + 2 k`: the home and away club of score panel `k` (0xff: no panel), written
    /// by `match_draw_live_screen` and read by the panel click.
    panel_teams: [[u8; 2]; 4],
    /// The cup mask of the running period (`match_live_period`'s `cmask`).
    cup_mask: u8,
    /// `FAR:2f22`: the half of the time bar (0 first, 1 second).
    half: u8,
    /// `FAR:2f18`: the direction of the ball marker.
    dir: i16,
    /// `FAR:2f12`: the x of the ball marker (0: none).
    ball_x: i16,
    /// `FAR:3057`: the current minute.
    minute: u8,
    /// `FAR:2e99` of the running period: it is shown live.
    shown: bool,
    /// The running period's end screen was started (crowd stopped, screen cleared).
    closed: bool,
    /// The y of the event panel to clear (`match_event_redraw`), 0 = none.
    event_y: i16,
    /// The injury whose panel waits for its text ([`injury_and_substitution`]).
    pending_injury: Option<TickerEvent>,
    /// Who took the running event's chance, per manager of the attacking club
    /// (`bmp_game::season::SeasonUi::chance_credits`).
    credits: [Option<ChanceCredits>; 4],
    /// MOD2026: MANA.DAT, read at the first card or injury of a computer club for the
    /// player's name ([`opponent_event`]).
    mana: Option<ManaDat>,
}

/// The people named in the event panel after a chance or a goal of a manager's club.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChanceCredits {
    /// Squad slot of the scorer, [`NOBODY`] for an own goal.
    scorer: u8,
    /// Squad slot of the assistant or [`NOBODY`].
    assistant: u8,
    /// Whether the assistant's line is drawn. Without it the scorer keeps the upper line that
    /// makes room for it, as in the original.
    name_assistant: bool,
}

impl LiveView {
    /// Remembers who took the running event's chance for [`ticker_event_end`].
    pub(crate) fn chance_credits(
        &mut self,
        m: u8,
        scorer: u8,
        assistant: u8,
        name_assistant: bool,
    ) {
        self.credits[usize::from(m) & 3] = Some(ChanceCredits {
            scorer,
            assistant,
            name_assistant,
        });
    }

    /// Frees the sprites (`PIC\\8.VGA`) and the score panel (`PIC\\38.VGA`) for a goal scene.
    ///
    /// Origin: BMMAIN.EXE 1310:2253 (match_live_free_pictures)
    pub(crate) fn free_pictures(&mut self, g: &mut Gfx) {
        for id in [self.sprites.take(), self.panel.take()]
            .into_iter()
            .flatten()
        {
            g.free(id);
        }
    }

    /// Loads the sprites and the score panel again after a goal scene (the original loads
    /// the panel first; both are plain file loads).
    ///
    /// Origin: BMMAIN.EXE 1310:2285 (match_live_load_pictures)
    pub(crate) fn load_pictures(&mut self, host: &mut Host) {
        self.sprites = host.load_picture(8).ok();
        self.panel = host.load_picture(0x26).ok();
    }

    /// The y of the running event's panel (`ybase`), 0 without one.
    pub(crate) fn event_base(&self) -> i16 {
        (self.event_y - 1).max(0)
    }
}

fn fill(host: &mut Host, x0: i16, y0: i16, x1: i16, y1: i16, color: u8) {
    ui_fill_rect(&mut host.g, &mut host.rp, x0, y0, x1, y1, color);
}

fn centered(host: &mut Host, text: &[u8], x0: i16, x1: i16, y: i16, color: u8, shadow: u8) {
    ui_draw_text_centered_shadow(&mut host.g, &mut host.rp, text, x0, x1, y, color, shadow);
}

// Full-width event captions share the strip x=10..310. Measure the complete
// line including names and diagnoses, keeping the original baseline and font.
fn event_caption(host: &mut Host, text: &[u8], y: i16, color: u8, shadow: u8) {
    let font = host.rp.font;
    if bmp_i18n::translated() && host.g.rastport_text_width(&host.rp, text) > 298 {
        host.set_font(2);
    }
    centered(host, text, 0, 0x13f, y, color, shadow);
    host.rp.font = font;
}

fn frame(host: &mut Host, x0: i16, y0: i16, x1: i16, y1: i16, color: u8) {
    ui_draw_frame(&mut host.g, &mut host.rp, x0, y0, x1, y1, color);
}

#[allow(clippy::too_many_arguments)]
fn blit(
    host: &mut Host,
    src: Option<BitmapId>,
    sx: i16,
    sy: i16,
    dx: i16,
    dy: i16,
    w: i16,
    h: i16,
) {
    if let Some(src) = src {
        let screen = host.screen();
        host.g.blit_bitmap(src, sx, sy, screen, dx, dy, w, h);
    }
}

fn delay(host: &mut Host, auto: bool, ticks: i32) -> Run<()> {
    if !auto {
        host.delay_ticks(ticks)?;
    }
    Ok(())
}

/// The whistle or the injury sound, then the crowd again (2a58:1198).
fn voice(host: &mut Host, n: u8) -> Run<()> {
    host.voice_play(n);
    host.voice_wait_end()?;
    host.voice_restart_loop();
    Ok(())
}

/// Clears the screen for a match-day title: the German flag bands when the game variant
/// options agree (the DM version), else black; then font 3.
///
/// Origin: BMMAIN.EXE 1310:00fa (match_screen_clear_background)
pub fn match_screen_clear_background(host: &mut Host) {
    let eq = GAME_OPTION_A == GAME_OPTION_B;
    host.g.rastport_clear(&host.rp, if eq { 0x0b } else { 0 });
    if eq {
        fill(host, 1, 1, 0x13e, 0x4f, 0);
        fill(host, 1, 0x50, 0x13e, 0xa0, 0x12);
        fill(host, 1, 0xa1, 0x13e, 0xee, 0x13);
    }
    host.set_font(3);
}

// Keep the VGA palette intact. Quantize the package artwork for Classic,
// including the frame that is revealed when Tab is pressed during a card.
fn package_background(host: &mut Host, mask: u8, title: &[u8], y: i16) {
    let Some(style) = crate::package::style() else { return };
    if style.flag_svg.is_none() || !matches!(mask, 0 | 1 | 2) { return; }
    let flag = if mask == 2 { None } else { crate::package::flag(320, 240) };
    let palette = host.g.palette;
    let mut colors = std::collections::HashMap::new();
    let mut nearest = |rgb: [u8; 3]| *colors.entry(rgb).or_insert_with(|| {
        (0..256).min_by_key(|&i| (0..3).map(|j| {
            (i32::from(palette[i + j*256])*4 - i32::from(rgb[j])).pow(2)
        }).sum::<i32>()).unwrap() as u8
    });
    let screen = host.screen();
    for y in 1..239 {
        for x in 1..319 {
            let rgb = if let Some(img) = &flag {
                let p = img.pixels()[320*y+x];
                [p.red(), p.green(), p.blue()]
            } else {
                let d = (x as i32 - 160).pow(2) + (y as i32 - 120).pow(2);
                let glow = (33000-d).max(0);
                std::array::from_fn(|j| ((style.cup_background[j] as i32 * (33000-glow)
                    + style.cup_glow[j] as i32 * glow)/33000) as u8)
            };
            host.g.put_pixel(x as i16, y as i16, screen, nearest(rgb));
        }
    }
    if title.is_empty() { return; }
    let half = (host.g.rastport_text_width(&host.rp, title)/2 + 6).min(158);
    fill(host, 160-half, y-11, 160+half, y+13, 0);
}

fn draw_match_title(host: &mut Host, title: &[u8], card: Option<(u8,&[u8])>) {
    let y = match card {
        Some((0, _)) => crate::package::league_title_y(),
        _ => 120,
    };
    let small = host.g.rastport_text_width(&host.rp, title) > 300;
    if small { host.set_font(1); }
    if let Some((mask, _)) = card { package_background(host, mask, title, y); }
    centered(host, title, 0, 0x13f, y + if small { 4 } else { 8 }, 0x1d, 0);
    if small { host.set_font(3); }
}

/// A match-day title on the flag, shown for 50 ticks.
///
/// Origin: BMMAIN.EXE 1310:01f2 (matchday_show_title)
pub fn matchday_show_title(
    host: &mut Host,
    title: &[u8],
    auto: bool,
    card: Option<(u8, &[u8])>,
) -> Run<()> {
    match_screen_clear_background(host);
    draw_match_title(host,title,card);
    if let Some((trophies, caption)) = card {
        crate::hd::match_card::show(host, trophies, caption, None);
    }
    host.screen_fade(1)?;
    delay(host, auto, 50)
}

/// The minute ticker under the time bar (`y` 0xef) or in an event panel: "8.Minute", or
/// "ELFMETER" for a penalty; under the time bar the ball marker is plotted.
///
/// Origin: BMMAIN.EXE 1310:2086 (match_ticker_minute)
fn match_ticker_minute(host: &mut Host, live: &LiveView, minute: u8, y: i16, penalty: bool) {
    host.set_font(1);
    fill(host, 0x7f, y - 6, 0xc1, y, 0);
    if minute != 0 {
        let text = if penalty {
            text!(PENALTY).to_vec()
        } else {
            let mut t = minute.to_string().into_bytes();
            // i18n: ctx=ordinal-minute note="mark after the number of the minute of the match in the ticker (what follows directly, without a blank: 'Minute')"
            append_ordinal(&mut t, minute, text!("ordinal-minute", b"."));
            t.extend_from_slice(text!(MINUTE));
            t
        };
        centered(host, &text, 4, 0x140, y, 0x1d, 4);
    }
    if live.ball_x != 0 && y == 0xef && !penalty {
        let (g, rp) = (&mut host.g, &mut host.rp);
        for (yy, c) in [(0xeb, 0x17), (0xec, 0x1d)] {
            Gfx::rastport_set_color(rp, c);
            g.rastport_put_pixel(rp, live.ball_x, yy);
            g.rastport_put_pixel(rp, live.ball_x + 1, yy);
        }
    }
    if y == 239 && !penalty {
        let elapsed = i16::from(if minute > 90 { minute - 90 } else { minute });
        let half = if minute > 90 { 15 } else { 45 };
        // Clear the extra two columns of the original right-hand frame.
        host.g.hd_region(host.screen(), [194, 234, 2, 4], |_, _| {
            crate::hd::Cell::asset(8, 100, 0)
        });
        for (start, reverse, played) in [
            (35, false, elapsed.min(half)),
            (196, true, (elapsed - half).max(0)),
        ] {
            host.g
                .hd_region(host.screen(), [start, 234, 92, 4], |dx, dy| {
                    let dist = if reverse { 91 - dx } else { dx };
                    crate::hd::Cell::asset(
                        8,
                        dx as usize,
                        (dy + if dist * 45 < 92 * played { 5 } else { 0 }) as usize,
                    )
                });
        }
    }
}

/// The time bar at the bottom: the two halves' frames, the played part and the ball marker,
/// then the minute ticker.
///
/// Origin: BMMAIN.EXE 1310:1def (match_draw_time_bar)
fn match_draw_time_bar(host: &mut Host, live: &LiveView, minute: u8) {
    fill(host, 0x24, 0xeb, 0x7d, 0xec, 4);
    fill(host, 0xc2, 0xeb, 0x11e, 0xec, 4);
    for (i, &(x0, y0, x1, y1)) in TIME_BAR_LINES.iter().enumerate() {
        let c = if i > 3 { 7 } else { 1 };
        ui_draw_line(&mut host.g, &mut host.rp, x0, y0, x1, y1, c);
    }
    let progress = |host: &mut Host, x0: i16, x1: i16| {
        ui_draw_line(&mut host.g, &mut host.rp, x0, 0xeb, x1, 0xeb, 0x17);
        ui_draw_line(&mut host.g, &mut host.rp, x0, 0xec, x1, 0xec, 0x1d);
    };
    if minute > 0x2d && minute < 0x5b {
        progress(host, 0x24, 0x7d);
    }
    if minute > 0x69 {
        progress(host, 0x24, 0x40);
    }
    if live.ball_x != 0 && (minute != 0x2e || live.half != 0) {
        progress(host, BALL_START[usize::from(live.half & 1)], live.ball_x);
    }
    match_ticker_minute(host, live, minute, 0xef, false);
}

/// A club name in the score panel, split at the first blank onto two lines when it is wider
/// than 60 pixels.
///
/// Origin: BMMAIN.EXE 2a58:0350 (draw_text_split_two_lines)
fn draw_text_split_two_lines(host: &mut Host, text: &[u8], x0: i16, x1: i16, y: i16) {
    let w = host.g.rastport_text_width(&host.rp, text) as u8;
    if w > 0x3c
        && let Some(i) = text.iter().position(|&c| c == b' ')
    {
        centered(host, &text[..i], x0, x1, y - 5, 1, 0);
        centered(host, &text[i + 1..], x0, x1, y + 1, 1, 0);
        return;
    }
    centered(host, text, x0, x1, y, 1, 0);
}

/// The event counters of manager `m` under the away (`side` 1) or home crest of the panel
/// `row`; the number of players on the pitch is refreshed first.
///
/// Origin: BMMAIN.EXE 2a58:024e (match_draw_manager_bar_stats)
fn match_draw_manager_bar_stats(
    host: &mut Host,
    live: &mut LiveView,
    state: &GameState,
    row: usize,
    m: Option<usize>,
    side: u8,
) {
    let Some(m) = m else { return };
    let side = i16::from(side.min(1));
    let (px, py) = (PANEL_X[row & 3], PANEL_Y[row & 3]);
    let x = side * 0x10 + px + 0x7e;
    fill(host, x, py + 0x4d, x + 10, py + 0x70, 0x0c);
    host.g
        .hd_region(host.screen(), [x, py + 77, 11, 36], |dx, dy| {
            crate::hd::Cell::asset(38, (x - px - 3 + dx) as usize, (dy + 77) as usize)
        });
    live.counters[m & 3][3] = squad_count_starters(state, m);
    let fmt = NumberFormat {
        pad_width: 1,
        ..host.number_format()
    };
    let mut y = py + 0x52;
    for i in 0..5usize {
        let k = if i == 4 && side != 0 { 5 } else { i };
        let text = format_long_thousands(i32::from(live.counters[m & 3][k]), fmt);
        ui_draw_text_at(&mut host.g, &mut host.rp, &text, x, y, 1);
        y += 7;
    }
}

/// MOD2026: the counters of the computer club that plays a manager's club in panel `row`
/// (PRD R13), as (side, values): its side (0 home, 1 away) and yellow cards, red cards,
/// injured players, players on the pitch and chances. The cards, the injured and the players
/// are those of [`Runtime::opponent_match`] (PRD R14); its chances are the ones the
/// manager's panel counts for the other side. `None` when the panel has no computer club or
/// no manager's club.
fn opponent_bar_stats(
    live: &LiveView,
    state: &GameState,
    rt: &Runtime,
    row: usize,
) -> Option<(u8, [u8; 5])> {
    let [home, away] = *live.panel_teams.get(row)?;
    for (side, team, other) in [(0u8, home, away), (1, away, home)] {
        if managers_of(state, team).next().is_some() {
            continue;
        }
        // The last manager of the club, whose column the panel shows.
        let Some(m) = managers_of(state, other).last() else {
            continue;
        };
        let chances = live.counters[m & 3][if side != 0 { 5 } else { 4 }];
        let o = &rt.opponent_match[m & 3];
        let values = [o.yellow_cards, o.red_cards, o.injured, o.players(), chances];
        return Some((side, values));
    }
    None
}

/// MOD2026: draws [`opponent_bar_stats`] of panel `row` in the column under the computer
/// club's crest, which the original leaves empty.
fn match_draw_opponent_bar_stats(
    host: &mut Host,
    live: &LiveView,
    state: &GameState,
    rt: &Runtime,
    row: usize,
) {
    if !is_mod2026() {
        return;
    }
    let Some((side, values)) = opponent_bar_stats(live, state, rt, row) else {
        return;
    };
    let (px, py) = (PANEL_X[row & 3], PANEL_Y[row & 3]);
    let x = i16::from(side) * 0x10 + px + 0x7e;
    fill(host, x, py + 0x4d, x + 10, py + 0x70, 0x0c);
    host.g
        .hd_region(host.screen(), [x, py + 77, 11, 36], |dx, dy| {
            crate::hd::Cell::asset(38, (x - px - 3 + dx) as usize, (dy + 77) as usize)
        });
    let fmt = NumberFormat {
        pad_width: 1,
        ..host.number_format()
    };
    let mut y = py + 0x52;
    for v in values {
        let text = format_long_thousands(i32::from(v), fmt);
        ui_draw_text_at(&mut host.g, &mut host.rp, &text, x, y, 1);
        y += 7;
    }
}

/// The digits of the score of panel `row` (`cup_mode`: a cup match).
///
/// Origin: BMMAIN.EXE 2a58:009d (match_draw_score_digit_pair)
fn match_draw_score_digit_pair(
    host: &mut Host,
    live: &LiveView,
    state: &GameState,
    rt: &Runtime,
    row: usize,
    cup_mode: bool,
) {
    let Some(lm) = rt.live_matches.get(row) else {
        return;
    };
    let (x, y) = (PANEL_X[row & 3], PANEL_Y[row & 3]);
    let goals = |j: usize| -> u8 {
        if cup_mode {
            state.cup_results.as_flattened()[usize::from(lm.row) * 32 + usize::from(lm.slot) + j]
        } else {
            let round = state.competition_rounds[usize::from(lm.row)] as i8;
            let r = (i16::from(lm.row) * 38 + i16::from(round) - 1).clamp(0, 3 * 38 - 1);
            state.league_results.as_flattened().as_flattened()
                [r as usize * 20 + usize::from(lm.slot) + j]
        }
    };
    for (j, dx) in [(0, 0x24), (1, 0x72)] {
        let v = goals(j) % 10;
        blit(
            host,
            live.panel,
            i16::from(v) * 0xe,
            0x72,
            x + dx,
            y + 0x10,
            0xb,
            0xf,
        );
    }
}

/// The two clubs of live match `i`.
fn live_pairing(state: &GameState, rt: &Runtime, i: usize, cup_mode: bool) -> (u8, u8) {
    let lm = rt.live_matches[i];
    if cup_mode {
        let c = usize::from(lm.row) * 32 + usize::from(lm.slot);
        let p = state.cup_pairings.as_flattened();
        (p[c], p[c + 1])
    } else {
        let [h, a] = state.matchday_pairings[usize::from(lm.row)][usize::from(lm.slot / 2)];
        (h, a)
    }
}

/// Every manager whose club is `team`.
pub(super) fn managers_of(state: &GameState, team: u8) -> impl Iterator<Item = usize> + '_ {
    let n = state.active_managers().len();
    (0..n).filter(move |&j| state.managers[j].team == team)
}

// One source for the live panel and Pixel-HD, including the 200000 marker.
fn attendance(
    state: &GameState,
    rt: &Runtime,
    h: u8,
    a: u8,
    row: u8,
    cup_mode: bool,
) -> (u8, i32, Option<i32>) {
    let mut mi = state.manager_index_of_team(h, 0xfe);
    if mi == 0 {
        mi = state.manager_index_of_team(a, 0xfe);
    }
    let mut v = if mi != 0 {
        rt.news_records[usize::from(mi - 1) & 3].spectators
    } else {
        0
    };
    if v > 200_000 {
        v -= 200_000;
    }
    // MOD2026: a league match at a computer club's ground shows the crowd of that
    // club's real stadium instead of "(AUSW.)" (PRD R13).
    let mut ground = None;
    if v == 0 && mi != 0 && !cup_mode && is_mod2026() && managers_of(state, h).next().is_none() {
        let tier = usize::from(row).min(2);
        if let Some(crowd) = home_crowd(state, h, a, state.competition_rounds[tier]) {
            v = crowd;
            ground = stadium_capacity(state, h);
        }
    }
    (mi, v, ground)
}

pub(super) fn scene_venue(
    state: &GameState,
    rt: &Runtime,
    h: u8,
    a: u8,
    comp: u8,
    scorer: Option<u8>,
    options: crate::hd::pixel2::Settings,
) -> crate::hd::pixel2::Venue {
    use crate::hd::pixel2::{MatchContext, clubs::Control};

    let neutral =
        (10..=13).contains(&comp) && bmp_game::cups::mod_neutral_final(state, rt, comp - 10);
    let (_, count, _) = attendance(state, rt, h, a, comp, comp >= 10);
    let manager = managers_of(state, h).next().map(|i| &state.managers[i]);
    let id = |team: u8| match team {
        0..=63 => Some(bmp_game::reputation::club_identity(state, team)),
        64..=199 => Some(team),
        _ => None,
    };
    let reference = stadium_capacity(state, h).and_then(|n| n.try_into().ok());
    let seats = manager
        .map(|m| (m.stadium[0][0].max(0) as u32).saturating_add(m.stadium[1][0].max(0) as u32));
    let derby = match (id(h), id(a)) {
        (Some(x), Some(y)) => matches!(
            (x.min(y), x.max(y)),
            (1, 15)
                | (10, 24)
                | (12, 20)
                | (11, 13)
                | (0, 56)
                | (13, 54)
                | (7, 63)
                | (21, 32)
                | (5, 13)
                | (12, 14)
                | (1, 26)
                | (2, 57)
        ),
        _ => false,
    };
    let ctx = MatchContext {
        home_id: id(h),
        domestic_tier: (h < 64).then(|| rt.tier_of_club(h)),
        home_control: if id(h).is_none() {
            Control::Unknown
        } else if manager.is_some() {
            Control::Manager
        } else {
            Control::Ai
        },
        reference_capacity: reference,
        capacity: if neutral {
            Some(76000)
        } else {
            seats.or(reference)
        },
        attendance: if neutral {
            Some(76000)
        } else if count > 0 || manager.is_some() {
            Some(count.max(0) as u32)
        } else {
            None
        },
        condition: if neutral {
            None
        } else {
            manager.map(|m| m.stadium[5][0].clamp(1, 6) as u8)
        },
        ai_condition_mode: options.ai,
        month: u8::try_from(state.month + 1).ok(),
        weather: options.weather,
        floodlights: options.lights,
        seed: bmp_game::scene_gen::seed_of(state.day_counter, [h, a], comp.into()),
        relegation: rt.relegation_mode != 0,
        derby: derby && !neutral,
        final_match: neutral,
        ..Default::default()
    };
    options.apply(
        ctx.for_chance(comp, scorer.unwrap_or(0), scorer.is_some())
            .venue(),
    )
}

/// The whole live screen: per live match the score panel with both crests (a manager's club
/// shows the cached crest, a computer club its crest picture, cached after the first draw),
/// the club names, the attendance, the managers' counters and the score; then the time bar.
///
/// Origin: BMMAIN.EXE 2a58:042f (match_draw_live_screen), `only_slot` 0xff
fn match_draw_live_screen(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    cup_mode: bool,
) -> Run<()> {
    match_draw_live_screen_slots(ui, state, rt, cup_mode, 0xff)
}

/// MOD2026 (PRD R23): the picture of foreign club `team`'s own crest, `None` outside the mod
/// and with mod data built before these crests (the original's picture of the live match's
/// row is drawn then).
fn mod_foreign_crest(host: &Host, team: u8) -> Option<u16> {
    let pic = bmp_game::mod2026::foreign_crest_picture(team)?;
    (host.mod2026 && host.has_picture(pic)).then_some(pic)
}

/// [`match_draw_live_screen`] for `only_slot` 0xff (every live match) or 0 (only the first
/// one, as the penalty shoot-out draws it).
///
/// Origin: BMMAIN.EXE 2a58:042f (match_draw_live_screen)
fn match_draw_live_screen_slots(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    cup_mode: bool,
    only_slot: u8,
) -> Run<()> {
    let crests = Some(ui.crest_cache());
    let host = &mut *ui.host;
    let live = &mut ui.live;
    host.screen_fade(0)?;
    host.g.rastport_clear(&host.rp, 0);
    let mut badge: u8 = 0;
    live.panel_teams = [[0xff; 2]; 4];
    let shown = if only_slot == 0xff { 4 } else { 1 };
    for i in 0..rt.live_matches.len().min(shown) {
        let (x, y) = (PANEL_X[i], PANEL_Y[i]);
        blit(host, live.panel, 0, 0, x + 3, y, 0x9b, 0x72);
        let (h, a) = live_pairing(state, rt, i, cup_mode);
        live.slots[i] = h;
        live.panel_teams[i] = [h, a];
        for (team, cx, nx0, nx1) in [
            (h, x + 0x16, x + 5, x + 0x4b),
            (a, x + 0x65, x + 0x55, x + 0x99),
        ] {
            let mut own = false;
            for j in managers_of(state, team) {
                own = true;
                if let Some(c) = crests {
                    let screen = host.screen();
                    host.g
                        .blit_bitmap(c, 0x29 * j as i16, 0, screen, cx, y + 0x23, 0x26, 0x26);
                }
            }
            if !own {
                let bx = i16::from(badge.wrapping_mul(0x26) as i8);
                if !live.badges_valid {
                    let pic = if team < 0x40 {
                        u16::from(state.clubs[usize::from(team)].crest & 0x7f) + 0x50
                    } else if let Some(pic) = mod_foreign_crest(host, team) {
                        pic
                    } else {
                        u16::from(rt.live_matches[i].row) + 0x90
                    };
                    if let Ok(bm) = host.load_picture(pic) {
                        let screen = host.screen();
                        host.g
                            .blit_bitmap(bm, 0, 0, screen, cx, y + 0x23, 0x26, 0x26);
                        if let Some(cache) = live.badges {
                            host.g.blit_bitmap(bm, 0, 0, cache, bx, 0, 0x26, 0x26);
                        }
                        host.g.free(bm);
                    }
                } else {
                    blit(host, live.badges, bx, 0, cx, y + 0x23, 0x26, 0x26);
                }
                badge = badge.wrapping_add(1);
            }
            host.set_font(2);
            let name = state.clubs[usize::from(team)].name().to_vec();
            draw_text_split_two_lines(host, &name, nx0, nx1, y + 0x0c);
        }
        let (mi, v, ground) = attendance(state, rt, h, a, rt.live_matches[i].row, cup_mode);
        let mut col = 1;
        let text = if v != 0 {
            let fmt = NumberFormat {
                no_separators: false,
                ..host.number_format()
            };
            let m = &state.managers[usize::from(mi - 1) & 3];
            let capacity = ground.unwrap_or(m.stadium[0][0].wrapping_add(m.stadium[1][0]));
            if capacity == v {
                col = 0x11;
            }
            format_long_thousands(v, fmt)
        } else {
            text!(AWAY).to_vec()
        };
        centered(host, &text, x + 9, x + 0x33, y + 0x63, col, 0);
        for j in managers_of(state, h).collect::<Vec<_>>() {
            match_draw_manager_bar_stats(host, live, state, i, Some(j), 0);
        }
        for j in managers_of(state, a).collect::<Vec<_>>() {
            match_draw_manager_bar_stats(host, live, state, i, Some(j), 1);
        }
        match_draw_opponent_bar_stats(host, live, state, rt, i);
        match_draw_score_digit_pair(host, live, state, rt, i, cup_mode);
    }
    live.badges_valid = true;
    let minute = live.minute;
    match_draw_time_bar(host, live, minute);
    host.screen_fade(1)
}

/// The start of a period: on the first one of the match day the pictures are loaded and the
/// live state is reset; a period shown live draws the score panels and the time bar, moves the
/// ball marker to its half and starts the crowd.
///
/// Origin: BMMAIN.EXE 1310:15db (matchday_play, the pictures) and 1310:2303
/// (match_live_period, 1310:2489..24ef)
pub fn period_start(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &mut Runtime,
    _league_mask: u8,
    cup_mask: u8,
    from: u8,
) -> Run<()> {
    if from == 1 {
        // office_free_bitmaps(1) only frees memory; the port keeps the office bitmaps.
        let host = &mut *ui.host;
        let live = &mut ui.live;
        if live.panel.is_none() {
            live.panel = host.load_picture(0x26).ok();
            live.sprites = host.load_picture(8).ok();
            live.badges = Some(host.blank_bitmap(0x98, 0x26, 0));
        }
        live.badges_valid = false;
        live.counters = [[0; 6]; 4];
        live.slots = [0xff; 4];
        live.dir = -1;
        live.ball_x = 0;
        live.half = 1;
    }
    ui.live.closed = false;
    ui.live.cup_mask = cup_mask;
    ui.live.shown = rt.live_match_shown != 0;
    if !ui.live.shown {
        // The screen comes back without the palette fade (`DS:060c` cleared around the call).
        let fade = std::mem::replace(&mut ui.host.palette_fade, false);
        let on = ui.host.screen_fade(1);
        ui.host.palette_fade = fade;
        on?;
    } else {
        match_draw_live_screen(ui, state, rt, cup_mask != 0)?;
        state.ticker_slots = ui.live.slots;
        // The bar is still the one of the period that ended: the ball moves to its new half
        // afterwards, with the first minute.
        match_draw_time_bar(ui.host, &ui.live, from);
        let live = &mut ui.live;
        live.half = (live.half + 1) % 2;
        live.dir = -live.dir;
        live.ball_x = BALL_START[usize::from(live.half)];
        ui.host.voice_play(1);
    }
    ui.host.input_wait_release()
}

/// The start of `minute` of a period shown live: the wait of the game speed, the minute
/// ticker and the ball marker.
///
/// Origin: BMMAIN.EXE 1310:2303 (match_live_period, 1310:24f9..2550)
pub fn period_minute(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    _rt: &Runtime,
    to: u8,
    minute: u8,
) -> Run<()> {
    if !ui.live.shown {
        return Ok(());
    }
    let speed = state.match_options;
    if !ui.session.auto_play && speed < FAST_SPEED {
        ui.host.delay_ticks(0x26 - i32::from(speed >> 1))?;
    }
    match_ticker_minute(ui.host, &ui.live, minute, 0xef, false);
    if minute < to {
        ui.live.ball_x += 2 * ui.live.dir;
    }
    ui.live.minute = minute;
    Ok(())
}

/// The input poll of `minute`: the mouse event and a key are read (in every minute, shown
/// live or not). The space key or a left click with the pointer at (0, 0) opens the settings
/// screen over the office background ("Einstellungen", where the copy protection may draw
/// from `rng`); the live screen is drawn again afterwards and the engine skips the minute.
/// Otherwise a right click, once a goal scene was played in this program run, shows who built
/// the last goal scene ("Der Erbauer der letzten gespielten Torszene war:" and the author of
/// the `TORE\` file); the OKAY click is then the minute's mouse event, so it reaches the
/// score panels' hit test at the restored pointer position, as in the original.
/// Returns whether the minute was paused.
///
/// Origin: BMMAIN.EXE 1310:2303 (match_live_period, 1310:2550..2571)
pub fn match_pause_poll(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
) -> Run<bool> {
    let button = ui.host.input_poll_mouse()?;
    let key = ui.host.read_key_nowait();
    if key != b' ' && !(ui.host.mouse_xy() == (0, 0) && button == LEFT_DOWN) {
        if button == RIGHT_DOWN && !ui.session.goal_scene_author.is_empty() {
            // i18n: asked SCENE_AUTHOR
            let [l1, l2, l3] = SCENE_AUTHOR.map(|line| text!(line));
            let author = ui.session.goal_scene_author.clone();
            let auto = ui.session.auto_play;
            dialog_okay_auto(ui.host, auto, l1, l2, l3, &author)?;
        }
        return Ok(false);
    }
    office_show_cached_background(ui.host)?;
    ui.lend(rng, rt, |ui| {
        super::disk::screen_settings(ui.host, ui.session, state)
    })?;
    let cup_mode = ui.live.cup_mask != 0;
    match_draw_live_screen(ui, state, rt, cup_mode)?;
    ui.host.screen_fade(1)?;
    Ok(true)
}

/// The manager whose lineup a left click at (`mx`, `my`) opens while pairing `home` vs
/// `away` is played, or `None`. Score panel `k` (scanned while its home club is not 0xff;
/// panel 0 is always tested) has its origin at (`DS:0632[k]`, `DS:063c[k]`); the click has to
/// lie strictly inside the crest row `y + 0x22 .. y + 0x49` and in the home half
/// `x + 0x22 .. x + 0x4c` or the away half `x + 0x63 .. x + 0x8f`. The home club's manager is
/// taken unless the click lies right of `x + 0x63` or the home club has none; then the away
/// club's manager. He has to manage `home` or `away`.
///
/// Origin: BMMAIN.EXE 1310:3314 (match_handle_panel_click, the hit test)
pub(crate) fn panel_click_manager(
    state: &GameState,
    panel_teams: &[[u8; 2]; 4],
    mx: i16,
    my: i16,
    home: u8,
    away: u8,
) -> Option<u8> {
    for (k, &[ph, pa]) in panel_teams.iter().enumerate() {
        if k > 0 && ph == 0xff {
            break;
        }
        let (x, y) = (PANEL_X[k], PANEL_Y[k]);
        // mouse_state[0] (y) is tested against DS:063c, mouse_state[1] (x) against DS:0632.
        let row = y + 0x22 < my && my < y + 0x49;
        let half = (x + 0x22 < mx && mx < x + 0x4c) || (x + 0x63 < mx && mx < x + 0x8f);
        if !(row && half) {
            continue;
        }
        let mut mh = state.manager_index_of_team(ph, 0xff);
        let ma = state.manager_index_of_team(0xff, pa) & 0x7f;
        if mh == 0 && ma == 0 {
            continue;
        }
        if mx > x + 0x63 {
            mh = 0;
        }
        if mh == 0 {
            mh = ma;
        }
        let m = mh.wrapping_sub(1);
        if mh != 0
            && state
                .managers
                .get(usize::from(m))
                .is_some_and(|r| r.team == home || r.team == away)
        {
            return Some(m);
        }
    }
    None
}

/// A left click on a live score panel in a minute of a period (the engine calls this for
/// every pairing of a minute before its last): the panel's manager whose club plays `home`
/// vs `away` gets his lineup screen (2a58:1f75, with the match's cup mask as its
/// competition), after the button was released. Returns the manager; the engine re-plans
/// the rest of his match (`match_reschedule_chances`). The click is the minute's mouse event
/// (`FAR:2ea2`) as the events of earlier pairings left it; the lineup screen ends with no
/// event pending, so one click opens at most one screen.
///
/// Origin: BMMAIN.EXE 1310:3314 (match_handle_panel_click)
#[allow(clippy::too_many_arguments)]
pub fn match_handle_panel_click(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    cup_mask: u8,
    home: u8,
    away: u8,
) -> (Option<u8>, Run<()>) {
    if ui.host.button != LEFT_DOWN {
        return (None, Ok(()));
    }
    let (mx, my) = ui.host.mouse_xy();
    let Some(m) = panel_click_manager(state, &ui.live.panel_teams, mx, my, home, away) else {
        return (None, Ok(()));
    };
    let r = ui
        .host
        .input_wait_release()
        .and_then(|()| match_substitution_screen(ui, state, rt, rng, m, cup_mask));
    (Some(m), r)
}

/// The end of a period: the crowd stops and the screen is cleared; then per played tier the
/// fixtures with the period's results when the tier's option asks for them (after minute 45
/// or 90; the rescheduled games by their own option), and on a cup day the cup results.
///
/// Origin: BMMAIN.EXE 1310:2303 (match_live_period, 1310:2aab..2c94)
pub fn period_end(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    league_mask: u8,
    cup_mask: u8,
    tier: Option<u8>,
    to: u8,
) -> Run<()> {
    if !ui.live.closed {
        ui.live.closed = true;
        if ui.live.shown {
            ui.host.stadium_end();
        }
        fill(ui.host, 0, 0, 0x13f, 0xef, 0);
    }
    match tier {
        Some(t) if league_mask == 0 => {
            if state.options[OPTION_RESCHEDULED] != 0 {
                office_show_cached_background(ui.host)?;
                screen_fixtures(ui.host, ui.session, state, usize::from(t), 2, to, false)?;
            }
        }
        Some(t) => {
            let row = 3 * usize::from(t);
            if (to == 0x2d && state.options[row + OPTION_HALF_TIME] != 0)
                || (to == 0x5a && state.options[row + OPTION_FULL_TIME] != 0)
            {
                office_show_cached_background(ui.host)?;
                screen_fixtures(ui.host, ui.session, state, usize::from(t), 2, to, true)?;
            }
        }
        None if cup_mask != 0 => {
            for c in euro_league::managers_cups(state, period_end_cup_rows(state, cup_mask)) {
                office_show_cached_background(ui.host)?;
                screen_cup_matches(ui.host, ui.session, state, c, to)?;
            }
        }
        None => {}
    }
    Ok(())
}

/// `DS:26cc`, `DS:26d0`, `DS:26d4`, `DS:0102`, `DS:26d8`: the texts of the penalty shoot-out
/// screens.
const SHOOTOUT_TITLE: &[u8] = b"!    Elfmeterschiessen    !";
const VERSUS: &[u8] = b"gegen";
const FINAL_SCORE: &[u8] = b"Endergebnis:";
const SCORE_SEPARATOR: &[u8] = b" : ";
const AFTER_PENALTIES: &[u8] = b"   n.E.";

/// The two clubs of cup pairing `slot` of cup row `cup` centred under `title` on the cleared
/// match background (font 3): the title at y 0x32, the home club at 0x64, "gegen" at 0x80
/// (colour 0x0b), the away club at 0x9c.
fn shootout_clubs_screen(host: &mut Host, state: &GameState, title: &[u8], cup: u8, slot: u8) {
    let c = usize::from(cup) * 32 + usize::from(slot);
    let p = state.cup_pairings.as_flattened();
    let (home, away) = (p[c], p[c + 1]);
    match_screen_clear_background(host);
    let name = |t: u8| state.clubs[usize::from(t)].name().to_vec();
    centered(host, title, 0, 0x140, 0x32, 0x1d, 0xff);
    centered(host, &name(home), 0, 0x140, 0x64, 0x1d, 0xff);
    centered(host, text!(VERSUS), 0, 0x140, 0x80, 0x0b, 0xff);
    centered(host, &name(away), 0, 0x140, 0x9c, 0x1d, 0xff);
}

fn penalty_card(
    host: &mut Host,
    state: &GameState,
    rt: &Runtime,
    cup: u8,
    slot: u8,
    caption: &[u8],
) {
    if rt.relegation_mode != 0 {
        return;
    }
    let [home, away] = state.cup_pairings[usize::from(cup) * 16 + usize::from(slot) / 2];
    let mut names = state.clubs[usize::from(home)].name().to_vec();
    names.extend_from_slice(b" - ");
    names.extend_from_slice(state.clubs[usize::from(away)].name());
    crate::hd::match_card::show(
        host,
        2 << cup,
        caption,
        Some((title_winner_texts(cup + 1).0, &names)),
    );
}

/// The start of a penalty shoot-out with a human club: the "Elfmeterschiessen" screen with
/// both clubs, a click, then the live screen with the first live score panel only (its
/// computer crests loaded afresh).
///
/// Origin: BMMAIN.EXE 1310:356d (match_penalty_shootout, 1310:3633..3856)
pub fn penalty_shootout_start(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &Runtime,
    cup: u8,
    slot: u8,
) -> Run<()> {
    let auto = ui.session.auto_play;
    shootout_clubs_screen(ui.host, state, text!(SHOOTOUT_TITLE), cup, slot);
    penalty_card(ui.host, state, rt, cup, slot, text!(SHOOTOUT_TITLE));
    ui.live.slots = [0xff; 4];
    ui.live.badges_valid = false;
    ui.host.screen_fade(1)?;
    super::widgets::input_wait_click(ui.host, auto)?;
    match_draw_live_screen_slots(ui, state, rt, true, 0)?;
    state.ticker_slots = ui.live.slots;
    Ok(())
}

/// A scored kick of a penalty shoot-out: the score digits of the first live panel (the
/// shoot-out's only pairing) with the kick counted. The kick's ticker event drew the score
/// before the shoot-out counted it.
///
/// Origin: BMMAIN.EXE 1310:356d (match_penalty_shootout, 1310:391c..3942)
pub fn penalty_shootout_goal(ui: &mut ScreenSeason<'_>, state: &GameState, rt: &Runtime) {
    match_draw_score_digit_pair(ui.host, &ui.live, state, rt, 0, true);
}

/// The end of a penalty shoot-out with a human club: after 50 ticks the "Endergebnis:"
/// screen with both clubs and the kicks scored ("4 : 3   n.E."), then a click.
///
/// Origin: BMMAIN.EXE 1310:356d (match_penalty_shootout, 1310:396a..3b5f)
pub fn penalty_shootout_end(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    cup: u8,
    slot: u8,
) -> Run<()> {
    let auto = ui.session.auto_play;
    let host = &mut *ui.host;
    delay(host, auto, 50)?;
    host.screen_fade(0)?;
    shootout_clubs_screen(host, state, text!(FINAL_SCORE), cup, slot);
    let c = usize::from(cup) * 32 + usize::from(slot);
    let r = state.cup_results.as_flattened();
    let fmt = host.number_format();
    let mut buf = format_long_thousands(i32::from(r[c]), fmt);
    buf.extend_from_slice(SCORE_SEPARATOR);
    buf.extend(format_long_thousands(i32::from(r[c + 1]), fmt));
    buf.extend_from_slice(AFTER_PENALTIES);
    centered(host, &buf, 0, 0x140, 0xc8, 0x1d, 0xff);
    let mut result = text!(FINAL_SCORE).to_vec();
    result.push(b' ');
    result.extend(buf);
    penalty_card(host, state, rt, cup, slot, &result);
    host.screen_fade(1)?;
    super::widgets::input_wait_click(host, auto)
}

/// After the last period: the cup results after a shoot-out, the pictures are freed, and the
/// tables of the played tiers whose option asks for them are shown.
///
/// Origin: BMMAIN.EXE 1310:15db (matchday_play, 1310:1a6a..1b9e)
pub fn matchday_results(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    league_mask: u8,
    cup_mask: u8,
    penalties: bool,
    relegation: bool,
) -> Run<()> {
    if penalties {
        for c in euro_league::managers_cups(state, shootout_cup_rows(state, cup_mask, relegation)) {
            office_show_cached_background(ui.host)?;
            screen_cup_matches(ui.host, ui.session, state, c, 0x78)?;
            ui.host.screen_fade(0)?;
        }
    }
    // MOD2026 (PRD R27): after a league match day of the European cups the tables of the
    // cups whose lists were shown, with the day in them.
    if cup_mask > 1 && !relegation {
        for c in euro_league::managers_cups(state, period_end_cup_rows(state, cup_mask)) {
            if euro_league::in_league_phase(state, c) {
                let mut shown = euro_league::with_day_played(state, c);
                office_show_cached_background(ui.host)?;
                screen_euro_league_table(ui.host, ui.session, &mut shown, c)?;
            }
        }
    }
    let live = &mut ui.live;
    for bm in [live.badges.take(), live.panel.take(), live.sprites.take()]
        .into_iter()
        .flatten()
    {
        ui.host.g.free(bm);
    }
    if cup_mask == 0 && league_mask != 0 {
        for t in 0..3usize {
            if (league_mask >> t) & 1 != 0 && state.options[3 * t + OPTION_TABLE] != 0 {
                office_show_cached_background(ui.host)?;
                screen_league_table(ui.host, ui.session, state, t, 0)?;
            }
        }
    }
    // The cup round (cup_round_complete) and its draw screens follow in the logic
    // (SeasonUi::ask_draw, draw_slot, draw_close).
    ui.host.screen_fade(0)
}

/// The cup rows whose list closes a period of a cup day: the DFB-Pokal (`cup_mask` 1) or
/// the masked European rows, when their option asks for them (`DS:0608`, `DS:0609`) or
/// always from day 316 on (the relegation play-off, `DS:07dc > 0x13b`).
///
/// Origin: BMMAIN.EXE 1310:2303 (match_live_period, 1310:2c0e..2c94)
fn period_end_cup_rows(state: &GameState, cup_mask: u8) -> Vec<u8> {
    let show = state.day_counter > 0x13b
        || (cup_mask == 1 && state.options[OPTION_DFB_CUP] != 0)
        || (cup_mask > 1 && state.options[OPTION_EURO_CUPS] != 0);
    if !show {
        Vec::new()
    } else if cup_mask == 1 {
        vec![0]
    } else {
        (1..4u8).filter(|c| (1 << c) & cup_mask != 0).collect()
    }
}

/// The cup rows whose results are shown after a penalty shoot-out: the DFB-Pokal when its
/// option `DS:0608` is set, otherwise the masked European rows when their option `DS:0609`
/// is set or a relegation play-off leg is played (`FAR:57dc`, `relegation`).
///
/// Origin: BMMAIN.EXE 1310:15db (matchday_play, 1310:1a51..1aec)
fn shootout_cup_rows(state: &GameState, cup_mask: u8, relegation: bool) -> Vec<u8> {
    if state.options[OPTION_DFB_CUP] != 0 && cup_mask == 1 {
        return vec![0];
    }
    if !relegation && state.options[OPTION_EURO_CUPS] == 0 {
        return Vec::new();
    }
    (1..4u8).filter(|c| (1 << c) & cup_mask != 0).collect()
}

/// The panel row of the match of `home` (`FAR:5350`) and the y of its event panel.
fn event_panel(live: &LiveView, home: u8) -> (usize, i16) {
    let mut k = 0usize;
    while k < 4 && live.slots[k] != home {
        k += 1;
    }
    (k, ((3 - k as i16) / 2) * 0x71)
}

/// The manager whose club plays on the event's side (the last one, as in the original).
fn side_manager(state: &GameState, e: &TickerEvent) -> Option<usize> {
    let team = if e.side == 0 { e.home } else { e.away };
    let n = state.active_managers().len();
    (0..n).rev().find(|&j| state.managers[j].team == team)
}

// Chances carry the encoded competition. Cards and injuries have only
// the raw row, and synthetic opponent events may not even have that.
fn event_competition(kind: u8, comp: u8, panel_row: Option<u8>, cup: bool) -> u8 {
    if matches!(kind, EVENT_GOAL | EVENT_CHANCE) {
        return comp;
    }
    let row = panel_row.unwrap_or(comp);
    if cup && row < 4 { 10 + row } else { row }
}

/// The event panel of a live ticker event before its logic: the panel with both crests, the
/// managers' portraits and the pitch, the whistle of a card or the injury sound, and for a
/// chance without goal scenes the blinking "Chance f]r ..." text and the goal or miss sound.
/// The chance counters of the panel are counted here.
///
/// Origin: BMMAIN.EXE 2a58:0ca3 (match_ticker_events, up to 2a58:14c0)
pub fn ticker_event_start(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    e: &TickerEvent,
) -> Run<()> {
    let hm = side_manager(state, e);
    let portraits = ui.portraits();
    let auto = ui.session.auto_play;
    let host = &mut *ui.host;
    let live = &mut ui.live;
    let (k, yb) = event_panel(live, e.home);
    fill(host, 0x81, 0xe9, 0xc0, 0xef, 0);
    if hm.is_some_and(|m| squad_count_starters(state, m) == 0) {
        live.event_y = 0;
        return Ok(());
    }
    host.set_font(2);
    fill(host, 0, yb, 0x13f, yb + 0x7e, 0);
    let penalty = e.arg10 != 0 && e.kind != EVENT_RED_CARD;
    let minute = live.minute;
    match_ticker_minute(host, live, minute, yb + 0x77, penalty);
    for i in 0..2 {
        blit(
            host,
            live.sprites,
            0xa3,
            0x66,
            0x73 + 0x4e * i,
            yb + 0x6c,
            0x0d,
            0x0d,
        );
    }
    frame(host, 0, yb, 0x13f, yb + 0x7e, 1);
    for i in 0..2i16 {
        let x = 0xf1 * i;
        fill(host, x + 0x13, yb + 4, x + 0x3a, yb + 0x2b, 0);
        frame(host, x + 0x12, yb + 3, x + 0x3b, yb + 0x2c, 2);
        fill(host, x + 0x13, yb + 0x3c, x + 0x3b, yb + 0x65, 0);
        frame(host, x + 0x12, yb + 0x3b, x + 0x3c, yb + 0x66, 2);
    }
    let n = state.active_managers().len();
    for j in 0..n {
        let team = state.managers[j].team;
        let dx = if team == e.home {
            0x14
        } else if team == e.away {
            0x105
        } else {
            continue;
        };
        let screen = host.screen();
        host.g.blit_bitmap(
            portraits,
            0x29 * j as i16 + 1,
            0,
            screen,
            dx,
            yb + 0x3d,
            0x28,
            0x28,
        );
    }
    let sy = i16::from(yb == 0) * 0x73 + 0x23;
    let sx = (k as i16 & 1) * 0xa1;
    let screen = host.screen();
    host.g
        .blit_bitmap(screen, sx + 0x16, sy, screen, 0x14, yb + 5, 0x26, 0x26);
    host.g
        .blit_bitmap(screen, sx + 0x65, sy, screen, 0x105, yb + 5, 0x26, 0x26);
    blit(host, live.sprites, 0, 0, 0x42, yb + 2, 0xbc, 0x66);
    // Keep PIC 8 for Classic and its three-pixel frame. Populate the HD
    // viewport before any delay or sound can present the empty original pitch.
    if host.mod2026 && host.hd.available {
        let kits = bmp_game::scene_kits::match_colours(state, e.home, e.away);
        let comp = event_competition(
            e.kind, e.comp, rt.live_matches.get(k).map(|m| m.row), live.cup_mask != 0,
        );
        host.hd.venue = scene_venue(
            state, rt, e.home, e.away, comp,
            (e.kind == EVENT_GOAL).then_some(e.side), host.hd.options,
        ).at_minute(minute);
        host.hd.show_midfield(kits);
        crate::hd::scene_region(&mut host.g, screen, yb + 5);
    }
    host.set_font(1);
    match e.kind {
        EVENT_RED_CARD | EVENT_YELLOW_CARD => voice(host, 3)?,
        EVENT_INJURY => voice(host, 4)?,
        _ => {}
    }
    live.event_y = yb + 1;
    live.credits = [None; 4];
    if e.kind == EVENT_INJURY {
        live.pending_injury = Some(*e);
    }
    if e.kind > EVENT_GOAL {
        return Ok(());
    }
    // The chance counters (2a58:11b0).
    let hm8 = hm.map_or(0xff, |m| m as u16);
    for (team, own, other) in [(e.home, 4, 5), (e.away, 5, 4)] {
        let mi = state.manager_index_of_team(team, 0xff);
        if mi != 0 {
            let idx = if u16::from(mi) - 1 == hm8 { own } else { other };
            let c = &mut live.counters[usize::from(mi - 1) & 3][idx];
            *c = c.wrapping_add(1);
        }
    }
    if state.options[9] == 0 {
        fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
        if !auto {
            let att = if e.side == 0 { e.home } else { e.away };
            let mut buf = if e.arg10 == 0 {
                text!(CHANCE_FOR).to_vec()
            } else {
                text!(PENALTY_FOR).to_vec()
            };
            buf.extend_from_slice(state.clubs[usize::from(att)].name());
            buf.extend_from_slice(b" !");
            for _ in 0..4 {
                host.delay_ticks(6)?;
                event_caption(host, &buf, yb + 0x75, 0x0b, 0);
                host.delay_ticks(6)?;
                fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
            }
            voice(host, if e.kind == EVENT_GOAL { 2 } else { 5 })?;
        }
    }
    // With the goal-scene option the logic plays the scene next (SeasonUi::goal_scene).
    Ok(())
}

/// The event panel after the logic: the scorer and the assistant of a human club's chance,
/// the card texts, the waits, the counters, and the panel is cleared again with the score and
/// the time bar redrawn.
///
/// Origin: BMMAIN.EXE 2a58:0ca3 (match_ticker_events, from 2a58:14c0), 1310:322c
/// (match_event_redraw) and 2a58:009d after a chance
pub fn ticker_event_end(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    e: &TickerEvent,
) -> Run<()> {
    if ui.live.event_y == 0 {
        return Ok(());
    }
    let hm = side_manager(state, e);
    let auto = ui.session.auto_play;
    let speed = i32::from(state.match_options);
    let (k, yb) = event_panel(&ui.live, e.home);
    let host = &mut *ui.host;
    let live = &mut ui.live;
    let fmt = host.number_format();
    let (m, pl) = (
        usize::from(e.manager_or_kind) & 3,
        usize::from(e.player_or_minute),
    );
    let player_name = |state: &GameState, m: usize, i: usize| -> Vec<u8> {
        state
            .squads
            .get(m)
            .and_then(|s| s.get(i))
            .map(|s| state.players[usize::from(s.player_id)].name().to_vec())
            .unwrap_or_default()
    };
    let tor_x = 0xf1 * i16::from(e.side.min(1)) + 0x14;
    match e.kind {
        EVENT_CHANCE | EVENT_GOAL => {
            let (att, def) = if e.side == 0 {
                (e.home, e.away)
            } else {
                (e.away, e.home)
            };
            let goal = e.kind == EVENT_GOAL;
            let mut human = 0;
            for am in managers_of(state, att).collect::<Vec<_>>() {
                human = 1;
                let Some(ChanceCredits {
                    scorer: sc,
                    assistant: assist,
                    name_assistant,
                }) = live.credits[am & 3]
                else {
                    continue;
                };
                let mut buf = if goal {
                    blit(host, live.sprites, 0x7c, 0x66, tor_x, yb + 0x3d, 0x27, 0x28);
                    text!(SCORER).to_vec()
                } else {
                    text!(MISSED).to_vec()
                };
                if sc != NOBODY {
                    buf.extend(player_name(state, am, usize::from(sc)));
                } else {
                    buf.extend_from_slice(text!(OWN_GOAL));
                }
                if goal && e.arg10 == 0 && sc != NOBODY {
                    let s = &state.squads[am][usize::from(sc)];
                    let total =
                        i32::from(s.goals[0]) + i32::from(s.goals[1]) + i32::from(s.goals[2]);
                    buf.extend_from_slice(b" (");
                    buf.extend(format_long_thousands(total, fmt));
                    buf.push(b')');
                }
                fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x7a, 0);
                if goal || sc != NOBODY {
                    let y = yb + 0x70 + 5 * i16::from(assist == NOBODY);
                    event_caption(host, &buf, y, 1, 0);
                    if assist != NOBODY && name_assistant {
                        let mut b = text!(ASSIST).to_vec();
                        b.extend(player_name(state, am, usize::from(assist)));
                        event_caption(host, &b, yb + 0x7a, 1, 0);
                    }
                }
            }
            if human == 0 && goal && managers_of(state, def).next().is_some() {
                blit(host, live.sprites, 0x7c, 0x66, tor_x, yb + 0x3d, 0x27, 0x28);
            }
            delay(host, auto, 0x78 - speed)?;
        }
        EVENT_RED_CARD => {
            let mut buf = if e.arg10 != 0 {
                text!(YELLOW_RED_CARD).to_vec()
            } else {
                text!(RED_CARD).to_vec()
            };
            buf.extend(player_name(state, m, pl));
            if let Some(h) = hm {
                live.counters[h & 3][1] = live.counters[h & 3][1].wrapping_add(1);
            }
            blit(host, live.sprites, 0x2a, 0x66, tor_x, yb + 0x3d, 0x28, 0x28);
            fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
            event_caption(host, &buf, yb + 0x75, 0x12, 0x10);
            delay(host, auto, 0x82 - speed)?;
        }
        EVENT_YELLOW_CARD => {
            let mut buf = text!(YELLOW_CARD).to_vec();
            buf.extend(player_name(state, m, pl));
            if let Some(h) = hm {
                live.counters[h & 3][0] = live.counters[h & 3][0].wrapping_add(1);
            }
            blit(host, live.sprites, 0x01, 0x66, tor_x, yb + 0x3d, 0x28, 0x28);
            let cards = state.squads[m].get(pl).map_or(0, |s| s.cards[1]);
            buf.extend_from_slice(b" (");
            buf.extend(format_long_thousands(i32::from(cards), fmt));
            buf.push(b')');
            fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
            event_caption(host, &buf, yb + 0x75, 0x17, 0);
            delay(host, auto, 0x82 - speed)?;
        }
        EVENT_INJURY if ui.live.pending_injury.take().is_some() => {
            draw_injury(ui, state, e)?;
        }
        _ => {}
    }
    let host = &mut *ui.host;
    let live = &mut ui.live;
    host.set_font(2);
    match_draw_manager_bar_stats(host, live, state, k, hm, e.side);
    match_draw_opponent_bar_stats(host, live, state, rt, k);
    // The event's `comp` does not tell a cup match: cards and injuries pass the bare cup row.
    let cup_mode = live.cup_mask != 0;
    event_redraw(ui, state, rt, k, cup_mode, e.kind <= EVENT_GOAL)
}

/// Closes the event panel of score panel `k`: clears it (or redraws everything with three
/// or more panels), then the time bar; with `score` (after a chance) the score digits too.
///
/// Origin: BMMAIN.EXE 1310:322c (match_event_redraw) and 2a58:009d after a chance
fn event_redraw(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    k: usize,
    cup_mode: bool,
    score: bool,
) -> Run<()> {
    let host = &mut *ui.host;
    let live = &mut ui.live;
    let ev = live.event_y;
    live.event_y = 0;
    host.hd.close_scene();
    let panels = live.slots.iter().take_while(|&&s| s != 0xff).count();
    if panels < 3 {
        fill(host, 0, ev - 1, 0x13f, ev + 0x7d, 0);
    } else {
        match_draw_live_screen(ui, state, rt, cup_mode)?;
    }
    let host = &mut *ui.host;
    let live = &ui.live;
    if score && k < 4 {
        match_draw_score_digit_pair(host, live, state, rt, k, cup_mode);
    }
    let minute = live.minute;
    match_draw_time_bar(host, live, minute);
    Ok(())
}

/// The line of a goal in another match: `"<home> - <away>   <goals>:<goals>"`.
fn goal_elsewhere_text(
    state: &GameState,
    teams: [u8; 2],
    goals: [i16; 2],
    fmt: NumberFormat,
) -> Vec<u8> {
    let [home, away] = teams.map(|t| state.clubs[usize::from(t)].name());
    let [home_goals, away_goals] = goals.map(|g| format_long_thousands(i32::from(g), fmt));
    [home, b" - ", away, b"   ", &home_goals, b":", &away_goals].concat()
}

/// A goal in another match of a club marked with "ANZEIGEN" in its info window: the score in
/// the strip of the time bar for 70 ticks, then the time bar again.
///
/// Origin: BMMAIN.EXE 1f9d:0c3b (match_goal_chance, the flash at its end)
pub fn goal_elsewhere(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    teams: [u8; 2],
    goals: [i16; 2],
    minute: u8,
) -> Run<()> {
    let host = &mut *ui.host;
    let fmt = NumberFormat {
        pad_width: 1,
        ..host.number_format()
    };
    let text = goal_elsewhere_text(state, teams, goals, fmt);
    host.set_font(1);
    fill(host, 0, 0xe7, 0x13f, 0xef, 0);
    centered(host, &text, 0, 0x140, 0xed, 0x1d, 0xff);
    host.delay_ticks(70)?;
    fill(host, 0, 0xe7, 0x13f, 0xef, 0);
    match_draw_time_bar(host, &ui.live, minute);
    Ok(())
}

/// Opponent events refer to a fixed roster slot, not a transfer-pool index.
/// A namesake in another club's original squad is not evidence of a transfer.
/// If the source slot is vacant or the player has moved, identify the slot
/// without attributing the event to a substitute or drawing another player.
fn opponent_label(mana: Option<&ManaDat>, state: &GameState, club: u8, slot: u8) -> Vec<u8> {
    let team = state.clubs[usize::from(club)].name();
    if let Some(mana) = mana {
        let name = mana_team_player_name_ptr(mana, state, club, usize::from(slot));
        if !name.trim_ascii().is_empty() {
            let moved = state.players[1..].iter().any(|p| {
                if p.team == club || p.name() != name {
                    return false;
                }
                let Some(other) = state.clubs.get(usize::from(p.team)) else {
                    return false;
                };
                !mana.clubs.iter().any(|c| {
                    c.name_bytes() == other.name()
                        && c.players.iter().any(|n| bmp_formats::mana::c_str(n) == name)
                })
            });
            if !moved {
                return name.to_vec();
            }
        }
    }
    let mut label = team.to_vec();
    let prefix = match bmp_i18n::language() {
        "en" => " (slot ",
        "it" => " (rosa ",
        _ => " (Kader ",
    };
    label.extend_from_slice(format!("{prefix}{})", u16::from(slot) + 1).as_bytes());
    label
}

/// MOD2026: the text of a computer club's card or injury (PRD R14): the event and the
/// player's `name`.
fn opponent_event_text(kind: OpponentEventKind, name: &[u8]) -> Vec<u8> {
    let mut buf = match kind {
        OpponentEventKind::YellowCard => text!(YELLOW_CARD).to_vec(),
        OpponentEventKind::YellowRedCard => text!(YELLOW_RED_CARD).to_vec(),
        OpponentEventKind::RedCard => text!(RED_CARD).to_vec(),
        OpponentEventKind::Injury { .. } => text!(INJURED).to_vec(),
    };
    buf.extend_from_slice(if name.is_empty() {
        text!(UNKNOWN_PLAYER)
    } else {
        name
    });
    if kind == (OpponentEventKind::Injury { substituted: true }) {
        buf.extend_from_slice(text!(SUBSTITUTED));
    }
    buf
}

/// MOD2026: the event panel of a card or an injury of the computer club in a manager's
/// match (PRD R14): the panel, sound, sprite and text of the manager's own event
/// ([`ticker_event_start`], [`ticker_event_end`]) with the player's MANA.DAT name, then the
/// club's counters and the panel is cleared again. A computer club's injured player needs no
/// substitution screen.
pub fn opponent_event(
    ui: &mut ScreenSeason<'_>,
    state: &GameState,
    rt: &Runtime,
    e: &OpponentEvent,
) -> Run<()> {
    let side = u8::from(e.club == e.away);
    let (kind, sprite_x, color, shadow) = match e.kind {
        OpponentEventKind::YellowCard => (EVENT_YELLOW_CARD, 0x01, 0x17, 0),
        OpponentEventKind::YellowRedCard | OpponentEventKind::RedCard => {
            (EVENT_RED_CARD, 0x2a, 0x12, 0x10)
        }
        OpponentEventKind::Injury { .. } => (EVENT_INJURY, 0x53, 0x12, 0x10),
    };
    let start = TickerEvent {
        kind,
        comp: 0,
        slot: 0,
        home: e.home,
        away: e.away,
        arg6: 0,
        player_or_minute: e.player,
        manager_or_kind: e.manager,
        side,
        arg10: u8::from(e.kind == OpponentEventKind::YellowRedCard),
    };
    ticker_event_start(ui, state, rt, &start)?;
    ui.live.pending_injury = None;
    if ui.live.event_y == 0 {
        return Ok(());
    }
    if ui.live.mana.is_none() {
        ui.live.mana = super::load_mana(ui.host).ok();
    }
    let label = opponent_label(ui.live.mana.as_ref(), state, e.club, e.player);
    let text = opponent_event_text(e.kind, &label);
    let auto = ui.session.auto_play;
    let speed = i32::from(state.match_options);
    let (k, yb) = event_panel(&ui.live, e.home);
    let host = &mut *ui.host;
    let live = &ui.live;
    let x = 0xf1 * i16::from(side) + 0x14;
    blit(host, live.sprites, sprite_x, 0x66, x, yb + 0x3d, 0x28, 0x28);
    host.set_font(1);
    fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
    event_caption(host, &text, yb + 0x75, color, shadow);
    delay(host, auto, 0x82 - speed)?;
    host.set_font(2);
    if k < 4 {
        match_draw_opponent_bar_stats(host, live, state, rt, k);
    }
    event_redraw(ui, state, rt, k, e.cup, false)
}

/// The injury text of a ticker event ("Verletzt: <name> (<injury>)").
///
/// Origin: BMMAIN.EXE 2a58:0ca3 (match_ticker_events, 2a58:1cf9..1e2c)
fn draw_injury(ui: &mut ScreenSeason<'_>, state: &GameState, e: &TickerEvent) -> Run<()> {
    let hm = side_manager(state, e);
    let (_, yb) = event_panel(&ui.live, e.home);
    let host = &mut *ui.host;
    let live = &mut ui.live;
    let (m, pl) = (
        usize::from(e.manager_or_kind) & 3,
        usize::from(e.player_or_minute),
    );
    let mut buf = text!(INJURED).to_vec();
    if let Some(s) = state.squads[m].get(pl) {
        buf.extend_from_slice(state.players[usize::from(s.player_id)].name());
        buf.extend_from_slice(b" (");
        // MOD2026 (PRD R42): the mod's list of injuries.
        buf.extend_from_slice(text!(if host.mod2026 {
            bmp_game::stats::mod_injury_name(s.injury)
        } else {
            INJURY_NAMES[usize::from(s.injury) % INJURY_NAMES.len()]
        }));
        buf.push(b')');
    }
    if let Some(h) = hm {
        live.counters[h & 3][2] = live.counters[h & 3][2].wrapping_add(1);
    }
    let tor_x = 0xf1 * i16::from(e.side.min(1)) + 0x14;
    blit(host, live.sprites, 0x53, 0x66, tor_x, yb + 0x3d, 0x28, 0x28);
    host.set_font(1);
    fill(host, 0x0a, yb + 0x6c, 0x136, yb + 0x79, 0);
    event_caption(host, &buf, yb + 0x75, 0x12, 0x10);
    Ok(())
}

/// The injury of a live match outside automatic play: its text, the stretcher animation
/// (when the logic's `random_range(0, 15)` drew 0) or a wait, and the substitution screen.
///
/// Origin: BMMAIN.EXE 2a58:0ca3 (match_ticker_events, 2a58:1cf9..1f3d)
pub fn injury_and_substitution(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    m: u8,
    cup_mode: u8,
    stretcher: bool,
) -> Run<()> {
    // The logic has drawn the stretcher's random number already; the event is the last one.
    let Some(e) = ui.live.pending_injury.take() else {
        return Ok(());
    };
    draw_injury(ui, state, &e)?;
    if stretcher {
        let (_, yb) = event_panel(&ui.live, e.home);
        super::goal_scene::stretcher_animation(ui.host, ui.live.sprites, yb)?;
    } else {
        ui.host.delay_ticks(150)?;
    }
    match_substitution_screen(ui, state, rt, rng, m, cup_mode)
}

/// The lineup screen of manager `m` during a live match (as many players on the pitch as
/// [`Runtime::players_on_pitch`] allows, the substitutions left), over the office
/// background; afterwards the live screen is drawn again.
///
/// Origin: BMMAIN.EXE 2a58:1f75 (match_substitution_screen)
pub fn match_substitution_screen(
    ui: &mut ScreenSeason<'_>,
    state: &mut GameState,
    rt: &mut Runtime,
    rng: &mut Rng,
    m: u8,
    cup_mode: u8,
) -> Run<()> {
    let mi = usize::from(m) & 3;
    let saved = state.current_manager;
    state.current_manager = m as i8;
    office_show_cached_background(ui.host)?;
    ui.host.input_wait_release()?;
    let mut subs = MatchSubs {
        remaining: rt.substitutions_left[mi],
        made: rt.lineup_change_count[mi],
    };
    let (allowed, rules) = (rt.players_on_pitch[mi], rt.lineup_rules);
    let r = ui.lend(rng, rt, |ui| {
        screen_squad_lineup(
            ui.host,
            ui.session,
            state,
            rules,
            allowed,
            cup_mode,
            Some(&mut subs),
        )
    });
    rt.substitutions_left[mi] = subs.remaining;
    rt.lineup_change_count[mi] = subs.made;
    r?;
    let host = &mut *ui.host;
    host.screen_fade(0)?;
    host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
    fill(host, 0, 0, 0x13f, 0xef, 0);
    match_draw_live_screen(ui, state, rt, cup_mode != 0)?;
    ui.host.set_font(2);
    ui.host.input_wait_release()?;
    ui.host.screen_fade(1)?;
    state.current_manager = saved;
    Ok(())
}

/// `UI` strings of the title screens.
const CHAMPIONSHIP: &[u8] = b"Deutsche Meisterschaft";
const WINS_THE_F: &[u8] = b"gewinnt die";
const WINS_THE_M: &[u8] = b"gewinnt den";

/// The competition name and the "gewinnt die"/"gewinnt den" line of the title screen for
/// competition `comp` (see [`screen_title_winner`]).
fn title_winner_texts(comp: u8) -> (&'static [u8], &'static [u8]) {
    match comp {
        0 if crate::package::profile::active().is_some() => {
            (super::tables::league_names()[0], text!(WINS_THE_F))
        }
        0 => (text!(CHAMPIONSHIP), text!(WINS_THE_F)),
        // MOD2026: the leagues that replace the European cups are feminine: "gewinnt die".
        2..=4 if is_mod2026() => (text!(cup_names()[usize::from(comp - 1)]), text!(WINS_THE_F)),
        _ => (
            text!(cup_names()[usize::from(comp - 1) & 3]),
            text!(WINS_THE_M),
        ),
    }
}

/// The title screen of manager `m`'s club winning competition `comp` (0 = the German
/// championship, 1 = the DFB-Pokal, 2..4 = the European cups 1..3): the club name on the
/// flag, "gewinnt die"/"gewinnt den", the trophy (`PIC\50..54.VGA`) and the competition name
/// ("Deutsche Meisterschaft" or `DS:24d8[comp]`); it waits for a click.
///
/// Origin: BMMAIN.EXE 27c2:274d (screen_title_winner)
pub fn screen_title_winner(
    host: &mut Host,
    state: &GameState,
    m: u8,
    comp: u8,
    auto: bool,
) -> Run<()> {
    host.screen_fade(0)?;
    match_screen_clear_background(host);
    if comp <= 1 { package_background(host, 1 << comp, &[], 120); }
    let team = state.managers[usize::from(m) & 3].team;
    let name = state.clubs[usize::from(team)].name().to_vec();
    centered(host, &name, 0, 0x13f, 0x21, 0x1d, 0);
    let (title, wins) = title_winner_texts(comp);
    centered(host, title, 0, 0x13f, 0xdd, 0x1d, 0);
    host.set_font(1);
    centered(host, wins, 0, 0x13f, 0x3c, 0x1d, 0);
    {
        let pic = host.picture(0x32 + u16::from(comp))?;
        let screen = host.screen();
        host.g
            .blit_bitmap(pic, 0, 0, screen, 0x74, 0x54, 0x58, 0x58);
        host.g.free(pic);
    }
    crate::hd::match_card::show(host, 1 << comp, title, Some((&name, wins)));
    host.screen_fade(1)?;
    host.input_wait_release()?;
    super::widgets::input_wait_click(host, auto)?;
    host.g.rastport_clear(&host.rp, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run separately with BMP_CARD_ROOT (portable game) and BMP_CARD_EXPORT (screenshots).
    /// The script supplies no input until Quit. A missing pause would return before it.
    #[test]
    #[ignore]
    fn injury_waits_in_lineup() {
        use crate::game::{Session, office::OfficeBitmaps, start_menu::Pictures};
        use crate::host::ScriptStep;
        let root = std::path::PathBuf::from(std::env::var_os("BMP_CARD_ROOT").unwrap());
        let dir = std::path::PathBuf::from(std::env::var_os("BMP_CARD_EXPORT").unwrap());
        crate::package::command(&root, "poc-check", &["mod2026".to_owned()]).unwrap();
        for modern in [false, true] {
            for side in [0, 1] {
                let name = format!("injury-{}-{side}", if modern { "hd" } else { "classic" });
                let steps = vec![ScriptStep::Wait(10000), ScriptStep::Shot(name.clone()),
                                 ScriptStep::Wait(5000), ScriptStep::Shot(format!("{name}-later")), ScriptStep::Quit];
                let mut h = Host::with_script(&root, steps, &dir, false).unwrap();
                h.mod2026 = true;
                h.enable_display_layer();
                h.hd.modern = modern;
                h.load_palette_slots().unwrap();
                h.g.palette_load_slot(0, 256);
                h.g.video_screen_on();
                crate::game::load_main_pictures(&mut h).unwrap();
                let pics = Pictures::load(&mut h).unwrap();
                let bitmaps = OfficeBitmaps::load(&mut h, 0).unwrap();
                let mut session = Session::new(Rng::new(1));
                let mut ui = ScreenSeason::new(&mut h, &mut session, &pics, &bitmaps);
                ui.live.sprites = Some(ui.host.load_picture(8).unwrap());
                ui.live.slots = [3, 255, 255, 255];
                let mut s = GameState::zeroed();
                s.manager_count = 1;
                s.managers[0].team = if side == 0 { 3 } else { 5 };
                for i in 0..15 {
                    let p = &mut s.squads[0][i];
                    p.player_id = i as u8 + 1;
                    p.lineup_position = i as u8 + 1;
                    p.skills = [50, 60, 50];
                    p.board_row = (i % 8) as i8;
                    p.board_col = 3;
                    s.players[i + 1].position_value = if i == 0 { 0 } else { 60 };
                }
                let mut rt = Runtime::default();
                rt.mod2026 = true;
                rt.players_on_pitch[0] = 11;
                rt.substitutions_left[0] = [3, 0];
                let event = TickerEvent {kind: EVENT_INJURY, comp: 0, slot: 0, home: 3, away: 5,
                    arg6: 0, player_or_minute: 6, manager_or_kind: 0, side, arg10: 0};
                ticker_event_start(&mut ui, &s, &rt, &event).unwrap();
                bmp_game::season::match_ticker_events(&mut s, &mut rt, &mut Rng::new(38), event, &mut ui);
                assert!(ui.quitting(), "match continued without a lineup decision");
                assert_eq!(s.squads[0][6].lineup_position, 0);
                assert_eq!(rt.match_log[0].injuries.len(), 1);
                let shot = |suffix: &str| std::fs::read(dir.join(format!("{name}{suffix}.png"))).unwrap();
                assert_eq!(shot(""), shot("-later"));
            }
        }
    }

    #[test]
    #[ignore]
    fn package_cards_classic() {
        let root = std::path::PathBuf::from(std::env::var_os("BMP_CARD_ROOT").unwrap());
        let id = std::env::var("BMP_CARD_ID").unwrap();
        let dir = std::path::PathBuf::from(std::env::var_os("BMP_CARD_EXPORT").unwrap());
        crate::package::command(&root, "poc-check", std::slice::from_ref(&id)).unwrap();
        let mut h = Host::with_script(&root, Vec::new(), &dir, false).unwrap();
        h.enable_display_layer();
        h.load_palette_slots().unwrap();
        h.g.palette_load_slot(0, 256);
        h.g.video_screen_on();
        let mut frame = crate::display::DisplayFrame::new();
        for (mask, lang, text) in [
            (0, "", b"LIGASPIEL".as_slice()),
            (0, "-en", b"LEAGUE MATCH"),
            (0, "-it", b"PARTITA DI CAMPIONATO"),
            (2, "", crate::package::profile::cup(b"CUP")),
        ] {
            match_screen_clear_background(&mut h);
            draw_match_title(&mut h, text, Some((mask,text)));
            assert!(h.g.to_display(&mut frame));
            crate::video::write_rgb_png(&dir.join(format!("{id}-{mask}{lang}-classic.png")), 640, frame.height as u32, &frame.to_rgb24()).unwrap();
        }
    }

    #[test]
    fn injury_and_card_use_the_same_competition_as_the_attack() {
        for kind in [EVENT_INJURY, EVENT_RED_CARD, EVENT_YELLOW_CARD] {
            for row in 0..=3 {
                assert_eq!(event_competition(kind, 0, Some(row), true), 10 + row);
                assert_eq!(event_competition(kind, row, None, true), 10 + row);
                assert_eq!(event_competition(kind, 0, Some(row), false), row);
            }
        }
        assert_eq!(event_competition(EVENT_GOAL, 11, Some(1), true), 11);
        assert_eq!(event_competition(EVENT_CHANCE, 2, Some(2), false), 2);
    }

    #[test]
    fn winner_panels_hd() {
        let Some(dir) = std::env::var_os("BMP_WINNER_EXPORT") else {
            return;
        };
        let data = bmp_formats::data_dir().unwrap();
        let mut host = Host::with_script(&data, Vec::new(), &data, false).unwrap();
        host.enable_display_layer();
        host.load_palette_slots().unwrap();
        host.g.palette_load_slot(0, 256);
        host.g.video_screen_on();
        let mut frame = crate::display::DisplayFrame::new();
        let mut view = crate::hd::View::new(&data, false);
        let mut unique = std::collections::HashSet::new();
        const S: usize = 6;
        for id in 50..=54 {
            match_screen_clear_background(&mut host);
            let pic = host.picture(id).unwrap();
            let screen = host.screen();
            host.g.blit_bitmap(pic, 0, 0, screen, 116, 84, 88, 88);
            host.g.free(pic);
            assert!(host.g.to_display(&mut frame));
            let hd = view.render(&frame, S);
            let mut rgb = Vec::new();
            for y in 84 * S..172 * S {
                let start = (y * 320 + 116) * S * 3;
                rgb.extend_from_slice(&hd[start..start + 88 * S * 3]);
            }
            assert_eq!(frame.art[84 * 320 + 116], crate::hd::sprite(id, 88, 88)[0]);
            assert!(rgb.iter().any(|&v| v > 200));
            let path = std::path::Path::new(&dir).join(format!("Pokal-{id}.png"));
            let mut png = png::Encoder::new(std::fs::File::create(path).unwrap(), 528, 528);
            png.set_color(png::ColorType::Rgb);
            png.set_depth(png::BitDepth::Eight);
            png.write_header().unwrap().write_image_data(&rgb).unwrap();
            assert!(unique.insert(rgb));
        }
    }

    /// MOD2026: the title screen of a mod game names the real European cups, which a club
    /// wins as "die"; the Champions League is no wider than the name it replaces, the Conference
    /// and the Europa League fit the screen in font 3 (skipped without `BMP_DATA` from there on).
    #[test]
    fn the_title_screen_names_the_real_european_cups() {
        use crate::game::{FLOW, NEWBOLD, centered_fits, euro_gfx};
        use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};
        set_layout(&MOD2026);
        let modded: Vec<_> = (0..5).map(title_winner_texts).collect();
        set_layout(&ORIGINAL);
        let original: Vec<_> = (0..5).map(title_winner_texts).collect();
        let the = |name: &'static [u8], wins: &'static [u8]| (name, wins);
        assert_eq!(
            modded,
            [
                the(b"Deutsche Meisterschaft", b"gewinnt die"),
                the(b"DfB-Pokal", b"gewinnt den"),
                the(b"Champions League", b"gewinnt die"),
                the(b"Conference League", b"gewinnt die"),
                the(b"Europa League", b"gewinnt die"),
            ]
        );
        assert_eq!(
            original,
            [
                the(b"Deutsche Meisterschaft", b"gewinnt die"),
                the(b"DfB-Pokal", b"gewinnt den"),
                the(b"Pokal der Landesmeister", b"gewinnt den"),
                the(b"Pokal der Pokalsieger", b"gewinnt den"),
                the(b"UEFA-Pokal", b"gewinnt den"),
            ]
        );
        let Some(g) = euro_gfx() else {
            eprintln!("skipped: no BMP_DATA");
            return;
        };
        assert!(g.text_width(NEWBOLD, modded[2].0) <= g.text_width(NEWBOLD, original[2].0));
        for (name, wins) in &modded[2..] {
            assert!(g.text_width(FLOW, wins) <= g.text_width(FLOW, WINS_THE_M));
            assert!(centered_fits(&g, NEWBOLD, name, (0, 0x13f), 0..=0x13f));
        }
    }

    #[test]
    fn period_end_shows_the_relegation_list_without_the_option() {
        let mut s = GameState::zeroed();
        s.day_counter = 0x13b;
        assert!(period_end_cup_rows(&s, 2).is_empty());
        assert!(period_end_cup_rows(&s, 1).is_empty());
        s.options[OPTION_EURO_CUPS] = 1;
        assert_eq!(period_end_cup_rows(&s, 0x0e), [1, 2, 3]);
        assert!(period_end_cup_rows(&s, 1).is_empty());
        s.options[OPTION_EURO_CUPS] = 0;
        s.day_counter = 0x13c;
        assert_eq!(period_end_cup_rows(&s, 2), [1]);
        assert_eq!(period_end_cup_rows(&s, 1), [0]);
    }

    #[test]
    fn shootout_lists_follow_the_options_or_the_relegation_leg() {
        let mut s = GameState::zeroed();
        assert!(shootout_cup_rows(&s, 1, false).is_empty());
        assert!(shootout_cup_rows(&s, 2, false).is_empty());
        // FAR:57dc shows the relegation leg's row although DS:0609 is off.
        assert_eq!(shootout_cup_rows(&s, 2, true), [1]);
        s.options[OPTION_DFB_CUP] = 1;
        assert_eq!(shootout_cup_rows(&s, 1, false), [0]);
        assert!(shootout_cup_rows(&s, 0x0a, false).is_empty());
        s.options[OPTION_EURO_CUPS] = 1;
        assert_eq!(shootout_cup_rows(&s, 0x0a, false), [1, 3]);
    }

    /// Two managers: 0 manages club 7 (home of panel 0), 1 manages club 12 (away of panel 1).
    fn panel_state() -> (GameState, [[u8; 2]; 4]) {
        let mut s = GameState::zeroed();
        s.manager_count = 2;
        s.managers[0].team = 7;
        s.managers[1].team = 12;
        (s, [[7, 8], [11, 12], [0xff; 2], [0xff; 2]])
    }

    #[test]
    fn panel_hit_boxes_are_the_crest_halves_of_each_panel() {
        let (s, teams) = panel_state();
        // Panel 0 at (0, 0): home half x 0x23..=0x4b, crest row y 0x23..=0x48.
        assert_eq!(panel_click_manager(&s, &teams, 0x23, 0x23, 7, 8), Some(0));
        assert_eq!(panel_click_manager(&s, &teams, 0x4b, 0x48, 7, 8), Some(0));
        // The bounds are exclusive.
        assert_eq!(panel_click_manager(&s, &teams, 0x22, 0x30, 7, 8), None);
        assert_eq!(panel_click_manager(&s, &teams, 0x4c, 0x30, 7, 8), None);
        assert_eq!(panel_click_manager(&s, &teams, 0x30, 0x22, 7, 8), None);
        assert_eq!(panel_click_manager(&s, &teams, 0x30, 0x49, 7, 8), None);
        // Between the halves and right of the away half nothing happens.
        assert_eq!(panel_click_manager(&s, &teams, 0x50, 0x30, 7, 8), None);
        assert_eq!(panel_click_manager(&s, &teams, 0x8f, 0x30, 7, 8), None);
        // Panel 1 at (0xa1, 0): its away half belongs to manager 1 (club 12).
        assert_eq!(
            panel_click_manager(&s, &teams, 0xa1 + 0x70, 0x30, 11, 12),
            Some(1)
        );
        // Its home half: club 11 has no manager, so the away manager is taken.
        assert_eq!(
            panel_click_manager(&s, &teams, 0xa1 + 0x30, 0x30, 11, 12),
            Some(1)
        );
        // Panel 2 (y 0x73) is not tested: the scan stops at its 0xff.
        assert_eq!(
            panel_click_manager(&s, &teams, 0x30, 0x73 + 0x30, 7, 8),
            None
        );
    }

    #[test]
    fn panel_click_away_half_takes_the_away_manager() {
        let (mut s, mut teams) = panel_state();
        // Both clubs of panel 0 human: manager 0 at home (7), manager 1 away (12).
        teams[0] = [7, 12];
        s.managers[1].team = 12;
        assert_eq!(panel_click_manager(&s, &teams, 0x30, 0x30, 7, 12), Some(0));
        assert_eq!(panel_click_manager(&s, &teams, 0x70, 0x30, 7, 12), Some(1));
        // An away-half click on a panel whose away club has no manager finds nobody.
        teams[0] = [7, 8];
        assert_eq!(panel_click_manager(&s, &teams, 0x70, 0x30, 7, 8), None);
    }

    #[test]
    fn panel_click_needs_the_manager_in_the_pairing_being_played() {
        let (s, teams) = panel_state();
        // The click on panel 0 is only taken while manager 0's pairing (club 7) is played.
        assert_eq!(panel_click_manager(&s, &teams, 0x30, 0x30, 3, 4), None);
        assert_eq!(panel_click_manager(&s, &teams, 0x30, 0x30, 4, 7), Some(0));
        // Panel 0 is tested even when no panel is registered (the original's do-while).
        let none = [[0xff; 2]; 4];
        assert_eq!(panel_click_manager(&s, &none, 0x30, 0x30, 7, 8), None);
    }

    #[test]
    fn goal_elsewhere_line_names_the_match_and_its_score() {
        let mut s = GameState::zeroed();
        s.clubs[4].name[..8].copy_from_slice(b"DORTMUND");
        s.clubs[70].name[..5].copy_from_slice(b"PARIS");
        let fmt = NumberFormat {
            pad_width: 1,
            ..NumberFormat::default()
        };
        assert_eq!(
            goal_elsewhere_text(&s, [4, 70], [1, 0], fmt),
            b"DORTMUND - PARIS   1:0"
        );
    }

    #[test]
    fn opponent_booking_distinguishes_namesakes_transfers_and_empty_slots() {
        use bmp_formats::mana::FILE_SIZE;
        let mut mana = ManaDat::parse(&vec![0; FILE_SIZE]).unwrap();
        let mut state = GameState::zeroed();
        for (i, club) in [(0, b"ABC"), (1, b"XYZ")] {
            mana.clubs[i].name[..3].copy_from_slice(club);
            state.clubs[i].name[..3].copy_from_slice(club);
        }
        mana.clubs[0].players[4][..4].copy_from_slice(b"MEER");
        state.players[1].name[..4].copy_from_slice(b"MEER");
        state.players[1].team = 1;
        let label = |m: &ManaDat, slot| opponent_label(Some(m), &state, 0, slot);
        assert_eq!(label(&mana, 4), b"ABC (Kader 5)");
        mana.clubs[1].players[9][..4].copy_from_slice(b"MEER");
        assert_eq!(
            opponent_event_text(OpponentEventKind::YellowCard, &label(&mana, 4)),
            b"Gelbe Karte: MEER"
        );
        assert_eq!(label(&mana, 19), b"ABC (Kader 20)");
        assert_eq!(opponent_label(None, &state, 0, 4), b"ABC (Kader 5)");
    }

    /// MOD2026: the text of a computer club's event names the player.
    #[test]
    fn the_event_text_of_a_computer_club_names_the_player() {
        use OpponentEventKind::*;
        assert_eq!(
            opponent_event_text(YellowCard, b"KIMMICH"),
            b"Gelbe Karte: KIMMICH"
        );
        assert_eq!(opponent_event_text(RedCard, b"TAH"), b"Rote Karte: TAH");
        assert_eq!(
            opponent_event_text(YellowRedCard, b"TAH"),
            b"Gelb-Rote Karte: TAH"
        );
        assert_eq!(
            opponent_event_text(Injury { substituted: true }, b"NEUER"),
            b"Verletzt: NEUER (Wechsel)"
        );
        assert_eq!(
            opponent_event_text(Injury { substituted: false }, b""),
            b"Verletzt: Ein Spieler"
        );
    }

    /// MOD2026: the computer club's column shows its cards, injured players and players of
    /// the match and the chances the manager's panel counted for the other side.
    #[test]
    fn the_computer_club_of_a_panel_shows_its_chances() {
        let (s, teams) = panel_state();
        let mut rt = Runtime::default();
        rt.opponent_match[0].yellow_cards = 2;
        rt.opponent_match[1].red_cards = 1;
        rt.opponent_match[1].injured = 4;
        rt.opponent_match[1].missing = 2;
        let rt = &rt;
        let mut live = LiveView {
            panel_teams: teams,
            ..LiveView::default()
        };
        // Manager 0 (home of panel 0): 3 own chances, 2 of the visitor.
        live.counters[0] = [1, 0, 0, 11, 3, 2];
        // Manager 1 (away of panel 1): 4 chances of the home club, 5 own.
        live.counters[1] = [0, 1, 0, 10, 4, 5];
        assert_eq!(
            opponent_bar_stats(&live, &s, rt, 0),
            Some((1, [2, 0, 0, 11, 2]))
        );
        assert_eq!(
            opponent_bar_stats(&live, &s, rt, 1),
            Some((0, [0, 1, 4, 9, 4]))
        );
        // No panel, and a panel of two computer clubs.
        assert_eq!(opponent_bar_stats(&live, &s, rt, 2), None);
        assert_eq!(opponent_bar_stats(&live, &s, rt, 4), None);
        live.panel_teams[2] = [20, 21];
        assert_eq!(opponent_bar_stats(&live, &s, rt, 2), None);
        // Two managers' clubs against each other: both columns are the managers' own.
        live.panel_teams[3] = [7, 12];
        assert_eq!(opponent_bar_stats(&live, &s, rt, 3), None);
    }

    #[test]
    fn event_panels_of_the_first_two_rows_lie_in_the_lower_half() {
        let live = LiveView {
            slots: [7, 9, 11, 0xff],
            ..LiveView::default()
        };
        assert_eq!(event_panel(&live, 7), (0, 0x71));
        assert_eq!(event_panel(&live, 9), (1, 0x71));
        assert_eq!(event_panel(&live, 11), (2, 0));
        // A club without a panel runs off the end: row 4, top half.
        assert_eq!(event_panel(&live, 3), (4, 0));
    }

    #[test]
    fn the_side_manager_is_the_last_one_of_the_club() {
        let mut s = GameState::zeroed();
        s.manager_count = 3;
        s.managers[0].team = 5;
        s.managers[1].team = 8;
        s.managers[2].team = 5;
        let e = |side| TickerEvent {
            kind: EVENT_GOAL,
            comp: 0,
            slot: 0,
            home: 5,
            away: 8,
            arg6: side,
            player_or_minute: 10,
            manager_or_kind: 0,
            side,
            arg10: 0,
        };
        assert_eq!(side_manager(&s, &e(0)), Some(2));
        assert_eq!(side_manager(&s, &e(1)), Some(1));
        s.managers[1].team = 9;
        assert_eq!(side_manager(&s, &e(1)), None);
    }
}

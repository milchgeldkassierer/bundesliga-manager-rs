//! The message viewer `screen_messages` 4091:05c4 (`docs/re/logic/news.md` §6.4): the office
//! mail (the inbox of the current manager, three messages per page, scrolled one message at a
//! time) and the single message shown at once by `message_post`.
//!
//! The inbox is [`GameState::messages`] (`FAR:5524`), its length [`GameState::message_counts`]
//! (`DS:0618`); messages are added and removed by [`bmp_game::news::message_post`] and
//! [`bmp_game::news::message_delete`]. The viewer itself never changes the inbox.

use bmp_game::state::GameState;

use bmp_i18n::text;

use crate::gfx::{
    BitmapId, ui_draw_frame, ui_draw_line, ui_draw_text_centered_shadow, ui_fill_rect,
};
use crate::host::{Host, LEFT_DOWN, LEFT_UP, Run};

/// `DS:2694`: the text of an empty inbox.
const NO_MESSAGE: &[u8] = b"Keine Nachricht vorhanden.";
/// `y` of the first line of the first panel.
const FIRST_LINE_Y: i16 = 0x7a;
/// Messages per page (one per panel).
const PAGE_ROWS: u8 = 3;
/// The index value "exit" of the paging loop.
const EXIT: i16 = 0xff;

/// The HD view shows the three message panels in the dark blue of its other panels, so that the
/// text stands out from the ground. The VGA picture keeps the original's colours.
fn hd_panels(host: &mut Host) {
    let (w, h) = crate::hd::MESSAGE_PANEL;
    for k in 0..3i16 {
        let (bitmap, y) = (host.rp.bitmap, 0x71 + 41 * k);
        host.g.hd_panel(bitmap, 0x3a, y, w as i16, h.into(), 8);
    }
}

fn fill(host: &mut Host, x0: i16, y0: i16, x1: i16, y1: i16, color: u8) {
    ui_fill_rect(&mut host.g, &mut host.rp, x0, y0, x1, y1, color);
}

#[allow(clippy::too_many_arguments)]
fn blit(host: &mut Host, src: BitmapId, sx: i16, sy: i16, dx: i16, dy: i16, w: i16, h: i16) {
    let screen = host.screen();
    host.g.blit_bitmap(src, sx, sy, screen, dx, dy, w, h);
}

/// Waits for a click on the message strip and returns `(y - 0x6c) / 0x29`: 0 up, 1 exit,
/// 2 down (3 for the strip's last pixel row, which no button handles); automatic play exits.
///
/// Origin: BMMAIN.EXE 4091:0aaa (ui_messages_wait_button)
fn ui_messages_wait_button(host: &mut Host, auto: bool) -> Run<i16> {
    if auto {
        return Ok(1);
    }
    loop {
        let ev = host.input_poll_mouse()?;
        if ev != LEFT_DOWN {
            continue;
        }
        let (x, y) = host.mouse_xy();
        if y > 0x6b && y < 0xe8 && x > 0xf5 && x < 0x106 {
            return Ok((y - 0x6c) / 0x29);
        }
    }
}

/// The lines of a message up to its NUL: the `^`-terminated parts (text after the last `^`
/// is not drawn).
fn message_lines(text: &[u8]) -> Vec<&[u8]> {
    let text = text.split(|&c| c == 0).next().unwrap_or(&[]);
    let mut parts: Vec<&[u8]> = text.split(|&c| c == b'^').collect();
    parts.pop();
    parts
}

/// What a click on the strip does to the paging loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Click {
    /// Nothing to scroll (or no button): wait for the next click.
    Again,
    /// Leave the viewer.
    Exit,
    /// Clear the panels and continue the loop with the index `i` (incremented before the
    /// next message is drawn).
    Page(i16),
}

/// The paging rules of `screen_messages`: `i` is the index of the last message drawn, `row`
/// the messages on the page, `count` the inbox length. "Up" needs `i > 2` and goes back
/// `row + 1` (not below -1), "down" needs a message after `i` and goes back 2: a full page
/// scrolls by one message either way.
///
/// Origin: BMMAIN.EXE 4091:05c4 (screen_messages, 4091:0986..09cf)
fn messages_click(sel: i16, i: i16, row: u8, count: u8) -> Click {
    match sel {
        0 if i > 2 => Click::Page((i - (i16::from(row) + 1)).max(-1)),
        1 => Click::Exit,
        2 if i16::from(count) > i + 1 => Click::Page(i - 2),
        _ => Click::Again,
    }
}

/// MOD2026 (PRD R45): [`messages_click`] by whole pages: "down" goes on with the message after
/// the page, "up" with the three before it, so that no message shows twice on the way.
fn mod_messages_click(sel: i16, i: i16, row: u8, count: u8) -> Click {
    let first = i + 1 - i16::from(row);
    match sel {
        0 if first > 0 => Click::Page((first - 1 - i16::from(PAGE_ROWS)).max(-1)),
        1 => Click::Exit,
        2 if i16::from(count) > i + 1 => Click::Page(i),
        _ => Click::Again,
    }
}

/// The message viewer. With `single`, it shows only that message; without, the inbox of
/// the current manager (`FAR:304a`) from the newest message on, or "Keine Nachricht
/// vorhanden." when it is empty. Every `^`-terminated line of a message is drawn centred
/// (the date line in colour 0x19 and 2 pixels apart, the others in 0x18), text after the
/// last `^` is not drawn, and every message starts its own panel. The strip of `PIC\2.VGA`
/// scrolls ([`messages_click`]) and exits; with `single`, "down" exits as well when the inbox
/// holds more than one message. The background is restored from VRAM page 2.
///
/// `count` is `DS:0618[FAR:304a]` (also used in the `single` case) and `inbox` the messages
/// `FAR:5524[FAR:304a * 20..]`; a missing entry below `count` draws nothing.
///
/// Origin: BMMAIN.EXE 4091:05c4 (screen_messages)
pub(super) fn screen_messages(
    host: &mut Host,
    inbox: &[bmp_formats::savegame::StringEntry],
    count: u8,
    single: Option<&[u8]>,
    auto: bool,
) -> Run<()> {
    let pic = host.picture(2)?;
    fill(host, 0x3b, 0x72, 0xf5, 0xea, 4);
    ui_draw_frame(&mut host.g, &mut host.rp, 0x39, 0x70, 0x106, 0xea, 7);
    for k in 0..3i16 {
        let d = 41 * k;
        let (g, rp) = (&mut host.g, &mut host.rp);
        let l = |v: i16| v as u8;
        ui_draw_line(g, rp, 0x3a, l(0x71 + d), 0xf2, l(0x71 + d), 1);
        ui_draw_line(g, rp, 0x3a, l(0x71 + d), 0x3a, l(0x97 + d), 1);
        ui_draw_line(g, rp, 0x3b, l(0x98 + d), 0xf3, l(0x98 + d), 7);
        ui_draw_line(g, rp, 0xf3, l(0x72 + d), 0xf3, l(0x98 + d), 7);
    }
    hd_panels(host);
    blit(host, pic, 0, 0, 0xf5, 0x71, 0x12, 0x7a);
    host.set_font(1);
    host.screen_fade(1)?;
    let mut i: i16 = 0;
    let mut y = FIRST_LINE_Y;
    let mut row: u8 = 0;
    loop {
        let text = match single {
            Some(t) => Some(t),
            None => usize::try_from(i)
                .ok()
                .and_then(|j| inbox.get(j))
                .map(|e| e.bytes.as_slice()),
        };
        if let Some(text) = text {
            let mut first = true;
            for line in message_lines(text) {
                let color = if first { 0x19 } else { 0x18 };
                ui_draw_text_centered_shadow(
                    &mut host.g,
                    &mut host.rp,
                    line,
                    0x3a,
                    0xf5,
                    y,
                    color,
                    0,
                );
                y += 8 + if first { 2 } else { 0 };
                first = false;
            }
        }
        row += 1;
        y += 7;
        if count == 0 && single.is_none() {
            ui_draw_text_centered_shadow(
                &mut host.g,
                &mut host.rp,
                text!(NO_MESSAGE),
                0x3a,
                0xf5,
                0xb1,
                1,
                0,
            );
            i = -1;
        }
        if row == PAGE_ROWS || i16::from(count) - i - 1 == 0 || single.is_some() {
            let page = loop {
                let sel = ui_messages_wait_button(host, auto)?;
                let dy = sel * 0x28 + i16::from(sel == 2);
                let h = 0x28 + i16::from(sel == 2);
                blit(host, pic, 0x13, dy, 0xf5, 0x71 + dy, 0x12, h);
                while !auto && host.input_poll_mouse()? != LEFT_UP {}
                blit(host, pic, 0, dy, 0xf5, 0x71 + dy, 0x12, h);
                let click = if host.mod2026 {
                    mod_messages_click(sel, i, row, count)
                } else {
                    messages_click(sel, i, row, count)
                };
                match click {
                    Click::Again => {}
                    Click::Exit => break EXIT,
                    Click::Page(next) => break next,
                }
            };
            i = page;
            if i != EXIT {
                for k in 0..3i16 {
                    fill(host, 0x3b, 0x72 + 41 * k, 0xf0, 0x97 + 41 * k, 4);
                }
                hd_panels(host);
            }
            y = FIRST_LINE_Y;
            row = 0;
        }
        i += 1;
        if i16::from(count) <= i || single.is_some() {
            break;
        }
    }
    if let Some(work) = host.ui.work {
        let screen = host.screen();
        host.g
            .blit_bitmap_or_restore_page2(work, 0x39, 0x6e, screen, 0x39, 0x6e, 0xce, 0x89);
    }
    host.g.free(pic);
    Ok(())
}

/// The office mail of the current manager (`screen_messages(NULL)`), its newest `limit`
/// messages.
///
/// Origin: BMMAIN.EXE 4091:05c4 (screen_messages)
pub(super) fn screen_messages_inbox(
    host: &mut Host,
    state: &GameState,
    limit: u8,
    auto: bool,
) -> Run<()> {
    let m = (state.current_manager as usize).min(3);
    let inbox = state.messages.get(m).map_or(&[][..], Vec::as_slice);
    let count = state.message_counts[m].min(limit);
    screen_messages(host, inbox, count, None, auto)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_text_keeps_the_lines_before_the_last_separator() {
        let parts = message_lines(b"1. Juli 1968^Kuntz h{ngt^die Schuhe an den Nagel.^rest");
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[2], b"die Schuhe an den Nagel.");
        assert!(message_lines(b"no separator").is_empty());
        assert_eq!(message_lines(b"a^b^\0c^"), [b"a", b"b"]);
    }

    /// MOD2026 (PRD R39): the lines of the mail about new advertising offers lie within the
    /// part of a panel that paging clears (font 1, centred on 0x3a..0xf5, cleared from 0x3b
    /// to 0xf0), also with the widest amounts (skipped without `BMP_DATA`). The original's
    /// widest mail line, "In der neuen Komfortbewertung", does not.
    #[test]
    fn the_mail_about_new_offers_fits_the_panel() {
        use crate::game::{FLOW, centered_fits, euro_gfx};
        use bmp_game::sponsors::{OpenOffers, new_offers_mail_lines};
        let Some(g) = euro_gfx() else {
            eprintln!("skipped: no BMP_DATA");
            return;
        };
        let cases = [
            OpenOffers {
                free: [1, 6],
                best: [8_888_888, 888_888],
            },
            OpenOffers {
                free: [0, 1],
                best: [0, 888_888],
            },
        ];
        for open in cases {
            for line in new_offers_mail_lines(&open) {
                let shown = String::from_utf8_lossy(&line).into_owned();
                assert!(
                    centered_fits(&g, FLOW, &line, (0x3a, 0xf5), 0x3c..=0xef),
                    "{shown}"
                );
            }
        }
    }

    /// MOD2026 (PRD R45): so do the lines of the mails about the transfer list and the full
    /// hundreds, with every name of the mod's and the original's players (skipped without
    /// `BMP_DATA`).
    #[test]
    fn the_mails_about_players_fit_the_panel() {
        use crate::game::{FLOW, centered_fits, euro_gfx};
        use bmp_formats::mana::ManaDat;
        use bmp_game::archive::{Feat, Milestone};
        use bmp_game::mod_mail::milestone_lines;
        let Some(g) = euro_gfx() else {
            eprintln!("skipped: no BMP_DATA");
            return;
        };
        let fits = |line: &[u8]| {
            let shown = String::from_utf8_lossy(line).into_owned();
            assert!(
                centered_fits(&g, FLOW, line, (0x3a, 0xf5), 0x3c..=0xef),
                "{shown}"
            );
        };
        fits(bmp_game::mod_mail::TRANSFERS_HEAD);
        fits(b"3 TOR, 3 ABW, 3 MIT, 3 ANG");
        let mut names: Vec<Vec<u8>> = (0..=u8::MAX)
            .flat_map(|club| (0..40).map_while(move |n| bmp_game::mod2026::squad_name(club, n)))
            .map(<[u8]>::to_vec)
            .collect();
        assert!(names.len() > 1000);
        let mana = bmp_formats::data_dir().map(|dir| std::fs::read(dir.join("MANA.DAT")).unwrap());
        let mana = ManaDat::parse(&mana.unwrap()).unwrap();
        for club in &mana.clubs {
            names.extend((0..40).map_while(|n| club.player_name_bytes(n).map(<[u8]>::to_vec)));
        }
        for name in &names {
            fits(&[b"Bester: ", &name[..], b" (88)"].concat());
        }
        for feat in [
            Feat::Games,
            Feat::Goals,
            Feat::Assists,
            Feat::Yellow,
            Feat::Red,
        ] {
            let milestone = Milestone {
                player: 1,
                feat,
                count: 800,
            };
            for line in milestone_lines(&names[0], &milestone) {
                fits(&line);
            }
        }
    }

    /// MOD2026 (PRD R39): the office opens the inbox with the mail about new advertising
    /// offers while its screen is still off; the viewer switches the screen on and waits
    /// for the exit button. Needs `BMP_DATA`.
    #[test]
    fn the_inbox_with_the_offers_mail_is_shown_on_a_screen_that_is_on() {
        use crate::host::parse_script;
        use bmp_game::mod_mail::{ModSwitches, new_offers};
        use bmp_game::sponsors::NEW_OFFERS_HEAD;
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let script = parse_script("wait 300\nshot mail\nclick 254 170\nwait 300\n").unwrap();
        let shots = std::env::temp_dir().join(format!("bmp-offers-mail-{}", std::process::id()));
        std::fs::create_dir_all(&shots).unwrap();
        let mut host = Host::with_script(&data, script, &shots, false).unwrap();
        let mut state = GameState::program_start();
        state.manager_count = 1;
        state.current_manager = 0;
        // Manager 0's first shirt offer and first board offer; every slot is free.
        state.far_002e[..4].copy_from_slice(&85_000i32.to_le_bytes());
        state.far_002e[40..44].copy_from_slice(&21_000i32.to_le_bytes());
        assert!(new_offers(&mut state, ModSwitches::default()));
        assert_eq!(state.far_56e2[0], 1, "the office opens the inbox");
        let lines = message_lines(&state.messages[0][0].bytes);
        assert_eq!(lines[1], NEW_OFFERS_HEAD);
        assert_eq!(lines[2], b"Trikot frei: bis 85.000 \xd5");
        assert_eq!(lines[3], b"6 Banden frei: bis 21.000 \xd5 ");

        host.screen_fade(0).unwrap();
        assert!(host.g.blanked);
        screen_messages_inbox(&mut host, &state, u8::MAX, false).unwrap();
        assert_eq!(
            host.script_clicks_left(),
            0,
            "the viewer waited for the click"
        );
        assert!(!host.g.blanked, "the mail is read on a screen that is on");
        std::fs::remove_dir_all(&shots).unwrap();
    }

    #[test]
    fn up_needs_a_message_before_the_page_and_scrolls_by_one() {
        // Messages 0..2 shown: nothing above.
        assert_eq!(messages_click(0, 2, 3, 5), Click::Again);
        // Messages 1..3 shown: i 3 - 4 = -1, so the next page starts at 0.
        assert_eq!(messages_click(0, 3, 3, 5), Click::Page(-1));
        // Messages 2..4 shown: next page starts at 1.
        assert_eq!(messages_click(0, 4, 3, 5), Click::Page(0));
        // A short page never goes below -1.
        assert_eq!(messages_click(0, 3, 1, 4), Click::Page(1));
    }

    #[test]
    fn down_needs_a_message_after_the_page_and_scrolls_by_one() {
        // Messages 0..2 of 5 shown: i 2 - 2 = 0, the next page starts at 1.
        assert_eq!(messages_click(2, 2, 3, 5), Click::Page(0));
        // The last message is shown: nothing below.
        assert_eq!(messages_click(2, 4, 3, 5), Click::Again);
        assert_eq!(messages_click(2, 2, 3, 3), Click::Again);
        // Empty inbox (i = -1).
        assert_eq!(messages_click(2, -1, 1, 0), Click::Again);
        assert_eq!(messages_click(0, -1, 1, 0), Click::Again);
    }

    /// MOD2026 (PRD R45): five messages are the pages 0..2 and 3..4, back and forth.
    #[test]
    fn the_mod_turns_whole_pages() {
        assert_eq!(mod_messages_click(0, 2, 3, 5), Click::Again);
        assert_eq!(mod_messages_click(2, 2, 3, 5), Click::Page(2));
        assert_eq!(mod_messages_click(2, 4, 2, 5), Click::Again);
        assert_eq!(mod_messages_click(0, 4, 2, 5), Click::Page(-1));
        assert_eq!(mod_messages_click(0, 6, 1, 7), Click::Page(2));
        assert_eq!(mod_messages_click(1, 2, 3, 5), Click::Exit);
        // An empty inbox.
        assert_eq!(mod_messages_click(2, -1, 1, 0), Click::Again);
        assert_eq!(mod_messages_click(0, -1, 1, 0), Click::Again);
    }

    #[test]
    fn exit_and_the_last_pixel_row() {
        assert_eq!(messages_click(1, 2, 3, 5), Click::Exit);
        assert_eq!(messages_click(3, 2, 3, 5), Click::Again);
    }

    #[test]
    fn a_single_message_exits_with_down_only_when_the_inbox_has_more() {
        // The single case runs with i = 0: down pages (and the loop then leaves).
        assert_eq!(messages_click(2, 0, 1, 2), Click::Page(-2));
        assert_eq!(messages_click(2, 0, 1, 1), Click::Again);
    }
}

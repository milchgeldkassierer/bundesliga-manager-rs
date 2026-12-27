//! Package selection before a career. No package can be changed through this
//! screen after a manager has joined the game.
use super::{Session, graphics, load_game, office_show_cached_background, start_menu::Pictures};
use crate::gfx::{ui_draw_line, ui_draw_text_at, ui_draw_text_centered_shadow, ui_fill_rect};
use crate::host::{Host, LEFT_DOWN, Quit, Run};
use crate::package;
use bmp_game::state::{Club, GameState};

const BUTTONS: [i16; 4] = [46, 95, 144, 193];
const HEADER: i16 = BUTTONS[0];
const TOP: i16 = HEADER + 22;
const BOTTOM: i16 = BUTTONS[3] + 40;
const ROW: i16 = (BOTTOM - TOP) / VISIBLE as i16;
const _: () = assert!(TOP + ROW * VISIBLE as i16 == BOTTOM);
const VISIBLE: usize = 5;
const LEFT: i16 = 77;
const ARROW: i16 = 282;

fn icon(h: &mut Host, i: usize, pressed: bool) {
    let code = [0x96, 31, 0x2000, 5][i] | if pressed { i16::MIN } else { 0 };
    h.ui.draw_button(&mut h.g, &mut h.rp, 6, BUTTONS[i], 0, code, false, 8);
    if i == 2 {
        graphics::icon(h, 15, BUTTONS[i] + 9);
    }
}

const COLUMNS: usize = 28;
const TEXT_WIDTH: i16 = ARROW - LEFT - 8;

// Break the encoded text once for both renderers. Font 1 has variable
// advances, so also respect the pixel width of the bank panel.
fn wrap(bytes: &[u8], fits: impl Fn(&[u8]) -> bool) -> (&[u8], &[u8]) {
    if fits(bytes) {
        return (bytes, &[]);
    }
    let end = (1..=bytes.len().min(COLUMNS))
        .rev()
        .find(|&n| fits(&bytes[..n]))
        .unwrap_or(0);
    let at = (1..=end)
        .rev()
        .filter(|&n| bytes.get(n) == Some(&b' '))
        .find(|&n| fits(bytes[n..].trim_ascii_start()) && n * 2 <= bytes.len() + 6)
        .or_else(|| (1..=end).rev().find(|&n| bytes.get(n) == Some(&b' ')))
        .unwrap_or(end);
    (&bytes[..at], bytes[at..].trim_ascii_start())
}

fn line(h: &mut Host, bytes: &[u8], y: i16, ink: i16) {
    let mut shown = bytes[..bytes.len().min(COLUMNS)].to_vec();
    if shown.len() < bytes.len() || h.g.rastport_text_width(&h.rp, &shown) > TEXT_WIDTH {
        let room = TEXT_WIDTH - h.g.rastport_text_width(&h.rp, b".");
        let n = load_game::fitting(&h.g, &h.rp, &shown, room)
            .len()
            .min(COLUMNS - 1);
        shown.truncate(n);
        shown.push(b'.');
    }
    ui_draw_text_at(&mut h.g, &mut h.rp, &shown, LEFT + 4, y, ink);
}

fn list(h: &mut Host, items: &[package::Summary], first: usize) {
    let lang = bmp_i18n::language();
    let title = match lang {
        "en" => "SELECT DATA PACK",
        "it" => "SELEZIONA PACCHETTO",
        _ => "DATENPAKETE",
    };
    h.set_font(1);
    ui_fill_rect(&mut h.g, &mut h.rp, LEFT, HEADER + 1, 295, TOP - 3, 8);
    ui_draw_text_centered_shadow(
        &mut h.g,
        &mut h.rp,
        title.as_bytes(),
        LEFT,
        295,
        HEADER + 14,
        0x1d,
        0,
    );
    let current = bmp_game::mod2026::package_index();
    for row in 0..VISIBLE {
        let y = TOP + row as i16 * ROW;
        let active = first + row == current;
        ui_fill_rect(
            &mut h.g,
            &mut h.rp,
            LEFT,
            y,
            ARROW - 1,
            y + ROW - 2,
            if active { 30 } else { 7 },
        );
        if row + 1 < VISIBLE {
            ui_draw_line(
                &mut h.g,
                &mut h.rp,
                LEFT,
                (y + ROW - 1) as u8,
                ARROW - 1,
                (y + ROW - 1) as u8,
                6,
            );
        }
        let Some(item) = items.get(first + row) else {
            continue;
        };
        let title = bmp_i18n::encode::encode(&item.name, lang, false).0;
        let desc = bmp_i18n::encode::encode(item.description(lang), lang, false).0;
        let (first, second) = wrap(&desc, |s| {
            s.len() <= COLUMNS && h.g.rastport_text_width(&h.rp, s) <= TEXT_WIDTH
        });
        let ink = if active { 0 } else { 29 };
        line(h, &title, y + 9, if active { 0 } else { 30 });
        line(h, first, y + 19, ink);
        line(h, second, y + 29, ink);
    }
}

fn draw(h: &mut Host, items: &[package::Summary], first: usize) -> Run<()> {
    office_show_cached_background(h)?;
    h.g.palette_load_slot(0, 0x100);
    h.g.palette_set_entry(30, 60, 52, 16);
    let screen = h.screen();
    let header = h.picture(4)?;
    h.g.blit_bitmap(header, 0, 0, screen, 0, -3, 320, 44);
    h.g.free(header);
    for i in 0..4 {
        icon(h, i, false);
    }
    h.ui.draw_button(&mut h.g, &mut h.rp, LEFT - 1, HEADER, 220, 20, false, 8);
    h.ui.draw_button(
        &mut h.g,
        &mut h.rp,
        LEFT - 1,
        TOP - 1,
        220,
        BOTTOM - TOP + 1,
        false,
        7,
    );
    let bank = h.picture(7)?;
    for (i, sy) in [0, 27, 27, 27, 54].into_iter().enumerate() {
        // Preserve the bank arrows and bevels. Extend only the plain strips
        // above and below each glyph, equally in Classic and HD.
        let y = TOP + i as i16 * ROW;
        let pad = (ROW - 27) / 2;
        for (src, dst, height) in [(0, 0, 3), (3, 3 + pad, 21), (24, ROW - 3, 3)] {
            h.g.blit_bitmap(bank, 139, sy + src, screen, ARROW, y + dst, 14, height);
        }
        for j in 0..pad {
            h.g.blit_bitmap(bank, 139, sy + 3, screen, ARROW, y + 3 + j, 14, 1);
            h.g.blit_bitmap(bank, 139, sy + 23, screen, ARROW, y + ROW - 4 - j, 14, 1);
        }
    }
    h.g.free(bank);
    list(h, items, first);
    h.screen_fade(1)
}

pub(super) fn show(
    h: &mut Host,
    pics: &Pictures,
    session: &mut Session,
    clubs: &mut Vec<Club>,
    reload: &mut dyn FnMut(&mut Session) -> Vec<Club>,
) -> Run<Option<Box<GameState>>> {
    let items = package::summaries();
    let max = items.len().saturating_sub(VISIBLE);
    let mut first = bmp_game::mod2026::package_index().min(max);
    'menu: loop {
        draw(h, &items, first)?;
        loop {
            let ev = h.input_poll_mouse()?;
            if ev != LEFT_DOWN {
                continue;
            }
            let (x, y) = h.mouse_xy();
            if (6..56).contains(&x)
                && let Some(i) = BUTTONS.iter().position(|&b| (b..b + 41).contains(&y))
            {
                icon(h, i, true);
                h.input_wait_release()?;
                if i == 3 {
                    return Err(Quit);
                }
                h.screen_fade(0)?;
                h.ui.redraw_buttons(&mut h.g, &mut h.rp, 0x7f, 0);
                office_show_cached_background(h)?;
                h.g.palette_load_slot(0, 0x100);
                match i {
                    0 => return Ok(None),
                    1 => {
                        if let Some(game) = load_game::screen_load_game(h, session, pics, 1, b"")? {
                            return Ok(Some(game));
                        }
                    }
                    _ => graphics::screen(h, session)?,
                }
                h.screen_fade(0)?;
                h.ui.redraw_buttons(&mut h.g, &mut h.rp, 0x7f, 0);
                continue 'menu;
            }
            if !(TOP..BOTTOM).contains(&y) {
                continue;
            }
            let row = ((y - TOP) / ROW) as usize;
            h.input_wait_release()?;
            if (ARROW..ARROW + 14).contains(&x) {
                first = match row {
                    0 => first.saturating_sub(1),
                    4 => (first + 1).min(max),
                    _ => continue,
                };
            } else if (LEFT..ARROW).contains(&x)
                && first + row < items.len()
                && first + row != bmp_game::mod2026::package_index()
                && let Some(dir) = package::select(first + row)
            {
                h.data = dir;
                h.hd.package_changed();
                *clubs = reload(session);
            } else {
                continue;
            }
            list(h, &items, first);
        }
    }
}

#[test]
fn shared_package_lines() {
    let fits = |s: &[u8]| s.len() <= COLUMNS;
    assert_eq!(
        wrap(b"Serie A", fits),
        (b"Serie A".as_slice(), b"".as_slice())
    );
    let (a, b) = wrap(b"Aus der League One in die Premier League.", fits);
    assert_eq!(
        [a, b].join(&b' '),
        b"Aus der League One in die Premier League."
    );
    assert!(fits(a) && fits(b));
    assert_eq!(wrap(&[b'x'; 35], fits).0.len(), COLUMNS);
}

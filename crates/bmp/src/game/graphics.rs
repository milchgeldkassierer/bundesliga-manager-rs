//! Presentation settings only. No options in a career or save file change.
use super::{Session, widgets::ui_wait_right_click_button};
use crate::gfx::{Ui, ui_draw_line, ui_draw_text_at, ui_draw_text_centered_shadow, ui_fill_rect};
use crate::host::{Host, LEFT_DOWN, RIGHT_DOWN, Run};

pub(super) fn icon(host: &mut Host, x: i16, y: i16) {
    // Palette version for the original framebuffer, vector version for HD.
    let mut bar = |a, b, c, d, colour| {
        ui_fill_rect(
            &mut host.g,
            &mut host.rp,
            x + a,
            y + b,
            x + c,
            y + d,
            colour,
        )
    };
    bar(0, 0, 31, 22, 8);
    bar(12, 18, 19, 20, 6);
    bar(7, 20, 24, 21, 1);
    bar(7, 22, 24, 22, 6);
    bar(1, 1, 30, 18, 6);
    bar(1, 1, 29, 17, 1);
    bar(2, 2, 28, 16, 3);
    bar(3, 3, 27, 15, 0);
    for (a, b) in [(8, 5), (20, 9), (13, 13)] {
        bar(5, b, 25, b, 3);
        bar(a, b - 1, a + 3, b + 1, 0x13);
        bar(a, b - 1, a + 3, b - 1, 1);
    }
    bar(26, 17, 27, 17, 0x1d);
    let screen = host.screen();
    host.g.hd_region(screen, [x, y, 32, 23], |u, v| {
        crate::hd::Cell::asset(crate::hd::GRAPHICS_ICON, u as usize, v as usize)
    });
}

const ROWS: [i16; 8] = [27, 46, 65, 84, 138, 157, 205, 103];
const LANGS: [&str; 3] = ["de", "en", "it"];
fn labels() -> [&'static str; 10] {
    match bmp_i18n::language() {
        "it" => [
            "INTERFACCIA",
            "Grafica",
            "Formato",
            "Schermo intero",
            "Scanline",
            "AZIONI",
            "Stile",
            "Stadio",
            "Lingua",
            "CRT",
        ],
        "en" => [
            "INTERFACE",
            "Graphics",
            "Aspect ratio",
            "Fullscreen",
            "Scanlines",
            "GOAL SCENES",
            "Style",
            "Stadium",
            "Language",
            "CRT",
        ],
        _ => [
            "OBERFL[CHE",
            "Grafik",
            "Format",
            "Vollbild",
            "Scanlines",
            "TORSZENEN",
            "Stil",
            "Stadion",
            "Sprache",
            "CRT",
        ],
    }
}
fn state(h: &Host) -> [usize; 8] {
    [
        usize::from(h.hd.modern),
        usize::from(h.hd.widescreen()),
        usize::from(!h.hd.fullscreen),
        usize::from(!h.hd.scanlines),
        usize::from(!h.hd.classic_scene),
        usize::from(!h.hd.options.individual),
        LANGS
            .iter()
            .position(|&s| s == bmp_i18n::language())
            .unwrap_or(0),
        usize::from(!h.hd.crt),
    ]
}
fn enabled(h: &Host, row: usize, col: usize) -> bool {
    match row {
        0 | 4 => {
            if col == 0 {
                !crate::package::hd_only()
            } else {
                h.hd.available
            }
        }
        1 => h.hd.modern,
        5 => !h.hd.classic_scene,
        _ => true,
    }
}
fn choose(h: &mut Host, row: usize, col: usize) {
    if !enabled(h, row, col) || state(h)[row] == col {
        return;
    }
    match row {
        0 => h.hd.toggle(),
        1 => h.hd.toggle_aspect(),
        2 => h.hd.fullscreen = col == 0,
        3 => h.hd.scanlines = col == 0,
        7 => h.hd.crt = col == 0,
        4 => h.hd.classic_scene = col == 0,
        5 => h.hd.options.individual = col == 0,
        6 => match crate::lang::choose(LANGS[col]) {
            Ok(()) => h.languages_changed(),
            Err(e) => eprintln!("{e}"),
        },
        _ => return,
    }
    h.refresh_graphics(row <= 2);
    h.hd.save_graphics();
}

fn choices(row: usize) -> impl Iterator<Item = (usize, i16)> {
    let count = if row == 6 { 3 } else { 2 };
    (0..count).map(move |i| (i, (if count == 3 { 174 } else { 187 }) + 26 * i as i16))
}

// Preserve the imported 24x17 bevel and replace just its caption. The HD
// layer uses the same SVG faces and lettering as the original options page.
fn caption(h: &mut Host, pic: crate::gfx::BitmapId, x: i16, y: i16, label: usize, face: usize) {
    let screen = h.screen();
    h.g.blit_bitmap(
        pic,
        if face == 1 { 148 } else { 100 },
        0,
        screen,
        x,
        y,
        24,
        17,
    );
    let bg = h.g.rastport_get_pixel(&h.rp, x + 4, y + 4) as u8;
    ui_fill_rect(&mut h.g, &mut h.rp, x + 3, y + 3, x + 20, y + 13, bg);
    h.set_font(2);
    ui_draw_text_centered_shadow(
        &mut h.g,
        &mut h.rp,
        crate::hd::SWITCH_TEXT[label].as_bytes(),
        x + 2,
        x + 21,
        y + 11,
        [1, 19, 3][face],
        0,
    );
    h.g.hd_region(screen, [x, y, 24, 17], |u, v| {
        crate::hd::Cell::asset(
            crate::hd::GRAPHICS_SWITCHES,
            24 * label + u as usize,
            17 * face + v as usize,
        )
    });
}

fn draw(h: &mut Host, pic: crate::gfx::BitmapId) {
    let t = labels();
    let values = state(h);
    h.set_font(1);
    for (title, y) in [(t[0], 20), (t[5], 131)] {
        ui_draw_text_centered_shadow(&mut h.g, &mut h.rp, title.as_bytes(), 16, 302, y, 0x13, 0);
    }
    for y in [24, 135] {
        ui_draw_line(&mut h.g, &mut h.rp, 16, y, 303, y, 0xb);
    }
    for (row, y) in ROWS.into_iter().enumerate() {
        h.set_font(1);
        let label = t[[1, 2, 3, 4, 6, 7, 8, 9][row]];
        let color = if enabled(h, row, 1) { 0x1d } else { 3 };
        ui_draw_text_at(&mut h.g, &mut h.rp, label.as_bytes(), 65, y + 11, color);
        let base = match row {
            0 | 4 => 0,
            1 => 2,
            6 => 4,
            _ => {
                let on = i16::from(values[row] == 0);
                if enabled(h, row, 1) {
                    super::disk::settings_draw_toggle(h, pic, 187, y, on);
                } else {
                    let screen = h.screen();
                    h.g.blit_bitmap(pic, 100, 0, screen, 187, y, 24, 17);
                    h.g.blit_bitmap(pic, 124, 0, screen, 213, y, 24, 17);
                }
                continue;
            }
        };
        for (i, x) in choices(row) {
            let face = if enabled(h, row, i) {
                usize::from(values[row] == i)
            } else {
                2
            };
            caption(h, pic, x, y, base + i, face);
        }
    }
}

pub(super) fn screen(h: &mut Host, session: &Session) -> Run<()> {
    let mut first = true;
    loop {
        h.ui.draw_button(&mut h.g, &mut h.rp, 13, 7, 293, 179, false, 8);
        h.ui.draw_button(&mut h.g, &mut h.rp, 13, 193, 247, 41, false, 8);
        let exit =
            h.ui.draw_button(&mut h.g, &mut h.rp, 268, 193, 0, 0x22, false, 8)
                .1;
        let pic = h.picture(33)?;
        draw(h, pic);
        h.g.free(pic);
        if first {
            h.screen_fade(1)?;
            first = false;
        }
        let before = state(h);
        loop {
            h.input_poll_mouse()?;
            let (mx, my) = h.mouse_xy();
            if h.button == RIGHT_DOWN || h.read_key_nowait() == 27 {
                h.input_wait_release()?;
                return Ok(());
            }
            if h.button == LEFT_DOWN {
                if Ui::hit_test_buttons(&[exit], 1, mx, my, None) == 1 {
                    ui_wait_right_click_button(h, 268, 193, session.auto_play)?;
                    h.input_wait_release()?;
                    return Ok(());
                }
                h.input_wait_release()?;
                for (row, y) in ROWS.into_iter().enumerate() {
                    if (y..y + 17).contains(&my) {
                        for (i, x) in choices(row) {
                            if (x..x + 24).contains(&mx) {
                                choose(h, row, i);
                            }
                        }
                    }
                }
            }
            if before != state(h) {
                break;
            }
        }
        h.ui.redraw_buttons(&mut h.g, &mut h.rp, 0x7f, 0);
    }
}

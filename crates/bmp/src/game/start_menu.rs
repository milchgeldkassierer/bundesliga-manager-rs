//! Start menu: club carousel, four manager slots with portraits and names, then the
//! new-game options dialog. Spec: `docs/re/logic/flow.md` Â§4.

use std::borrow::Cow;

use bmp_game::newgame::{
    GameOptions, MODE_ENDLESS, MODE_HISTORICAL, MODE_LENGTHS, MODE_ONE_YEAR, MODE_THREE_YEARS,
    ManagerChoice, MenuChoices,
};
use bmp_game::rng::format_long_thousands;
use bmp_game::state::{Club, GameState, NO_TEAM};
use bmp_i18n::text_str;

use super::disk::copy_protection;
use super::{Session, load_game, office_show_cached_background};
use crate::gfx::{
    BitmapId, Gfx, RastPort, ui_draw_text_at, ui_draw_text_centered_shadow, ui_fill_rect,
};
use crate::host::{Host, LEFT_DOWN, LEFT_UP, RIGHT_DOWN, Run};

/// Pictures `main` loads before the start menu.
pub struct Pictures {
    /// `PIC\0.VGA`, manager portrait sheet (`FAR:2f24`).
    pub portraits: BitmapId,
    /// Blank 164x38 crest cache of the four managers (`DS:05b0`).
    pub crest_cache: BitmapId,
}

impl Pictures {
    pub fn load(host: &mut Host) -> Result<Self, String> {
        let crest_cache = host.blank_bitmap(0xa4, 0x26, 0);
        let portraits = host.load_picture(0)?;
        Ok(Self {
            portraits,
            crest_cache,
        })
    }
}

/// Result of the start menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    NewGame(MenuChoices),
    /// The header bar was clicked and a saved game was loaded.
    LoadGame(Box<GameState>),
}

struct Screen<'a> {
    host: &'a mut Host,
    pics: &'a Pictures,
    clubs: Vec<Club>,
    managers: [ManagerChoice; 4],
    /// `DS:07ab`.
    count: u8,
    hdr: BitmapId,
    strip: BitmapId,
    frame: BitmapId,
    slot_frame: BitmapId,
    /// MOD2026: the number of portraits of the sheet when a click chooses a slot's face
    /// (the mod's sheet, PRD R18), else 0: two clicks swap two portraits as in the original.
    faces: u16,
}

/// MOD2026: the face after (`step` 1) or before (`step` -1) `slot` among the `faces` of the
/// sheet (numbered from 1, wrapping) that none of `used`, the other slots' faces, shows.
/// `slot` when there is no such face.
fn next_face(slot: u8, step: i16, faces: u16, used: &[u8]) -> u8 {
    let faces = faces.min(u16::from(u8::MAX)) as i16;
    let mut face = i16::from(slot);
    for _ in 0..faces {
        face = (face - 1 + step).rem_euclid(faces) + 1;
        if !used.contains(&(face as u8)) {
            return face as u8;
        }
    }
    slot
}

fn rp_for(bm: BitmapId) -> RastPort {
    RastPort::new(bm)
}

// Restore a complete HD surface where the original only clears a solid colour
// or updates the non-transparent pixels of a sprite.
fn hd_crop(host: &mut Host, sheet: u8, [sx, sy]: [i16; 2], rect: [i16; 4]) {
    host.g.hd_region(host.screen(), rect, |dx, dy| {
        crate::hd::Cell::asset(sheet, (sx + dx) as usize, (sy + dy) as usize)
    });
}

impl Screen<'_> {
    fn g(&mut self) -> &mut Gfx {
        &mut self.host.g
    }

    #[allow(clippy::too_many_arguments)]
    fn blit(
        &mut self,
        src: BitmapId,
        sx: i16,
        sy: i16,
        dst: BitmapId,
        dx: i16,
        dy: i16,
        w: i16,
        h: i16,
    ) {
        self.host.g.blit_bitmap(src, sx, sy, dst, dx, dy, w, h);
    }

    fn fill(&mut self, x0: i16, y0: i16, x1: i16, y1: i16, c: u8) {
        ui_fill_rect(&mut self.host.g, &mut self.host.rp, x0, y0, x1, y1, c);
    }

    fn centered(&mut self, text: &[u8], x0: i16, x1: i16, y: i16, c: u8, shadow: u8) {
        ui_draw_text_centered_shadow(
            &mut self.host.g,
            &mut self.host.rp,
            text,
            x0,
            x1,
            y,
            c,
            shadow,
        );
    }

    /// Draws crest `code` (`PIC\<code + 0x50>.VGA`) into `dst` at `(x, y)` and clears
    /// the two columns right of it. The "blank crest" list `DS:05dc` is inactive
    /// (`DS:05da == 0`).
    ///
    /// Origin: BMMAIN.EXE 18bc:1cdd (draw_club_crest)
    fn draw_club_crest(&mut self, code: u8, dst: BitmapId, x: i16, y: i16) -> Run<()> {
        let spr = self.host.picture(u16::from(code) + 0x50)?;
        let mut rp = rp_for(dst);
        ui_fill_rect(
            &mut self.host.g,
            &mut rp,
            x + 0x26,
            y,
            x + 0x27,
            y + 0x25,
            0,
        );
        self.blit(spr, 0, 0, dst, x, y, 0x26, 0x26);
        self.g().free(spr);
        Ok(())
    }

    // The logical DOS blit spans 39 x 40. Rebuild the bevel under its extra
    // column and last two rows, then fill the same square as the crest above.
    fn hd_face(&mut self, pos: i16) {
        if !crate::package::active() {
            return;
        }
        let face = self.managers[pos as usize].slot;
        if !(1..=30).contains(&face) {
            return;
        }
        let x = pos * 80 + 22;
        hd_crop(self.host, 35, [9, 65], [x - 1, 170, 39, 40]);
        hd_crop(
            self.host,
            crate::hd::office_art::PORTRAITS,
            [41 * (i16::from(face) - 1), 40],
            [x, 170, 38, 38],
        );
    }

    /// Â§4.2, label 18bc:22ca.
    fn full_redraw(&mut self, n0: u8, session: &mut Session) -> Run<()> {
        office_show_cached_background(self.host)?;
        let screen = self.host.screen();
        self.blit(self.frame, 0, 0, screen, 5, 0x28, 0x135, 0x41);
        // The DOS frame is 309 pixels wide. Complete the 310-pixel HD frame
        // for equal five-pixel margins without changing the saved VGA strip.
        hd_crop(self.host, 34, [309, 0], [314, 40, 1, 65]);
        self.blit(self.hdr, 0, 0, screen, 0, -3, 0x140, 0x2c);
        // copy_protection_penalty: one RNG call after loading a save whose protection
        // flag is clear.
        copy_protection(self.host, session)?;
        for i in 0..4i16 {
            self.blit(
                self.slot_frame,
                0,
                0,
                screen,
                i * 0x50 + 0x0c,
                0x69,
                0x3a,
                0x89,
            );
            self.blit(
                self.pics.portraits,
                i * 0x29 + 1,
                0,
                screen,
                i * 0x50 + 0x15,
                0xaa,
                0x27,
                0x28,
            );
            self.hd_face(i);
            if i + 1 > i16::from(n0) {
                self.managers[i as usize].team = NO_TEAM;
            } else {
                self.blit(
                    self.pics.crest_cache,
                    i * 0x29,
                    0,
                    screen,
                    i * 0x50 + 0x16,
                    0x72,
                    0x26,
                    0x26,
                );
                let name = self.managers[i as usize].name.clone();
                ui_draw_text_at(
                    &mut self.host.g,
                    &mut self.host.rp,
                    &name,
                    i * 0x50 + 0x14,
                    0xe6,
                    0x13,
                );
                manager_field(self.host, i * 80 + 20, &name, false);
            }
        }
        self.blit(screen, 0x11, 0x30, self.strip, 0, 0, 0x11f, 0x26);
        self.refresh_strip()?;
        self.label(3);
        self.host.screen_fade(1)
    }

    fn ready(&self) -> bool {
        self.count != 0 && self.managers[..self.count as usize].iter().all(|m| m.team != NO_TEAM)
    }

    fn label(&mut self, center: i16) {
        self.host.set_font(1);
        Gfx::rastport_set_draw_mode(&mut self.host.rp, 0);
        self.fill(85, 89, 235, 99, 5);
        hd_crop(self.host, 34, [80, 49], [85, 89, 151, 11]);
        let mut name = self.clubs[center as usize].name().to_vec();
        if self.host.g.rastport_text_width(&self.host.rp, &name) > 148 {
            name.push(b'.');
            while name.len() > 1 && self.host.g.rastport_text_width(&self.host.rp, &name) > 148 {
                name.remove(name.len()-2);
            }
        }
        self.centered(&name, 85, 235, 98, 0, 0xff);
    }

    fn continue_button(&mut self, visible: bool) {
        let screen = self.host.screen();
        self.blit(self.frame, 249, 49, screen, 254, 89, 57, 12);
        if visible {
            let text = match bmp_i18n::language() {
                "en" => "NEXT",
                "it" => "AVANTI",
                _ => "WEITER",
            };
            super::widgets::TextButtons::default().register(self.host, 254, 89, text.as_bytes(), 0x13);
            self.host.set_font(1);
        }
    }

    fn carousel_edges(&mut self, first:usize) {
        let edges=[(first+CAROUSEL_CLUBS-1)%CAROUSEL_CLUBS,(first+7)%CAROUSEL_CLUBS];
        self.host.hd.carousel_edges(edges.map(|i| self.clubs[i].crest & 0x7f));
    }

    fn refresh_strip(&mut self) -> Run<()> {
        self.carousel_edges(0);
        let screen = self.host.screen();
        for i in 0..7usize {
            let code = self.clubs[i].crest & 0x7f;
            self.draw_club_crest(code, self.strip, i as i16 * 0x29 + 1, 0)?;
        }
        self.blit(self.strip, 0, 0, screen, 0x11, 0x30, 0x11f, 0x26);
        Ok(())
    }

    /// Â§4.4: scroll while the left button is held.
    fn scroll(&mut self, dir: i8, pos: &mut i16, center: &mut i16) -> Run<()> {
        let screen = self.host.screen();
        let (sx, dx) = if dir < 0 { (0x0d, 0x0a) } else { (0x13, 0x131) };
        self.host
            .g
            .blit_bitmap_transparent(self.frame, sx, 0x41, screen, dx, 0x32, 6, 0x22);
        // Mirror the HD buttons about x=160. The DOS right arrow extends
        // one column past the HD button, so restore that column as well.
        let arrow_x = if dir < 0 { 10 } else { 304 };
        if dir > 0 {
            hd_crop(self.host, 34, [305, 10], [310, 50, 1, 34]);
        }
        hd_crop(self.host, 34, [sx, 65], [arrow_x, 50, 6, 34]);
        self.host.delay_ticks(8)?;
        loop {
            if dir < 0 {
                *pos -= 1;
                if *pos < 0 {
                    *pos = 0x3f;
                }
            } else {
                *pos += 1;
                if *pos > 0x3f {
                    *pos = 0;
                }
            }
            self.carousel_edges(*pos as usize);
            *center = *pos + 3;
            if *center > 0x3f {
                *center -= 0x40;
            }
            if dir < 0 {
                for k in (1..=6i16).rev() {
                    self.blit(
                        self.strip,
                        k * 0x29 - 0x28,
                        0,
                        self.strip,
                        k * 0x29 + 1,
                        0,
                        0x28,
                        0x26,
                    );
                }
                let code = self.clubs[*pos as usize].crest & 0x7f;
                self.draw_club_crest(code, self.strip, 1, 0)?;
            } else {
                for k in 0..6i16 {
                    self.blit(
                        self.strip,
                        k * 0x29 + 0x2a,
                        0,
                        self.strip,
                        k * 0x29 + 1,
                        0,
                        0x28,
                        0x26,
                    );
                }
                let mut n = *pos + 6;
                if n > 0x3f {
                    n -= 0x40;
                }
                let code = self.clubs[n as usize].crest & 0x7f;
                self.draw_club_crest(code, self.strip, 0xf7, 0)?;
            }
            self.blit(self.strip, 0, 0, screen, 0x11, 0x30, 0x11f, 0x26);
            self.fill(0x55, 0x59, 0xeb, 0x63, 5);
            hd_crop(self.host, 34, [80, 49], [85, 89, 151, 11]);
            let name = self.clubs[*center as usize].name().to_vec();
            self.centered(&name, 0x55, 0xeb, 0x62, 0, 0xff);
            self.host.input_poll_mouse()?;
            self.host.wait_5_ticks()?;
            if self.host.button == LEFT_UP {
                break;
            }
        }
        let sx = if dir < 0 { 0 } else { 6 };
        self.host
            .g
            .blit_bitmap_transparent(self.frame, sx, 0x41, screen, dx, 0x32, 6, 0x22);
        hd_crop(self.host, 34, [arrow_x - 5, 10], [arrow_x, 50, 7, 34]);
        Ok(())
    }

    /// Origin: BMMAIN.EXE 18bc:1e96 (start_menu_swap_portraits)
    fn swap_portraits(&mut self, a: i16, b: i16) {
        let screen = self.host.screen();
        let p = self.pics.portraits;
        self.blit(
            p,
            a * 0x29 + 1,
            0,
            screen,
            b * 0x50 + 0x15,
            0xaa,
            0x27,
            0x28,
        );
        self.blit(
            p,
            b * 0x29 + 1,
            0,
            screen,
            a * 0x50 + 0x15,
            0xaa,
            0x27,
            0x28,
        );
        self.blit(
            screen,
            b * 0x50 + 0x15,
            0xaa,
            p,
            b * 0x29 + 1,
            0,
            0x27,
            0x28,
        );
        self.blit(
            screen,
            a * 0x50 + 0x15,
            0xaa,
            p,
            a * 0x29 + 1,
            0,
            0x27,
            0x28,
        );
    }

    /// MOD2026: gives slot `m` the next (`step` 1) or previous (-1) face of the portrait sheet
    /// that no other slot shows: the face goes from the file's sheet into the slot's cell of
    /// the loaded sheet, as loading a saved game does it, and onto the screen (PRD R18).
    fn change_face(&mut self, m: u8, step: i16) -> Run<()> {
        let mi = usize::from(m);
        let used: Vec<u8> = (0..4)
            .filter(|&k| k != mi)
            .map(|k| self.managers[k].slot)
            .collect();
        let face = next_face(self.managers[mi].slot, step, self.faces, &used);
        self.set_face(m,face)
    }

    fn set_face(&mut self, m: u8, face: u8) -> Run<()> {
        let mi = usize::from(m);
        let sheet = self
            .host
            .picture(bmp_game::mod2026::PORTRAIT_PICTURE.into())?;
        let (cell, screen) = (i16::from(m) * 0x29 + 1, self.host.screen());
        let portraits = self.pics.portraits;
        self.blit(
            sheet,
            i16::from(face) * 0x29 - 0x28,
            0,
            portraits,
            cell,
            0,
            0x27,
            0x28,
        );
        self.blit(
            portraits,
            cell,
            0,
            screen,
            i16::from(m) * 0x50 + 0x15,
            0xaa,
            0x27,
            0x28,
        );
        self.host.g.free(sheet);
        self.managers[mi].slot = face;
        self.hd_face(i16::from(m));
        Ok(())
    }

    /// Â§4.5: clicks on the manager slots `n0..4`.
    fn slot_clicks(
        &mut self,
        n0: u8,
        mx: i16,
        my: i16,
        center: i16,
        pending_swap: &mut i16,
    ) -> Run<()> {
        let screen = self.host.screen();
        for m in n0..4 {
            let mi = m as usize;
            let xl = i16::from(m) * 0x50 + 0x16;
            // (a) crest box: assign the centre club.
            if self.count > m && xl < mx && my > 0x72 && mx < xl + 0x29 && my < 0x99 {
                let used = self.managers[..self.count as usize]
                    .iter()
                    .any(|mg| i16::from(mg.team) == center);
                if !used {
                    self.managers[mi].team = center as u8;
                    self.blit(screen, 0x8d, 0x30, screen, xl, 0x72, 0x26, 0x26);
                }
            }
            // (b) portrait: two clicks swap two portraits.
            // MOD2026: with the mod's sheet a click chooses the slot's face instead, the
            // next one on the right half of the portrait and the previous one on the left.
            if xl < mx && my > 0x97 && my < 0xd2 && mx < xl + 0x29 {
                if self.faces != 0 {
                    self.change_face(m, if mx < xl + 0x14 { -1 } else { 1 })?;
                } else if *pending_swap != 0 {
                    *pending_swap -= 1;
                    let other = *pending_swap;
                    self.swap_portraits(other, i16::from(m));
                    let (a, b) = (self.managers[other as usize].slot, self.managers[mi].slot);
                    self.managers[other as usize].slot = b;
                    self.managers[mi].slot = a;
                    self.hd_face(other);
                    self.hd_face(i16::from(m));
                    *pending_swap = 0;
                } else {
                    *pending_swap = i16::from(m) + 1;
                }
            }
            // (c) name field.
            if (self.count >= m || !self.managers[mi].name.is_empty())
                && xl < mx
                && my > 0xd2
                && mx < xl + 0x29
            {
                self.fill(xl - 3, 0xe1, xl + 0x27, 0xe7, 0);
                self.host.set_font(2);
                let name = text_input(self.host, xl - 2, 0xe6, 0x28, 0x13, 0)?;
                manager_field(self.host, xl - 2, &name, false);
                self.managers[mi].name = name;
                if self.managers[mi].name.is_empty() {
                    for k in i16::from(m)..4 {
                        // NB: index m, not k (original bug).
                        self.managers[mi].team = NO_TEAM;
                        self.fill(k * 0x50 + 0x16, 0x72, k * 0x50 + 0x3d, 0x97, 0);
                        self.fill(k * 0x50 + 0x13, 0xe1, k * 0x50 + 0x3b, 0xe7, 0);
                        hd_crop(self.host, 35, [10, 9], [k * 80 + 22, 114, 40, 38]);
                        hd_crop(self.host, 35, [7, 115], [k * 80 + 19, 220, 44, 14]);
                    }
                    self.count = m;
                } else if self.count < m + 1 {
                    self.count = m + 1;
                }
            }
        }
        Ok(())
    }
}

// The DOS cursor sits below the middle of the HD name box. Render the entire
// field together so typing, deletion and the accepted name use one baseline.
fn manager_field(host: &mut Host, left: i16, name: &[u8], cursor: bool) {
    use crate::hd::{Cell, layout, letters};
    if host.g.art.is_empty() {
        return;
    }
    let chars = name
        .iter()
        .map(|&c| {
            let w = host.g.rastport_text_width(&host.rp, &[c]) as u8;
            (
                crate::hd::SLOTS + u16::from(bmp_formats::font::map_char(c)),
                w,
            )
        })
        .collect::<Vec<_>>();
    let cols = layout(&chars);
    let width = cols.len();
    let text = letters(&cols, 19, 0, &vec![0; width * 8], false);
    host.g
        .hd_region(host.rp.bitmap, [left - 1, 220, 44, 14], |dx, dy| {
            let bg = Cell::asset(35, (dx + 7) as usize, (dy + 115) as usize);
            let x = dx - 1;
            if (3..11).contains(&dy) && (0..width as i16).contains(&x) {
                text[(dy - 3) as usize * width + x as usize].over(bg, 0, 0, true)
            } else if cursor && x == width as i16 + 1 && (3..10).contains(&dy) {
                Cell::panel(2, 2, 5, 5, 19)
            } else {
                bg
            }
        });
}

/// Single-line text input as used for the manager names and the two fields of the
/// file selector: letters are upper-cased, Enter accepts, Esc clears, Backspace
/// deletes; characters are accepted while the text stays within `max_width` pixels
/// (there is no character limit: the callers' buffers hold more than the pixel
/// limit lets through, e.g. 58 narrow glyphs in the 0xaf-pixel directory field).
///
/// DEVIATION: Backspace on an empty text falls through to the "add a character"
/// path in the original (176b:0911 jumps to 176b:0a0e) and appends the control
/// character 8 to the text; the port ignores it.
///
/// TODO(re): the cursor and erase rectangles are read from a damaged decompile of
/// 176b:07d7 and may be off by a pixel. The numeric mode is
/// [`super::widgets::ui_input_number`].
///
/// Origin: BMMAIN.EXE 176b:07d7 (ui_scroll_text_box, text mode)
pub fn text_input(
    host: &mut Host,
    mut x: i16,
    y: i16,
    max_width: i16,
    color: u8,
    bg: u8,
) -> Run<Vec<u8>> {
    let color = if color == 0 { 0xff } else { color };
    let mut text: Vec<u8> = Vec::new();
    let field_left = x;
    let height = host.rp.font.map_or(8, |f| {
        host.g.fonts[f as usize]
            .as_ref()
            .map_or(8, |f| f.height as i16)
    });
    loop {
        ui_fill_rect(&mut host.g, &mut host.rp, x + 2, y - 4, x + 4, y, color);
        if y == 0xe6 && max_width == 40 {
            manager_field(host, field_left, &text, true);
        }
        let key = host.getch()?;
        ui_fill_rect(&mut host.g, &mut host.rp, x + 2, y - 4, x + 4, y, bg);
        match key {
            b'\r' => return Ok(text),
            0x1b => return Ok(Vec::new()),
            8 => {
                if let Some(c) = text.pop() {
                    let w = host.g.rastport_text_width(&host.rp, &[c]);
                    x -= w;
                    ui_fill_rect(
                        &mut host.g,
                        &mut host.rp,
                        x,
                        y - height + 1,
                        x + w,
                        y + 1,
                        bg,
                    );
                }
            }
            _ => {
                let up = key & 0xdf;
                let c = if up.is_ascii_uppercase() { up } else { key };
                let w = host.g.rastport_text_width(&host.rp, &[c]);
                if w + host.g.rastport_text_width(&host.rp, &text) <= max_width {
                    Gfx::rastport_move_to(&mut host.rp, x, y);
                    Gfx::rastport_set_color(&mut host.rp, color);
                    host.g.rastport_draw_text(&host.rp, &[c]);
                    text.push(c);
                    x += w;
                }
            }
        }
    }
}

/// Origin: BMMAIN.EXE 18bc:2061 (start_menu_draw_level_box)
fn draw_level_box(host: &mut Host, k: i16, selected: bool) {
    let y = (k & 0xfe) * 9;
    let x = (k % 2) * 0x1a;
    let (c1, c2) = if selected { (0, 1) } else { (1, 3) };
    let label = format_long_thousands(i32::from(k), host.number_format());
    let (g, rp) = (&mut host.g, &mut host.rp);
    ui_fill_rect(g, rp, x + 0xb7, y + 0x4d, x + 0xca, y + 0x59, c1);
    ui_fill_rect(g, rp, x + 0xb8, y + 0x4e, x + 0xca, y + 0x59, c2);
    ui_fill_rect(g, rp, x + 0xb8, y + 0x4e, x + 0xc9, y + 0x58, 6);
    ui_draw_text_centered_shadow(
        g,
        rp,
        &label,
        x + 0xb8,
        x + 0xce,
        y + 0x56,
        u8::from(selected) * 0xf + 4,
        0,
    );
    hd_option(host, x + 181, y + 75, k, selected);
}

// The two rows of levels.svg hold keys 0..5, AN and AUS in both states.
fn hd_option(host: &mut Host, x: i16, y: i16, key: i16, selected: bool) {
    hd_crop(
        host,
        44,
        [key * 24, 17 * i16::from(selected)],
        [x, y, 24, 17],
    );
}

/// Draws the on/off toggle pair of `PIC\33.VGA`.
///
/// Origin: BMMAIN.EXE 362f:0004 (FUN_362f_0004)
fn draw_toggle(host: &mut Host, pic: BitmapId, x: i16, y: i16, on: bool) {
    let on = i16::from(on);
    let screen = host.screen();
    host.g
        .blit_bitmap(pic, 0x64 + 0x30 * on, 0, screen, x, y, 0x18, 0x11);
    host.g
        .blit_bitmap(pic, 0xac - 0x30 * on, 0, screen, x + 0x1a, y, 0x18, 0x11);
    hd_option(host, x, y, 6, on != 0);
    hd_option(host, x + 26, y, 7, on == 0);
}

pub(crate) const LEVEL_LABELS: [&str; 3] = ["Spiel-Level", "", ""];
/// The mode rows of the dialog, top to bottom, with the bit each row sets.
pub(crate) const MODE_ROWS: [(&str, u8); 4] = [
    ("Endlosspiel", MODE_ENDLESS),
    ("1-Jahres-Spiel", MODE_ONE_YEAR),
    ("3-Jahres-Spiel", MODE_THREE_YEARS),
    ("Histor. Start", MODE_HISTORICAL),
];

/// The UTF-8 label `shown` of the dialog, as the language layer gives it back, in the bytes
/// the fonts of the page draw: the label's own bytes while the game is German.
fn page_label(shown: &'static str) -> Cow<'static, [u8]> {
    if bmp_i18n::translated() {
        Cow::Owned(bmp_i18n::encode::encode(shown, bmp_i18n::language(), false).0)
    } else {
        Cow::Borrowed(shown.as_bytes())
    }
}

/// Â§4.7: level and game-mode dialog of a new game. Returns `(level, flags)`.
fn options_dialog(host: &mut Host) -> Result<Run<(u8, u8)>, String> {
    let dlg = host.load_picture(0x21)?;
    // DS:2252/2254 == DS:224e/2250 (both 1 in the shipped data): four mode rows.
    let four: i16 = 4;
    let mut level: i16 = 2; // DS:4a28 initial value
    let mut flags = MODE_ENDLESS;
    let h = 0x8e - 0x14 * i16::from(four == 3);
    host.ui
        .draw_button(&mut host.g, &mut host.rp, 0x4e, 0x45, 0xa4, h, true, 8);
    // Install the button bed first. The left section has pre-centred HD labels
    // and goes on after the original has written its text to the VGA page.
    let split = 0xb5 - 0x4e;
    hd_crop(host, 44, [split, 34], [0xb5, 0x45, 0xa5 - split, h + 1]);
    for i in 0..3i16 {
        ui_draw_text_centered_shadow(
            &mut host.g,
            &mut host.rp,
            &page_label(text_str!(LEVEL_LABELS[i as usize])),
            0x4f,
            0xb9,
            i * 0x12 + 0x57,
            1,
            0,
        );
        draw_toggle(host, dlg, 0xb5, i * 0x12 + 0x4b, false);
        draw_level_box(host, 2 * i, i == 1);
        draw_level_box(host, 2 * i + 1, false);
    }
    for i in 0..four {
        ui_draw_text_centered_shadow(
            &mut host.g,
            &mut host.rp,
            &page_label(text_str!(MODE_ROWS[i as usize].0)),
            0x4f,
            0xb9,
            i * 0x12 + 0x92,
            1,
            0,
        );
        draw_toggle(
            host,
            dlg,
            0xb5,
            i * 0x12 + 0x86,
            flags & MODE_ROWS[i as usize].1 != 0,
        );
    }
    hd_crop(host, 44, [0, 34], [0x4e, 0x45, split, h + 1]);
    loop {
        let ev = match host.input_poll_mouse() {
            Ok(ev) => ev,
            Err(q) => return Ok(Err(q)),
        };
        let (mut mx, my) = host.mouse_xy();
        if ev == LEFT_DOWN {
            for _ in 0..4 {
                if !(mx > 0xb4 && mx < 0xe8) {
                    continue;
                }
                if my > 0x85 && my < 0xcd - 0x12 * i16::from(four == 3) {
                    let i = (my - 0x86) / 0x12;
                    let bit = MODE_ROWS[i as usize].1;
                    if bit == MODE_HISTORICAL {
                        flags &= MODE_LENGTHS;
                    } else {
                        flags &= MODE_HISTORICAL;
                    }
                    if mx < 0xcd {
                        flags |= bit;
                    }
                    // The original reuses mx as the loop counter here.
                    mx = 0;
                    while mx < four {
                        draw_toggle(
                            host,
                            dlg,
                            0xb5,
                            mx * 0x12 + 0x86,
                            flags & MODE_ROWS[mx as usize].1 != 0,
                        );
                        mx += 1;
                    }
                }
                if my > 0x4a && my < 0x80 {
                    draw_level_box(host, level, false);
                    level = ((my - 0x4b) / 0x12) * 2 + i16::from(mx > 0xcd);
                    draw_level_box(host, level, true);
                }
            }
        }
        if ev == RIGHT_DOWN && flags & MODE_LENGTHS != 0 {
            break;
        }
    }
    if let Err(q) = host.screen_fade(0) {
        return Ok(Err(q));
    }
    host.g.free(dlg);
    host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
    Ok(Ok((level as u8, flags)))
}

/// The start menu with `allow_load = 1` and no existing managers (new game).
///
/// Origin: BMMAIN.EXE 18bc:2184 (start_menu_new_or_load)
pub fn start_menu_new_or_load(
    host: &mut Host,
    pics: &Pictures,
    clubs: Vec<Club>,
    session: &mut Session,
    reload: &mut dyn FnMut(&mut Session) -> Vec<Club>,
) -> Result<Run<Outcome>, String> {
    let mut clubs = clubs;
    loop {
        if crate::package::active() {
            match super::home::show(host, pics, session, &mut clubs, reload) {
                Ok(Some(game)) => return Ok(Ok(Outcome::LoadGame(game))),
                Ok(None) => {}
                Err(q) => return Ok(Err(q)),
            }
        }
        let empty = std::array::from_fn(|m| ManagerChoice {
            name: Vec::new(),
            team: NO_TEAM,
            slot: m as u8 + 1,
        });
        let (outcome, s) = match run_menu(host, pics, clubs, session, true, empty, 0)? {
            Ok(v) => v,
            Err(q) => return Ok(Err(q)),
        };
        s.free(host);
        let outcome = match outcome {
            MenuEnd::Back(current) => {
                clubs = current;
                continue;
            }
            MenuEnd::Loaded(state) => Outcome::LoadGame(state),
            MenuEnd::Finished {
                managers,
                count,
                pos,
            } => {
                host.set_font(1);
                let (level, mode_flags) = match options_dialog(host)? {
                    Ok(v) => v,
                    Err(q) => return Ok(Err(q)),
                };
                Outcome::NewGame(MenuChoices {
                    managers,
                    count,
                    carousel_pos: pos,
                    options: GameOptions { level, mode_flags },
                })
            }
        };
        return Ok(Ok(outcome));
    }
}

/// The start menu opened from the office (`allow_load = 0`) with the managers of the running
/// game in slots `0..n0`: returns the managers the player added in the free slots (possibly
/// none). The caller hands them to [`bmp_game::newgame::add_managers`].
///
/// Origin: BMMAIN.EXE 18bc:2184 (start_menu_new_or_load(0), office sub icon 5/5)
pub fn start_menu_add_managers(
    host: &mut Host,
    pics: &Pictures,
    state: &GameState,
    session: &mut Session,
) -> Result<Run<Vec<ManagerChoice>>, String> {
    let n0 = state.manager_count.min(4);
    let current = std::array::from_fn(|m| {
        let mgr = &state.managers[m];
        ManagerChoice {
            name: mgr.name().to_vec(),
            team: mgr.team,
            slot: mgr.slot,
        }
    });
    let clubs = &state.clubs[..CAROUSEL_CLUBS];
    let (outcome, s) = match run_menu(host, pics, clubs.to_vec(), session, false, current, n0)? {
        Ok(v) => v,
        Err(q) => return Ok(Err(q)),
    };
    s.free(host);
    let added = match outcome {
        MenuEnd::Finished {
            managers, count, ..
        } => managers[usize::from(n0)..usize::from(count.max(n0))].to_vec(),
        // `allow_load = 0`: the header bar does not load.
        MenuEnd::Back(_) | MenuEnd::Loaded(_) => unreachable!("the office start menu cannot load a game"),
    };
    // Â§4.7b starts with screen_fade(0).
    host.set_font(1);
    if let Err(q) = host.screen_fade(0) {
        return Ok(Err(q));
    }
    Ok(Ok(added))
}

/// The clubs of the carousel: indices 0..63.
const CAROUSEL_CLUBS: usize = 0x40;

/// How [`run_menu`] ended.
enum MenuEnd {
    Back(Vec<Club>),
    Loaded(Box<GameState>),
    /// Confirmed with every active slot holding a club (Â§4.6). The chosen crests are
    /// already cached.
    Finished {
        managers: [ManagerChoice; 4],
        count: u8,
        /// `[bp-4]`, the carousel position.
        pos: i16,
    },
}

/// The pictures [`run_menu`] loaded; [`MenuPictures::free`] releases them.
struct MenuPictures {
    hdr: BitmapId,
    strip: BitmapId,
    frame: BitmapId,
    slot_frame: BitmapId,
}

impl MenuPictures {
    fn free(self, host: &mut Host) {
        for bm in [self.slot_frame, self.frame, self.hdr, self.strip] {
            host.g.free(bm);
        }
    }
}

/// Â§4.1..4.6 up to the options dialog / adding the managers: slots `0..n0` hold the
/// existing managers (`managers`, `DS:07ab = n0`) and cannot be edited.
#[allow(clippy::type_complexity)]
fn run_menu(
    host: &mut Host,
    pics: &Pictures,
    clubs: Vec<Club>,
    session: &mut Session,
    allow_load: bool,
    managers: [ManagerChoice; 4],
    n0: u8,
) -> Result<Run<(MenuEnd, MenuPictures)>, String> {
    host.set_font(2);
    let from_home = allow_load && crate::package::active();
    let hdr = host.load_picture(4)?;
    let strip = host.blank_bitmap(0x135, 0x26, 0);
    let frame = host.load_picture(0x22)?;
    let slot_frame = host.load_picture(0x23)?;
    let loaded = MenuPictures {
        hdr,
        strip,
        frame,
        slot_frame,
    };
    // MOD2026: the mod's sheet holds more than the original's four portraits.
    let sheet_faces = if crate::package::active() {
        crate::package::portrait_count()
    } else {
        bmp_game::mod2026::portrait_count(host.g.bitmap(pics.portraits).width as u16)
    };
    let faces = if host.mod2026 && sheet_faces > 4 {
        sheet_faces
    } else {
        0
    };
    let mut s = Screen {
        host,
        pics,
        clubs,
        managers,
        count: n0,
        hdr,
        strip,
        frame,
        slot_frame,
        faces,
    };
    // `[bp-4]` and `[bp-0xa]`: the carousel position and the club under the centre crest.
    let (mut pos, mut center) = (0i16, 3i16);
    let mut back = false;
    let mut result = || -> Run<Option<Box<GameState>>> {
        s.host.screen_fade(0)?;
        s.host.g.palette_load_slot(0, 0x100);
        s.full_redraw(n0, session)?;
        let mut pending_swap = 0i16;
        let mut visible = false;
        loop {
            let ev = s.host.input_poll_mouse()?;
            let (mx,my) = s.host.mouse_xy();
            if from_home {
                let key = s.host.read_key_nowait();
                if ev == RIGHT_DOWN {
                    s.host.input_wait_release()?;
                    // Face selection modifies the shared portrait sheet in place.
                    let original = s.host.picture(0)?;
                    s.blit(original, 0, 0, s.pics.portraits, 0, 0, 164, 40);
                    s.host.g.free(original);
                    back = true;
                    return Ok(None);
                }
                if visible && (key == 13 || (ev == LEFT_DOWN
                    && (254..311).contains(&mx) && (89..101).contains(&my)))
                {
                    s.host.input_wait_release()?;
                    return Ok(None);
                }
            } else if ev == RIGHT_DOWN && s.ready() {
                return Ok(None);
            }
            if ev != LEFT_DOWN {
                continue;
            }
            if my < 0x24 && allow_load {
                office_show_cached_background(s.host)?;
                // FAR:304a is 0 in the start menu: the dialogs address the first slot.
                let who = s.managers[0].name.clone();
                if let Some(state) = load_game::screen_load_game(s.host, session, s.pics, 1, &who)?
                {
                    return Ok(Some(state));
                }
                s.full_redraw(n0, session)?;
                (pos,center) = (0,3);
                if visible { s.continue_button(true); }
                continue;
            }
            if my > 0x2e && my < 0x69 && (!from_home || my < 88) {
                s.host.set_font(1);
                if mx > 5 && mx < 0xa0 {
                    s.scroll(-1, &mut pos, &mut center)?;
                } else if mx > 0x9f && mx < 0x13a {
                    s.scroll(1, &mut pos, &mut center)?;
                }
            }
            s.slot_clicks(n0, mx, my, center, &mut pending_swap)?;
            if from_home && visible != s.ready() {
                visible = s.ready();
                s.continue_button(visible);
            }
        }
    };
    let result = result();
    let end = match result {
        Err(q) => {
            loaded.free(s.host);
            return Ok(Err(q));
        }
        Ok(Some(state)) => MenuEnd::Loaded(state),
        Ok(None) if back => MenuEnd::Back(s.clubs),
        Ok(None) => {
            // Â§4.6: cache the chosen crests of the new managers.
            let screen = s.host.screen();
            for i in n0..s.count {
                let i = i16::from(i);
                s.blit(
                    screen,
                    i * 0x50 + 0x16,
                    0x72,
                    s.pics.crest_cache,
                    i * 0x29,
                    0,
                    0x28,
                    0x26,
                );
            }
            MenuEnd::Finished {
                managers: s.managers.clone(),
                count: s.count,
                pos,
            }
        }
    };
    Ok(Ok((end, loaded)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::parse_script;

    /// MOD2026: the next and the previous face wrap around the sheet and skip the faces of
    /// the other slots.
    #[test]
    fn next_face_skips_the_other_slots_faces() {
        assert_eq!(next_face(1, 1, 30, &[2, 3, 4]), 5);
        assert_eq!(next_face(5, -1, 30, &[2, 3, 4]), 1);
        assert_eq!(next_face(1, -1, 30, &[2, 3, 30]), 29);
        assert_eq!(next_face(30, 1, 30, &[1, 2, 4]), 3);
        assert_eq!(next_face(2, 1, 4, &[1, 3, 4]), 2, "no free face");
        let mut face = 1;
        let mut seen = vec![face];
        for _ in 0..26 {
            face = next_face(face, 1, 30, &[2, 3, 4]);
            seen.push(face);
        }
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 27, "every free face is reached");
    }

    /// The directory field of the file selector (0xaf pixels, font 2) takes
    /// characters up to its pixel width only: narrow glyphs fill it with more
    /// than 28 characters, and Backspace on the empty text adds nothing.
    #[test]
    fn text_input_is_limited_by_pixels_only() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let typed = "1".repeat(80);
        let script = parse_script(&format!(
            "wait 100\nkey backspace\ntype {typed}\nkey enter\nwait 1000\n"
        ))
        .unwrap();
        let shots = std::env::temp_dir();
        let mut host = Host::with_script(&data, script, &shots, false).unwrap();
        host.set_font(2);
        let w = host.g.rastport_text_width(&host.rp, b"1");
        assert!(w > 0);
        let expected = (0xaf / w) as usize;
        assert!(expected > 28, "the glyph is {w} pixels wide");
        let text = text_input(&mut host, 0x3f, 0xaa, 0xaf, 1, 8).unwrap();
        assert_eq!(text, vec![b'1'; expected]);
    }
}

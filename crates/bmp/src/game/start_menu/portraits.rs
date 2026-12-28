//! Modal portrait picker. Coordinates are shared by VGA, HD and the wide inverse map.
use super::*;
use crate::gfx::ui_draw_frame;

const SIDE: i16 = 40;
const STEP: i16 = SIDE + 3;

fn top(count: u8) -> i16 {
    (240 - 19 - i16::from(count.div_ceil(6)) * STEP) / 2
}

fn tile(face: u8, count: u8) -> (i16, i16) {
    let i = i16::from(face - 1);
    let row = i / 6;
    let cols = (i16::from(count) - row * 6).min(6);

    (
        140 + (2 * (i % 6) + 1 - cols) * 22,
        top(count) + 19 + row * STEP,
    )
}

fn hit(count: u8, (mx, my): (i16, i16)) -> Option<u8> {
    (1..=count).find(|&face| {
        let (x, y) = tile(face, count);
        (x - 1..x + SIDE + 1).contains(&mx) && (y - 1..y + SIDE + 1).contains(&my)
    })
}

impl Screen<'_> {
    fn outline(&mut self, face: u8, count: u8, current: u8, hover: bool) {
        let (x, y) = tile(face, count);
        let c = if face == current {
            23
        } else if hover {
            1
        } else {
            6
        };
        ui_draw_frame(
            &mut self.host.g,
            &mut self.host.rp,
            x - 1,
            y - 1,
            x + SIDE,
            y + SIDE,
            c,
        );
    }

    fn gallery(&mut self, m: u8, n0: u8, sheet: BitmapId) -> Run<Option<u8>> {
        let count = crate::package::portrait_count().min(30) as u8;
        let current = self.managers[m as usize].slot;
        let screen = self.host.screen();
        let title = match bmp_i18n::language() {
            "en" => "SELECT PORTRAIT",
            "it" => "SCEGLI RITRATTO",
            _ => "PORTR\u{00c4}T AUSW\u{00c4}HLEN",
        };
        let title = bmp_i18n::encode::encode(title, bmp_i18n::language(), false).0;
        self.host.set_font(1);
        let y0 = top(count);
        self.centered(&title, 24, 295, y0 + 13, 0x1d, 0);
        self.centered(b"X", 279, 294, y0 + 13, 1, 0);
        for face in 1..=count {
            let (x, y) = tile(face, count);
            let sx = 41 * i16::from(face - 1);
            self.blit(sheet, sx, 0, screen, x, y, SIDE, SIDE);
            hd_crop(
                self.host,
                crate::hd::office_art::PORTRAITS,
                [sx, crate::hd::office_art::GALLERY_Y],
                [x, y, SIDE, SIDE],
            );
            self.outline(face, count, current, false);
            if self.managers[..n0 as usize].iter().any(|a| a.slot == face) {
                self.fill(x + SIDE - 11, y + SIDE - 11, x + SIDE - 1, y + SIDE - 1, 8);
                self.centered(b"X", x + SIDE - 11, x + SIDE - 1, y + SIDE - 2, 1, 0);
            }
        }
        let mut hover = None;
        loop {
            let ev = self.host.input_poll_mouse()?;
            let (x, y) = self.host.mouse_xy();
            let next = hit(count, (x, y))
                .filter(|&f| !self.managers[..n0 as usize].iter().any(|a| a.slot == f));
            if next != hover {
                if let Some(f) = hover {
                    self.outline(f, count, current, false);
                }
                if let Some(f) = next {
                    self.outline(f, count, current, true);
                }
                hover = next;
            }
            if self.host.read_key_nowait() == 27
                || ev == RIGHT_DOWN
                || (ev == LEFT_DOWN && (278..296).contains(&x) && (y0 + 1..y0 + 18).contains(&y))
            {
                return Ok(None);
            }
            if ev == LEFT_DOWN && next.is_some() {
                return Ok(next);
            }
        }
    }

    pub(super) fn pick_face(&mut self, m: u8, n0: u8) -> Run<()> {
        self.host.input_wait_release()?;
        // The live sheet's first four cells already reflect earlier choices.
        let sheet = self.host.picture(0)?;
        let rp = self.host.rp;
        let y0 = top(crate::package::portrait_count().min(30) as u8);
        let h = &mut self.host;
        let (panel, _) =
            h.ui.draw_button(&mut h.g, &mut h.rp, 22, y0, 275, 239 - 2 * y0, true, 8);
        let choice = self.gallery(m, n0, sheet);
        self.host.g.free(sheet);
        self.host
            .ui
            .redraw_buttons(&mut self.host.g, &mut self.host.rp, panel, 0);
        self.host.rp = rp;
        let choice = choice?;
        self.host.input_wait_release()?;
        if let Some(face) = choice {
            let old = self.managers[m as usize].slot;
            if face != old {
                // Swap editable slots so the four standard portraits are selectable too.
                if let Some(other) = (n0..4).find(|&i| self.managers[i as usize].slot == face) {
                    self.set_face(other, old)?;
                }
                self.set_face(m, face)?;
            }
        }
        Ok(())
    }
}

#[test]
fn gallery_hits_every_portrait_without_overlap() {
    for count in 4..=30 {
        for face in 1..=count {
            let (x, y) = tile(face, count);
            assert!(
                x > 23
                    && x + SIDE + 1 < 297
                    && y > top(count) + 17
                    && y + SIDE + 1 < 239 - top(count)
            );
            assert_eq!(hit(count, (x - 1, y - 1)), Some(face));
            assert_eq!(hit(count, (x + SIDE, y + SIDE)), Some(face));
            assert_eq!(hit(count, (x + SIDE + 1, y)), None);
        }
    }
}

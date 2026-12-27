use super::{DisplayFrame, WIDTH, Wide, shift};
use crate::gfx::{Gfx, Ui};

// Keep each saved dialog intact. A centered question stays centered, while
// a right-hand detail panel tracks the right edge of the expanded list.
pub(super) struct Window {
    x: usize,
    y: usize,
    // Passive file warnings have no controls. Paint below the title and
    // let the pointer continue to follow the underlying browser.
    passive_y: Option<usize>,
    w: usize,
    h: usize,
    pub(super) anchor: usize,
    pixels: Vec<u8>,
}
impl Window {
    pub(super) fn contains(&self, x: usize, y: usize, offset: usize) -> bool {
        self.passive_y.is_none()
            && ((self.x * 3 + offset)..((self.x + self.w) * 3 + offset)).contains(&x)
            && (self.y..self.y + self.h).contains(&y)
    }
    pub(super) fn offset(&self) -> usize {
        shift(self.anchor, 3)
    }
    pub(super) fn paint(&self, out: &mut [u8], width: usize, s: usize) {
        let len = self.w * s * 3;
        // The saved notification includes a strip of the old title at
        // the top, left and bottom. Only relocate the framed interior.
        let (left, top, trim) = if let Some(y) = self.passive_y {
            ((128 * s + shift(36, s)) - (self.w - 1) * s / 2, y * s, s)
        } else {
            (self.x * s + shift(self.anchor, s), self.y * s, 0)
        };
        let rows = self.h * s - 2 * trim;
        for (dy, row) in self
            .pixels
            .chunks_exact(len)
            .skip(trim)
            .take(rows)
            .enumerate()
        {
            let at = ((top + dy) * width + left) * 3;
            let visible = &row[trim * 3..];
            out[at..at + visible.len()].copy_from_slice(visible);
        }
    }
}

impl Wide {
    pub(crate) fn prepare(&mut self, frame: &DisplayFrame, g: &Gfx, ui: &Ui) {
        self.windows.clear();
        self.backdrop = None;
        if frame.height != 480 {
            return;
        }
        let panel = frame.art[35 * WIDTH + 8];
        let browser = (panel.sheet, panel.width, panel.height) == (4, 242, 182);
        // The small timed notice uses a direct bitmap save instead of a UI slot.
        if let Some(id) = self.notice {
            let (x, y, w, h) = (164, 12, 156, 34);
            let mut base = Box::new(frame.clone());
            g.dialog_backdrop(id, [x, y, w, h], 0, &mut base);
            self.backdrop = Some(base);
            self.windows.push(Window {
                x,
                y,
                w,
                h,
                passive_y: browser.then_some(81),
                anchor: 54,
                pixels: Vec::new(),
            });
        }
        for &slot in ui.slots.iter().rev() {
            if slot.saved.is_none()
                || slot.w < 60
                || slot.h < 24
                || !(0..320).contains(&slot.x)
                || slot.y >= 238
            {
                continue;
            }
            let x = slot.x as usize;
            let y = slot.y as usize + 2;
            let w = (slot.w as usize + 1).min(WIDTH - x);
            let h = (slot.h as usize + 1).min(240 - y);
            // Both the dialog and its shadow fit in the viewport.
            let anchor = if x == 4 && y == 199 {
                15 // 4 * 3 + shift(15, 3) aligns with the roster at x=80
            } else if y == 110 && x < 85 && browser {
                // Centre confirmations over the file browser, excluding the exit icon.
                let left = (128 * 3 + super::EXTRA / 2usize).saturating_sub(w * 3 / 2);
                ((left.saturating_sub(x * 3) * 72 + super::EXTRA / 2) / super::EXTRA).min(72)
            } else if x >= 85 {
                54
            } else {
                let left = super::WIDE.saturating_sub(w * 3) / 2;
                ((left.saturating_sub(x * 3) * 72 + super::EXTRA / 2) / super::EXTRA).min(72)
            };
            // Overlapping popups must move as a group. Their common pixels
            // are already composited in the original framebuffer.
            for child in &mut self.windows {
                if child.x < x + w
                    && child.x + child.w > x
                    && child.y < y + h
                    && child.y + child.h > y
                {
                    child.anchor = anchor;
                }
            }
            self.windows.push(Window {
                x,
                y,
                w,
                h,
                passive_y: None,
                anchor,
                pixels: Vec::new(),
            });
            let base = self.backdrop.get_or_insert_with(|| Box::new(frame.clone()));
            g.dialog_backdrop(slot.saved.unwrap(), [x, y, w, h], 2, base);
            if (x, y, w) == (181, 86, 135) {
                // With the formation board open, squad hover only redraws
                // through x=175. Clear the old selection in the five-column
                // gutter, retaining the separator and the physical pointer.
                for row in (86..174).chain(177..186) {
                    for col in 176..181 {
                        let c = &mut base.art[row * WIDTH + col];
                        *c = crate::hd::Cell {
                            cursor: c.cursor,
                            ..crate::hd::Cell::panel(
                                (col - 2) as i16,
                                (row - 7) as i16,
                                239,
                                182,
                                8,
                            )
                        };
                    }
                }
            }
        }
    }

    pub(crate) fn capture(&mut self, rgb: &[u8], s: usize) {
        for win in &mut self.windows {
            for y in win.y * s..(win.y + win.h) * s {
                let i = (y * WIDTH + win.x) * s * 3;
                win.pixels.extend_from_slice(&rgb[i..i + win.w * s * 3]);
            }
        }
    }
}

#[test]
fn dialog_mouse_tracks_the_window_and_not_its_old_position() {
    let mut wide = Wide::default();
    wide.windows.push(Window {
        x: 89,
        y: 55,
        passive_y: None,
        w: 227,
        h: 177,
        anchor: 54,
        pixels: Vec::new(),
    });
    for y in [55, 110, 229] {
        for x in 89..316 {
            for dx in 0..3 {
                assert_eq!(wide.mouse(x * 3 + 240 + dx, y * 3), (x, y, false));
            }
        }
        assert!(wide.mouse(89 * 3 + 160, y * 3).2);
    }
    wide.windows.clear();
    assert_eq!(wide.mouse(89 * 3 + 160, 110 * 3), (89, 110, false));
}

//! Chart geometry travels with the screen cells so that a restored window,
//! cursor or change of scale redraws the same series without querying game state.
use super::Cell;
use crate::game::office::Line;
use crate::gfx::{BitmapId, Gfx};

const POSITION: u8 = 190;
const EMPTY: u8 = 191;
const ATTENDANCE: u8 = 192;
const HISTORY: u8 = 193;

pub(super) fn is_chart(c: Cell) -> bool {
    (POSITION..=HISTORY).contains(&c.sheet)
}

pub(crate) fn positions(g: &mut Gfx, screen: BitmapId, curve: &[Line]) {
    // Keep the bevel of the office desk. Each column carries the two ends of
    // its line segment, in the same logical coordinates as the VGA path.
    let Some(&last) = curve.last() else { return };
    // The first sample can land on the desk's upper rim in VGA.
    g.hd_region(screen, [61, 64, 120, 22], |x, y| {
        if y == 0 {
            return Cell::asset(23, (61 + x) as usize, 64 - 41);
        }
        let (x0, y0, x1, y1, colour) = curve
            .iter()
            .copied()
            .find(|line| x + 61 <= line.2)
            .unwrap_or(last);
        Cell {
            width: u16::from_le_bytes([x0 as u8, x1 as u8]),
            height: y0,
            background: y1,
            ..Cell::asset(
                if colour == 7 { EMPTY } else { POSITION },
                x as usize,
                (y - 1) as usize,
            )
        }
    });
}

pub(crate) fn attendance(g: &mut Gfx, screen: BitmapId, bars: &[i16]) {
    // The original has 19 slots but can store a twentieth home game.
    let width = 98.max(2 + 5 * bars.len() as i16);
    g.hd_region(screen, [208, 104, width, 16], |x, y| {
        let i = (x - 1).max(0) as usize / 5;
        Cell {
            height: bars.get(i).copied().unwrap_or(0).clamp(0, 13) as u8,
            width: width as u16,
            ..Cell::asset(ATTENDANCE, x as usize, y as usize)
        }
    });
}

pub(crate) fn history(g: &mut Gfx, screen: BitmapId, lines: &[(i16, i16, u8, u8)]) {
    let mut top = [u8::MAX; 50];
    let mut bands = [0; 256];
    for &(left, _, row, colour) in lines {
        let season = (left - 7) as usize / 5;
        top[season] = top[season].min(row);
        bands[row as usize] = colour;
    }
    g.hd_region(screen, [7, 169, 254, 60], |x, y| Cell {
        height: top.get(x as usize / 5).copied().unwrap_or(u8::MAX),
        background: bands[169 + y as usize],
        ..Cell::asset(HISTORY, x as usize, y as usize)
    });
}

type Rgb = [u8; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t + 0.5) as u8)
}

pub(super) fn pixel(c: Cell, dx: usize, dy: usize, scale: usize) -> Rgb {
    let s = scale as f32;
    let x = c.x as f32 + (dx as f32 + 0.5) / s;
    let y = c.y as f32 + (dy as f32 + 0.5) / s;
    let cover = |d: f32| (0.5 - d * s).clamp(0., 1.);
    if matches!(c.sheet, POSITION | EMPTY) {
        let mut bg = mix([33, 57, 115], [8, 22, 56], y / 21.);
        // The lip casts a short shadow onto the plot, never onto the data.
        let edge = x.min(y).min((120. - x).min(21. - y) * 2.);
        bg = mix(bg, [2, 8, 26], 0.72 * (1. - edge / 2.4).max(0.).powi(2));
        if c.sheet == EMPTY {
            return mix(bg, [84, 108, 149], cover((y - 9.5).abs() - 0.22));
        }
        let [a, b] = c.width.to_le_bytes();
        // Change segments exactly at the column boundary. Keep the end dots
        // inside the bezel without merging adjacent positions at the top.
        let x0 = a as f32 + 1. - 61.;
        let x1 = b as f32 + 1. - 61.;
        let ordinate = |v: u8| 1.25 + (v as f32 - 64.).clamp(0., 20.) * 18.5 / 20.;
        let y0 = ordinate(c.height);
        let y1 = ordinate(c.background);
        let (vx, vy) = (x1 - x0, y1 - y0);
        let t = (((x - x0) * vx + (y - y0) * vy) / (vx * vx + vy * vy).max(1.)).clamp(0., 1.);
        let distance = ((x - x0 - vx * t).powi(2) + (y - y0 - vy * t).powi(2)).sqrt();
        let point = ((x - x0).powi(2) + (y - y0).powi(2))
            .min((x - x1).powi(2) + (y - y1).powi(2))
            .sqrt();
        if (x0..=x1).contains(&x) && y > y0 + vy * (x - x0) / vx.max(1.) {
            bg = mix(bg, [81, 151, 221], 0.32 * (1. - y / 21.));
        }
        let line = mix(bg, [255, 201, 88], cover(distance - 0.48));
        return mix(line, [255, 242, 188], cover(point - 1.02));
    }

    let attendance = c.sheet == ATTENDANCE;
    let mut bg = mix(
        [8, 19, 42],
        [16, 36, 73],
        y / if attendance { 16. } else { 60. },
    );
    let (u, top, bottom, base) = if attendance {
        let edge = x.min(c.width as f32 - x).min(y).min(16. - y);
        bg = mix(bg, [122, 147, 184], cover(edge - 0.48));
        if c.height == 0 || x < 1. || x >= c.width as f32 - 1. {
            return bg;
        }
        ((x - 1.) % 5., 14.5 - c.height as f32, 15., [220, 65, 44])
    } else {
        let base = match c.background {
            25 => [252, 193, 81],
            26 => [211, 135, 64],
            27 => [151, 88, 52],
            _ => return bg,
        };
        (x % 5., c.height as f32 - 169., 60., base)
    };
    // Signed distance to a column with a slightly rounded cap.
    let side = (u - 2.5).abs() - 2.12;
    let cap = top - y;
    let radius = 0.62;
    let d = ((side + radius).max(0.).powi(2) + (cap + radius).max(0.).powi(2)).sqrt()
        + (side.max(cap) + radius).min(0.)
        - radius;
    let body = mix(base, [255, 229, 163], 0.22 * (1. - u / 5.));
    let colour = mix(body, [255, 226, 151], cover(cap.abs() - 0.48));
    mix(bg, colour, cover(d.max(y - bottom)))
}

#[test]
fn chart_limits_and_empty_series() {
    use crate::display::DisplayFrame;
    use crate::game::{office::office_curve, stats_screens::history_graph_lines};
    let mut g = Gfx::new();
    let screen = g.screen_open().bitmap;
    g.display_on();
    g.video_screen_on();
    let mut frame = DisplayFrame::new();
    positions(&mut g, screen, &office_curve(0, 1, |_| 0));
    attendance(&mut g, screen, &[]);
    history(&mut g, screen, &[]);
    assert!(g.to_display(&mut frame));
    assert_eq!(frame.art[74 * 320 + 120].sheet, EMPTY);
    assert_eq!(frame.art[110 * 320 + 210].height, 0);
    assert_eq!(frame.art[228 * 320 + 7].height, u8::MAX);
    positions(&mut g, screen, &office_curve(38, 90, |i| (i % 20) as u8));
    attendance(&mut g, screen, &[13; 20]);
    history(&mut g, screen, &history_graph_lines(&[1; 50]));
    assert!(g.to_display(&mut frame));
    assert_eq!(frame.art[74 * 320 + 120].sheet, POSITION);
    assert_eq!(frame.art[110 * 320 + 306].height, 13);
    assert_eq!(frame.art[171 * 320 + 254].height, 171);
    for s in [3, 5, 6, 9] {
        for i in [110 * 320 + 306, 171 * 320 + 254] {
            let [r, _, b] = pixel(frame.art[i], s / 2, s / 2, s);
            assert!(r > b);
        }
    }
}

//! HD coverage for BMINTRO. The original loop supplies all animation state.
use super::anim::{HEIGHT, WIDTH};
use crate::video::Vga;
use resvg::{tiny_skia as sk, usvg};

struct Artwork {
    scale: usize,
    masks: sk::Pixmap,
    rgb: Vec<u8>,
    cells: [u8; 24 * 24],
    lines: usize,
}

impl Artwork {
    fn new(scale: usize) -> Self {
        let tree = usvg::Tree::from_str(crate::assets::svg("intro.svg"), &Default::default())
            .expect("intro artwork");
        let mut masks = sk::Pixmap::new((WIDTH * scale) as u32, (HEIGHT * scale) as u32).unwrap();
        resvg::render(
            &tree,
            sk::Transform::from_scale(scale as f32, scale as f32),
            &mut masks.as_mut(),
        );
        Self {
            scale,
            masks,
            rgb: vec![0; WIDTH * HEIGHT * scale * scale * 3],
            cells: [0; 24 * 24],
            lines: 0,
        }
    }

    fn update(&mut self, vga: &Vga, shifts: usize) {
        let s = self.scale;
        let stride = WIDTH * s;
        let masks = self.masks.pixels();
        let colour = |id: u8| vga.dac[id as usize].map(Vga::dac_to_rgb8);
        let shade = |c: u8, a: u8| ((c as u16 * a as u16 + 127) / 255) as u8;

        // Even a partially filled corner cell has the same fade stage throughout.
        // Skip the hollow centre and repaint only cells that changed colour.
        for (i, old) in self.cells.iter_mut().enumerate() {
            let x = 64 + i % 24 * 8;
            let y = i / 24 * 8;
            if (88..232).contains(&x) && (16..152).contains(&y) {
                continue;
            }
            let start = y * WIDTH + x;
            let id = (0..8)
                .find_map(|r| {
                    let at = start + r * WIDTH;
                    vga.pixels[at..at + 8]
                        .iter()
                        .copied()
                        .find(|p| (2..=18).contains(p))
                })
                .unwrap_or(0);
            if id == *old {
                continue;
            }
            *old = id;
            let col = colour(id);
            for row in y * s..(y + 8) * s {
                let at = row * stride + x * s;
                for (j, m) in masks[at..at + 8 * s].iter().enumerate() {
                    if m.red() != 0 {
                        let k = 3 * (at + j);
                        self.rgb[k..k + 3].copy_from_slice(&col.map(|v| shade(v, m.red())));
                    }
                }
            }
        }

        // Reconstruct a smooth ramp between DAC samples, without revealing any
        // scanline before the original draws it. Catch up after Tab or resize.
        let sample = |row: usize| vga.pixels[(18 + row) * WIDTH + 160];
        let mut end = self.lines;
        while end < 132 && sample(end) != 0 {
            end += 1;
        }
        if end > self.lines {
            for row in self.lines.saturating_sub(2)..end {
                let lo = row.saturating_sub(1);
                let hi = (row + 2).min(end - 1);
                let a = colour(sample(lo));
                let b = colour(sample(hi));
                for dy in 0..s {
                    let t = (((row - lo) * s + dy) as f32 / ((hi - lo).max(1) * s) as f32).min(1.);
                    let col: [u8; 3] = std::array::from_fn(|c| {
                        (a[c] as f32 * (1. - t) + b[c] as f32 * t).round() as u8
                    });
                    let at = ((18 + row) * s + dy) * stride + 82 * s;
                    for (j, m) in masks[at..at + 156 * s].iter().enumerate() {
                        let k = 3 * (at + j);
                        self.rgb[k..k + 3].copy_from_slice(&col.map(|v| shade(v, m.green())));
                    }
                }
            }
            self.lines = end;
        }

        // Each odd band enters at x=3 and each even one at x=316.
        let remaining = 253 - shifts.min(253);
        let ink = colour(1);
        for y in 193 * s..200 * s {
            let row = y * stride;
            self.rgb[row * 3..(row + stride) * 3].fill(0);
            let right = (y / s) % 2 == 1;
            let len = shifts.min(192) * s;
            let src = row + 64 * s + if right { 192 * s - len } else { 0 };
            let dst = row
                + if right {
                    (256 - remaining) * s - len
                } else {
                    (64 + remaining) * s
                };
            for (j, m) in masks[src..src + len].iter().enumerate() {
                let k = 3 * (dst + j);
                self.rgb[k..k + 3].copy_from_slice(&ink.map(|v| shade(v, m.blue())));
            }
        }
    }
}

#[derive(Default)]
pub struct Screen {
    pub shifts: usize,
    artwork: Option<Artwork>,
}

impl Screen {
    pub fn render(&mut self, vga: &Vga, scale: usize) -> &[u8] {
        if self.artwork.as_ref().is_none_or(|a| a.scale != scale) {
            self.artwork = Some(Artwork::new(scale));
        }
        let art = self.artwork.as_mut().unwrap();
        art.update(vga, self.shifts);
        &art.rgb
    }
}

#[test]
fn intro_hd_follows_original() {
    use super::anim::{ITERATIONS_TO_FINISH, Intro, data_segment};
    let Some(dir) = bmp_formats::data_dir() else {
        return;
    };
    let exe = std::fs::read(dir.join("BMINTRO.EXE")).unwrap();
    let mut anim = Intro::new(data_segment(&exe).unwrap());
    let mut screen = Screen::default();
    let mut vga = Vga::new();
    vga.dac = bmp_formats::pal::bmintro_palette(&exe).unwrap().entries;
    let mut preview = std::env::var_os("BMP_EXPORT_INTRO").map(|dir| {
        [("Classic", 1), ("HD", 3)].map(|(name, s)| {
            let file =
                std::fs::File::create(std::path::Path::new(&dir).join(format!("Intro-{name}.png")))
                    .unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 320 * s, 200 * s);
            enc.set_color(png::ColorType::Rgb);
            enc.set_animated(ITERATIONS_TO_FINISH + 1, 1).unwrap();
            enc.set_frame_delay(100, 7009).unwrap();
            enc.write_header().unwrap()
        })
    });
    for n in 0..=ITERATIONS_TO_FINISH {
        if n > 0 {
            anim.iterate();
        }
        vga.pixels[..WIDTH * HEIGHT].copy_from_slice(anim.screen());
        screen.shifts = anim.shifts;
        assert_eq!(screen.shifts, n.saturating_sub(90) as usize);
        let rgb = screen.render(&vga, 3);
        for y in 18..150 {
            let k = ((y * 3 + 1) * 960 + 480) * 3;
            assert_eq!(rgb[k] > 0, anim.screen()[y * 320 + 160] != 0);
        }
        if matches!(n, 83 | 144 | 210 | 263 | 342 | 343) {
            let mut resumed = Screen {
                shifts: anim.shifts,
                artwork: None,
            };
            assert!(resumed.render(&vga, 3) == rgb, "frame {n}");
        }
        if let Some([classic, hd]) = &mut preview {
            classic.write_image_data(&vga.to_rgb24()).unwrap();
            hd.write_image_data(rgb).unwrap();
        }
    }
    assert!(anim.finished());
}

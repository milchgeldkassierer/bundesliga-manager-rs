//! Inconsolata with one baseline and one advance per size.
use super::sk;
use std::sync::OnceLock;
use ttf_parser::{Face, OutlineBuilder, Tag};

struct Builder(sk::PathBuilder);
impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, -y1, x, -y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, -y1, x2, -y2, x, -y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn character(i: usize) -> char {
    // Reverse the game's map_char, including the mod's additional euro slot.
    let c = match (i % 96 + 32) as u8 {
        // Micro4 repurposes these slots for goal differences and empty results.
        b'#' if i < 96 => '±',
        b'@' if i < 96 => '–',
        b'[' => 'Ä',
        b'\\' => 'Ö',
        b']' => 'Ü',
        b'\x60' => '\\',
        b'{' => 'ä',
        b'|' => 'ö',
        b'}' => 'ü',
        b'~' => 'ß',
        127 => '€',
        b => b as char,
    };
    if i >= 192 && c != 'ß' {
        c.to_uppercase().next().unwrap()
    } else {
        c
    }
}

pub(super) fn advance(i: usize) -> usize {
    [5, 7, 14][i / 96]
}

fn letters() -> &'static [Option<sk::Path>] {
    static CACHE: OnceLock<Vec<Option<sk::Path>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut face =
            Face::parse(crate::assets::bytes("Inconsolata.ttf"), 0).expect("Inconsolata");
        (0..288)
            .map(|i| {
                let size = i / 96;
                if i % 96 == 0 {
                    face.set_variation(Tag::from_bytes(b"wght"), [730., 760., 820.][size])
                        .expect("variable weight");
                }
                let original = character(i);
                let c = match original {
                    'Ä' => 'A',
                    'Ö' => 'O',
                    'Ü' => 'U',
                    c => c,
                };
                if c == ' ' {
                    return None;
                }
                let id = face.glyph_index(c).expect("Inconsolata game glyph");
                let mut outline = Builder(sk::PathBuilder::new());
                face.outline_glyph(id, &mut outline)?;
                let units = face.glyph_hor_advance(face.glyph_index('M')?)? as f32;
                let cap = face.glyph_bounding_box(face.glyph_index('H')?)?.y_max as f32;
                let width = advance(i) as f32;
                let base: f32 = [4.95, 6.65, 14.4][size];
                let sy = [4.6, 6.1, 13.2][size] / cap;
                let sx = width * 0.94 / units;
                let path = outline.0.finish()?;
                let r = path.compute_tight_bounds()?;
                // Reserve room for accents and descenders without changing the horizontal metrics.
                let height = [6., 8., 16.][size];
                let scale = sy.min(height / r.height()) * if original == c { 1. } else { 0.87 };
                let y = base.max(-r.top() * scale).min(height - r.bottom() * scale);
                let body =
                    path.transform(sk::Transform::from_row(sx, 0., 0., scale, width * 0.03, y))?;
                if original == c {
                    return Some(body);
                }
                // Keep the baseline fixed. Put compact dots in the top margin.
                let mut joined = sk::PathBuilder::new();
                joined.push_path(&body);
                for x in [0.33, 0.67] {
                    let radius = width * 0.072;
                    joined.push_circle(width * x, radius, radius);
                }
                joined.finish()
            })
            .collect()
    })
}

pub(super) fn path(i: usize) -> Option<&'static sk::Path> {
    letters()[i].as_ref()
}

pub(super) fn labels(image: &mut sk::Pixmap, id: usize, s: usize) {
    let white = [242, 247, 255];
    let grey = [184, 199, 228];
    let gold = [17, 33, 65];
    let labels: &[(&str, f32, f32, [u8; 3])] = match id {
        33 => &[
            ("L", 6., 1., white),
            ("S", 95., 1., white),
            ("AN", 112., 1., grey),
            ("AUS", 136., 1., grey),
            ("AN", 160., 1., gold),
            ("AUS", 184., 1., gold),
        ],
        37 => &[("EINSATZ", 25., 1.1, white)],
        _ => return,
    };
    for &(text, center, size, [r, g, b]) in labels {
        let mut paint = sk::Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        let bounds = |b: u8| {
            path((b - 32) as usize)
                .unwrap()
                .compute_tight_bounds()
                .unwrap()
        };
        let unit = 4. * size / advance(0) as f32;
        let width = (text.len() - 1) as f32 * 4. * size
            + (bounds(text.as_bytes()[0]).left()
                + bounds(*text.as_bytes().last().unwrap()).right())
                * unit;
        for (n, c) in text.bytes().enumerate() {
            let i = (c - 32) as usize;
            let x = center - width / 2. + n as f32 * 4. * size;
            let letter = path(i).unwrap();
            let scale = s as f32;
            image.fill_path(
                letter,
                &paint,
                sk::FillRule::Winding,
                sk::Transform::from_row(
                    scale * size * 4. / advance(i) as f32,
                    0.,
                    0.,
                    scale * size,
                    x * scale,
                    6. * scale,
                ),
                None,
            );
        }
    }
}

#[cfg(test)]
#[test]
fn raster_dimensions() {
    assert_eq!(character(3), '±');
    assert_eq!(character(32), '–');
    for scale in [3, 5, 6, 9, 12] {
        let atlas = super::Atlas::new(scale);
        assert_eq!(atlas.masks.len(), 288);
        for (i, m) in atlas.masks.iter().enumerate() {
            assert_eq!(m.width() as usize, advance(i) * scale * 3);
            assert_eq!(m.height() as usize, [6, 8, 16][i / 96] * scale);
            assert_eq!(
                m.pixels().iter().any(|p| p.alpha() > 0),
                character(i) != ' ',
                "slot {i}"
            );
        }
    }
}

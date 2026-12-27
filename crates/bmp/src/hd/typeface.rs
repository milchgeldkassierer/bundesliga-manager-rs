//! Tektur with one baseline per size. A letter's outline fills a cell of its own share of
//! the line: its ink and an even gap, so narrow letters leave no holes.
use super::sk;
use bmp_formats::font::ACCENT_CODES;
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

/// The slots of one size: the 95 of the game's fonts, the mod's euro sign, and the letters
/// another language needs (`bmp_formats::font::ACCENT_CODES`, in that order) with two spare.
pub(crate) const SLOTS: usize = 112;

/// The slot of a letter that has no slot in the game's fonts: one of another language's
/// letters by its byte code, else the euro sign.
pub(crate) fn extra_slot(code: u8) -> usize {
    if code == b'\'' {
        return (code - b' ') as usize;
    }
    ACCENT_CODES
        .iter()
        .position(|c| c.1 == code)
        .map_or(95, |at| 96 + at)
}

/// The slot of a character of a label.
fn slot_of(c: char) -> usize {
    match c {
        ' '..='~' => c as usize - 32,
        'Ä' => (b'[' - 32) as usize,
        'Ö' => (b'\\' - 32) as usize,
        'Ü' => (b']' - 32) as usize,
        'ä' => (b'{' - 32) as usize,
        'ö' => (b'|' - 32) as usize,
        'ü' => (b'}' - 32) as usize,
        'ß' => (b'~' - 32) as usize,
        '€' => 95,
        _ => ACCENT_CODES
            .iter()
            .position(|a| a.0 == c)
            .map_or(0, |at| 96 + at),
    }
}

fn character(i: usize) -> char {
    if i % SLOTS >= 96 {
        let c = ACCENT_CODES.get(i % SLOTS - 96).map_or(' ', |c| c.0);
        // The headline font has capitals only.
        return if i >= 2 * SLOTS {
            c.to_uppercase().next().unwrap()
        } else {
            c
        };
    }
    // Reverse the game's map_char, including the mod's additional euro slot.
    let c = match (i % SLOTS + 32) as u8 {
        // Micro4 repurposes these slots for goal differences and empty results.
        b'#' if i < SLOTS => '±',
        b'@' if i < SLOTS => '–',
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
    if i >= 2 * SLOTS && c != 'ß' {
        c.to_uppercase().next().unwrap()
    } else {
        c
    }
}

pub(super) fn advance(i: usize) -> usize {
    [5, 7, 14][i / SLOTS]
}

/// The gap beside a letter and the width of a space, in cap heights.
const GAP: f32 = 0.2;
const SPACE: f32 = 0.5;
/// The most pixels per cap height of width that a letter may take, for each size.
pub(super) const WIDEST: [usize; 3] = [6, 8, 18];

struct Letter {
    path: Option<sk::Path>,
    /// The width the letter wants, in thousandths of the cap height.
    share: usize,
}

fn letters() -> &'static [Letter] {
    static CACHE: OnceLock<Vec<Letter>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut face = Face::parse(crate::assets::bytes("Tektur.ttf"), 0).expect("Tektur");
        (0..3 * SLOTS)
            .map(|i| {
                if i % SLOTS == 0 {
                    face.set_variation(Tag::from_bytes(b"wght"), [600., 600., 700.][i / SLOTS])
                        .expect("variable weight");
                }
                letter(&face, i)
            })
            .collect()
    })
}

fn letter(face: &Face, i: usize) -> Letter {
    let original = character(i);
    let c = match original {
        ' ' => {
            return Letter {
                path: None,
                share: (SPACE * 1000.) as usize,
            };
        }
        'Ä' => 'A',
        'Ö' => 'O',
        'Ü' => 'U',
        c => c,
    };
    let umlaut = original != c;
    let glyph = |c| face.glyph_index(c).expect("Tektur game glyph");
    let bounds = |c| face.glyph_bounding_box(glyph(c)).expect("Tektur outline");
    let mut outline = Builder(sk::PathBuilder::new());
    face.outline_glyph(glyph(c), &mut outline);
    let path = outline.0.finish().expect("Tektur outline");
    let r = path.bounds();
    let cap = bounds('H').y_max as f32;
    // All digits take the same width, so numbers stay in their columns.
    let ink = match c {
        '0'..='9' => bounds('0').width() as f32,
        _ => r.width(),
    };
    let want = ink / cap + GAP;
    let size = i / SLOTS;
    let width = advance(i) as f32;
    let base: f32 = [4.95, 6.65, 14.4][size];
    let sy = [4.6, 6.1, 13.2][size] / cap;
    // Reserve room for accents and descenders.
    let height = [6., 8., 16.][size];
    let scale = sy.min(height / r.height()) * if umlaut { 0.87 } else { 1. };
    let y = base.max(-r.top() * scale).min(height - r.bottom() * scale);
    let sx = width / (want * cap);
    let x = width / 2. - (r.left() + r.right()) / 2. * sx;
    let mut path = path
        .transform(sk::Transform::from_row(sx, 0., 0., scale, x, y))
        .expect("Tektur outline");
    if umlaut {
        // Keep the baseline fixed. Put compact square dots in the top margin.
        let mut joined = sk::PathBuilder::new();
        joined.push_path(&path);
        let dot = width * 0.14;
        for x in [0.33, 0.67] {
            let (x, y) = (width * x - dot / 2., width * 0.02);
            joined.push_rect(sk::Rect::from_xywh(x, y, dot, dot * 0.9).unwrap());
        }
        path = joined.finish().unwrap();
    }
    Letter {
        path: Some(path),
        share: (want * 1000.) as usize,
    }
}

/// A letter's share of its line; only the ratio to the others counts. Text is laid out for HD
/// in the original look too, so without the HD folder all letters count the same.
pub(super) fn share(i: usize) -> usize {
    if !crate::assets::loaded() {
        return 1000;
    }
    letters()[i].share
}

/// The letters of `text` in font `size`, each with its left edge and its horizontal scale
/// in a line of the given width.
pub(super) fn line(
    text: &str,
    size: usize,
    width: f32,
) -> impl Iterator<Item = (Option<&'static sk::Path>, f32, f32)> {
    let slot = move |c: char| size * SLOTS + slot_of(c);
    let total = shares(text, size) as f32;
    let mut left = 0.;
    text.chars().map(move |b| {
        let i = slot(b);
        let own = share(i) as f32 / total * width;
        let x = left;
        left += own;
        (path(i), x, own / advance(i) as f32)
    })
}

/// The shares of the letters of `text` in font `size` together: the whole that [`line`]
/// divides its width by.
pub(super) fn shares(text: &str, size: usize) -> usize {
    text.chars().map(|c| share(size * SLOTS + slot_of(c))).sum()
}

pub(crate) fn path(i: usize) -> Option<&'static sk::Path> {
    letters()[i].path.as_ref()
}

/// A word that is painted into a picture: its German wording, for which its place was
/// measured, and the text the language layer shows for it (the German slice itself while
/// the game is German).
pub(super) type Label = (&'static str, &'static str);

/// The [`Label`] of a German word: `both!(text_str!("AUS"))`. The request to the language
/// layer is written out at the word, where a reader and `tools/i18n.py coverage` look for
/// it; the macro makes that request and keeps the German wording beside the answer.
macro_rules! both {
    (text_str!($german:expr)) => {{
        let german: &'static str = $german;
        (german, ::bmp_i18n::text_str!(german))
    }};
}
pub(super) use both;

pub(super) fn labels(image: &mut sk::Pixmap, id: usize, s: usize) {
    let white = [242, 247, 255];
    let grey = [184, 199, 228];
    let gold = [17, 33, 65];
    let labels: &[(Label, f32, f32, [u8; 3])] = match id {
        33 => &[
            // The ends of the speed slider (langsam, schnell): single letters, which the
            // language files do not hold.
            (
                (
                    "L",
                    match bmp_i18n::language() {
                        "en" => "S",
                        _ => "L",
                    },
                ),
                6.,
                1.,
                white,
            ),
            (
                (
                    "S",
                    match bmp_i18n::language() {
                        "en" => "F",
                        "it" => "V",
                        _ => "S",
                    },
                ),
                95.,
                1.,
                white,
            ),
            (both!(text_str!("AN")), 112., 1., grey),
            (both!(text_str!("AUS")), 136., 1., grey),
            (both!(text_str!("AN")), 160., 1., gold),
            (both!(text_str!("AUS")), 184., 1., gold),
        ],
        37 => &[(both!(text_str!("EINSATZ")), 25., 1.1, white)],
        _ => return,
    };
    draw_labels(image, labels, s);
}

// Reuse the two faces from options.svg before AN/AUS is painted on them.
pub(super) fn switches(options: &sk::Pixmap, s: usize) -> sk::Pixmap {
    let w = 24 * s;
    let h = 17 * s;
    let mut image = sk::Pixmap::new((w * super::SWITCH_TEXT.len()) as u32, (3 * h) as u32).unwrap();
    let stride = image.width() as usize;
    for (state, (source, ink)) in [
        (100, [184, 199, 228]),
        (148, [17, 33, 65]),
        (100, [96, 113, 145]),
    ]
    .into_iter()
    .enumerate()
    {
        let face = options
            .clone_rect(sk::IntRect::from_xywh((source * s) as i32, 0, w as u32, h as u32).unwrap())
            .unwrap();
        for (i, label) in super::SWITCH_TEXT.into_iter().enumerate() {
            let mut tile = face.clone();
            draw_labels(&mut tile, &[((label, label), 12., 1., ink)], s);
            for (y, row) in tile.pixels().chunks_exact(w).enumerate() {
                let start = (state * h + y) * stride + i * w;
                image.pixels_mut()[start..start + w].copy_from_slice(row);
            }
        }
    }
    image
}

fn draw_labels(image: &mut sk::Pixmap, labels: &[(Label, f32, f32, [u8; 3])], s: usize) {
    for &((german, text), center, size, [r, g, b]) in labels {
        let mut paint = sk::Paint::default();
        paint.set_color_rgba8(r, g, b, 255);
        // Four pixels a letter; a long translation is squeezed into 1.4 times the room of
        // the German word, which keeps it off the label beside it.
        let room = |text: &str| text.chars().count() as f32 * 4. * size;
        let width = room(text).min(1.4 * room(german));
        let scale = s as f32;
        for (letter, x, stretch) in line(text, 0, width) {
            // A blank between two words of a translation has no outline.
            let Some(letter) = letter else { continue };
            image.fill_path(
                letter,
                &paint,
                sk::FillRule::Winding,
                sk::Transform::from_row(
                    scale * stretch,
                    0.,
                    0.,
                    scale * size,
                    (center - width / 2. + x) * scale,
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
    assert_eq!(character(2 * SLOTS + 96), 'À');
    assert_eq!(character(extra_slot(b'\'')), '\'');
    assert_eq!(extra_slot(0x85), 96);
    assert_eq!(extra_slot(bmp_formats::font::EURO), 95);
    for scale in [3, 5, 6, 9, 12] {
        let atlas = super::Atlas::new(scale);
        assert_eq!(atlas.masks.len(), 3 * SLOTS);
        for (i, m) in atlas.masks.iter().enumerate() {
            assert_eq!(m.width() as usize, advance(i) * scale * 3);
            assert_eq!(m.height() as usize, [6, 8, 16][i / SLOTS] * scale);
            assert_eq!(
                m.pixels().iter().any(|p| p.alpha() > 0),
                character(i) != ' ',
                "slot {i}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn shares_follow_the_letters() {
    for size in 0..3 {
        let share = |b: u8| share(size * SLOTS + (b - 32) as usize);
        assert!(share(b'I') < share(b'E') && share(b'E') < share(b'M'));
        assert!((b'0'..=b'9').all(|b| share(b) == share(b'0')));
    }
    let placed: Vec<_> = line("MIT 1", 0, 25.).collect();
    assert_eq!(placed[0].1, 0.);
    assert!(placed[3].0.is_none());
    let (_, x, stretch) = placed[4];
    assert!((x + stretch * advance(0) as f32 - 25.).abs() < 0.01);
}

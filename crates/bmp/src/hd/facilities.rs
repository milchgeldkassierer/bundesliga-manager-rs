//! Modern menu sheets. Dimensions and offsets are logical VGA coordinates.
use super::typeface::{Label, both};
use super::{office_art::paint, sk, typeface};
type Image = sk::Pixmap;
const WHITE: u32 = 0xf1f5ff;
const GOLD: u32 = 0xffd57a;

pub(super) fn label(dst: &mut Image, text: &str, [cx, cy, w, h]: [f32; 4], rgb: u32, s: u32) {
    let scale = s as f32;
    // Centre numeric labels on the visible ink, including the narrow digit 1.
    let (mut left, mut top) = (cx - w / 2., cy - h / 2.);
    if !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit()) {
        let bounds = |c: u8| {
            typeface::path(typeface::SLOTS + (c - 32) as usize)
                .unwrap()
                .compute_tight_bounds()
                .unwrap()
        };
        let advance = typeface::advance(typeface::SLOTS) as f32;
        let bytes = text.as_bytes();
        let before = bounds(bytes[0]).left();
        let after = advance - bounds(bytes[bytes.len() - 1]).right();
        left += (after - before) * w / (text.len() as f32 * advance) / 2.;
        let zero = bounds(b'0');
        top += (7. - zero.top() - zero.bottom()) * h / 14.;
    }
    let mut pen = sk::Paint::default();
    pen.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
    for (letter, x, stretch) in typeface::line(text, 1, w) {
        if let Some(path) = letter {
            dst.fill_path(
                path,
                &pen,
                sk::FillRule::Winding,
                sk::Transform::from_row(
                    scale * stretch,
                    0.,
                    0.,
                    scale * h / 7.,
                    (left + x) * scale,
                    top * scale,
                ),
                None,
            );
        }
    }
}

/// The width of the box of a label whose box was measured `w` wide for its German word: a
/// translation gets the width its letters take at the size of the German ones, at most 1.4
/// times the German width, so that a long word is squeezed instead of running over what
/// stands beside it.
fn width_tr((german, shown): Label, w: f32) -> f32 {
    if shown == german {
        return w;
    }
    // `label` paints in the middle size.
    let letters = |text| typeface::shares(text, 1) as f32;
    (w * letters(shown) / letters(german)).min(1.4 * w)
}

/// [`label`] for a German word of the program in the selected language
/// (`both!(text_str!("NEIN"))`): around the same centre, in a box as wide as [`width_tr`]
/// gives. German is painted exactly as by [`label`].
pub(super) fn label_tr(dst: &mut Image, text: Label, [cx, cy, w, h]: [f32; 4], rgb: u32, s: u32) {
    label(dst, text.1, [cx, cy, width_tr(text, w), h], rgb, s);
}

use super::{BOARD_SIZES, LAMP_SIZES};
fn stadiums(sheets: &mut [Option<Image>], s: u32) {
    // Each strip contains three separately painted views, from pristine to dilapidated.
    for (size, bytes) in [
        "stands-0.webp",
        "stands-1.webp",
        "stands-2.webp",
        "stands-3.webp",
    ]
    .into_iter()
    .enumerate()
    {
        let strip = crate::assets::image(bytes);
        let h = strip.height() / 3;
        for wear in 0..3 {
            let mut view = Image::new(138 * s, 81 * s).unwrap();
            paint(
                &mut view,
                &strip,
                [0, wear * h + 6, strip.width(), h - 12],
                [0, 0, 138 * s, 81 * s],
            );
            sheets[9 + 3 * size + wear as usize] = Some(view);
        }
    }
    let lamps = crate::assets::image("lamps.webp");
    let boards = crate::assets::image("boards.webp");
    let mut fixtures = Image::new(158 * s, 106 * s).unwrap();
    // Row = wear, three lamp sizes followed by three scoreboard sizes.
    for wear in 0..3 {
        for level in 0..3 {
            let (w, h) = LAMP_SIZES[level];
            paint(
                &mut fixtures,
                &lamps,
                [44 + 509 * wear, 48, 432, 936],
                [18 * level as u32 * s, 34 * wear * s, w * s, h * s],
            );
            let (w, h) = BOARD_SIZES[level];
            paint(
                &mut fixtures,
                &boards,
                [48, 112 + 474 * wear, 930, 407],
                [(54 + 34 * level as u32) * s, 34 * wear * s, w * s, h * s],
            );
        }
    }
    sheets[40] = Some(fixtures);
}

fn sponsors(logo: &mut Image, s: u32) {
    // Remove the neutral paper from the supplied artwork before scaling for the shirt.
    for (bytes, crop, area, white) in [
        (
            "software2000.webp",
            [17, 12, 84, 84],
            [8, 2, 22, 22],
            255u32,
        ),
        (
            "amiga-joker.webp",
            [5, 32, 606, 248],
            [40, 42, 36, 15],
            239u32,
        ),
    ] {
        let mut mark = crate::assets::image(bytes);
        for p in mark.data_mut().as_chunks_mut::<4>().0 {
            let paper =
                (*p[..3].iter().min().unwrap() as u32).saturating_sub(180) * 255 / (white - 180);
            let paper = paper.min(255);
            for c in &mut p[..3] {
                *c = c
                    .saturating_sub((white * paper / 255) as u8)
                    .min((255 - paper) as u8);
            }
            p[3] = (255 - paper) as u8;
        }
        paint(logo, &mark, crop, area.map(|v| v * s));
    }
    for (n, title, cy, w, h, col) in [
        (0, "Software 2000", 26, 37, 4, 0x101944),
        (1, "Foto", 4, 24, 6, 0x742441),
        (1, "Oka", 26, 22, 6, 0x742441),
        (2, "KBC", 15, 23, 6, 0xb82330),
        (3, "Stahl KG", 26, 34, 5, 0x302440),
        (4, "V-Bank", 6, 32, 6, 0x295a36),
        (5, "Studio", 7, 32, 7, 0x1d3f83),
        (7, "Chemie", 23, 33, 6, 0x9e2641),
        (9, "KRON", 18, 27, 6, 0xfff2c7),
        (9, "SOFTWARE", 26, 32, 5, 0x702c18),
    ] {
        label(
            logo,
            title,
            [
                (n % 5 * 39 + 19) as f32,
                (n / 5 * 33 + 1 + cy) as f32,
                w as f32,
                h as f32,
            ],
            col,
            s,
        );
    }
    // The signs have a solid backing. Print only the transparent artwork on fabric.
    let large = logo.clone();
    let mut backing = sk::Paint::default();
    backing.set_color_rgba8(248, 242, 216, 255);
    for n in 0..10 {
        let (x, y) = (n % 5 * 39 * s, (1 + n / 5 * 33) * s);
        logo.fill_rect(
            sk::Rect::from_xywh(x as f32, y as f32, (38 * s) as f32, (30 * s) as f32).unwrap(),
            &backing,
            sk::Transform::identity(),
            None,
        );
        paint(logo, &large, [x, y, 38 * s, 30 * s], [x, y, 38 * s, 30 * s]);
        paint(
            logo,
            &large,
            [n % 5 * 39 * s, (1 + n / 5 * 33) * s, 38 * s, 30 * s],
            [(n % 5 * 28 + 3) * s, (67 + n / 5 * 18) * s, 20 * s, 16 * s],
        );
    }
}

pub(super) fn install(sheets: &mut [Option<Image>], s: u32, wanted: usize) {
    if sheets[wanted].is_some() {
        return;
    }
    match wanted {
        9..=20 | 40 => stadiums(sheets, s),
        36 | 57..=61 => trophies(sheets, s),
        38 => scoreboard(sheets, s),
        55 | 56 => dates(sheets, s),
        id if id == super::KRON as usize => credits(sheets, s),
        8 | 28 | 31 | 32 | 39 | 41..=54 => {
            let id = match wanted {
                51 => 50,
                52 => 46,
                _ => wanted,
            };
            if id == 46 {
                install(sheets, s, 32);
            }
            menu(sheets, s, id);
        }
        _ => {}
    }
}

fn credits(sheets: &mut [Option<Image>], s: u32) {
    // The full credits logo includes its own lettering. Fit it inside PIC 39.
    let logo = &crate::assets::image("kron.webp");
    let side = 76 * s;
    let height = (side * logo.height() + logo.width() / 2) / logo.width();
    let mut credits = Image::new(side, side).unwrap();
    paint(
        &mut credits,
        logo,
        [0, 0, logo.width(), logo.height()],
        [0, (side - height) / 2, side, height],
    );
    sheets[super::KRON as usize] = Some(credits);
}

pub(super) const AREAS: [[u32; 4]; 5] = [
    [4, 125, 465, 465],
    [486, 98, 356, 550],
    [871, 46, 440, 612],
    [1370, 88, 316, 564],
    [1777, 62, 354, 591],
];
pub(super) fn areas() -> [[u32; 4]; 5] {
    let mut a = AREAS;
    if let Some(style) = crate::package::style() {
        a[0] = style.trophies.league;
        a[1] = style.trophies.cup;
    }
    a
}
pub(super) fn trophy(i: usize) -> Image {
    if crate::package::individual_trophies() {
        return crate::package::trophy(i);
    }
    let [x,y,w,h] = areas()[i];
    static ATLAS: bmp_game::mod2026::PerPackage<Image> = bmp_game::mod2026::PerPackage::new();
    let mut img = ATLAS.get_or_init(|| crate::assets::image("trophies.webp"))
        .clone_rect(sk::IntRect::from_xywh(x as i32,y as i32,w,h).unwrap()).unwrap();
    // Only the legacy atlas has a navy backing.
    for p in img.data_mut().as_chunks_mut::<4>().0 {
        let blue = p[2] as i32 - p[0] as i32;
        let key = ((blue - 17) * 255 / 29).clamp(0, 255) as u8;
        for (c, b) in p.iter_mut().zip([5, 22, 56, 255]) {
            *c = c
                .saturating_sub((b as u32 * key as u32 / 255) as u8)
                .min(255 - key);
        }
    }
    img
}

fn trophies(sheets: &mut [Option<Image>], s: u32) {
    let mut trophies = Image::new(21 * s, 113 * s).unwrap();

    for i in 0..5 {
        let cups = &trophy(i);
        let area = [0,0,cups.width(),cups.height()];
        let w = ((21 * area[2] + area[3] / 2) / area[3]).clamp(1,21);
        paint(
            &mut trophies,
            cups,
            area,
            [(21 - w) * s / 2, i as u32 * 23 * s, w * s, 21 * s],
        );
        // The winner panel uses the original cutout, independently of the small career strip.
        let side = 88 * s;
        let mut panel = Image::new(side, side).unwrap();
        for (n, pixel) in panel.pixels_mut().iter_mut().enumerate() {
            let (x, y) = (n as u32 % side, n as u32 / side);
            let edge = x.min(y).min(side - 1 - x).min(side - 1 - y);
            let [r, g, b] = if edge < s {
                [105, 61, 20]
            } else if edge < 2 * s {
                [255, 215, 122]
            } else {
                [9, 24 + (side - y) * 21 / side, 59 + (side - y) * 38 / side]
            };
            *pixel = sk::PremultipliedColorU8::from_rgba(r as u8, g as u8, b as u8, 255).unwrap();
        }
        let h = 78 * s;
        let w = (h * area[2] + area[3] / 2) / area[3];
        paint(
            &mut panel,
            cups,
            area,
            [(side - w) / 2, (side - h) / 2, w, h],
        );
        sheets[super::WINNER_BASE as usize + i] = Some(panel);
    }
    sheets[36] = Some(trophies);
}

fn dates(sheets: &mut [Option<Image>], s: u32) {
    let dates = &crate::assets::image("special-dates.webp");
    // Both source rectangles match the 48:57 frame without stretching either motif.
    for (id, area) in [(55, [138, 41, 704, 836]), (56, [994, 6, 672, 798])] {
        let mut img = Image::new(48 * s, 57 * s).unwrap();
        paint(&mut img, dates, area, [0, 0, 48 * s, 57 * s]);
        sheets[id] = Some(img);
    }
}

fn scoreboard(sheets: &mut [Option<Image>], s: u32) {
    let mut img = super::scoreboard::render(s);
    label_tr(
        &mut img,
        both!(text_str!("Zuschauer")),
        [27., 85., 43., 7.],
        WHITE,
        s,
    );
    // PIC 38: the leaders end at x=115, the colon at x=118. Keep their
    // spacing independent of the font's advance and the two live values.
    let mut dots = sk::PathBuilder::new();
    for (i, (text, count)) in [
        (both!(text_str!("Gelbe Karten")), 2),
        (both!(text_str!("Rote Karten")), 3),
        (both!(text_str!("Verletzt")), 11),
        (both!(text_str!("Spieler")), 14),
        (both!(text_str!("Chancen")), 10),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 80.5 + 7. * i as f32;
        let german = 117. - 2. * count as f32 - 62.;
        // A translation starts at the same left edge, ends before the colon at the latest
        // and is followed by as many leaders as still fit.
        let w = width_tr(text, german).min(55.);
        let count = if w == german {
            count
        } else {
            ((55. - w) / 2.) as i32
        };
        label(&mut img, text.1, [61. + w / 2., y, w, 6.], WHITE, s);
        for j in 0..count {
            dots.push_circle(115.5 - 2. * j as f32, y + 2., 0.53);
        }
        dots.push_circle(118.5, y, 0.56);
        dots.push_circle(118.5, y + 2., 0.56);
    }
    let mut ink = sk::Paint::default();
    ink.set_color_rgba8(241, 245, 255, 255);
    img.fill_path(
        &dots.finish().unwrap(),
        &ink,
        sk::FillRule::Winding,
        sk::Transform::from_scale(s as f32, s as f32),
        None,
    );

    sheets[38] = Some(img);
}

fn menu(sheets: &mut [Option<Image>], s: u32, wanted: usize) {
    for (id, svg) in [
        (8, crate::assets::svg("match.svg")),
        (39, crate::assets::svg("masthead.svg")),
        (28, crate::assets::svg("camp-player.svg")),
        (31, crate::assets::svg("contract.svg")),
        (32, crate::assets::svg("marks.svg")),
        (41, crate::assets::svg("tactics.svg")),
        (42, crate::assets::svg("bank.svg")),
        (44, crate::assets::svg("levels.svg")),
        (45, crate::assets::svg("highscore.svg")),
        (46, crate::assets::svg("sponsors.svg")),
        (47, crate::assets::svg("draw.svg")),
        (48, crate::assets::svg("drum.svg")),
        (49, crate::assets::svg("training.svg")),
        (50, crate::assets::svg("camps.svg")),
        (53, crate::assets::svg("slider.svg")),
        (54, crate::assets::svg("day.svg")),
    ] {
        if id != wanted {
            continue;
        }
        let tree = resvg::usvg::Tree::from_str(svg, &Default::default()).unwrap();
        let size = tree.size().to_int_size();
        let mut img = Image::new(size.width() * s, size.height() * s).unwrap();
        if id == 45 {
            let goal = &crate::assets::image("goal.webp");
            paint(
                &mut img,
                goal,
                // Keep the entire floodlight visible to the left of the ranking.
                [12, 4, goal.width() - 12, goal.height() - 9],
                [0, 0, 320 * s, 240 * s],
            );
        }
        resvg::render(
            &tree,
            sk::Transform::from_scale(s as f32, s as f32),
            &mut img.as_mut(),
        );
        match id {
            8 => {
                let events = &crate::assets::image("referee.webp");
                // Sample inside each tile, excluding the white gutters and rounded corners.
                for (left, x, w) in [(6, 1, 40), (549, 42, 40), (1092, 83, 40), (1635, 124, 39)] {
                    paint(
                        &mut img,
                        events,
                        [left, 74, 530, 566],
                        [x * s, 102 * s, w * s, 40 * s],
                    );
                }
                for (german, rect, rgb) in [
                    ("TOR!", [129., 111., 29., 12.], 0xbbf6ff),
                    ("Foul!", [85., 103., 36., 13.], 0xff6952),
                ] {
                    let shown = bmp_i18n::tr_str("match.image", german);
                    if shown == german {
                        continue;
                    }
                    let [x, y, w, h] = rect;
                    let mut paint = sk::Paint::default();
                    paint.set_color_rgba8(4, 23, 42, 255);
                    img.fill_rect(
                        sk::Rect::from_xywh(x, y, w, h).unwrap(),
                        &paint,
                        sk::Transform::from_scale(s as f32, s as f32),
                        None,
                    );
                    label(
                        &mut img,
                        shown,
                        [x + w / 2., y + h / 2., w - 2., h - 2.],
                        rgb,
                        s,
                    );
                }
                let clock = &crate::assets::image("stadium-clock.webp");
                paint(
                    &mut img,
                    clock,
                    [21, 13, 1220, 1220],
                    [163 * s, 102 * s, 13 * s, 13 * s],
                );
            }
            39 => {
                let masthead = both!(text_str!("Sportnachrichten"));
                label(
                    &mut img,
                    masthead.1,
                    [144., 10., width_tr(masthead, 144.).min(144.), 15.],
                    0x172334,
                    s,
                );
                label_tr(
                    &mut img,
                    both!(text_str!("Fu~ball")),
                    [144., 22., 46., 9.],
                    0xa32a27,
                    s,
                );
                label_tr(
                    &mut img,
                    both!(text_str!("AUSGABE")),
                    [33., 9., 38., 7.],
                    0xa32a27,
                    s,
                );
            }
            31 => {
                for k in 0..2 {
                    let x = 24. + 48. * k as f32;
                    label_tr(&mut img, both!(text_str!("OK")), [x, 55., 14., 7.], GOLD, s);
                    label_tr(
                        &mut img,
                        both!(text_str!("NEIN")),
                        [x, 71., 25., 7.],
                        WHITE,
                        s,
                    );
                }
            }
            32 => sponsors(&mut img, s),
            42 => {
                let scenes = &crate::assets::image("scenes.webp");
                paint(
                    &mut img,
                    scenes,
                    [673, 1, 853, 463],
                    [0, 0, 138 * s, 81 * s],
                );
                paint(
                    &mut img,
                    scenes,
                    [764, 1, 680, 463],
                    [155 * s, 0, 32 * s, 23 * s],
                );
            }
            28 => {
                let p = &crate::assets::image("camp-player.webp");
                paint(
                    &mut img,
                    p,
                    [0, 0, p.width(), p.height()],
                    [4 * s, 4 * s, 47 * s, 48 * s],
                );
            }
            41 => {
                for row in 0..2 {
                    for slot in 1..=11 {
                        label(
                            &mut img,
                            &slot.to_string(),
                            [
                                slot as f32 * 13. - 6.5,
                                141.5 + row as f32 * 13.,
                                if slot < 10 { 5. } else { 8.6 },
                                6.6,
                            ],
                            WHITE,
                            s,
                        );
                    }
                }
            }
            49 => {
                let ball = resvg::usvg::Tree::from_str(
                    crate::assets::svg("ball.svg"),
                    &Default::default(),
                )
                .unwrap();
                resvg::render(
                    &ball,
                    sk::Transform::from_scale(s as f32 / 10., s as f32 / 10.)
                        .post_translate(21. * s as f32, 21. * s as f32),
                    &mut img.as_mut(),
                );
            }
            50 => {
                let p = &crate::assets::image("camps.webp");
                let (w, h) = (p.width() / 2, p.height() / 4);
                for i in 0..8 {
                    paint(
                        &mut img,
                        p,
                        [i / 4 * w + 2, i % 4 * h + 3, w - 4, h - 6],
                        [
                            (47 + 85 * (i / 4)) * s,
                            (1 + i % 4 * 39) * s,
                            80 * s,
                            37 * s,
                        ],
                    );
                }
                let mut closed = img.clone();
                let web = resvg::usvg::Tree::from_str(
                    crate::assets::svg("cobweb.svg"),
                    &Default::default(),
                )
                .unwrap();
                for i in 0..8 {
                    resvg::render(
                        &web,
                        sk::Transform::from_scale(s as f32, s as f32).post_translate(
                            ((48 + 84 * (i / 4)) * s) as f32,
                            ((2 + i % 4 * 39) * s) as f32,
                        ),
                        &mut closed.as_mut(),
                    );
                }
                sheets[51] = Some(closed);
            }
            54 => {
                for n in 0..31 {
                    label(
                        &mut img,
                        &(n + 1).to_string(),
                        [
                            30. + (n % 4) as f32 * 58.,
                            9. + (n / 4) as f32 * 18.,
                            if n < 9 { 12. } else { 24. },
                            17.5,
                        ],
                        0x9c2026,
                        s,
                    );
                }
            }
            44 => {
                use crate::game::start_menu::{LEVEL_LABELS, MODE_ROWS};
                let keys = ["0", "1", "2", "3", "4", "5"].map(|level| (level, level));
                let switch = [both!(text_str!("AN")), both!(text_str!("AUS"))];
                for (column, key) in keys.into_iter().chain(switch).enumerate() {
                    let cx = 12. + column as f32 * 24.;
                    let w = if column < 6 {
                        6.
                    } else {
                        4.65 * key.0.len() as f32
                    };
                    label_tr(&mut img, key, [cx, 8.5, w, 7.], WHITE, s);
                    label_tr(&mut img, key, [cx, 25.5, w, 7.], 0x101b36, s);
                }
                // The panel starts below the two 17-pixel rows of key caps.
                // Align the labels to the button centres at a common monospace advance.
                let mut row = |text: Label, y: f32| {
                    let width = text.0.len() as f32 * 6.1;
                    label_tr(&mut img, text, [53., 34. + y, width, 7.], 0xe0eaff, s);
                };
                row(both!(text_str!(LEVEL_LABELS[0])), 14.5);
                // i18n: asked MODE_ROWS
                for (i, &(text, _)) in MODE_ROWS.iter().enumerate() {
                    row(both!(text_str!(text)), 73.5 + 18. * i as f32);
                }
            }
            45 => {
                label_tr(
                    &mut img,
                    both!(text_str!("BUNDESLIGA MANAGER   /   HIGHSCORES")),
                    [160., 18., 174., 7.],
                    GOLD,
                    s,
                );
                for i in 1..=20 {
                    label(
                        &mut img,
                        &i.to_string(),
                        [46., 20. + 10. * i as f32, if i < 10 { 4. } else { 8. }, 5.],
                        if i <= 3 { 0x142447 } else { WHITE },
                        s,
                    );
                }
            }
            46 => {
                let scenes = &crate::assets::image("scenes.webp");
                paint(
                    &mut img,
                    scenes,
                    [1, 1, 516, 938],
                    [6 * s, 60 * s, 104 * s, 169 * s],
                );
                label_tr(
                    &mut img,
                    both!(text_str!("SPONSOREN")),
                    [160., 9., 64., 6.],
                    GOLD,
                    s,
                );
                label_tr(
                    &mut img,
                    both!(text_str!("EINNAHMEN")),
                    [216., 119., 64., 6.],
                    GOLD,
                    s,
                );
                label_tr(
                    &mut img,
                    both!(text_str!("AUSGABEN")),
                    [216., 179., 56., 6.],
                    GOLD,
                    s,
                );
                for (name, y, w) in [
                    (both!(text_str!("Trikotwerbung")), 133., 80.),
                    (both!(text_str!("Bandenwerbung")), 147., 88.),
                    (both!(text_str!("TV-]bertragung")), 161., 88.),
                    (both!(text_str!("Werbeausgaben")), 190., 84.),
                    (both!(text_str!("Summe")), 215., 36.),
                ] {
                    // The rows keep their common left edge.
                    let w = width_tr(name, w);
                    label(&mut img, name.1, [120. + w / 2., y, w, 6.], WHITE, s);
                }
            }
            _ => {}
        }
        if id == 46 {
            let mut active = img.clone();
            let outline = resvg::usvg::Tree::from_str(
                crate::assets::svg("selection.svg"),
                &Default::default(),
            )
            .unwrap();
            resvg::render(
                &outline,
                sk::Transform::from_scale(s as f32, s as f32),
                &mut active.as_mut(),
            );
            sheets[52] = Some(active);
        }
        sheets[id] = Some(img);
    }
}
#[cfg(test)]
#[test]
fn facility_artwork() {
    let s = 6;
    let mut sheets: Vec<Option<Image>> = (0..super::SHEET_COUNT).map(|_| None).collect();
    for id in 0..sheets.len() {
        install(&mut sheets, s, id);
    }
    let get = |i: usize| sheets[i].as_ref().unwrap();
    let mut assets = Vec::new();
    let ball =
        resvg::usvg::Tree::from_str(crate::assets::svg("ball.svg"), &Default::default()).unwrap();
    let mut preview = Image::new(1200, 1200).unwrap();
    resvg::render(
        &ball,
        sk::Transform::from_scale(8., 8.),
        &mut preview.as_mut(),
    );
    assets.push(("Fussball".into(), preview));
    for wear in 0..3 {
        for (name, x, w, h) in [("Flutlicht", 36, 15, 26), ("Tortafel", 122, 32, 14)] {
            let tile = get(40)
                .clone_rect(
                    sk::IntRect::from_xywh(x * s as i32, 34 * wear * s as i32, w * s, h * s)
                        .unwrap(),
                )
                .unwrap();
            assert!(tile.pixels().iter().any(|p| p.alpha() == 0));
            assert!(tile.pixels().iter().any(|p| p.alpha() == 255));
            assets.push((format!("{name}-{}", wear + 1), tile));
        }
    }
    for id in 9..=20 {
        let view = get(id);
        assert_eq!((view.width(), view.height()), (138 * s, 81 * s));
        if id > 9 {
            assert!(view.data() != get(id - 1).data());
        }
        assets.push((
            format!("Stadion-{}-{}", (id - 9) / 3 + 1, (id - 9) % 3 + 1),
            view.clone(),
        ));
    }
    for (n, title) in [
        "Meisterschale",
        "DFB-Pokal",
        "Champions-League",
        "Conference-League",
        "Europa-League",
    ]
    .iter()
    .enumerate()
    {
        let cup = get(36)
            .clone_rect(
                sk::IntRect::from_xywh(0, (n * 23 * s as usize) as i32, 21 * s, 21 * s).unwrap(),
            )
            .unwrap();
        assert!(cup.pixels().iter().any(|p| p.red() > 180));
        assert_eq!(cup.pixels()[0].alpha(), 0);
        if n == 1 {
            assert!(
                cup.pixels()
                    .iter()
                    .filter(|p| p.red() > 180 && p.blue() < 100)
                    .count()
                    > 200
            );
        }
        assets.push((title.to_string(), cup));
    }
    for (name, x, w, h) in [
        ("Gelbe-Karte", 1, 40, 40),
        ("Rote-Karte", 42, 40, 40),
        ("Foul", 83, 40, 40),
        ("Tor", 124, 39, 40),
        ("Uhr", 163, 13, 13),
    ] {
        assets.push((
            name.into(),
            get(8)
                .clone_rect(
                    sk::IntRect::from_xywh((x * s) as i32, (102 * s) as i32, w * s, h * s).unwrap(),
                )
                .unwrap(),
        ));
    }
    for (id, name, w, h) in [
        (38, "Spielstand", 155, 129),
        (39, "Zeitungskopf", 299, 30),
        (31, "Vertrag", 144, 79),
        (32, "Sponsoren", 196, 102),
        (40, "Ausbau", 158, 106),
        (41, "Taktik", 154, 161),
        (42, "Bank", 188, 82),
        (44, "Spiellevel", 192, 177),
        (45, "Highscore", 320, 240),
        (46, "Trikot", 320, 240),
        (28, "Spieler", 55, 56),
        (47, "Auslosung", 282, 203),
        (48, "Drucker", 8, 9),
        (49, "Training", 105, 165),
        (50, "Trainingslager", 260, 156),
        (51, "Geschlossen", 260, 156),
        (53, "Regler", 82, 8),
        (55, "Geburtstagstorte", 48, 57),
        (56, "Weihnachtsbaum", 48, 57),
    ] {
        let img = get(id);
        assert_eq!((img.width(), img.height()), (w * s, h * s));
        assets.push((name.into(), img.clone()));
    }
    for (n, title) in [
        "Software-2000",
        "Foto-Oka",
        "KBC",
        "Stahl-KG",
        "V-Bank",
        "Studio",
        "Amiga-Joker",
        "Chemie",
        "Commodore",
        "Kron-Software",
    ]
    .iter()
    .enumerate()
    {
        let x = (n as u32 % 5) * 28 * s;
        let y = (67 + n as u32 / 5 * 18) * s;
        let mark = get(32)
            .clone_rect(sk::IntRect::from_xywh(x as i32, y as i32, 26 * s, 16 * s).unwrap())
            .unwrap();
        assert_eq!(mark.pixels()[0].alpha(), 0);
        assert!(mark.pixels().iter().any(|p| p.alpha() == 255));
        assets.push((format!("Trikot-{title}"), mark));
    }
    if let Some(dir) = std::env::var_os("BMP_EXPORT_FACILITIES") {
        let path = std::path::Path::new(&dir);
        std::fs::create_dir_all(path).unwrap();
        for (name, img) in assets {
            img.save_png(path.join(format!("{name}.png"))).unwrap();
        }
    }
}

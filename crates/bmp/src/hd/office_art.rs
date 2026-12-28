//! Modern artwork for PIC/0, PIC/3 and PIC/4. The DOS sheet indices and hit areas stay unchanged.
use super::{sk, slate, typeface};
use bmp_i18n::text_str;

// 4 and 5 are reserved for dynamic panels and disabled buttons in Cell.
pub(super) const TITLE: u8 = 6;
pub(crate) const PORTRAITS: u8 = 7;
pub(crate) const GALLERY_Y: i16 = 78;
pub(super) const ORIGINAL_WIDTH: usize = 41 * 4 - 1;

const FACES: [&str; 4] = [
    "Manager-1.webp",
    "Manager-2.webp",
    "Manager-3.webp",
    "Manager-4.webp",
];

pub(super) fn portraits(scale: usize) -> sk::Pixmap {
    let s = scale as u32;
    let width = if crate::package::active() {
        1229
    } else {
        ORIGINAL_WIDTH as u32
    };
    // Second row for the square new-game slots. The office retains its original crop.
    let rows = if crate::package::active() { GALLERY_Y as u32 + 40 } else { 40 };
    let mut sheet = sk::Pixmap::new(width * s, rows * s).unwrap();
    // The slot blit starts at column 1 and transfers 39 x 40 cells.
    // Keep an opaque inner lip on all four sides, even at fractional window scales.
    sheet.fill(sk::Color::from_rgba8(5, 9, 31, 255));
    for (i,name) in FACES.iter().enumerate() {
        put_face(&mut sheet,s,i as u32,&crate::assets::image(name));
    }
    sheet
}

pub(super) fn put_face(sheet: &mut sk::Pixmap, s: u32, i: u32, portrait: &sk::Pixmap) {
    let inset = s.div_ceil(3);
    let rows = sheet.height()/s;
    // Full 40-pixel square for the gallery, independent of the smaller slot crop.
    if rows >= GALLERY_Y as u32 + 40 {
        paint(
            sheet,
            portrait,
            [0, 0, portrait.width(), portrait.height()],
            [i * 41 * s, GALLERY_Y as u32 * s, 40 * s, 40 * s],
        );
    }
    if rows > 40 {
        paint(
            sheet,
            portrait,
            [0, 0, portrait.width(), portrait.height()],
            [i * 41 * s, 40 * s, 38 * s, 38 * s],
        );
    }
    let side = 39 * s - 2 * inset;
    let mut tile = sk::Pixmap::new(side, side).unwrap();
    paint(
        &mut tile,
        portrait,
        [0, 0, portrait.width(), portrait.height()],
        [0, 0, side, side],
    );
    sheet.draw_pixmap(
        ((i * 41 + 1) * s + inset) as i32,
        ((40 * s - side) / 2) as i32,
        tile.as_ref(),
        &Default::default(),
        sk::Transform::identity(),
        None,
    );
}

// Use the source rectangle only, so the filter never samples adjacent symbols.
pub(crate) fn paint(
    target: &mut sk::Pixmap,
    source: &sk::Pixmap,
    [sx, sy, sw, sh]: [u32; 4],
    [x, y, w, h]: [u32; 4],
) {
    let mut sprite = source
        .clone_rect(sk::IntRect::from_xywh(sx as i32, sy as i32, sw, sh).unwrap())
        .unwrap();
    // Prefilter fine lines before shrinking the artwork for small windows.
    while sprite.width() >= w * 2 || sprite.height() >= h * 2 {
        let half = |a, b| if a >= b * 2 { a / 2 } else { a };
        let mut smaller =
            sk::Pixmap::new(half(sprite.width(), w), half(sprite.height(), h)).unwrap();
        let shrink = sk::Transform::from_scale(
            smaller.width() as f32 / sprite.width() as f32,
            smaller.height() as f32 / sprite.height() as f32,
        );
        smaller.draw_pixmap(
            0,
            0,
            sprite.as_ref(),
            &sk::PixmapPaint {
                quality: sk::FilterQuality::Bilinear,
                ..Default::default()
            },
            shrink,
            None,
        );
        sprite = smaller;
    }
    let (sw, sh) = (sprite.width(), sprite.height());
    let paint = sk::PixmapPaint {
        quality: sk::FilterQuality::Bicubic,
        ..Default::default()
    };
    target.draw_pixmap(
        0,
        0,
        sprite.as_ref(),
        &paint,
        sk::Transform::from_row(
            w as f32 / sw as f32,
            0.,
            0.,
            h as f32 / sh as f32,
            x as f32,
            y as f32,
        ),
        None,
    );
}

// Extend the pitch behind the unchanged wordmark. Reuse strips of clean turf
// below the gold lettering and both horizontal stone edges of the source.
pub(super) fn wings(scale:usize)->sk::Pixmap {
    let source=crate::assets::image("title.webp");
    let width=source.width() as usize;
    let mut extra=sk::Pixmap::new(726,293).unwrap();
    for (i,p) in extra.pixels_mut().iter_mut().enumerate() {
        let (x,y)=(i%726,206+i/726);
        let (u,v)=if (228..474).contains(&y) {
            let band=(y-228)/41;
            let row=(y-228)%41;
            let v=428+if band%2==0 {row} else {40-row};
            let u=80+(band*197+x)%1080;
            (u,v)
        } else {
            (100+x,y)
        };
        *p=source.pixels()[v*width+u];
    }
    let mut out=sk::Pixmap::new(((super::wide::WIDE-320*3)*scale+1) as u32/3,41*scale as u32).unwrap();
    let dst=[0,0,out.width(),out.height()];
    paint(&mut out,&extra,[0,0,726,293],dst);
    out
}

pub(super) fn title(scale: usize) -> sk::Pixmap {
    let logo = &crate::assets::image("title.webp");
    let s = scale as u32;
    let mut sheet = sk::Pixmap::new(320 * s, 44 * s).unwrap();
    // In both club selection and the office the top three rows are clipped.
    paint(
        &mut sheet,
        logo,
        [5, 206, 2176, 293],
        [0, 3 * s, 320 * s, 41 * s],
    );
    // Analytic pitch markings. Only grass receives chalk, leaving the
    // lettering, bevels and cast shadows in front of the centre circle.
    let width = sheet.width() as usize;
    let scale = s as f32;
    for (i, p) in sheet
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let x = (i % width) as f32 + 0.5 - 170. * scale;
        let y = (i / width) as f32 + 0.5 - 21. * scale;
        if y < -15. * scale || y > 19. * scale || x.abs() > 27. * scale {
            continue;
        }
        let depth = (y / scale + 15.) / 34.;
        let half_width = scale * (0.9 + 4.4 * depth);
        let ring = (x.hypot(y * 4.) - 23. * scale).abs() / 4.;
        let distance = (x.abs() - half_width).min(ring - 0.64 * scale);
        let grass = ((p[1] as f32 - p[2] as f32 - 18.) / 42.).clamp(0., 1.)
            * ((p[1] as f32 - p[0] as f32 + 18.) / 17.).clamp(0., 1.);
        let opacity = (0.5 - distance).clamp(0., 1.) * grass * (0.32 + 0.52 * depth);
        for (c, chalk) in p[..3].iter_mut().zip([255., 253., 224.]) {
            *c = (*c as f32 * (1. - opacity) + chalk * opacity).round() as u8;
        }
    }
    sheet
}

/// Texture only the carved surfaces, leaving the live sprite and text wells clear.
pub(super) fn stone_frame(frame: &mut sk::Pixmap, id: usize, scale: usize) {
    let tile = slate();
    let stride = frame.width() as usize;
    let tw = tile.width() as usize;
    let th = tile.height() as usize;
    for (i, p) in frame
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (i % stride, i / stride);
        let (u, v) = (x / scale, y / scale);
        let plain = match id {
            23 => {
                !(5..235).contains(&u)
                    || !(1..67).contains(&v)
                    || (16..55).contains(&u) && (14..54).contains(&v)
                    || (187..225).contains(&u) && (15..53).contains(&v)
                    || (67..173).contains(&u) && (6..21).contains(&v)
                    || (61..179).contains(&u) && (47..61).contains(&v)
                    || (61..181).contains(&u) && (23..44).contains(&v)
            }
            34 => {
                v >= 65
                    || ((5..11).contains(&u) || (299..305).contains(&u)) && (10..44).contains(&v)
                    || (12..299).contains(&u) && (6..48).contains(&v)
                    || (77..233).contains(&u) && (49..61).contains(&v)
            }
            35 => {
                (10..48).contains(&u) && (9..47).contains(&v)
                    || (10..48).contains(&u) && (65..103).contains(&v)
                    || (7..51).contains(&u) && (115..129).contains(&v)
            }
            _ => (8..42).contains(&u) && (8..33).contains(&v),
        };
        if plain {
            continue;
        }
        let stone = tile.pixels()[(y * 14 / scale % th) * tw + (x * 14 / scale % tw)];
        let variation = (stone.green() as i16 - 58) * 5 / 4;
        for v in &mut p[..3] {
            *v = (*v as i16 + variation).clamp(0, 255) as u8;
        }
    }
}

// Labels belong to their original cells. Render them separately at output size.
pub(crate) const LABELS: [&str; 46] = [
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "BUNDESL.",
    "2.LIGA",
    "3.LIGA",
    "BUNDESL.",
    "2.LIGA",
    "3.LIGA",
    "BUNDESL.",
    "2.LIGA",
    "3.LIGA",
    "",
    "",
    "",
    "",
    "",
    "",
    "DFB\nPOKAL",
    "CHAMP.\nLEAGUE",
    "CONF.\nLEAGUE",
    "EUROPA\nLEAGUE",
    "",
    "",
    "HIGHSCORE",
    "",
    "HAUPT\nMENU",
    "WEITER",
    "",
    "NEU",
    "",
    "",
    "",
    "STATISTIK",
    "5-JAHRE\nWERTUNG",
    "ARCHIV",
    "FINANZEN",
];

fn caption(sheet: &mut sk::Pixmap, label: &str, x: u32, y: u32, s: u32) {
    // By letters, not bytes: an accented letter of a translation is two bytes.
    let letters = label.chars().count();
    let width = (letters as f32 * typeface::advance(0) as f32 * 1.05).min(30.);
    let left = x as f32 + (32. - width) / 2.;
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(252, 244, 221, 255);
    let scale = s as f32;
    for (letter, x, stretch) in typeface::line(label, 0, width) {
        if let Some(path) = letter {
            sheet.fill_path(
                path,
                &paint,
                sk::FillRule::Winding,
                sk::Transform::from_row(
                    scale * stretch,
                    0.,
                    0.,
                    scale * 0.9,
                    (left + x) * scale,
                    y as f32 * scale,
                ),
                None,
            );
        }
    }
}

// Full button recess including the one-cell rim outside the DOS icon.
pub(crate) const WEB_Y: usize = 192;

pub(super) fn menu_web(scale: usize) -> sk::Pixmap {
    let svg = resvg::usvg::Tree::from_str(include_str!("menu_web.svg"), &Default::default()).unwrap();
    let mut web = sk::Pixmap::new(34 * scale as u32, 25 * scale as u32).unwrap();
    resvg::render(&svg, sk::Transform::from_scale(scale as f32, scale as f32), &mut web.as_mut());
    web
}

pub(super) fn icons(scale: usize, web: &sk::Pixmap) -> sk::Pixmap {
    let sheets = [
        &crate::assets::image("office.webp"),
        &crate::assets::image("actions.webp"),
    ];
    let s = scale as u32;
    let mut atlas = sk::Pixmap::new(197 * s, (WEB_Y as u32 + 25) * s).unwrap();
    atlas.fill(sk::Color::from_rgba8(0, 0, 81, 255));
    atlas.draw_pixmap(0, (WEB_Y * scale) as i32, web.as_ref(),
        &Default::default(), sk::Transform::identity(), None);
    // i18n: asked LABELS
    for (idx, &label) in LABELS.iter().enumerate() {
        let label = crate::package::profile::icon(idx).unwrap_or_else(|| text_str!(label));
        let motif = match idx {
            12..=14 => 14,
            15..=17 | 27..=30 => 15,
            _ => idx,
        };
        let page = sheets[motif / 24];
        let col = idx as u32 % 6;
        let (x, y) = (col * 33, idx as u32 / 6 * 24);
        let (col, row) = (motif as u32 % 6, motif as u32 / 6 % 4);
        let left = page.width() * col / 6;
        let top = page.height() * row / 4;
        let w = page.width() * (col + 1) / 6 - left;
        let h = page.height() * (row + 1) / 4 - top;
        let lines = label.lines().count() as u32;
        let height = 23 - lines * 5;
        let width = match lines {
            0 => 32,
            1 => 28,
            _ => 22,
        };
        // Crop within the source tile. Keep a separate baseline for each caption.
        let (crop_x, crop_top, crop_bottom, width) = match idx {
            15..=17 | 27..=30 => (3, 26, 4, if lines == 2 { 22 } else { 29 }),
            21 | 26 => (2, 8, 5, 32),
            24 => (2, 19, 0, 32),
            25 => (0, 17, 0, 29),
            31 | 32 => (1, 22, 18, 32),
            37 => (4, 12, 10, 30),
            38 => (4, 8, 9, 28),
            41 => (1, 2, 2, 32),
            _ => (0, 0, 0, width),
        };
        let offset = if idx == 25 { 0 } else { (32 - width) / 2 };
        if matches!(idx, 8 | 35 | 45) {
            let icon = resvg::usvg::Tree::from_str(
                match idx {
                    8 => crate::assets::svg("podium.svg"),
                    // MOD2026 (PRD R52): the finances button has its own picture.
                    45 => crate::assets::svg("ledger.svg"),
                    _ => crate::assets::svg("home.svg"),
                },
                &Default::default(),
            )
            .unwrap();
            resvg::render(
                &icon,
                sk::Transform::from_scale(s as f32, s as f32)
                    .post_translate((x * s) as f32, (y * s) as f32),
                &mut atlas.as_mut(),
            );
        } else {
            paint(
                &mut atlas,
                page,
                [
                    left + w * crop_x / 100,
                    top + h * crop_top / 100,
                    w - 2 * (w * crop_x / 100),
                    h - h * crop_top / 100 - h * crop_bottom / 100,
                ],
                [
                    (x + offset) * s,
                    y * s,
                    width * s,
                    (height - 3 * u32::from(idx == 38)) * s,
                ],
            );
        }
        for (i, line) in label.lines().enumerate() {
            let baseline = if idx == 35 {
                1 + i as u32 * 7
            } else {
                height - 1 + i as u32 * 5
            };
            caption(&mut atlas, line, x, y + baseline, s);
        }
    }
    atlas
}

pub(super) fn angry_manager(icons: &sk::Pixmap, sheet: &mut sk::Pixmap, s: u32) {
    let mut tile = icons
        .clone_rect(sk::IntRect::from_xywh((165 * s) as i32, 0, 32 * s, 23 * s).unwrap())
        .unwrap();
    // A soft face mask keeps the suit, hands, teeth and eyes in their original colours.
    for (i, p) in tile
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let x = (i % (32 * s) as usize) as f32 / s as f32;
        let y = (i / (32 * s) as usize) as f32 / s as f32;
        let d = ((x - 16.) / 5.6).hypot((y - 11.2) / 6.7);
        let a = ((1. - d) * 5.).clamp(0., 1.) * ((p[0] as f32 - p[2] as f32) / 52.).clamp(0., 1.);
        p[0] = (p[0] as f32 * (1. + 0.25 * a)) as u8;
        p[1] = (p[1] as f32 * (1. - 0.76 * a)) as u8;
        p[2] = (p[2] as f32 * (1. - 0.49 * a)) as u8;
    }
    paint(
        sheet,
        &tile,
        [0, 0, 32 * s, 23 * s],
        [0, 31 * s, 32 * s, 23 * s],
    );
}

#[cfg(test)]
#[test]
fn calendar_fits_paper() {
    let Some(data) = bmp_formats::data_dir() else {
        return;
    };
    let mut host = crate::host::Host::with_script(&data, vec![], &data, false).unwrap();
    host.enable_display_layer_with(false);
    host.g.video_screen_on();
    let desk = host.load_picture(23).unwrap();
    let screen = host.screen();
    let mut state = bmp_game::state::GameState::program_start();
    state.year = 2026;
    let mut frame = crate::display::DisplayFrame::new();
    // Cover every day tile, weekday and month, including the long German labels.
    for i in 0..31 {
        state.day_counter = i;
        state.month = i % 12;
        state.day_of_month = i + 1;
        host.g.blit_bitmap(desk, 0, 0, screen, 0, 41, 319, 69);
        crate::game::office::office_draw_date_panel(&mut host, &state);
        assert!(host.g.to_display(&mut frame));
        let tile = frame.art[64 * 320 + 244];
        assert_eq!(tile.sheet, 54);
        assert_eq!((tile.x, tile.y), ((i % 4 * 58) as u16, (i / 4 * 18) as u8));
        for rows in [52..64, 82..93, 93..103] {
            let mut cells = frame.art[rows.start * 320..rows.end * 320]
                .iter()
                .filter(|cell| cell.ink.id != 0)
                .peekable();
            assert!(cells.peek().is_some());
            for cell in cells {
                assert_eq!(cell.sheet, 23);
                assert!((239..309).contains(&cell.x), "calendar overflow: {cell:?}");
            }
        }
    }
}

#[cfg(test)]
#[test]
fn office_assets() {
    let atlas = super::Atlas::new(9);
    let get = |i: usize| atlas.sheets[i].as_ref().unwrap();
    let sheet = super::sprite(0, 245, 40);
    for (i, pixel) in sheet.iter().enumerate() {
        let x = i % 245;
        assert_eq!(pixel.sheet == PORTRAITS, x < 163 && x % 41 != 40);
    }
    let icons = get(3);
    let banner = get(TITLE as usize);
    assert_eq!((icons.width(), icons.height()), (1773, 1719));
    let visible = banner
        .clone_rect(sk::IntRect::from_xywh(0, 27, 2880, 369).unwrap())
        .unwrap();
    assert!(visible.pixels().iter().all(|p| p.alpha() == 255));
    if let Some(dir) = std::env::var_os("BMP_EXPORT_OFFICE") {
        let path = std::path::Path::new(&dir);
        let portraits = path.join("Manager");
        std::fs::create_dir_all(&portraits).unwrap();
        for (i, face) in FACES.iter().enumerate() {
            crate::assets::image(face)
                .save_png(portraits.join(format!("Manager-{}.png", i + 1)))
                .unwrap();
        }
        get(37)
            .clone_rect(sk::IntRect::from_xywh(0, 279, 288, 207).unwrap())
            .unwrap()
            .save_png(path.join("Spielende.png"))
            .unwrap();
        visible.save_png(path.join("Logo.png")).unwrap();
        icons.save_png(path.join("Symbole.png")).unwrap();
        let buttons = path.join("Buttons");
        std::fs::create_dir_all(&buttons).unwrap();
        for idx in 0..LABELS.len() as u32 {
            let mut frame = get(24).clone();
            let tile = icons
                .clone_rect(
                    sk::IntRect::from_xywh(
                        (idx % 6 * 297) as i32,
                        (idx / 6 * 216) as i32,
                        288,
                        207,
                    )
                    .unwrap(),
                )
                .unwrap();
            frame.draw_pixmap(
                81,
                81,
                tile.as_ref(),
                &Default::default(),
                sk::Transform::identity(),
                None,
            );
            frame
                .save_png(buttons.join(format!("{idx:02}.png")))
                .unwrap();
        }
        get(25).save_png(path.join("Rahmen-aktiv.png")).unwrap();
    }
}

#[test]
fn faces_have_a_clean_lower_edge() {
    for s in [3usize, 5, 9] {
        let atlas = portraits(s);
        let edge = sk::PremultipliedColorU8::from_rgba(5, 9, 31, 255).unwrap();
        for n in 0..4 {
            let x = (n * 41 + 1) * s;
            let row = (40 * s - 1) * atlas.width() as usize;
            assert!(
                atlas.pixels()[row + x..row + x + 39 * s]
                    .iter()
                    .all(|p| *p == edge)
            );
            assert_ne!(
                atlas.pixels()[20 * s * atlas.width() as usize + x + 19 * s],
                edge
            );
        }
    }
}

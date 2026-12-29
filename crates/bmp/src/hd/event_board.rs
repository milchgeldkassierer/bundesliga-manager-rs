use resvg::{tiny_skia as sk,usvg};
use std::fmt::Write;

fn glyph(c:char)->Option<(u32,&'static str)> {
    Some(match c {
        'F'=>(64,"M0 0H64V20H23V42H56V62H23V100H0Z"),
        'U'=>(72,"M0 0H23V71Q23 82 36 82T49 71V0H72V70Q72 100 36 100T0 70Z"),
        'T'=>(76,"M0 0H76V20H50V100H26V20H0Z"),
        'O'=>(72,"M0 30Q0 0 36 0T72 30V70Q72 100 36 100T0 70Z M23 29V71Q23 82 36 82T49 71V29Q49 18 36 18T23 29Z"),
        'R'=>(72,"M0 100V0H39Q70 0 70 29Q70 51 54 57L73 100H47L32 62H23V100Z M23 18V44H36Q47 44 47 31T36 18Z"),
        'G'=>(72,"M72 31H49Q49 18 36 18T23 29V71Q23 82 36 82T49 71V61H36V43H72V73Q72 100 36 100T0 70V30Q0 0 36 0T72 31Z"),
        'A'=>(82,"M0 100L26 0H56L82 100H58L54 81H28L24 100Z M32 63H50L41 20Z"),
        'L'=>(60,"M0 0H23V80H60V100H0Z"),
        '!'=>(24,"M0 0H24L20 70H4Z M1 79H23V100H1Z"),
        _=>return None,
    })
}


/// Render once per atlas rebuild, using the existing match.image translations.
#[derive(Clone, Copy)]
enum Event { Goal, Foul }

impl Event {
    fn tile(self) -> (&'static str, u32, u32) {
        match self {
            Self::Goal => ("TOR!", 124, 39),
            Self::Foul => ("Foul!", 83, 40),
        }
    }

    fn render(self, text: &str, scale: u32) -> sk::Pixmap {
        let (_, _, w) = self.tile();
        let mut svg = include_str!("event_board.svg").to_owned();
        let (fill, stroke) = match self {
            Self::Goal => ("#13ef9d", "#41ffb2"),
            Self::Foul => {
                svg = svg.replace("url(#screen)", "url(#red-screen)")
                         .replace("url(#light)", "url(#red-light)");
                ("#ff4621", "#ff7152")
            }
        };
        let word = text.to_uppercase();
        let lettering = letters(&word, fill, stroke);
        svg = svg.replace("<!--WORD-->", lettering.as_deref().unwrap_or(""));
        let tree = usvg::Tree::from_str(&svg, &Default::default()).expect("event board");
        let mut out = sk::Pixmap::new(w * scale, 40 * scale).unwrap();
        let transform = sk::Transform::from_scale(
            out.width() as f32 / tree.size().width(), out.height() as f32 / tree.size().height());
        resvg::render(&tree, transform, &mut out.as_mut());
        if lettering.is_none() {
            super::facilities::label(&mut out, &word, [w as f32 / 2., 20., 29., 10.], 0xffffff, scale);
        }
        out
    }
}

pub(super) fn install(sheet: &mut sk::Pixmap, scale: u32) {
    for event in [Event::Goal, Event::Foul] {
        let (key, x, _) = event.tile();
        let tile = event.render(bmp_i18n::tr_str("match.image", key), scale);
        sheet.draw_pixmap((x * scale) as i32, (102 * scale) as i32, tile.as_ref(),
            &Default::default(), Default::default(), None);
    }
}

fn letters(word: &str, fill: &str, stroke: &str) -> Option<String> {
    let mut paths = String::new();
    let mut x = 0;
    for c in word.chars() {
        let (w, d) = glyph(c)?;
        write!(paths, r#"<path transform="translate({x})" d="{d}"/>"#).unwrap();
        x += w + 9;
    }
    if x == 0 { return None; }
    let sx = 354.0 / (x - 9) as f32;
    let mut layer = format!(r#"<defs><g id="letters" fill-rule="evenodd">{paths}</g></defs>
    <g transform="translate(110 205) matrix({sx} 0 -.28 1.56 0 0)" stroke-linejoin="round">"#);
    for (w, opacity) in [(34,0.025),(22,0.06),(14,0.11),(9,0.22),(5,0.42),(2,0.85)] {
        write!(layer, r##"<use xlink:href="#letters" fill="{fill}" stroke="{stroke}" stroke-width="{w}" opacity="{opacity}"/>"##).unwrap();
    }
    layer.push_str(r##"<use xlink:href="#letters" fill="#faffed"/><use xlink:href="#letters" fill="url(#rows)" opacity=".34"/></g>"##);
    Some(layer)
}

#[test]
fn translated_boards() {
    for (event, words) in [(Event::Goal, &["TOR!", "GOAL!", "GOL!"][..]),
                           (Event::Foul, &["Foul!", "Fallo!"][..])] {
        let mut last = None;
        for text in words {
            assert!(letters(&text.to_uppercase(), "white", "white").is_some());
            for scale in [1, 3, 10] {
                let frame = event.render(text, scale);
                assert_eq!((frame.width(), frame.height()), (event.tile().2 * scale, 40 * scale));
                assert!(frame.data().chunks_exact(4).all(|p| p[3] == 255));
                if let Some(dir) = std::env::var_os("BMP_BOARD_QA") {
                    let path = std::path::PathBuf::from(dir).join(format!("{text}-{scale}.png"));
                    frame.save_png(path).unwrap();
                }
                if scale == 3 {
                    assert!(last.as_ref().is_none_or(|old: &sk::Pixmap| old.data() != frame.data()));
                    last = Some(frame);
                }
            }
        }
    }
}

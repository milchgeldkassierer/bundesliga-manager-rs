#![windows_subsystem = "windows"]
mod classic;
use bmp_formats::tore::{self, Bitmap, Scene};
use bmp_game::scene_kits;
use classic::Stage;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tiny_skia as sk;
type Col = [u8; 3];
fn palette(st: &Stage) -> [Col; 256] {
    st.dac.map(|a| a.map(|v| ((v & 63) << 2) | ((v & 63) >> 4)))
}
fn raster(b: &Bitmap, p: &[Col; 256]) -> sk::Pixmap {
    let mut out = sk::Pixmap::new(b.width as u32, b.height as u32).unwrap();
    for (dst, &id) in out.data_mut().chunks_exact_mut(4).zip(&b.pixels) {
        dst[..3].copy_from_slice(&p[id as usize]);
        dst[3] = 255;
    }
    out
}

mod art;
const SCALES: [u32; 4] = [1, 4, 12, 12];
const NAMES: [&str; 4] = ["Classic", "Pixel-HD", "Handgezeichnet", "Retro-2,5D"];
fn path(i: usize) -> PathBuf {
    Path::new("Assets").join(["Classic", "Pixel-HD", "Handgezeichnet", "Retro-25D"][i])
}
struct Pen(sk::PathBuilder);
impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, x: f32, y: f32, a: f32, b: f32) {
        self.0.quad_to(x, y, a, b)
    }
    fn curve_to(&mut self, x: f32, y: f32, a: f32, b: f32, u: f32, v: f32) {
        self.0.cubic_to(x, y, a, b, u, v)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
fn text(
    p: &mut sk::Pixmap,
    face: &ttf_parser::Face,
    t: &str,
    x: i32,
    y: i32,
    size: u32,
    c: Col,
    center: bool,
) {
    let s = size as f32 / face.units_per_em() as f32;
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(c[0], c[1], c[2], 255);
    let advance = |ch| {
        let glyph = face.glyph_index(ch);
        glyph
            .and_then(|g| face.glyph_hor_advance(g))
            .map_or(size as f32 * 0.5, |v| v as f32 * s)
    };
    let mut dx = x as f32
        - if center {
            t.chars().map(advance).sum::<f32>() / 2.
        } else {
            0.
        };
    for ch in t.chars() {
        if let Some(g) = face.glyph_index(ch) {
            let mut pen = Pen(sk::PathBuilder::new());
            face.outline_glyph(g, &mut pen);
            if let Some(path) = pen.0.finish() {
                p.fill_path(
                    &path,
                    &paint,
                    sk::FillRule::Winding,
                    sk::Transform::from_row(s, 0., 0., -s, dx, y as f32 + size as f32 * 0.32),
                    None,
                );
            }
        }
        dx += advance(ch);
    }
}
fn font() -> ttf_parser::Face<'static> {
    let data = fs::read("Assets/Tektur.ttf").unwrap();
    let mut f = ttf_parser::Face::parse(data.leak(), 0).unwrap();
    f.set_variation(ttf_parser::Tag::from_bytes(b"wght"), 700.);
    f
}

mod render;
use render::{ArtSet, Clip, resize};
use std::time::{Duration, Instant};
struct Item {
    name: String,
    scene: Scene,
}
fn library(dir: &Path) -> Vec<Item> {
    let mut items = vec![];
    for entry in fs::read_dir(dir.join("TORE"))
        .expect("TORE fehlt")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_uppercase();
        let Some((num, ext)) = name.split_once('.') else {
            continue;
        };
        if !matches!(ext, "T" | "V" | "TE" | "VE" | "TJ" | "VJ") || num.parse::<u32>().is_err() {
            continue;
        }
        match tore::parse_scene(&fs::read(entry.path()).unwrap_or_default()) {
            Ok(scene) => items.push(Item { name, scene }),
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    items.sort_by_key(|a| {
        let (n, e) = a.name.split_once('.').unwrap();
        (n.parse::<u32>().unwrap(), e.to_owned())
    });
    assert!(!items.is_empty(), "Keine gültigen Szenen in TORE");
    items
}
fn compare(frames: &[sk::Pixmap], f: &ttf_parser::Face, w: u32, h: u32) -> sk::Pixmap {
    let mut p = sk::Pixmap::new(w, h).unwrap();
    p.fill(sk::Color::from_rgba8(8, 19, 37, 255));
    let k = w as f32 / 1920.;
    let gap = (k * 14.) as i32;
    let title = (k * 40.) as i32;
    let width = (w as i32 - 3 * gap) / 2;
    let height = (h as i32 - 3 * gap) / 2;
    let vw = width.min((height - title) * 182 / 96);
    let vh = vw * 96 / 182;
    for (i, s) in frames.iter().enumerate() {
        let x = gap + (width + gap) * (i as i32 % 2) + (width - vw) / 2;
        let y = gap + (height + gap) * (i as i32 / 2) + (height - vh - title) / 2;
        text(
            &mut p,
            f,
            &format!("0{}  /  {}", i + 1, NAMES[i]),
            x,
            y + title / 2,
            (27. * k) as u32,
            [255, 210, 113],
            false,
        );
        let v = resize(s, vw as u32, vh as u32, i >= 2);
        p.draw_pixmap(
            x,
            y + title,
            v.as_ref(),
            &sk::PixmapPaint::default(),
            sk::Transform::identity(),
            None,
        );
    }
    p
}
fn validate(data: &Path, items: &[Item], arts: &mut [ArtSet], face: &ttf_parser::Face) {
    let mut total = 0;
    let mut ids = std::collections::BTreeSet::new();
    let mut report = String::new();
    for (index, item) in items.iter().enumerate() {
        let mirrored = index % 2 == 1;
        let c = Clip::new(item.scene.clone(), mirrored);
        let teams = if index % 3 == 2 {
            None
        } else if index % 3 == 1 {
            Some([1, 0])
        } else {
            Some([0, 1])
        };
        let st = Stage::load(data, teams).unwrap();
        for a in &mut *arts {
            a.dress(teams)
        }
        for (n, frame) in c.scene.frames.iter().enumerate() {
            assert!(
                frame.camera_x <= 138 && frame.camera_y <= 16,
                "{} {n} {:?}",
                item.name,
                (frame.camera_x, frame.camera_y)
            );
            for o in frame.objects {
                ids.insert(o.sprite);
                assert!(
                    o.sprite <= 145 || o.sprite >= 1000,
                    "{} {}",
                    item.name,
                    o.sprite
                );
            }
            let frames: Vec<_> = (0..4).map(|i| c.draw(&st, arts, i, n, 0., None)).collect();
            for (i, p) in frames.iter().enumerate() {
                assert_eq!(p.width(), 182 * SCALES[i]);
                assert_eq!(p.height(), 96 * SCALES[i]);
                let samples = p.pixels().iter().step_by(173);
                assert!(samples.clone().all(|px| px.alpha() == 255));
                assert!(samples.clone().any(|px| px.green() > 80));
            }
            if [0, 5, 21, 75, 126, 173].contains(&index) && n == c.scene.frames.len() * 2 / 3 {
                compare(&frames, face, 1920, 1080)
                    .save_png(format!("Screenshots/QA-{}.png", item.name))
                    .unwrap();
                if index == 0 {
                    for (w, h) in [(2560, 1440), (3840, 2160)] {
                        compare(&frames, face, w, h)
                            .save_png(format!("Screenshots/QA-{h}p.png"))
                            .unwrap();
                    }
                }
            }
            total += 1;
        }
        report += &format!(
            "{}  {}  mirror={}  teams={teams:?}\n",
            item.name,
            c.scene.frames.len(),
            mirrored
        );
    }
    let msg = format!(
        "{} Szenen / {total} Frames / {} IDs / 4 Ansichten",
        items.len(),
        ids.len()
    );
    println!("{msg}");
    {
        fs::write("Pruefbericht.txt", format!("{msg}\n{report}")).unwrap();
    }
}
mod ui;
fn valid(p: &Path) -> bool {
    p.join("TORE").is_dir() && Stage::load(p, None).is_ok()
}
fn choose() -> Option<PathBuf> {
    #[repr(C)]
    struct Browse {
        owner: usize,
        root: usize,
        display: *mut u16,
        title: *const u16,
        flags: u32,
        callback: usize,
        param: usize,
        image: i32,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHBrowseForFolderW(b: *mut Browse) -> *mut u8;
        fn SHGetPathFromIDListW(p: *mut u8, out: *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(p: *mut u8);
    }
    let title: Vec<u16> = "BMP-Datenordner mit PIC und TORE auswählen\0"
        .encode_utf16()
        .collect();
    let mut buf = [0u16; 260];
    let mut b = Browse {
        owner: 0,
        root: 0,
        display: buf.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 1,
        callback: 0,
        param: 0,
        image: 0,
    };
    unsafe {
        let p = SHBrowseForFolderW(&mut b);
        if p.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(p, buf.as_mut_ptr());
        CoTaskMemFree(p);
        if ok == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(
            &buf[..buf.iter().position(|v| *v == 0)?],
        )))
    }
}
fn main() {
    std::panic::set_hook(Box::new(|msg| {
        let _ = fs::write("Fehler.txt", msg.to_string());
        eprintln!("{msg}");
        if !std::env::args().any(|a| a.starts_with("--")) {
            let _ = sdl2::messagebox::show_simple_message_box(
                sdl2::messagebox::MessageBoxFlag::ERROR,
                "BMP Szenenlabor",
                &msg.to_string(),
                None,
            );
        }
    }));
    let args: Vec<_> = std::env::args().collect();
    let requested = args
        .windows(2)
        .find(|a| a[0] == "--data")
        .map(|a| std::env::current_dir().unwrap().join(&a[1]));
    let dir = std::env::current_exe().unwrap();
    std::env::set_current_dir(dir.parent().unwrap()).unwrap();
    fs::create_dir_all("Screenshots").unwrap();
    let saved = fs::read_to_string("Einstellungen.ini").unwrap_or_default();
    let data = requested
        .or_else(|| {
            saved
                .lines()
                .find_map(|s| s.strip_prefix("daten=").map(PathBuf::from))
                .filter(|p| valid(p))
        })
        .unwrap_or_else(|| PathBuf::from("data"));
    let data = if valid(&data) {
        data
    } else {
        if args
            .iter()
            .any(|a| matches!(a.as_str(), "--generate" | "--check" | "--smoke" | "--test"))
        {
            panic!("Ungültiger Datenordner: {}", data.display());
        }
        let Some(p) = choose() else { return };
        p
    };
    let face = font();
    if args.iter().any(|a| a == "--generate") {
        art::generate(&face);
        return;
    }
    let mut arts: Vec<_> = (1..4).map(ArtSet::new).collect();
    let items = library(&data);
    if args.iter().any(|a| a == "--test") {
        validate(&data, &items, &mut arts, &face);
        return;
    }
    ui::run(
        data,
        items,
        arts,
        &face,
        args.iter().any(|a| a == "--check"),
        args.iter().any(|a| a == "--smoke"),
    )
    .unwrap();
}

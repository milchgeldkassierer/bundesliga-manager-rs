#![windows_subsystem = "windows"]
mod broadcast;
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

#[allow(dead_code)]
mod build004;
mod pixel2;
const PREVIOUS: usize = 6;
const GRID: [usize; 3] = [0, PREVIOUS, 5];
const NAMES: [&str; 7] = [
    "Classic",
    "Basis",
    "Bewegung",
    "Strikt",
    "3D",
    "Pixel-HD · 005",
    "Vorgänger · 004",
];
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
    let mut dx = x as f32
        - if center {
            t.chars().count() as f32 * size as f32 * 0.25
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
        dx += size as f32 * 0.5;
    }
}
fn font() -> ttf_parser::Face<'static> {
    let data = fs::read("Assets/Inconsolata.ttf").unwrap();
    let mut f = ttf_parser::Face::parse(data.leak(), 0).unwrap();
    f.set_variation(ttf_parser::Tag::from_bytes(b"wght"), 700.);
    f
}

mod render;
use render::{Clip, resize};
use std::time::{Duration, Instant};
struct Item {
    name: String,
    scene: Scene,
}
fn library(dir: &Path, full: bool, full31: bool) -> (Vec<Item>, pixel2::strict::qa::Report) {
    let mut items = vec![];
    let mut errors = vec![];
    for entry in fs::read_dir(dir.join("TORE")).expect("TORE fehlt") {
        let entry = match entry {
            Ok(v) => v,
            Err(e) => {
                errors.push(e.to_string());
                continue;
            }
        };
        let name = entry.file_name().to_string_lossy().to_uppercase();
        let Some((num, ext)) = name.split_once('.') else {
            continue;
        };
        if !matches!(ext, "T" | "V" | "TE" | "VE" | "TJ" | "VJ") || num.parse::<u32>().is_err() {
            continue;
        }
        let parsed = fs::read(entry.path())
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let scene = tore::parse_scene(&bytes).map_err(|e| e.to_string())?;
                if scene.frames.is_empty() || scene.to_bytes() != bytes {
                    return Err("Datei nicht verlustfrei lesbar".to_string());
                }
                Ok(scene)
            });
        match parsed {
            Ok(scene) => items.push(Item { name, scene }),
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    items.sort_by_key(|a| {
        let (n, e) = a.name.split_once('.').unwrap();
        (n.parse::<u32>().unwrap(), e.to_owned())
    });
    let mut qa = pixel2::strict::qa::check(dir, &items, errors, full);
    assert!(!items.is_empty(), "Keine gültigen Szenen in TORE");
    if qa.ok() {
        qa.include_motion(pixel2::movement::flow::qa::validate(&items, full31));
    }
    (items, qa)
}
fn compare(frames: &[sk::Pixmap], f: &ttf_parser::Face, w: u32, h: u32) -> sk::Pixmap {
    let mut p = sk::Pixmap::new(w, h).unwrap();
    p.fill(sk::Color::from_rgba8(8, 19, 37, 255));
    let k = w as f32 / 1920.;
    let gap = (k * 14.) as i32;
    let title = (k * 40.) as i32;
    let width = (w as i32 - 4 * gap) / 3;
    let height = h as i32 - 2 * gap;
    let vw = width.min((height - title) * 182 / 96);
    let vh = vw * 96 / 182;
    for (i, s) in frames.iter().enumerate() {
        let x = gap + (width + gap) * (i as i32 % 3) + (width - vw) / 2;
        let y = gap + (height + gap) * (i as i32 / 3) + (height - vh - title) / 2;
        text(
            &mut p,
            f,
            &format!("0{}  /  {}", i + 1, NAMES[GRID[i]]),
            x,
            y + title / 2,
            (27. * k) as u32,
            [255, 210, 113],
            false,
        );
        let v = resize(s, vw as u32, vh as u32, false);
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
        let Some(p) = choose() else { return };
        p
    };
    let face = font();
    let full = args
        .iter()
        .any(|a| matches!(a.as_str(), "--testpixel30" | "--test"));
    let full31 = args
        .iter()
        .any(|a| matches!(a.as_str(), "--testpixel31" | "--testbuild" | "--test"));
    let (items, qa) = library(&data, full, full31);
    if full
        || full31
        || args
            .iter()
            .any(|a| matches!(a.as_str(), "--verify" | "--verify31"))
    {
        assert!(qa.ok(), "Szenenprüfung fehlgeschlagen: {}", qa.label());
        return;
    }
    if args.iter().any(|a| a == "--testpixel25") {
        pixel2::movement::qa::validate(&items);
        return;
    }
    if args.iter().any(|a| a == "--testpixel") {
        pixel2::qa::validate(&items);
        return;
    }
    if args.iter().any(|a| a == "--demo3d" || a == "--test3d") {
        broadcast::demo(&face, &items, args.contains(&"--test3d".to_string()));
        return;
    }

    ui::run(
        data,
        items,
        qa,
        &face,
        args.iter().any(|a| a == "--check"),
        args.iter().any(|a| a == "--smoke"),
    )
    .unwrap();
}

//! The installed HD pack is optional. Pin its validated compressed bytes for
//! the session so an update on disk cannot invalidate a later lazy decode.
use resvg::tiny_skia::{ColorU8, Pixmap};
use std::{
    collections::HashMap,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub(crate) const INDEX: &str = include_str!(concat!(env!("OUT_DIR"), "/hd-index"));
type Pack = HashMap<&'static str, Vec<u8>>;
static PACK: OnceLock<Result<Pack, String>> = OnceLock::new();

fn load(root: &Path) -> Result<Pack, String> {
    let mut files = Pack::new();
    for line in INDEX.lines() {
        let mut fields = line.splitn(3, ' ');
        let checksum = u32::from_str_radix(fields.next().unwrap(), 16).unwrap();
        let size: u64 = fields.next().unwrap().parse().unwrap();
        let path = fields.next().unwrap();
        // A v2 package has no atlas. Never pin the first package's trophies in the shared cache.
        if path == "interface/trophies.webp" && crate::package::active() {
            continue;
        }
        let file = root.join(path);
        if fs::metadata(&file).map(|m| m.len()).ok() != Some(size) {
            return Err(format!("HD/{path} fehlt oder hat die falsche Größe."));
        }
        let bytes = fs::read(&file).map_err(|e| format!("HD/{path} – {e}"))?;
        if crc32fast::hash(&bytes) != checksum {
            return Err(format!(
                "HD/{path} ist beschädigt oder gehört zu einer anderen Version."
            ));
        }
        let key = path.rsplit('/').next().unwrap();
        assert!(files.insert(key, bytes).is_none());
    }
    Ok(files)
}

/// The `HD` folder of the program `exe`: the one beside it, or for a program built in the
/// source tree (`target/...`) the tree's own.
pub(crate) fn folder(exe: &Path) -> Option<PathBuf> {
    let installed = exe.with_file_name("assets").join("HD");
    if installed.is_dir() {
        return Some(installed);
    }
    let beside = exe.with_file_name("HD");
    if beside.exists() {
        return Some(beside);
    }
    exe.ancestors()
        .find(|dir| dir.join("crates/bmp/hd-files.txt").is_file())
        .map(|dir| dir.join("HD"))
}

fn pack() -> &'static Result<Pack, String> {
    PACK.get_or_init(|| {
        #[cfg(test)]
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../HD");
        #[cfg(not(test))]
        let Some(root) = folder(&std::env::current_exe().map_err(|e| e.to_string())?) else {
            return Ok(Pack::new());
        };
        load(&root)
    })
}

/// Whether the pack is there and whole, without a message.
pub fn loaded() -> bool {
    pack().as_ref().is_ok_and(|files| !files.is_empty())
}

pub fn available(window: bool) -> bool {
    static NOTICE: std::sync::Once = std::sync::Once::new();
    match pack() {
        Ok(files) => !files.is_empty(),
        Err(e) => {
            NOTICE.call_once(|| {
                let message = format!(
                    "{e}\nDas Spiel läuft in der ursprünglichen Darstellung.\nBitte den \
                     vollständigen HD-Ordner neben dem Programm wiederherstellen und neu starten."
                );
                eprintln!("{message}");
                if window {
                    let _ = sdl2::messagebox::show_simple_message_box(
                        sdl2::messagebox::MessageBoxFlag::WARNING,
                        "Bundesliga Manager Professional",
                        &message,
                        None,
                    );
                }
            });
            false
        }
    }
}

pub fn bytes(name: &str) -> &'static [u8] {
    if name == "trophies.webp" && let Some(data) = crate::package::asset("presentation/trophies.webp") {
        return data;
    }
    &pack().as_ref().expect("verified HD pack")[name]
}

pub fn svg(name: &str) -> &'static str {
    std::str::from_utf8(bytes(name)).expect("verified SVG")
}

pub fn image(name: &str) -> Pixmap {
    decode_image(bytes(name))
}

pub fn decode_image(raw: &[u8]) -> Pixmap {
    let mut decoder =
        image_webp::WebPDecoder::new(Cursor::new(raw)).expect("verified WebP");
    let (w, h) = decoder.dimensions();
    let mut image = Pixmap::new(w, h).unwrap();
    if decoder.has_alpha() {
        decoder.read_image(image.data_mut()).expect("RGBA WebP");
        for p in image.data_mut().as_chunks_mut::<4>().0 {
            let c = ColorU8::from_rgba(p[0], p[1], p[2], p[3]).premultiply();
            p.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
    } else {
        let n = (w * h) as usize;
        let raw = image.data_mut();
        decoder.read_image(&mut raw[..n * 3]).expect("RGB WebP");
        for i in (0..n).rev() {
            raw.copy_within(3 * i..3 * i + 3, 4 * i);
            raw[4 * i + 3] = 255;
        }
    }
    image
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_beside_the_program_or_the_source_tree() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = root.canonicalize().unwrap();
        let built = root.join("target/debug/bmp");
        assert_eq!(folder(&built), Some(root.join("HD")));
        assert_eq!(folder(&root.join("bmp")), Some(root.join("HD")));

        let dir = std::env::temp_dir().join(format!("bmp-hd-folder-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(folder(&dir.join("bmp")), None);
        fs::create_dir(dir.join("HD")).unwrap();
        assert_eq!(folder(&dir.join("bmp")), Some(dir.join("HD")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn resources_match_masters() {
        let masters = std::env::var_os("BMP_SOURCE_PNG");
        let mut count = 0;
        for (&key, data) in pack().as_ref().unwrap() {
            if key.ends_with(".svg") {
                resvg::usvg::Tree::from_data(data, &Default::default()).unwrap();
            } else if key.ends_with(".ttf") {
                ttf_parser::Face::parse(data, 0).unwrap();
            } else {
                count += 1;
                let decoded = image(key);
                let Some(dir) = &masters else { continue };
                let original = Path::new(dir).join(key).with_extension("png");
                let old = Pixmap::decode_png(&fs::read(original).unwrap()).unwrap();
                assert_eq!(
                    (decoded.width(), decoded.height()),
                    (old.width(), old.height()),
                    "{key}"
                );
                let lossy = key.starts_with("press-")
                    || key.starts_with("stands-")
                    || matches!(
                        key,
                        "slate.webp"
                            | "goal.webp"
                            | "camps.webp"
                            | "camp-player.webp"
                            | "title-screen.webp"
                    );
                if lossy {
                    let mut error = 0u64;
                    for (a, b) in decoded
                        .data()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(old.data().as_chunks::<4>().0)
                    {
                        assert_eq!(a[3], b[3], "{key}");
                        for c in 0..3 {
                            error += u64::from(a[c].abs_diff(b[c])).pow(2);
                        }
                    }
                    let psnr = 10.
                        * (255.0_f64.powi(2) * decoded.pixels().len() as f64 * 3. / error as f64)
                            .log10();
                    eprintln!("{key} {psnr:.2} dB");
                    assert!(psnr > 28., "{key}");
                } else {
                    assert!(decoded.data() == old.data(), "{key}");
                }
            }
        }
        // PIC 38 now has its own vector renderer and reference checksum.
        assert_eq!(count, 34);
    }
}

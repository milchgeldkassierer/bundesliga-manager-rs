//! `bmp show-scene`: draws frames of a goal scene into one PNG, without starting the game.
//! A development tool for the Mod 2026 goal scenes (PRD R36, R38): it shows a scene file of
//! `TORE\`, or a scene the mod makes itself, in the original's colours or in the kits of two
//! clubs of the mod's data.

use std::path::Path;

use bmp_formats::tore::{self, Bitmap, Scene, blit_opaque, blit_transparent};
use bmp_formats::{pal, vga};
use bmp_game::scene_gen;
use bmp_game::scene_kits::{self, KIT_COLOUR_FIRST};

use crate::video::{rgb24, write_rgb_png};

/// The frames in one row of the sheet and the gap between them.
const COLUMNS: usize = 5;
const GAP: usize = 2;

fn picture(data: &Path, n: u8) -> Result<Bitmap, String> {
    let path = data.join(vga::file_name(n));
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = vga::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Bitmap::from_pixels(img.width, img.height, img.pixels))
}

/// The pictures a scene is drawn with; `keepers` is the sheet in the goalkeepers' colours.
pub struct Stage {
    pitch: Bitmap,
    sprites: Bitmap,
    keepers: Option<Bitmap>,
    goals: Bitmap,
    pub dac: [[u8; 3]; 256],
}

impl Stage {
    /// Loads the scene pictures and the palette of `data`; with `kits` (the rows of the home
    /// and the away club in `docs/mod2026/data/kits.json`) the players wear the clubs' kits.
    pub fn load(data: &Path, kits: Option<[usize; 2]>) -> Result<Stage, String> {
        let pals = pal::PalFile::load(data).map_err(|e| e.to_string())?;
        let mut stage = Stage {
            pitch: picture(data, tore::PIC_PITCH)?,
            sprites: picture(data, tore::PIC_SPRITES)?,
            keepers: None,
            goals: picture(data, tore::PIC_GOALS)?,
            dac: pals.vram_palette(0).entries,
        };
        if let Some([home, away]) = kits {
            let colours = scene_kits::row_colours(home, away)
                .ok_or_else(|| format!("no kits for the rows {home} and {away}"))?;
            for (k, c) in colours.iter().enumerate() {
                stage.dac[KIT_COLOUR_FIRST + k] = c.map(|v| v >> 2);
            }
            let width = usize::from(stage.sprites.width);
            let entry = scene_kits::outfit_entry;
            let mut keepers = stage.sprites.clone();
            scene_kits::recolour_sheet(&mut keepers.pixels, width, [entry(2), entry(3)]);
            scene_kits::recolour_sheet(&mut stage.sprites.pixels, width, [entry(0), entry(1)]);
            stage.keepers = Some(keepers);
        }
        Ok(stage)
    }

    /// The 182x96 window of frame `f` of `scene`, drawn as the scene player draws it.
    pub fn view(&self, scene: &Scene, f: usize, keepers: &[[Option<usize>; 2]]) -> Bitmap {
        let mut canvas = self.pitch.clone();
        let frame = &scene.frames[f];
        let frame_keepers = keepers.get(f).copied().unwrap_or_default();
        for (k, o) in frame.objects.iter().enumerate() {
            let id = o.sprite;
            if id > 999 {
                let (sx, dx, w) = if id == tore::LEFT_GOAL_ID {
                    (0, 0, 0x18)
                } else {
                    (0x18, 0x128, 0x17)
                };
                blit_transparent(&self.goals, sx, 0, &mut canvas, dx, 0x36, w, 0x14);
                continue;
            }
            let (ofs, w) = if id >= tore::BALL_FIRST_ID {
                (4, 4)
            } else {
                (0, 12)
            };
            let sheet = match &self.keepers {
                Some(sheet) if frame_keepers.contains(&Some(k)) => sheet,
                _ => &self.sprites,
            };
            blit_transparent(
                sheet,
                ((id % 24) * 12 + ofs) as i16,
                ((id / 24) * 11) as i16,
                &mut canvas,
                o.x as i16,
                i16::from(o.y) + tore::PITCH_TOP,
                w,
                11,
            );
        }
        let mut view = Bitmap::new(tore::VIEW_WIDTH, tore::VIEW_HEIGHT);
        blit_opaque(
            &canvas,
            i16::from(frame.camera_x),
            i16::from(frame.camera_y),
            &mut view,
            0,
            0,
            tore::VIEW_WIDTH as i16,
            tore::VIEW_HEIGHT as i16,
        );
        view
    }

    /// Writes every `every`-th frame of `scene` (and its last one) into the PNG `out`.
    pub fn sheet(&self, scene: &Scene, every: usize, out: &Path) -> Result<(), String> {
        let keepers = if self.keepers.is_some() {
            scene_kits::keeper_objects(scene)
        } else {
            Vec::new()
        };
        let last = usize::from(scene.last_frame).min(scene.frames.len().saturating_sub(1));
        let mut frames: Vec<usize> = (0..=last).step_by(every.max(1)).collect();
        if frames.last() != Some(&last) {
            frames.push(last);
        }
        let (vw, vh) = (
            usize::from(tore::VIEW_WIDTH),
            usize::from(tore::VIEW_HEIGHT),
        );
        let rows = frames.len().div_ceil(COLUMNS);
        let (w, h) = (COLUMNS * (vw + GAP) - GAP, rows * (vh + GAP) - GAP);
        let mut pixels = vec![0u8; w * h];
        for (n, &f) in frames.iter().enumerate() {
            let view = self.view(scene, f, &keepers);
            let (x0, y0) = (n % COLUMNS * (vw + GAP), n / COLUMNS * (vh + GAP));
            for y in 0..vh {
                pixels[(y0 + y) * w + x0..][..vw].copy_from_slice(&view.pixels[y * vw..][..vw]);
            }
        }
        write_rgb_png(out, w as u32, h as u32, &rgb24(&pixels, &self.dac))
            .map_err(|e| format!("{}: {e}", out.display()))
    }
}

/// `bmp show-scene <file> --out <png> [--every <n>] [--mirror] [--kits <home>,<away>]`;
/// `<file>` is a file of `TORE\` or `made:<kind>:<goal|miss>:<seed>`.
pub fn show_scene(data: &Path, mut rest: Vec<String>) -> Result<(), String> {
    let take = |rest: &mut Vec<String>, flag: &str| -> Result<Option<String>, String> {
        match rest.iter().position(|a| a == flag) {
            Some(i) if i + 1 < rest.len() => {
                let v = rest.remove(i + 1);
                rest.remove(i);
                Ok(Some(v))
            }
            Some(_) => Err(format!("{flag} needs a value")),
            None => Ok(None),
        }
    };
    let out = take(&mut rest, "--out")?.ok_or("show-scene needs --out <png>")?;
    let every = take(&mut rest, "--every")?
        .map(|v| v.parse::<usize>().map_err(|e| format!("--every: {e}")))
        .transpose()?
        .unwrap_or(4);
    let kits = take(&mut rest, "--kits")?
        .map(|v| {
            let rows: Vec<usize> = v.split(',').filter_map(|r| r.parse().ok()).collect();
            <[usize; 2]>::try_from(rows).map_err(|_| "--kits needs <home>,<away>".to_string())
        })
        .transpose()?;
    let mirror = match rest.iter().position(|a| a == "--mirror") {
        Some(i) => {
            rest.remove(i);
            true
        }
        None => false,
    };
    let name = rest
        .first()
        .ok_or("show-scene needs a scene file of TORE or made:<kind>:<goal|miss>:<seed>")?;
    let mut scene = match name.strip_prefix("made:") {
        // MOD2026: a scene the port makes itself (PRD R38).
        Some(made) => {
            let parts: Vec<&str> = made.split(':').collect();
            let [kind, end, seed] = parts[..] else {
                return Err("made:<kind>:<goal|miss>:<seed>".to_string());
            };
            let kind = scene_gen::Kind::named(kind)
                .ok_or_else(|| format!("no kind {kind}; there are {:?}", scene_gen::KINDS))?;
            let seed = seed.parse::<u32>().map_err(|e| format!("seed: {e}"))?;
            scene_gen::scene(kind, end == "goal", seed)
        }
        None => {
            let path = data.join("TORE").join(name);
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            tore::parse_scene(&bytes).map_err(|e| format!("{}: {e:?}", path.display()))?
        }
    };
    tore::mirror_scene(&mut scene, mirror);
    Stage::load(data, kits)?.sheet(&scene, every, Path::new(&out))
}

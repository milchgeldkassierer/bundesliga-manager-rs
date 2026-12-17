// Classic reference from bmp/src/scene_tool.rs (MIT).
use std::path::Path;

use bmp_formats::tore::{self, Bitmap, Scene, blit_opaque, blit_transparent};
use bmp_formats::{pal, vga};

use bmp_game::scene_kits::{self, KIT_COLOUR_FIRST};

fn picture(data: &Path, n: u8) -> Result<Bitmap, String> {
    let path = data.join(vga::file_name(n));
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let img = vga::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Bitmap::from_pixels(img.width, img.height, img.pixels))
}

/// The pictures a scene is drawn with; `keepers` is the sheet in the goalkeepers' colours.
pub struct Stage {
    pub pitch: Bitmap,
    pub sprites: Bitmap,
    pub keepers: Option<Bitmap>,
    pub goals: Bitmap,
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
}

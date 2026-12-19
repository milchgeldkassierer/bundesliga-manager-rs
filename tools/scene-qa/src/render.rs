use super::*;
type Pix = sk::Pixmap;
pub struct Clip {
    pub scene: Scene,
    pub keepers: Vec<[Option<usize>; 2]>,
}
impl Clip {
    pub fn new(mut scene: Scene, mirror: bool) -> Self {
        tore::mirror_scene(&mut scene, mirror);
        let keepers = scene_kits::keeper_objects(&scene);
        Self { scene, keepers }
    }
    pub fn classic(&self, st: &Stage, n: usize, debug: Option<&ttf_parser::Face>) -> Pix {
        let f = &self.scene.frames[n];
        let mut out = raster(&st.view(&self.scene, n, &self.keepers), &palette(st));
        if let Some(face) = debug {
            out = resize(&out, 182 * 5, 96 * 5, false);
            let z = 5;
            for a in &f.objects {
                if a.sprite > 145 {
                    continue;
                }
                let x = (a.x as i32 - f.camera_x as i32) * z;
                let y = (a.y as i32 + 35 - f.camera_y as i32) * z;
                if x < 0 || x >= 182 * z || y < 0 || y >= 96 * z {
                    continue;
                }
                let info = format!("{} {},{}", a.sprite, a.x, a.y);
                let size = (z * 2 + 3) as u32;
                let mut paint = sk::Paint::default();
                paint.set_color_rgba8(4, 16, 30, 215);
                out.fill_rect(
                    sk::Rect::from_xywh(
                        x as f32,
                        (y - size as i32) as f32,
                        info.len() as f32 * size as f32 / 2. + 2.,
                        size as f32,
                    )
                    .unwrap(),
                    &paint,
                    sk::Transform::identity(),
                    None,
                );
                text(
                    &mut out,
                    face,
                    &info,
                    x + 1,
                    y - size as i32 / 2,
                    size,
                    [255, 224, 108],
                    false,
                );
            }
        }
        out
    }
}
pub fn resize(src: &Pix, w: u32, h: u32, linear: bool) -> Pix {
    let mut p = Pix::new(w, h).unwrap();
    let mut brush = sk::PixmapPaint::default();
    if linear {
        brush.quality = sk::FilterQuality::Bilinear;
    }
    p.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &brush,
        sk::Transform::from_scale(
            w as f32 / src.width() as f32,
            h as f32 / src.height() as f32,
        ),
        None,
    );
    p
}
// Scale into the presentation buffer. Nearest sampling preserves the two pixel styles.
// For opaque HD frames two packed colour channels can be interpolated at once.
pub fn fit(dst: &mut Pix, x: usize, y: usize, src: &Pix, w: usize, h: usize, linear: bool) {
    let sw = src.width() as usize;
    let sh = src.height() as usize;
    let stride = dst.width() as usize;
    let axis = |n: usize, from: usize, to: usize| {
        let z = (((n * 2 + 1) * from * 128 / to).saturating_sub(128)).min((from - 1) * 256);
        (z >> 8, ((z >> 8) + 1).min(from - 1), (z & 255) as u32)
    };
    let input = src.data();
    let read =
        |offset: usize| u32::from_le_bytes(input[offset * 4..offset * 4 + 4].try_into().unwrap());
    let packed = |c: u32| (c as u64 & 0xff00ff) | (((c as u64 >> 8) & 255) << 32);
    let blend = |a: u64, b: u64, t: u32| {
        (a * (256 - t) as u64 + b * t as u64 + 0x8000800080) >> 8 & 0xff00ff00ff
    };
    let cols: Vec<_> = (0..w).map(|i| axis(i, sw, w)).collect();
    for j in 0..h {
        let (a, b, t) = axis(j, sh, h);
        let start = ((y + j) * stride + x) * 4;
        let row = &mut dst.data_mut()[start..start + w * 4];
        if linear {
            for (pixel, &(l, r, fx)) in row.chunks_exact_mut(4).zip(&cols) {
                let top = blend(packed(read(a * sw + l)), packed(read(a * sw + r)), fx);
                let bot = blend(packed(read(b * sw + l)), packed(read(b * sw + r)), fx);
                let c = blend(top, bot, t);
                let v = 0xff000000 | (c as u32 & 0xff00ff) | (((c >> 32) as u32) << 8);
                pixel.copy_from_slice(&v.to_le_bytes());
            }
        } else {
            let line = if t >= 128 { b } else { a };
            for (pixel, &(l, r, fx)) in row.chunks_exact_mut(4).zip(&cols) {
                pixel.copy_from_slice(
                    &read(line * sw + if fx >= 128 { r } else { l }).to_le_bytes(),
                );
            }
        }
    }
}

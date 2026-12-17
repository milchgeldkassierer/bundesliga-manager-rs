use super::*;
type Pix = sk::Pixmap;
fn load(i: usize, name: &str, size: (u32, u32)) -> Pix {
    let file = path(i).join(format!("{name}.webp"));
    let mut dec = image_webp::WebPDecoder::new(std::io::Cursor::new(
        fs::read(&file).unwrap_or_else(|_| panic!("Datei fehlt: {}", file.display())),
    ))
    .unwrap();
    let (w, h) = dec.dimensions();
    let s = SCALES[i];
    assert_eq!((w, h), (size.0 * s, size.1 * s));
    let mut p = Pix::new(w, h).unwrap();
    let mut data = vec![0; dec.output_buffer_size().unwrap()];
    dec.read_image(&mut data).unwrap();
    let stride = if dec.has_alpha() { 4 } else { 3 };
    for (src, dst) in data
        .chunks_exact(stride)
        .zip(p.data_mut().chunks_exact_mut(4))
    {
        let a = *src.get(3).unwrap_or(&255);
        dst[3] = a;
        for k in 0..3 {
            dst[k] = (src[k] as u16 * a as u16 / 255) as u8;
        }
    }
    p
}
pub struct ArtSet {
    pitch: Pix,
    model: Pix,
    goalkeeper: Option<Pix>,
    shadow: Option<Pix>,
    actors: [Pix; 2],
    net: Pix,
    scale: i32,
}
impl ArtSet {
    pub fn new(i: usize) -> Self {
        let model = load(i, "Figuren", (288, 77));
        Self {
            pitch: load(i, "Stadion", (320, 112)),
            goalkeeper: (i == 3 || i == 1).then(|| load(i, "Torwart", (288, 55))),
            shadow: (i == 3).then(|| load(i, "Schatten", (480, 90))),
            actors: [model.clone(), model.clone()],
            model,
            net: load(i, "Tore", (47, 20)),
            scale: SCALES[i] as i32,
        }
    }
    pub fn update_preview(&mut self, src: &Self) {
        for (s, d) in src.actors.iter().zip(&mut self.actors) {
            *d = resize(s, s.width() / 2, s.height() / 2, true);
        }
    }
    pub fn preview(&self) -> Self {
        let shrink = |p: &Pix| resize(p, p.width() / 2, p.height() / 2, true);
        let model = shrink(&self.model);
        Self {
            scale: self.scale / 2,
            pitch: shrink(&self.pitch),
            goalkeeper: None,
            shadow: self.shadow.as_ref().map(shrink),
            net: shrink(&self.net),
            actors: [shrink(&self.actors[0]), shrink(&self.actors[1])],
            model,
        }
    }
    pub fn dress(&mut self, teams: Option<[usize; 2]>) {
        let kits = teams.and_then(|[h, a]| scene_kits::row_colours(h, a));
        let s = self.scale as usize;
        for (k, dst) in self.actors.iter_mut().enumerate() {
            let model = if k == 1 {
                self.goalkeeper.as_ref().unwrap_or(&self.model)
            } else {
                &self.model
            };
            let w = model.width() as usize;
            if k == 1 && self.goalkeeper.is_some() {
                dst.data_mut()[..model.data().len()].copy_from_slice(model.data());
            }
            for (n, (a, b)) in model
                .data()
                .chunks_exact(4)
                .zip(dst.data_mut().chunks_exact_mut(4))
                .enumerate()
            {
                let id = n / w / (11 * s) * 24 + (n % w) / (12 * s);
                if id >= 118 || a[3] == 0 {
                    continue;
                }
                let side = id / 59;
                let palette = if let Some(cols) = kits.as_ref() {
                    let idx = (k * 2 + side) * 3;
                    [cols[idx], cols[idx + 1], cols[idx + 2]]
                } else if side == 0 {
                    [[181, 13, 35], [114, 5, 21], [127, 9, 24]]
                } else {
                    [[76, 83, 151], [20, 25, 109], [24, 28, 102]]
                };
                let low = a[0].min(a[1]).min(a[2]);
                let band = if a[0] > a[1] && a[0] > a[2] {
                    0
                } else if a[1] > a[2] {
                    1
                } else {
                    2
                };
                if low > 32 || a[band] < 24 || (0..3).any(|j| j != band && a[j] > 48) {
                    continue;
                }
                for j in 0..3 {
                    b[j] = ((palette[band][j] as u32 * (a[band] - low) as u32 / 191 + low as u32)
                        .min(a[3] as u32)) as u8;
                }
            }
        }
    }
}
fn blit(dst: &mut Pix, src: &Pix, x: i32, y: i32, sx: i32, sy: i32, w: i32, h: i32) {
    let (dw, dh, sw) = (dst.width() as i32, dst.height() as i32, src.width() as i32);
    let left = 0.max(-x);
    let right = w.min(dw - x);
    if left >= right {
        return;
    }
    for j in 0.max(-y)..h.min(dh - y) {
        let si = ((sy + j) * sw + sx + left) as usize;
        let di = ((y + j) * dw + x + left) as usize;
        let len = (right - left) as usize;
        for (a, b) in src.pixels()[si..si + len]
            .iter()
            .zip(&mut dst.pixels_mut()[di..di + len])
        {
            let t = 255 - a.alpha() as u32;
            if t == 0 {
                *b = *a
            } else if t != 255 {
                let f = |u: u8, v: u8| (u as u32 + v as u32 * t / 255).min(255) as u8;
                *b = sk::PremultipliedColorU8::from_rgba(
                    f(a.red(), b.red()),
                    f(a.green(), b.green()),
                    f(a.blue(), b.blue()),
                    255,
                )
                .unwrap();
            }
        }
    }
}
pub struct Clip {
    pub scene: Scene,
    pub keepers: Vec<[Option<usize>; 2]>,
    links: Vec<[Option<usize>; 27]>,
}
fn group(id: u16) -> usize {
    match id {
        0..=58 => 0,
        59..=117 => 1,
        118..=141 => 2,
        142..=144 => 3,
        145 => 5,
        _ => 4,
    }
}
fn closest(a: &tore::SceneObject, b: &tore::Frame) -> Option<usize> {
    let g = group(a.sprite);
    if g == 4 {
        return None;
    }
    let mut best = None;
    let mut d = if g == 3 { 48 * 48 } else { 12 * 12 };
    let mut second = i32::MAX;
    for (j, o) in b.objects.iter().enumerate() {
        if group(o.sprite) != g {
            continue;
        }
        let dx = o.x as i32 - a.x as i32;
        let dy = o.y as i32 - a.y as i32;
        let v = dx * dx + dy * dy;
        if v < d {
            second = d;
            best = Some(j);
            d = v
        } else {
            second = second.min(v)
        }
    }
    if second <= d + 1 { None } else { best }
}
impl Clip {
    pub fn new(mut scene: Scene, mirror: bool) -> Self {
        tore::mirror_scene(&mut scene, mirror);
        let keepers = scene_kits::keeper_objects(&scene);
        let links = scene
            .frames
            .windows(2)
            .map(|p| {
                std::array::from_fn(|i| {
                    let j = closest(&p[0].objects[i], &p[1])?;
                    (closest(&p[1].objects[j], &p[0]) == Some(i)).then_some(j)
                })
            })
            .collect();
        Self {
            scene,
            keepers,
            links,
        }
    }
    pub fn draw(
        &self,
        st: &Stage,
        sets: &[ArtSet],
        i: usize,
        n: usize,
        t: f32,
        debug: Option<&ttf_parser::Face>,
    ) -> Pix {
        let f = &self.scene.frames[n];
        let next = self.scene.frames.get(n + 1).unwrap_or(f);
        let mut out = if i == 0 {
            raster(&st.view(&self.scene, n, &self.keepers), &palette(st))
        } else {
            let art = &sets[i - 1];
            let s = art.scale;
            let fac = s as f32;
            let inter = |a: i32, b: i32| ((a as f32 + (b - a) as f32 * t) * fac).round() as i32;
            let cx = inter(f.camera_x as i32, next.camera_x as i32);
            let cy = inter(f.camera_y as i32, next.camera_y as i32);
            let mut view = Pix::new(182 * s as u32, 96 * s as u32).unwrap();
            let width = art.pitch.width() as usize;
            let w = view.width() as usize;
            for (j, row) in view.pixels_mut().chunks_exact_mut(w).enumerate() {
                let offset = (cy as usize + j) * width + cx as usize;
                if let Some(line) = art.pitch.pixels().get(offset..offset + w) {
                    row.copy_from_slice(line)
                }
            }
            if let Some(shadow) = &art.shadow {
                for (k, a) in f.objects.iter().enumerate() {
                    let id = a.sprite as i32;
                    if id >= 142 {
                        continue;
                    }
                    let b = self
                        .links
                        .get(n)
                        .and_then(|r| r[k])
                        .map(|j| &next.objects[j])
                        .unwrap_or(a);
                    let x = inter(a.x as i32, b.x as i32) - cx;
                    let y = inter(a.y as i32, b.y as i32) + 35 * s - cy;
                    blit(
                        &mut view,
                        shadow,
                        x,
                        y + 9 * s,
                        id % 24 * 20 * s,
                        (id / 24 * 15 + 9) * s,
                        20 * s,
                        6 * s,
                    );
                }
            }
            for (k, a) in f.objects.iter().enumerate() {
                let id = a.sprite as i32;
                if id >= 1000 {
                    let (src, x, w) = if id == 1000 {
                        (0, 0, 24)
                    } else {
                        (24, 296, 23)
                    };
                    blit(
                        &mut view,
                        &art.net,
                        x * s - cx,
                        54 * s - cy,
                        src * s,
                        0,
                        w * s,
                        20 * s,
                    );
                    continue;
                }
                if id > 145 {
                    continue;
                }
                let b = self
                    .links
                    .get(n)
                    .and_then(|r| r[k])
                    .map(|j| &next.objects[j])
                    .unwrap_or(a);
                let x = inter(a.x as i32, b.x as i32) - cx;
                let y = inter(a.y as i32, b.y as i32) + 35 * s - cy;
                if x > 182 * s || y > 96 * s || x < -12 * s || y < -11 * s {
                    continue;
                }
                let (ofs, w) = if id >= 142 { (4, 4) } else { (0, 12) };
                if id < 142 && i != 3 {
                    let mut paint = sk::Paint::default();
                    paint.set_color_rgba8(16, 26, 18, if i == 3 { 101 } else { 75 });
                    let shadow = sk::Rect::from_xywh(
                        x as f32 + fac * 3.4,
                        y as f32 + fac * 9.5,
                        fac * 5.7,
                        fac * 1.35,
                    )
                    .unwrap();
                    view.fill_path(
                        &sk::PathBuilder::from_oval(shadow).unwrap(),
                        &paint,
                        sk::FillRule::Winding,
                        sk::Transform::identity(),
                        None,
                    );
                }
                let keeper = self.keepers[n].contains(&Some(k)) as usize;
                blit(
                    &mut view,
                    &art.actors[keeper],
                    x,
                    y,
                    (id % 24 * 12 + ofs) * s,
                    id / 24 * 11 * s,
                    w * s,
                    11 * s,
                )
            }
            view
        };
        if let Some(face) = debug {
            let scale = if i == 0 { 1 } else { sets[i - 1].scale };
            if scale == 1 {
                out = resize(&out, 182 * 5, 96 * 5, false);
            }
            let z = if scale == 1 { 5 } else { scale };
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

// Compare matched source cells at native sprite resolution. The second pair
// of rows uses the keeper kit so that cuffs and gloves are visible.
pub fn pose_chart(sets: &[ArtSet], face: &ttf_parser::Face, st: &Stage) {
    let mut classic = [
        raster(&st.sprites, &palette(st)),
        raster(st.keepers.as_ref().unwrap_or(&st.sprites), &palette(st)),
    ];
    for (p, b) in classic
        .iter_mut()
        .zip([&st.sprites, st.keepers.as_ref().unwrap_or(&st.sprites)])
    {
        for (pix, idx) in p.data_mut().chunks_exact_mut(4).zip(&b.pixels) {
            if *idx == 0 {
                pix.fill(0)
            }
        }
    }
    for base in [0, 2] {
        let mut p = Pix::new(1496, 802).unwrap();
        p.fill(sk::Color::from_rgba8(8, 18, 33, 255));
        let poses = [
            [0, 4, 9, 17, 19, 30, 39, 42, 51, 58],
            [25, 26, 27, 10, 12, 13, 22, 23, 36, 48],
        ];
        for row in 0..4 {
            let style = base + row % 2;
            let sheet = if style == 0 {
                &classic[row / 2]
            } else {
                &sets[style - 1].actors[row / 2]
            };
            let s = SCALES[style] as i32;
            let y = row as i32 * 198 + 6;
            let title = if row < 2 { "Feldspieler" } else { "Torwart" };
            text(
                &mut p,
                face,
                &format!("0{}   {}    /    {}", style + 1, NAMES[style], title),
                28,
                y + 25,
                24,
                [255, 212, 117],
                false,
            );
            for (i, &id) in poses[row as usize / 2].iter().enumerate() {
                let x = i as i32 * 144 + 28;
                let mut brush = sk::Paint::default();
                brush.set_color_rgba8(46, 111, 72, 255);
                p.fill_rect(
                    sk::Rect::from_xywh(x as f32, (y + 48) as f32, 143., 136.).unwrap(),
                    &brush,
                    sk::Transform::identity(),
                    None,
                );
                if s == 12 {
                    blit(
                        &mut p,
                        sheet,
                        x,
                        y + 50,
                        id % 24 * 144,
                        id / 24 * 132,
                        144,
                        132,
                    );
                    continue;
                }
                let mut cell = Pix::new(12 * s as u32, 11 * s as u32).unwrap();
                blit(
                    &mut cell,
                    sheet,
                    0,
                    0,
                    id % 24 * 12 * s,
                    id / 24 * 11 * s,
                    12 * s,
                    11 * s,
                );
                let cell = resize(&cell, 144, 132, false);
                blit(&mut p, &cell, x, y + 50, 0, 0, 144, 132);
            }
        }
        p.save_png(format!("Screenshots/Posen-{}-{}.png", base + 1, base + 2))
            .unwrap();
    }
}

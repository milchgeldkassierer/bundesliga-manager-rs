//! Keep the 728 x 384 celebration image at native pixel pitch.
//! Both canvases fit the complete animation including its captions.
pub(crate) struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}
impl Frame {
    pub fn new(wide: bool) -> Self {
        let (width, height) = if wide { (736, 414) } else { (728, 546) };
        Self {
            width,
            height,
            rgb: vec![0; width * height * 3],
        }
    }
    pub fn update(&mut self, img: &super::sk::Pixmap) {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let x = (self.width - w) / 2;
        let y = (self.height - h) / 2;
        for (dy, line) in img.data().chunks_exact(w * 4).enumerate() {
            let dest = ((y + dy) * self.width + x) * 3;
            for (dst, p) in self.rgb[dest..dest + w * 3]
                .chunks_exact_mut(3)
                .zip(line.chunks_exact(4))
            {
                dst.copy_from_slice(&p[..3]);
            }
        }
    }
}

#[test]
fn complete_picture_fits_both_formats() {
    let mut img = super::sk::Pixmap::new(728, 384).unwrap();
    img.fill(super::sk::Color::WHITE);
    for (wide, a, b) in [(true, 16, 9), (false, 4, 3)] {
        let mut f = Frame::new(wide);
        f.update(&img);
        assert_eq!(f.width * b, f.height * a);
        assert_eq!(f.rgb.iter().filter(|&&c| c == 255).count(), 728 * 384 * 3);
    }
}

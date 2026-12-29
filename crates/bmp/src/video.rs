//! Emulated VGA output: an indexed framebuffer plus a 256-entry 6-bit DAC palette.
//!
//! The original game uses mode 13h (320x200) and an unchained 320x240 mode ("mode X")
//! for full-screen pictures such as the title screen. Both are modelled as a linear
//! indexed buffer; only the visible height differs.

use std::path::Path;

use crate::display::{DISPLAY_W, DisplayFrame};

pub const WIDTH: usize = 320;
pub const MAX_HEIGHT: usize = 242;

/// Video modes used by the original game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Mode 13h, 320x200, 256 colors.
    Mode13h,
    /// Unchained 320x240, 256 colors.
    ModeX,
    /// The team editor's unchained mode: TEAMED.EXE's CRTC table (`16b7:039E`) shows
    /// 242 lines (vertical display end `0xE3`).
    ModeX242,
}

impl Mode {
    pub fn height(self) -> usize {
        match self {
            Mode::Mode13h => 200,
            Mode::ModeX => 240,
            Mode::ModeX242 => 242,
        }
    }
}

/// Indexed framebuffer with a 6-bit-per-channel VGA DAC palette.
#[derive(Clone)]
pub struct Vga {
    pub mode: Mode,
    pub pixels: Vec<u8>,
    /// DAC entries, 6 bits per channel (0..=63), as programmed through ports 0x3C8/0x3C9.
    pub dac: [[u8; 3]; 256],
}

impl Default for Vga {
    fn default() -> Self {
        Self::new()
    }
}

impl Vga {
    pub fn new() -> Self {
        Self {
            mode: Mode::Mode13h,
            pixels: vec![0; WIDTH * MAX_HEIGHT],
            dac: [[0; 3]; 256],
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.pixels.fill(0);
    }

    pub fn height(&self) -> usize {
        self.mode.height()
    }

    /// Converts a 6-bit DAC value to 8 bits the same way DOSBox does.
    pub fn dac_to_rgb8(v: u8) -> u8 {
        let v = v & 0x3f;
        (v << 2) | (v >> 4)
    }

    /// Renders the visible area to packed RGB24.
    pub fn to_rgb24(&self) -> Vec<u8> {
        rgb24(&self.pixels[..WIDTH * self.height()], &self.dac)
    }

    /// Writes the visible area as an RGB PNG at native resolution.
    pub fn save_png(&self, path: &Path) -> std::io::Result<()> {
        write_rgb_png(path, WIDTH as u32, self.height() as u32, &self.to_rgb24())
    }
}

/// Expands palette indices to packed RGB24 through `dac`.
pub fn rgb24(pixels: &[u8], dac: &[[u8; 3]; 256]) -> Vec<u8> {
    // The 256 colours are converted once, not per pixel: a window run converts every frame.
    let colours = dac.map(|rgb| rgb.map(Vga::dac_to_rgb8));
    let mut out = Vec::with_capacity(pixels.len() * 3);
    for &idx in pixels {
        out.extend_from_slice(&colours[idx as usize]);
    }
    out
}

/// Writes packed 8-bit RGB24 pixels, rows top to bottom, as a PNG.
pub fn write_rgb_png(path: &Path, width: u32, height: u32, rgb24: &[u8]) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer
        .write_image_data(rgb24)
        .map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)
}

// Soft horizontal phosphor bleed, RGB grille and edge falloff. No geometry
// change, so the existing logical mouse coordinates and letterboxing still fit.
pub(crate) fn crt_filter(rgb: &mut [u8], width: usize) {
    let height = rgb.len() / (width * 3);
    let distance = |p: usize, n: usize| {
        let v = (2 * p + 1).abs_diff(n) * 256 / n;
        (v * v / 256) as u32
    };
    let xs: Vec<_> = (0..width).map(|x| distance(x, width)).collect();
    for (y, row) in rgb.chunks_exact_mut(width * 3).enumerate() {
        let dy = distance(y, height);
        let pixels = row.as_chunks_mut::<3>().0;
        let mut left = pixels[0];
        for x in 0..width {
            let center = pixels[x];
            let right = pixels[(x + 1).min(width - 1)];
            let radius = xs[x] + dy;
            let gain = 265 - (radius * radius >> 12);
            for c in 0..3 {
                let glow = (u32::from(left[c]) + u32::from(right[c]) + 14 * u32::from(center[c]) + 8) >> 4;
                let mask = if x % 3 == c { 270 } else { 243 };
                pixels[x][c] = ((glow * gain * mask + 32768) >> 16).min(255) as u8;
            }
            left = center;
        }
    }
}

#[test]
fn crt_keeps_black_and_softens_the_edges() {
    for w in [320, 640, 728, 1280] {
        let mut rgb = vec![0; w * 240 * 3];
        crt_filter(&mut rgb, w);
        assert!(rgb.iter().all(|&c| c == 0));
        rgb.fill(160);
        crt_filter(&mut rgb, w);
        let mid = (120 * w + w / 2) * 3;
        assert!(rgb[0] < rgb[mid]);
        assert_ne!(rgb[mid..mid+3], rgb[mid+3..mid+6]);
    }
}

/// Window presenting a [`Vga`] (or the Mod 2026 [`DisplayFrame`]) with integer scaling
/// and 4:3 aspect correction.
pub struct Window {
    canvas: sdl2::render::Canvas<sdl2::video::Window>,
    creator: sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    pub events: sdl2::EventPump,
    pub(crate) scanlines: bool,
    pub(crate) crt: bool,
    crt_buffer: Vec<u8>,
    mouse: sdl2::mouse::MouseUtil,
    sdl: sdl2::Sdl,
    /// The frame the window shows: its width, indexed pixels and DAC. A frame equal to it
    /// is not presented again ([`Window::invalidate`] forgets it).
    shown: Option<(usize, Vec<u8>, [[u8; 3]; 256])>,
    /// Test support: the texture size of every presented frame.
    #[cfg(test)]
    pub(crate) presented: Vec<(usize, usize)>,
}

impl Window {
    #[cfg(test)]
    pub(crate) fn resize_test_window(&mut self, w: u32, h: u32) {
        self.canvas.window_mut().set_size(w, h).unwrap();
        assert_eq!(self.canvas.output_size().unwrap(), (w, h));
        self.invalidate();
    }

    pub fn open(scale: u32) -> Result<Self, String> {
        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        let window = video
            .window("Bundesliga Manager Professional", 320 * scale, 240 * scale)
            .position_centered()
            .resizable()
            .build()
            .map_err(|e| e.to_string())?;
        // No `present_vsync()`: the game's frames come at their own pace, and waiting for
        // the monitor on every one of them keeps a processor core busy with some drivers.
        // SDL's hint `SDL_RENDER_VSYNC=1` in the environment switches the wait on.
        let canvas = window.into_canvas().build().map_err(|e| e.to_string())?;
        let creator = canvas.texture_creator();
        let events = sdl.event_pump()?;
        Ok(Self {
            canvas,
            creator,
            events,
            scanlines: false,
            crt: false,
            crt_buffer: Vec::new(),
            mouse: sdl.mouse(),
            sdl,
            shown: None,
            #[cfg(test)]
            presented: Vec::new(),
        })
    }

    /// The SDL audio subsystem of the window's SDL context.
    pub fn audio(&self) -> Result<sdl2::AudioSubsystem, String> {
        self.sdl.audio()
    }

    /// Test support: the name of the SDL video driver the window runs on.
    #[cfg(test)]
    pub(crate) fn video_driver(&self) -> &'static str {
        self.sdl.video().map_or("", |v| v.current_video_driver())
    }

    /// Hides the host cursor; the game draws its own pointer into VRAM.
    pub fn hide_cursor(&self) {
        self.mouse.show_cursor(false);
    }

    pub fn present(&mut self, vga: &Vga) -> Result<(), String> {
        let pixels = &vga.pixels[..WIDTH * vga.height()];
        self.present_indexed(WIDTH, pixels, &vga.dac)
    }

    /// MOD2026: presents the 2x display frame in place of the logical frame.
    pub fn present_display(&mut self, frame: &DisplayFrame) -> Result<(), String> {
        let pixels = &frame.pixels[..DISPLAY_W * frame.height];
        self.present_indexed(DISPLAY_W, pixels, &frame.dac)
    }

    pub fn present_intro(
        &mut self,
        vga: &Vga,
        intro: &mut crate::intro::hd::Screen,
    ) -> Result<(), String> {
        let (w, h) = self.canvas.output_size()?;
        let scale = crate::hd::scale(w, h);
        let width = WIDTH * scale;
        let pixels = &vga.pixels[..WIDTH * vga.height()];
        if let Some((old_width, old, _)) = &self.shown
            && *old_width == width
            && old == pixels
        {
            return Ok(());
        }
        self.present_rgb(width, vga.height() * scale, intro.render(vga, scale))?;
        let shown = self
            .shown
            .get_or_insert_with(|| (width, Vec::new(), vga.dac));
        shown.0 = width;
        shown.1.clear();
        shown.1.extend_from_slice(pixels);
        shown.2 = vga.dac;
        Ok(())
    }

    pub fn fullscreen(&mut self, on: bool) -> Result<(), String> {
        use sdl2::video::FullscreenType::{Desktop, Off};
        let window = self.canvas.window_mut();
        let mode = if on { Desktop } else { Off };
        if window.fullscreen_state() != mode {
            window.set_fullscreen(mode)?;
        }
        self.invalidate();
        Ok(())
    }

    pub fn fit_aspect(&mut self, wide: bool) {
        let window = self.canvas.window_mut();
        if window.is_maximized() || window.fullscreen_state() != sdl2::video::FullscreenType::Off {
            return;
        }
        let (old, h) = window.size();
        let (a, b) = if wide {
            (crate::hd::wide::WIDE as u32, crate::hd::wide::HEIGHT as u32)
        } else {
            (4, 3)
        };
        let requested = (h * a + b / 2) / b;
        let mut width = requested;
        let (mut x, y) = window.position();
        x += (old as i32 - width as i32) / 2;
        if let Ok(bounds) = window
            .display_index()
            .and_then(|i| window.subsystem().display_usable_bounds(i))
        {
            width = width.min(bounds.width().saturating_sub(16).max(1));
            x = x.clamp(bounds.x(), bounds.right() - width as i32);
        }
        let target_height = if width == requested {
            h
        } else {
            (width * b / a).max(1)
        };
        let _ = window.set_size(width, target_height);
        window.set_position(
            sdl2::video::WindowPos::Positioned(x),
            sdl2::video::WindowPos::Positioned(y),
        );
    }

    pub fn present_hd(
        &mut self,
        frame: &DisplayFrame,
        view: &mut crate::hd::View,
    ) -> Result<(), String> {
        let (w, h) = self.canvas.output_size()?;
        let scale = crate::hd::scale(w, h);
        let width = view.output_width(scale);
        let wide = view.widescreen();
        let rgb = view.render(frame, scale);
        self.present_format(width, frame.height / 2 * scale, rgb, wide)?;
        // The host's VRAM stamp handles unchanged frames, including cursor motion.
        self.shown = Some((0, Vec::new(), frame.dac));
        Ok(())
    }

    /// Makes the next frame be presented even if it equals the shown one: the window
    /// was uncovered or resized and has lost its picture.
    pub fn invalidate(&mut self) {
        self.shown = None;
    }

    /// Whether the window has no frame to show: none was presented yet, or
    /// [`Window::invalidate`] was called since.
    pub fn needs_frame(&self) -> bool {
        self.shown.is_none()
    }

    /// Presents the rows `pixels` of `width` indexed pixels through `dac`, unless the
    /// window shows exactly this frame already: most of the time the game waits for a
    /// click and its screen does not change.
    fn present_indexed(
        &mut self,
        width: usize,
        pixels: &[u8],
        dac: &[[u8; 3]; 256],
    ) -> Result<(), String> {
        if let Some((w, shown, shown_dac)) = &self.shown
            && *w == width
            && shown == pixels
            && shown_dac == dac
        {
            return Ok(());
        }
        self.present_rgb(width, pixels.len() / width, &rgb24(pixels, dac))?;
        match &mut self.shown {
            Some((w, shown, shown_dac)) => {
                *w = width;
                shown.clear();
                shown.extend_from_slice(pixels);
                *shown_dac = *dac;
            }
            None => self.shown = Some((width, pixels.to_vec(), *dac)),
        }
        Ok(())
    }

    pub(crate) fn present_rgb(
        &mut self,
        width: usize,
        height: usize,
        rgb: &[u8],
    ) -> Result<(), String> {
        self.present_format(width, height, rgb, false)
    }

    pub(crate) fn present_format(
        &mut self,
        width: usize,
        height: usize,
        rgb: &[u8],
        wide: bool,
    ) -> Result<(), String> {
        sdl2::hint::set(
            "SDL_RENDER_SCALE_QUALITY",
            if width > DISPLAY_W {
                "linear"
            } else {
                "nearest"
            },
        );
        let mut tex = self
            .creator
            .create_texture_streaming(
                sdl2::pixels::PixelFormatEnum::RGB24,
                width as u32,
                height as u32,
            )
            .map_err(|e| e.to_string())?;
        let rgb = if self.crt {
            self.crt_buffer.resize(rgb.len(), 0);
            self.crt_buffer.copy_from_slice(rgb);
            crt_filter(&mut self.crt_buffer, width);
            self.crt_buffer.as_slice()
        } else { rgb };
        tex.update(None, rgb, width * 3)
            .map_err(|e| e.to_string())?;
        // SDL reports mouse events in this same coordinate space.
        let (w, h) = if wide {
            (crate::hd::wide::WIDE as u32, crate::hd::wide::HEIGHT as u32)
        } else {
            (320, 240)
        };
        self.canvas
            .set_logical_size(w, h)
            .map_err(|e| e.to_string())?;
        self.canvas.clear();
        self.canvas.copy(&tex, None, None)?;
        if self.scanlines {
            // One soft dark stripe per original VGA row, also for HD and
            // letterboxed fullscreen. Keep SDL's logical mouse space intact.
            let rows = if height * 8 == width * 5 { 200 } else { 240 };
            let mut mask = self
                .creator
                .create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGBA32, 1, rows * 2)
                .map_err(|e| e.to_string())?;
            mask.set_blend_mode(sdl2::render::BlendMode::Blend);
            mask.with_lock(None, |pixels, pitch| {
                for (i, row) in pixels.chunks_exact_mut(pitch).enumerate() {
                    row[..4].copy_from_slice(&[0, 0, 0, if i % 2 == 1 { 52 } else { 0 }]);
                }
            })?;
            self.canvas.copy(&mask, None, None)?;
        }
        self.canvas.present();
        #[cfg(test)]
        self.presented.push((width, height));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "run alone with SDL_VIDEODRIVER=dummy"]
    fn graphics_modes_sdl() {
        use sdl2::video::FullscreenType;
        assert_eq!(std::env::var("SDL_VIDEODRIVER").unwrap(), "dummy");
        let mut win = Window::open(2).unwrap();
        for fullscreen in [false, true, false] {
            win.fullscreen(fullscreen).unwrap();
            assert_eq!(
                win.canvas.window().fullscreen_state() != FullscreenType::Off,
                fullscreen
            );
            for (w, h, wide) in [(640, 480, false), (960, 720, false), (1280, 720, true)] {
                for (lines,crt) in [(true,false),(false,false),(false,true),(true,true)] {
                    win.scanlines = lines;
                    win.crt = crt;
                    win.present_format(w, h, &vec![255; w * h * 3], wide)
                        .unwrap();
                    let rgb = win
                        .canvas
                        .read_pixels(None, sdl2::pixels::PixelFormatEnum::RGB24)
                        .unwrap();
                    let center = rgb.len() / 2;
                    let slice = &rgb[center..center + rgb.len() / 4];
                    assert_eq!(slice.iter().any(|&v| v > 160 && v < 250), lines || crt);
                }
            }
        }
    }

    #[test]
    fn dac_conversion_matches_dosbox() {
        assert_eq!(Vga::dac_to_rgb8(0), 0);
        assert_eq!(Vga::dac_to_rgb8(63), 255);
        assert_eq!(Vga::dac_to_rgb8(32), 130);
    }

    #[test]
    fn rgb_buffer_has_visible_size() {
        let mut vga = Vga::new();
        assert_eq!(vga.to_rgb24().len(), 320 * 200 * 3);
        vga.set_mode(Mode::ModeX);
        assert_eq!(vga.to_rgb24().len(), 320 * 240 * 3);
    }
}

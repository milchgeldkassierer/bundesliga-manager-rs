//! Direct bridge to BMP 2.0's real CPU Pixel-HD 2.0 renderer (`crates/bmp/src/hd/pixel2`)
//! so the Scene Editor displays the exact same 728×384 Pixel-HD preview as `Spielszenen-Debug`
//! and the live game!

pub(crate) use tiny_skia as sk;

#[allow(dead_code, unused_imports, clippy::all)]
#[path = "../../../crates/bmp/src/hd/pixel2/mod.rs"]
pub(crate) mod pixel2;

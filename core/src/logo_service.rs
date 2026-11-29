//! Business logos.
//!
//! A logo is stored inside the template as a base64 PNG, so templates stay
//! self-contained: exporting, duplicating or snapshotting an invoice carries
//! the logo along. Pictures are shrunk and flattened on white when they're
//! added, which keeps templates small and lets the PDF embed plain RGB pixels.

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage, imageops::FilterType};
use std::io::Cursor;

use crate::error::{CoreError, Result, invalid};

/// Longest side, in pixels, of a stored logo.
pub const MAX_SIDE: u32 = 480;
/// Largest picture file accepted.
pub const MAX_FILE_BYTES: usize = 8 << 20;

/// Decoded logo pixels (8-bit RGB, row by row).
pub struct LogoPixels {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Turns a PNG or JPEG file into the string stored in a template.
pub fn from_file_bytes(bytes: &[u8]) -> Result<String> {
    if bytes.len() > MAX_FILE_BYTES {
        return invalid("That picture is too large. Choose one under 8 MB.");
    }
    let img = image::load_from_memory(bytes)
        .map_err(|_| CoreError::Validation("That file isn't a PNG or JPEG picture.".into()))?;
    let img = if img.width().max(img.height()) > MAX_SIDE {
        img.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
    } else {
        img
    };
    let flat = flatten(&img);
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(flat)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| CoreError::Validation(format!("Couldn't process the picture: {e}")))?;
    Ok(STANDARD.encode(png))
}

/// Draws transparent pixels over white.
fn flatten(img: &DynamicImage) -> RgbaImage {
    let src = img.to_rgba8();
    let mut out = RgbaImage::from_pixel(src.width(), src.height(), Rgba([255, 255, 255, 255]));
    for (x, y, p) in src.enumerate_pixels() {
        let a = p[3] as u32;
        let blend = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        out.put_pixel(x, y, Rgba([blend(p[0]), blend(p[1]), blend(p[2]), 255]));
    }
    out
}

/// Decodes a stored logo; `None` if there is none or it is damaged.
pub fn decode(stored: &str) -> Option<LogoPixels> {
    if stored.trim().is_empty() {
        return None;
    }
    let png = STANDARD.decode(stored.trim()).ok()?;
    let img = image::load_from_memory_with_format(&png, ImageFormat::Png)
        .ok()?
        .to_rgb8();
    Some(LogoPixels {
        width: img.width(),
        height: img.height(),
        rgb: img.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png(w: u32, h: u32) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, Rgba([200, 30, 30, 128]));
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn shrinks_and_flattens() {
        let stored = from_file_bytes(&sample_png(960, 480)).unwrap();
        let px = decode(&stored).unwrap();
        assert_eq!((px.width, px.height), (480, 240));
        // Half-transparent red over white is a light red, not the raw colour.
        assert!(px.rgb[1] > 100);
    }

    #[test]
    fn rejects_non_images() {
        assert!(from_file_bytes(b"hello").is_err());
        assert!(decode("").is_none());
        assert!(decode("!!!").is_none());
    }
}

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage, imageops::FilterType};
use std::io::Cursor;

use crate::dto::LogoPixels;
use crate::libraries::{CoreError, Result};

pub struct LogoImage;

impl LogoImage {
    pub const MAX_SIDE: u32 = 480;
    pub const MAX_FILE_BYTES: usize = 8 << 20;

    pub fn from_file_bytes(bytes: &[u8]) -> Result<String> {
        if bytes.len() > Self::MAX_FILE_BYTES {
            return CoreError::invalid("That picture is too large. Choose one under 8 MB.");
        }
        let img = image::load_from_memory(bytes)
            .map_err(|_| CoreError::Validation("That file isn't a PNG or JPEG picture.".into()))?;
        let img = if img.width().max(img.height()) > Self::MAX_SIDE {
            img.resize(Self::MAX_SIDE, Self::MAX_SIDE, FilterType::Lanczos3)
        } else {
            img
        };
        let flat = Self::flatten(&img);
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(flat)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .map_err(|e| CoreError::Validation(format!("Couldn't process the picture: {e}")))?;
        Ok(STANDARD.encode(png))
    }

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
}

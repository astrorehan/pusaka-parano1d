//! QR import and export. The decoder receives image bytes, never a URL.
use crate::{Error, Result};
use image::{
    imageops::{resize, FilterType},
    GrayImage, ImageFormat, ImageReader, Limits, Luma,
};
use qrcode::{EcLevel, QrCode};
use std::io::Cursor;
use zeroize::Zeroizing;

pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

pub(crate) fn encode(text: &str) -> Result<Zeroizing<Vec<u8>>> {
    let qr = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)
        .map_err(|_| Error::Image)?;
    let pixels = qr
        .render::<Luma<u8>>()
        .quiet_zone(true)
        .module_dimensions(8, 8)
        .build();
    let mut bytes = Zeroizing::new(Vec::new());
    pixels
        .write_to(&mut Cursor::new(&mut *bytes), ImageFormat::Png)
        .map_err(|_| Error::Image)?;
    Ok(bytes)
}

pub fn scan(bytes: &[u8]) -> Result<Zeroizing<String>> {
    let text = decode(bytes)?;
    if !text.starts_with("PUSAKA1.") || text.len() > 640 {
        return Err(Error::Card);
    }
    Ok(text)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Zeroizing<String>> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err(Error::Image);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error::Image)?;
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err(Error::Image);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(5000);
    limits.max_image_height = Some(5000);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| Error::Image)?;
    if image.width().min(image.height()) < 64 {
        return Err(Error::Image);
    }
    let pixels = if image.width().max(image.height()) > 1600 {
        image.thumbnail(1600, 1600).into_luma8()
    } else {
        image.into_luma8()
    };
    if let Some(text) = try_decode(pixels.clone())? {
        return Ok(text);
    }
    // The camera can put module boundaries between pixels. A new sample
    // grid can recover a card that failed detector alignment at its native
    // size. Always resample the original, keeping its aspect ratio.
    let (w, h) = pixels.dimensions();
    for width in [768, 1024] {
        let height = h * width / w;
        if width == w || !(64..=1600).contains(&height) {
            continue;
        }
        if let Some(text) = try_decode(resize(&pixels, width, height, FilterType::Triangle))? {
            return Ok(text);
        }
    }
    Err(Error::Image)
}

fn try_decode(pixels: GrayImage) -> Result<Option<Zeroizing<String>>> {
    let (width, height) = pixels.dimensions();
    let Ok(codes) = rxing::helpers::detect_multiple_in_luma(pixels.into_raw(), width, height)
    else {
        return Ok(None);
    };
    match codes.as_slice() {
        [] => Ok(None),
        [code] => Ok(Some(Zeroizing::new(code.getText().to_owned()))),
        _ => Err(Error::Image),
    }
}

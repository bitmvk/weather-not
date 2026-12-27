use crate::net::Error;
use image_webp::{DecodingError, WebPDecoder};
use rune::Pixels;
use std::io::Cursor;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub bytes: Vec<u8>,
}

impl Picture {
    pub fn into_rgba(self) -> Vec<u8> {
        match self.channels {
            4 => self.bytes,
            _ => self.bytes.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, u8::MAX]).collect(),
        }
    }

    pub fn into_pixels(self) -> Pixels {
        Pixels::from_rgba(self.width as u32, self.height as u32, self.into_rgba())
    }
}

pub fn unpack(file: &[u8]) -> Result<Picture, Error> {
    let bad = |error: DecodingError| Error::Bad(error.to_string());
    let mut decoder = WebPDecoder::new(Cursor::new(file)).map_err(bad)?;
    let (width, height) = decoder.dimensions();
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let size = decoder.output_buffer_size().ok_or_else(|| Error::Bad("The picture is too large".into()))?;
    let mut bytes = vec![0; size];
    decoder.read_image(&mut bytes).map_err(bad)?;
    Ok(Picture { width: width as usize, height: height as usize, channels, bytes })
}

pub fn pack_gray(width: usize, height: usize, pixels: &[u8]) -> std::sync::Arc<[u8]> {
    let mut file = Vec::new();
    let encoder = image_webp::WebPEncoder::new(&mut file);
    encoder.encode(pixels, width as u32, height as u32, image_webp::ColorType::L8).expect("a small picture");
    file.into()
}

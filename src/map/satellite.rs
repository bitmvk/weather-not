//! Clouds as satellites see them: NOAA's mosaic of the world's weather satellites in infrared,
//! once an hour. High clouds are cold and come out white.

use super::Field;
use crate::net::{self, Error};
use crate::weather::HOUR;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

const SERVER: &str = "https://nowcoast.noaa.gov/geoserver/satellite/wms";
const WIDTH: usize = 2880;
const HEIGHT: usize = 1440;

/// The newest hour that is surely out. Each takes about 40 minutes.
pub fn newest(now: i64) -> i64 {
    (now - HOUR).div_euclid(HOUR) * HOUR
}

pub fn fetch(time: i64) -> Result<Field, Error> {
    let time = jiff::Timestamp::from_second(time).unwrap_or_default().strftime("%Y-%m-%dT%H:%M:%S.000Z");
    let url = format!(
        "{SERVER}?service=WMS&version=1.1.1&request=GetMap&layers=global_longwave_imagery_mosaic&styles=\
         &srs=EPSG:4326&bbox=-180,-90,180,90&width={WIDTH}&height={HEIGHT}&format=image/jpeg&time={time}"
    );
    decode(&net::file(&url, None)?)
}

fn decode(file: &[u8]) -> Result<Field, Error> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    // For a time it does not have, the server answers with a note instead of a picture.
    let pixels = decoder.decode().map_err(|_| Error::NotCovered)?;
    if decoder.dimensions() != Some((WIDTH, HEIGHT)) || pixels.len() != WIDTH * HEIGHT {
        return Err(Error::Bad("The picture has the wrong size".into()));
    }
    let step = 360.0 / WIDTH as f32;
    let cover = |v: u8| match v {
        // Pure white is where no satellite looks, near the poles.
        250.. => 0,
        // Warm ground is dark, and low clouds are hardly lighter.
        v => (((f32::from(v) - 96.0) / 114.0).clamp(0.0, 1.0) * 255.0) as u8,
    };
    let plane = pixels.into_iter().map(cover).collect();
    Ok(Field {
        width: WIDTH,
        height: HEIGHT,
        west: -180.0 + step / 2.0,
        north: 90.0 - step / 2.0,
        step,
        planes: vec![plane],
    })
}

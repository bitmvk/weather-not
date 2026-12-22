//! GFS, the global forecast of the US weather service (NOAA). It is free for any use and comes
//! without a key. Files hold hundreds of layers for one time, and an index beside each says which
//! bytes hold which layer.

use super::{Field, HEAT, Layer, STEP, WIND, rain_part};
use crate::net::{self, Error};
use crate::weather::HOUR;
use grib::{Grib2SubmessageDecoder, LatLons};

const SERVER: &str = "https://noaa-gfs-bdp-pds.s3.amazonaws.com";
/// Between two forecasts, and how long one takes until its first files are out.
const RUN: i64 = 6 * HOUR;
const DELAY: i64 = 7 * HOUR / 2;

/// Downloads a layer for a time from the newest forecast that has it.
pub fn fetch(layer: Layer, time: i64, now: i64) -> Result<Field, Error> {
    // Clouds and wind have few details, and half the resolution is a third of the download. That
    // comes every third hour only.
    let (grid, time) = match layer {
        Layer::Rain | Layer::Temperature => ("0p25", time),
        Layer::Clouds | Layer::Wind => ("0p50", (time + STEP / 2).div_euclid(STEP) * STEP),
    };
    let newest = (now - DELAY).div_euclid(RUN) * RUN;
    let mut answer = Err(Error::NotCovered);
    for run in (0..4).map(|back| newest - back * RUN) {
        answer = fetch_from(layer, grid, run, (time - run) / HOUR);
        if !matches!(answer, Err(Error::NotCovered)) {
            break;
        }
    }
    answer
}

fn fetch_from(layer: Layer, grid: &str, run: i64, hours: i64) -> Result<Field, Error> {
    let start = jiff::Timestamp::from_second(run).unwrap_or_default().to_zoned(jiff::tz::TimeZone::UTC);
    let (day, hour) = (start.strftime("%Y%m%d"), start.strftime("%H"));
    let url = format!("{SERVER}/gfs.{day}/{hour}/atmos/gfs.t{hour}z.pgrb2.{grid}.f{hours:03}");
    let index = net::file(&format!("{url}.idx"), None)?;
    let index = String::from_utf8_lossy(&index);
    let names: &[[&str; 2]] = match layer {
        Layer::Rain => &[["PRATE", "surface"]],
        // The heat that leaves for space, which is what satellites see clouds by. The cover in
        // percent is close to all or nothing, and looks nothing like their pictures.
        Layer::Clouds => &[["ULWRF", "top of atmosphere"]],
        Layer::Temperature => &[["TMP", "2 m above ground"]],
        Layer::Wind => &[["UGRD", "10 m above ground"], ["VGRD", "10 m above ground"]],
    };
    let mut fields = names.iter().map(|&name| {
        let range = find(&index, name, hours).ok_or(Error::NotCovered)?;
        decode(net::file(&url, Some(range))?, |value| scale(layer, value))
    });
    let mut field = fields.next().expect("every layer has a name")?;
    for other in fields {
        field.planes.extend(other?.planes);
    }
    Ok(field)
}

/// The first and last byte of a layer, from lines such as
/// `596:423233545:d=2026122206:PRATE:surface:12 hour fcst:`. Heat only comes as the average since
/// the last sixth hour.
fn find(index: &str, [name, level]: [&str; 2], hours: i64) -> Option<(u64, u64)> {
    let when = match name {
        "ULWRF" => format!("{}-{hours} hour ave fcst", (hours - 1) / 6 * 6),
        _ => format!("{hours} hour fcst"),
    };
    let start = |line: &str| line.split(':').nth(1)?.parse::<u64>().ok();
    let mut lines = index.lines();
    let line = lines.find(|line| line.split(':').skip(3).take(3).eq([name, level, &when]))?;
    // The last layer has no next one, but none of these is last.
    Some((start(line)?, start(lines.next()?)? - 1))
}

/// Where a value in the file's units is on the layer's scale, from 0 to 1.
fn scale(layer: Layer, value: f32) -> f32 {
    match layer {
        // From mm a second.
        Layer::Rain => rain_part(value * 3600.0),
        // From watts a square metre, matched to the satellites' pictures of the same hours.
        Layer::Clouds => (255.0 - value) / 140.0,
        Layer::Temperature => (value - 273.15 - HEAT[0]) / (HEAT[1] - HEAT[0]),
        Layer::Wind => 0.5 + value / (2.0 * WIND),
    }
}

fn decode(file: Vec<u8>, scale: impl Fn(f32) -> f32) -> Result<Field, Error> {
    let bad = |error: grib::GribError| Error::Bad(error.to_string());
    let file = grib::from_bytes(file).map_err(bad)?;
    let (_, message) = file.iter().next().ok_or_else(|| Error::Bad("The file is empty".into()))?;
    let (width, height) = message.grid_shape().map_err(bad)?;
    let first = message.latlons().map_err(bad)?.next();
    let decoder = Grib2SubmessageDecoder::from(message).map_err(bad)?;
    let values = decoder.dispatch().map_err(bad)?;
    let plane: Vec<u8> = values.map(|value| (scale(value).clamp(0.0, 1.0) * 255.0).round() as u8).collect();
    // Anything else would end up in the wrong place on the map.
    if first != Some((90.0, 0.0)) || width != 2 * (height - 1) || plane.len() != width * height {
        return Err(Error::Bad("The forecast has a new shape".into()));
    }
    Ok(Field { width, height, west: 0.0, north: 90.0, step: 360.0 / width as f32, planes: vec![plane] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_layer_in_the_index() {
        let index = "595:100:d=2026122206:CPOFP:surface:12 hour fcst:\n\
            596:200:d=2026122206:PRATE:surface:12 hour fcst:\n\
            597:350:d=2026122206:PRATE:surface:6-12 hour ave fcst:\n";
        assert_eq!(find(index, ["PRATE", "surface"], 12), Some((200, 349)));
        assert_eq!(find(index, ["PRATE", "surface"], 15), None);
        let index = "1:10:d=2026122206:ULWRF:top of atmosphere:6-12 hour ave fcst:\n2:30:d=2026122206:X:y:z:\n";
        assert_eq!(find(index, ["ULWRF", "top of atmosphere"], 12), Some((10, 29)));
        assert_eq!(find(index, ["TMP", "2 m above ground"], 12), None);
    }
}

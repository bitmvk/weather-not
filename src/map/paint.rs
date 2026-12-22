//! Paints the map: land and sea, a layer of weather, and the lines over both, as one picture.

use super::land::{self, Land};
use super::{Field, HEAT, Layer, WIND, rain_part};
use crate::ui::palette::{Rgb, heat, rgb};
use std::f64::consts::PI;
use tiny_skia::{FillRule, LineCap, Mask, PathBuilder, Stroke, Transform};

pub const SEA: Rgb = rgb(0x17263A);
const LAND: Rgb = rgb(0x2C4058);
const LINE: Rgb = rgb(0xBED7F0);

/// Where a longitude and latitude are in the world: from 0 to 1 to the east, and from 0 to 1 to
/// the south. This is the Mercator projection, as on every other map on a phone.
pub fn world(lon: f64, lat: f64) -> [f64; 2] {
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    [lon / 360.0 + 0.5, 0.5 - lat.tan().asinh() / (2.0 * PI)]
}

/// The longitude and latitude of a point in the world.
fn degrees([x, y]: [f64; 2]) -> [f32; 2] {
    let lat = ((0.5 - y) * 2.0 * PI).sinh().atan().to_degrees();
    [((x - 0.5) * 360.0) as f32, lat as f32]
}

/// What part of the world is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub center: [f64; 2],
    /// How many points wide the whole world is.
    pub zoom: f64,
}

/// A picture to paint: a view, its size in points, and how many pixels a point gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub view: View,
    pub size: [f32; 2],
    pub scale: f32,
}

impl Canvas {
    pub fn pixels(&self) -> [u32; 2] {
        self.size.map(|v| (v * self.scale).round() as u32)
    }

    /// The edges in the world: left, top, right and bottom.
    pub fn reach(&self) -> [f64; 4] {
        let [w, h] = self.size.map(|v| f64::from(v) / 2.0 / self.view.zoom);
        let [x, y] = self.view.center;
        [x - w, y - h, x + w, y + h]
    }

    /// The pixel of a point in the world.
    pub fn pixel(&self, at: [f64; 2]) -> [f32; 2] {
        std::array::from_fn(|i| {
            let points = (at[i] - self.view.center[i]) * self.view.zoom + f64::from(self.size[i]) / 2.0;
            points as f32 * self.scale
        })
    }

    /// The longitude and latitude of a pixel.
    fn degrees(&self, x: f32, y: f32) -> [f32; 2] {
        let from_middle = |i: usize, v: f32| f64::from(v / self.scale - self.size[i] / 2.0) / self.view.zoom;
        degrees([self.view.center[0] + from_middle(0, x), self.view.center[1] + from_middle(1, y)])
    }
}

/// The colours of a layer over its scale from 0 to 1, and how much each covers.
fn ramp(layer: Layer) -> Vec<(f32, Rgb, f32)> {
    match layer {
        Layer::Rain => [
            (0.08, 0x78BEF0, 0.0),
            (0.2, 0x78BEF0, 0.35),
            (0.6, 0x6EC3F0, 0.68),
            (2.0, 0x78E1E1, 0.84),
            (5.0, 0xFFE282, 0.92),
            (12.0, 0xFF8C5A, 0.96),
            (30.0, 0xFF5A78, 0.98),
        ]
        .map(|(mm, color, cover)| (rain_part(mm), rgb(color), cover))
        .into(),
        Layer::Clouds => vec![(0.1, rgb(0xDDE7F2), 0.0), (0.55, rgb(0xDDE7F2), 0.42), (1.0, rgb(0xF4F8FC), 0.82)],
        Layer::Temperature => {
            let color = |t: f32| (heat_part(t), heat(t), 0.62);
            (-18..=46).step_by(2).map(|t| color(t as f32)).collect()
        }
        // In km/h.
        Layer::Wind => [
            (4.0, 0x5BA7D9, 0.0),
            (20.0, 0x5BA7D9, 0.35),
            (40.0, 0x6FD9C4, 0.55),
            (60.0, 0xFFE282, 0.68),
            (85.0, 0xFF9A62, 0.78),
            (120.0, 0xFF5A92, 0.86),
        ]
        .map(|(speed, color, cover)| (wind_part(speed), rgb(color), cover))
        .into(),
    }
}

/// A colour and how much it covers, in 256 steps over the layer's scale.
fn table(layer: Layer) -> Vec<[f32; 4]> {
    let stops = ramp(layer);
    let at = |t: f32| {
        let next = stops.partition_point(|stop| stop.0 <= t).clamp(1, stops.len() - 1);
        let ((a, from, low), (b, to, high)) = (stops[next - 1], stops[next]);
        let part = ((t - a) / (b - a)).clamp(0.0, 1.0);
        let [r, g, b] = from.mix(to, part).0.map(|v| v * 255.0);
        [r, g, b, low + (high - low) * part]
    };
    (0..256).map(|i| at(i as f32 / 255.0)).collect()
}

/// The colour of a part of the scale, as it looks over land.
pub fn legend(layer: Layer) -> impl Fn(f32) -> Rgb {
    let table = table(layer);
    move |part| {
        let [r, g, b, cover] = table[(part.clamp(0.0, 1.0) * 255.0) as usize];
        LAND.mix(Rgb([r, g, b].map(|v| v / 255.0)), cover)
    }
}

/// Where a temperature is on its scale.
pub fn heat_part(celsius: f32) -> f32 {
    (celsius - HEAT[0]) / (HEAT[1] - HEAT[0])
}

/// Where a wind speed in km/h is on its scale.
pub fn wind_part(kmh: f32) -> f32 {
    kmh / 3.6 / WIND
}

/// The temperature at a point in the world, or the speed of the wind in km/h.
pub fn number(layer: Layer, field: &Field, at: [f64; 2]) -> Option<f32> {
    let [lon, lat] = degrees(at);
    let (column, row) = (field.column(lon), field.row(lat));
    match layer {
        Layer::Temperature => Some(HEAT[0] + field.at(0, &column, &row) * (HEAT[1] - HEAT[0])),
        Layer::Wind => {
            let [east, north] = [0, 1].map(|plane| (field.at(plane, &column, &row) - 0.5) * 2.0);
            Some(east.hypot(north) * WIND * 3.6)
        }
        Layer::Rain | Layer::Clouds => None,
    }
}

/// The land under the weather. It only changes with the view, so it is kept between two times.
pub struct Ground {
    pub canvas: Canvas,
    land: Land,
}

impl Ground {
    pub fn new(canvas: Canvas) -> Ground {
        Ground { canvas, land: land::draw(&canvas) }
    }

    /// The finished picture, as red, green, blue and alpha.
    pub fn paint(&self, weather: Option<(Layer, &Field)>) -> Vec<u8> {
        let [width, height] = self.canvas.pixels().map(|v| v as usize);
        let weather = weather.map(|(layer, field)| Weather::new(&self.canvas, layer, field));
        let mut picture = vec![255; width * height * 4];
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
        let share = height.div_ceil(threads);
        std::thread::scope(|scope| {
            for (i, part) in picture.chunks_mut(share * width * 4).enumerate() {
                let weather = &weather;
                scope.spawn(move || {
                    for (row, line) in part.chunks_exact_mut(width * 4).enumerate() {
                        self.paint_row(i * share + row, line, weather.as_ref());
                    }
                });
            }
        });
        picture
    }

    fn paint_row(&self, y: usize, line: &mut [u8], weather: Option<&Weather>) {
        let width = line.len() / 4;
        let (ground, lines) = (&self.land.ground[y * width..], &self.land.lines[y * width..]);
        let [sea, land, ink] = [SEA, LAND, LINE].map(|color| color.0.map(|v| v * 255.0));
        let colors = weather.map(|weather| weather.row(y));
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let part = f32::from(ground[x]) / 255.0;
            let [r, g, b, cover] = weather.zip(colors.as_ref()).map_or([0.0; 4], |(w, row)| w.color(row, x));
            let trace = f32::from(lines[x]) / 255.0 * 0.42;
            let drops = weather.map_or(0.0, |w| w.streak(x, y));
            for (i, over) in [r, g, b].into_iter().enumerate() {
                let mut v = sea[i] + (land[i] - sea[i]) * part;
                v += (over - v) * cover;
                v += (ink[i] - v) * trace;
                v += (255.0 - v) * drops;
                pixel[i] = v as u8;
            }
        }
    }
}

/// How many pixels share one value of the field. In between, values are blended.
const COARSE: usize = 4;

/// A layer laid out on a canvas.
struct Weather {
    table: Vec<[f32; 4]>,
    /// Values on every fourth pixel, from 0 to 255.
    values: Vec<f32>,
    across: usize,
    /// Lines along the wind.
    streaks: Option<Mask>,
}

impl Weather {
    fn new(canvas: &Canvas, layer: Layer, field: &Field) -> Weather {
        let [width, height] = canvas.pixels().map(|v| v as usize);
        let (across, down) = (width / COARSE + 2, height / COARSE + 2);
        let columns: Vec<_> = (0..across).map(|x| field.column(canvas.degrees((x * COARSE) as f32, 0.0)[0])).collect();
        let mut values = Vec::with_capacity(across * down);
        for y in 0..down {
            let row = field.row(canvas.degrees(0.0, (y * COARSE) as f32)[1]);
            values.extend(columns.iter().map(|column| {
                let v = field.at(0, column, &row);
                if layer == Layer::Wind {
                    let north = field.at(1, column, &row);
                    (2.0 * (v - 0.5).hypot(north - 0.5)).min(1.0) * 255.0
                } else {
                    v * 255.0
                }
            }));
        }
        let streaks = (layer == Layer::Wind).then(|| streaks(canvas, field));
        Weather { table: table(layer), values, across, streaks }
    }

    /// The values along a row of pixels, still on every fourth only.
    fn row(&self, y: usize) -> Vec<f32> {
        let part = (y % COARSE) as f32 / COARSE as f32;
        let (above, below) = self.values[y / COARSE * self.across..].split_at(self.across);
        above.iter().zip(below).map(|(a, b)| a + (b - a) * part).collect()
    }

    fn color(&self, row: &[f32], x: usize) -> [f32; 4] {
        let part = (x % COARSE) as f32 / COARSE as f32;
        let (a, b) = (row[x / COARSE], row[x / COARSE + 1]);
        let value = (a + (b - a) * part).clamp(0.0, 255.0);
        let (low, part) = (value as usize, value.fract());
        let (a, b) = (self.table[low], self.table[(low + 1).min(255)]);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
    }

    fn streak(&self, x: usize, y: usize) -> f32 {
        self.streaks.as_ref().map_or(0.0, |mask| f32::from(mask.data()[y * mask.width() as usize + x]) / 255.0)
    }
}

/// Between two streaks, in points, before zooming in doubles them.
const APART: f64 = 15.0;

/// Short lines that follow the wind and get brighter towards where it blows. They stay with the
/// ground when the map moves.
fn streaks(canvas: &Canvas, field: &Field) -> Mask {
    const PARTS: usize = 6;
    let [width, height] = canvas.pixels();
    let zoom = canvas.view.zoom;
    let cell = 0.5_f64.powi((zoom / APART).log2().floor() as i32);
    let [left, top, right, bottom] = canvas.reach();
    let mut paths: [PathBuilder; PARTS] = std::array::from_fn(|_| PathBuilder::new());
    for j in (top / cell).floor() as i64 - 1..=(bottom / cell).ceil() as i64 {
        for i in (left / cell).floor() as i64 - 1..=(right / cell).ceil() as i64 {
            // Not on a grid that shows. The same place always gets the same shift.
            let shift = |salt: i64| {
                let n = (i * 7919 + j * 104_729 + salt).wrapping_mul(0x5851_F42D_4C95_7F2D);
                ((n >> 40) & 0xFFFF) as f64 / 65536.0
            };
            let at = [(i as f64 + shift(1)) * cell, (j as f64 + shift(2)) * cell];
            let mut at = canvas.pixel(at);
            for path in &mut paths {
                let [lon, lat] = canvas.degrees(at[0], at[1]);
                let (column, row) = (field.column(lon), field.row(lat));
                let [east, north] = [0, 1].map(|plane| (field.at(plane, &column, &row) - 0.5) * 2.0 * WIND);
                // Strong wind draws longer lines, though never very long ones.
                let speed = east.hypot(north);
                let step = canvas.scale * 32.0 * (speed / (speed + 9.0)) / PARTS as f32 / speed.max(0.1);
                let next = [at[0] + east * step, at[1] - north * step];
                path.move_to(at[0], at[1]);
                path.line_to(next[0], next[1]);
                at = next;
            }
        }
    }
    let mask = || Mask::new(width, height).expect("a map has a size");
    let mut sum = mask();
    for (i, path) in paths.into_iter().enumerate() {
        let part = (i + 1) as f32 / PARTS as f32;
        let stroke = Stroke { width: canvas.scale * (0.7 + 0.8 * part), line_cap: LineCap::Round, ..Stroke::default() };
        let mut layer = mask();
        if let Some(outline) = path.finish().and_then(|path| path.stroke(&stroke, 1.0)) {
            layer.fill_path(&outline, FillRule::Winding, true, Transform::identity());
        }
        for (sum, &v) in sum.data_mut().iter_mut().zip(layer.data()) {
            *sum = (*sum).max((f32::from(v) * part * 0.62) as u8);
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_and_degrees_agree() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let canvas = Canvas { view, size: [540.0, 1040.0], scale: 2.0 };
        for [lon, lat] in [[-4.25, 55.86], [-12.0, 48.0], [3.5, 63.0]] {
            let [x, y] = canvas.pixel(world(lon, lat));
            let [a, b] = canvas.degrees(x, y);
            assert!((f64::from(a) - lon).abs() < 0.001 && (f64::from(b) - lat).abs() < 0.001, "{lon} {lat}: {a} {b}");
        }
        assert_eq!(canvas.pixels(), [1080, 2080]);
    }

    #[test]
    fn paints_land_sea_and_weather() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let ground = Ground::new(Canvas { view, size: [360.0, 400.0], scale: 1.0 });
        let at = |picture: &[u8], lon: f64, lat: f64| {
            let [x, y] = ground.canvas.pixel(world(lon, lat)).map(|v| v as usize);
            [0, 1, 2].map(|i| picture[(y * 360 + x) * 4 + i])
        };
        let near = |a: [u8; 3], b: Rgb| (0..3).all(|i| (f32::from(a[i]) - b.0[i] * 255.0).abs() < 2.0);
        let plain = ground.paint(None);
        assert!(near(at(&plain, -3.9, 57.0), LAND) && near(at(&plain, -10.0, 56.0), SEA));
        // Loch Ness is no wider than a pixel or two, but Lough Neagh is water.
        assert!(near(at(&plain, -6.42, 54.6), SEA));
        // The same downpour everywhere.
        let wet = Field { width: 4, height: 3, west: 0.0, north: 90.0, step: 90.0, planes: vec![vec![255; 12]] };
        assert!(near(at(&ground.paint(Some((Layer::Rain, &wet))), -10.0, 56.0), SEA.mix(rgb(0xFF5A78), 0.98)));
    }

    #[test]
    fn reads_numbers() {
        let field =
            |values: Vec<Vec<u8>>| Field { width: 4, height: 3, west: 0.0, north: 90.0, step: 90.0, planes: values };
        let mild = field(vec![vec![(heat_part(12.0) * 255.0).round() as u8; 12]]);
        assert!((number(Layer::Temperature, &mild, [0.3, 0.4]).unwrap() - 12.0).abs() < 0.5);
        let windy = field(vec![vec![255; 12], vec![128; 12]]);
        assert!((number(Layer::Wind, &windy, [0.3, 0.4]).unwrap() - 216.0).abs() < 2.0);
        assert_eq!(number(Layer::Rain, &mild, [0.3, 0.4]), None);
    }
}

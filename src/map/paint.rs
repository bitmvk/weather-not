//! Paints the map: land and sea, a layer of weather, and the lines over both, as one picture.

use super::land::{self, Town};
use super::tiles::{self, Tile, TileId};
use super::{HEAT, Layer, Moment, Style, WIND, rain_part, street};
use crate::ui::palette::{Rgb, heat, rgb};
use std::f64::consts::PI;
use std::sync::Arc;
use tiny_skia::{FillRule, IntSize, LineCap, Mask, PathBuilder, Pixmap, Stroke, Transform};

const SEA: Rgb = rgb(0x17263A);
const LAND: Rgb = rgb(0x2C4058);

/// What is around the world, above the north pole and below the south pole.
pub fn space(style: Style) -> Rgb {
    match style {
        Style::Night => rgb(0x0E1826),
        Style::Street => rgb(0xD5DEE6),
        Style::Satellite => rgb(0x080C14),
    }
}

/// Coasts and borders over the weather, how strong they are, and lines along the wind.
fn inks(style: Style) -> (Rgb, f32, Rgb) {
    match style {
        Style::Night => (rgb(0xBED7F0), 0.42, rgb(0xFFFFFF)),
        Style::Street => (rgb(0x5D6B80), 0.6, rgb(0x24344A)),
        Style::Satellite => (rgb(0xFFFFFF), 0.5, rgb(0xFFFFFF)),
    }
}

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

/// The point in the world of a position on a tile, from 0 to 1.
pub fn world_of_tile(id: TileId, at: [f32; 2]) -> [f64; 2] {
    let (corner, size) = id.place();
    std::array::from_fn(|i| corner[i] + f64::from(at[i]) * size)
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

    /// The edges as degrees: west, north, east and south. They may go past the date line.
    pub fn degrees_around(&self) -> [f64; 4] {
        let [left, top, right, bottom] = self.reach();
        let ([west, north], [east, south]) = (degrees([left, top]), degrees([right, bottom]));
        [west, north, east, south].map(f64::from)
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
fn ramp(layer: Layer, style: Style) -> Vec<(f32, Rgb, f32)> {
    match layer {
        // Pale blue is lost on pale land.
        Layer::Rain if style.is_light() => [
            (0.08, 0x4B9FE8, 0.0),
            (0.2, 0x4B9FE8, 0.35),
            (0.6, 0x2F86DC, 0.6),
            (2.0, 0x1FA3A8, 0.72),
            (5.0, 0xF2B632, 0.82),
            (12.0, 0xF0703A, 0.86),
            (30.0, 0xE23660, 0.9),
        ]
        .map(|(mm, color, cover)| (rain_part(mm), rgb(color), cover))
        .into(),
        // Nor do white clouds show there.
        Layer::Clouds if style.is_light() => {
            vec![(0.1, rgb(0x8391A6), 0.0), (0.55, rgb(0x8391A6), 0.4), (1.0, rgb(0x67758C), 0.74)]
        }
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
fn table(layer: Layer, style: Style) -> Vec<[f32; 4]> {
    let stops = ramp(layer, style);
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
pub fn legend(layer: Layer, style: Style) -> impl Fn(f32) -> Rgb {
    let (table, land) = (table(layer, style), if style.is_light() { street::LAND } else { LAND });
    move |part| {
        let [r, g, b, cover] = table[(part.clamp(0.0, 1.0) * 255.0) as usize];
        land.mix(Rgb([r, g, b].map(|v| v / 255.0)), cover)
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
pub fn number(layer: Layer, weather: &Moment, at: [f64; 2]) -> Option<f32> {
    let [lon, lat] = degrees(at);
    match layer {
        Layer::Temperature => Some(HEAT[0] + weather.at::<1>(lon, lat)[0] * (HEAT[1] - HEAT[0])),
        Layer::Wind => {
            let [east, north] = weather.at::<2>(lon, lat).map(|v| (v - 0.5) * 2.0);
            Some(east.hypot(north) * WIND * 3.6)
        }
        Layer::Rain | Layer::Clouds => None,
    }
}

/// What is under the weather and the lines over it. It only changes with the view, so it is kept
/// between two times.
pub struct Ground {
    pub canvas: Canvas,
    pub style: Style,
    /// How many tiles went into it.
    pub tiles: usize,
    /// The towns there are to name, if the tiles know better than the list in the app.
    pub towns: Option<Vec<Town>>,
    /// Red, green, blue and alpha.
    base: Vec<u8>,
    lines: Vec<u8>,
}

impl Ground {
    pub fn new(canvas: Canvas, style: Style, tiles: &[(TileId, Arc<Tile>)]) -> Ground {
        let land = land::draw(&canvas);
        let (from, to) = match style {
            Style::Night | Style::Satellite => (SEA, LAND),
            Style::Street => (street::WATER, street::LAND),
        };
        let blend = |&part: &u8| {
            let Rgb(color) = from.mix(to, f32::from(part) / 255.0);
            let [r, g, b] = color.map(|v| (v * 255.0) as u8);
            [r, g, b, 255]
        };
        let mut ground = Ground {
            canvas,
            style,
            tiles: tiles.len(),
            towns: None,
            base: land.ground.iter().flat_map(blend).collect(),
            lines: land.lines,
        };
        match style {
            Style::Night => {}
            Style::Street => ground.draw_streets(tiles),
            Style::Satellite => {
                tiles.iter().for_each(|(id, tile)| ground.draw_photo(*id, tile));
                // The built-in coasts are too rough to match a photo from close by.
                if canvas.view.zoom > Style::Night.deepest() {
                    ground.lines.fill(0);
                }
            }
        }
        ground
    }

    fn draw_streets(&mut self, tiles: &[(TileId, Arc<Tile>)]) {
        let streets: Vec<_> = tiles
            .iter()
            .filter_map(|(id, tile)| if let Tile::Street(tile) = &**tile { Some((*id, tile)) } else { None })
            .collect();
        let [width, height] = self.canvas.pixels();
        let picture =
            IntSize::from_wh(width, height).and_then(|size| Pixmap::from_vec(std::mem::take(&mut self.base), size));
        let mut picture = picture.expect("a map has a size");
        street::draw(&mut picture, &self.canvas, &streets);
        self.base = picture.take();
        if !streets.is_empty() {
            let mut towns: Vec<Town> = streets.iter().flat_map(|(id, tile)| tile.towns(*id)).collect();
            towns.sort_by_key(|town| town.rank);
            self.towns = Some(towns);
            if self.canvas.view.zoom > Style::Night.deepest() {
                self.lines.fill(0);
            }
        }
    }

    /// Lays a photo over its part of the picture.
    fn draw_photo(&mut self, id: TileId, tile: &Tile) {
        let Tile::Photo(photo) = tile else { return };
        let [width, height] = self.canvas.pixels().map(|v| v as i32);
        let ([left, top], size) = id.place();
        let side = tiles::SIDE;
        for turn in [-1.0, 0.0, 1.0] {
            let [x0, y0] = self.canvas.pixel([left + turn, top]);
            let [x1, y1] = self.canvas.pixel([left + turn + size, top + size]);
            let (columns, rows) = (
                (x0.round() as i32).clamp(0, width)..(x1.round() as i32).clamp(0, width),
                (y0.round() as i32).clamp(0, height)..(y1.round() as i32).clamp(0, height),
            );
            // The pixel before, and how much the one after it counts.
            let find = |v: i32, from: f32, to: f32| {
                let at = ((v as f32 + 0.5 - from) / (to - from) * side as f32 - 0.5).clamp(0.0, side as f32 - 1.0);
                (at as usize, (at.fract() * 256.0) as u32)
            };
            let across: Vec<_> = columns.clone().map(|x| find(x, x0, x1)).collect();
            for y in rows {
                let (row, down) = find(y, y0, y1);
                let below = (row + 1).min(side - 1);
                let line = &mut self.base[((y * width + columns.start) * 4) as usize..];
                for (pixel, &(x, part)) in line.as_chunks_mut::<4>().0.iter_mut().zip(&across) {
                    let next = (x + 1).min(side - 1);
                    for (i, v) in pixel.iter_mut().take(3).enumerate() {
                        let at = |x: usize, y: usize| u32::from(photo[(y * side + x) * 3 + i]);
                        let mix = |y: usize| at(x, y) * (256 - part) + at(next, y) * part;
                        *v = ((mix(row) * (256 - down) + mix(below) * down) >> 16) as u8;
                    }
                }
            }
        }
    }

    /// The finished picture, as red, green, blue and alpha.
    pub fn paint(&self, weather: Option<(Layer, &Moment)>) -> Vec<u8> {
        let [width, height] = self.canvas.pixels().map(|v| v as usize);
        let weather = weather.map(|(layer, moment)| Weather::new(&self.canvas, layer, self.style, moment));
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
        let (down, view) = (y as f32 / self.canvas.scale - self.canvas.size[1] / 2.0, self.canvas.view);
        if !(0.0..1.0).contains(&(view.center[1] + f64::from(down) / view.zoom)) {
            let Rgb(color) = space(self.style);
            let [r, g, b] = color.map(|v| (v * 255.0) as u8);
            line.as_chunks_mut::<4>().0.fill([r, g, b, 255]);
            return;
        }
        let (base, lines) = (self.base[y * width * 4..].as_chunks::<4>().0, &self.lines[y * width..]);
        let (ink, strength, streak) = inks(self.style);
        let [ink, streak] = [ink, streak].map(|color| color.0.map(|v| v * 255.0));
        let colors = weather.map(|weather| weather.row(y));
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let [r, g, b, cover] = weather.zip(colors.as_ref()).map_or([0.0; 4], |(w, row)| w.color(row, x));
            let trace = f32::from(lines[x]) / 255.0 * strength;
            let blown = weather.map_or(0.0, |w| w.streak(x, y));
            for (i, over) in [r, g, b].into_iter().enumerate() {
                let mut v = f32::from(base[x][i]);
                v += (over - v) * cover;
                v += (ink[i] - v) * trace;
                v += (streak[i] - v) * blown;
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
    fn new(canvas: &Canvas, layer: Layer, style: Style, moment: &Moment) -> Weather {
        let [width, height] = canvas.pixels().map(|v| v as usize);
        let (across, down) = (width / COARSE + 2, height / COARSE + 2);
        let lons: Vec<f32> = (0..across).map(|x| canvas.degrees((x * COARSE) as f32, 0.0)[0]).collect();
        let lats: Vec<f32> = (0..down).map(|y| canvas.degrees(0.0, (y * COARSE) as f32)[1]).collect();
        let lay_out = |plane: usize| {
            let mut values = vec![0.0; across * down];
            for (field, weight) in &moment.0 {
                let columns: Vec<_> = lons.iter().map(|&lon| field.column(lon)).collect();
                for (line, &lat) in values.chunks_exact_mut(across).zip(&lats) {
                    let row = field.row(lat);
                    for (value, column) in line.iter_mut().zip(&columns) {
                        *value += field.at(plane, column, &row) * weight * 255.0;
                    }
                }
            }
            values
        };
        let mut values = lay_out(0);
        if layer == Layer::Wind {
            for (east, north) in values.iter_mut().zip(lay_out(1)) {
                *east = (2.0 * (*east - 127.5).hypot(north - 127.5)).min(255.0);
            }
        }
        let streaks = (layer == Layer::Wind).then(|| streaks(canvas, moment));
        Weather { table: table(layer, style), values, across, streaks }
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
fn streaks(canvas: &Canvas, moment: &Moment) -> Mask {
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
                let [east, north] = moment.at::<2>(lon, lat).map(|v| (v - 0.5) * 2.0 * WIND);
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
    use super::super::Field;
    use super::*;

    fn moment(planes: Vec<Vec<u8>>) -> Moment {
        let field = Field { width: 4, height: 3, west: 0.0, north: 90.0, step: 90.0, planes };
        Moment(vec![(Arc::new(field), 1.0)])
    }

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
        let ground = Ground::new(Canvas { view, size: [360.0, 400.0], scale: 1.0 }, Style::Night, &[]);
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
        let wet = moment(vec![vec![255; 12]]);
        assert!(near(at(&ground.paint(Some((Layer::Rain, &wet))), -10.0, 56.0), SEA.mix(rgb(0xFF5A78), 0.98)));
    }

    #[test]
    fn reads_numbers() {
        let mild = moment(vec![vec![(heat_part(12.0) * 255.0).round() as u8; 12]]);
        assert!((number(Layer::Temperature, &mild, [0.3, 0.4]).unwrap() - 12.0).abs() < 0.5);
        let windy = moment(vec![vec![255; 12], vec![128; 12]]);
        assert!((number(Layer::Wind, &windy, [0.3, 0.4]).unwrap() - 216.0).abs() < 2.0);
        assert_eq!(number(Layer::Rain, &mild, [0.3, 0.4]), None);
    }

    #[test]
    fn a_photo_lands_on_its_place() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let canvas = Canvas { view, size: [360.0, 400.0], scale: 1.0 };
        let red = Arc::new(Tile::Photo([200, 30, 20].repeat(tiles::SIDE * tiles::SIDE)));
        // The north-west quarter of the world, which ends at Greenwich.
        let id = TileId { style: Style::Satellite, z: 1, x: 0, y: 0 };
        let picture = Ground::new(canvas, Style::Satellite, &[(id, red)]).paint(None);
        let at = |lon: f64, lat: f64| {
            let [x, y] = canvas.pixel(world(lon, lat)).map(|v| v as usize);
            picture[(y * 360 + x) * 4]
        };
        assert!(at(-10.0, 56.0) >= 199 && at(1.5, 56.0) < 100, "{} {}", at(-10.0, 56.0), at(1.5, 56.0));
    }

    #[test]
    fn there_is_space_past_the_poles() {
        let canvas = Canvas { view: View { center: [0.5, 0.0], zoom: 360.0 }, size: [360.0, 400.0], scale: 1.0 };
        for style in Style::ALL {
            let picture = Ground::new(canvas, style, &[]).paint(None);
            let near = |y: usize| {
                let pixel = &picture[(y * 360 + 180) * 4..];
                (0..3).all(|i| (f32::from(pixel[i]) - space(style).0[i] * 255.0).abs() < 2.0)
            };
            assert!(near(20) && near(195) && !near(205), "{style:?}");
        }
    }
}

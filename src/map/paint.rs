//! Paints the map: land and sea, the weather with clouds and night over it, and coasts and borders,
//! as one picture.

use super::land::{self, Town};
use super::tiles::{self, Tile, TileId};
use super::{HEAT, Kind, Moment, Style, WIND, rain_part, street};
use crate::ui::palette::{Rgb, WHITE, heat, rgb};
use std::f64::consts::PI;
use std::sync::Arc;
use tiny_skia::{IntSize, Pixmap};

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

/// Coasts and borders over the weather, and how strong they are.
fn lines(style: Style) -> (Rgb, f32) {
    match style {
        Style::Night => (rgb(0xBED7F0), 0.42),
        Style::Street => (rgb(0x5D6B80), 0.6),
        Style::Satellite => (rgb(0xFFFFFF), 0.5),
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

/// The colours of a kind of weather over its scale from 0 to 1, and how much each covers.
fn ramp(kind: Kind, style: Style) -> Vec<(f32, Rgb, f32)> {
    match kind {
        // Pale blue is lost on pale land.
        Kind::Rain if style.is_light() => [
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
        Kind::Clouds if style.is_light() => {
            vec![(0.1, rgb(0x8391A6), 0.0), (0.55, rgb(0x8391A6), 0.4), (1.0, rgb(0x67758C), 0.74)]
        }
        Kind::Rain => [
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
        Kind::Clouds => vec![(0.1, rgb(0xDDE7F2), 0.0), (0.55, rgb(0xDDE7F2), 0.42), (1.0, rgb(0xF4F8FC), 0.82)],
        Kind::Temperature => {
            let color = |t: f32| (heat_part(t), heat(t), 0.62);
            (-18..=46).step_by(2).map(|t| color(t as f32)).collect()
        }
        // In km/h.
        Kind::Wind => [
            (4.0, 0x5BA7D9, 0.0),
            (20.0, 0x5BA7D9, 0.35),
            (40.0, 0x6FD9C4, 0.55),
            (60.0, 0xFFE282, 0.68),
            (85.0, 0xFF9A62, 0.78),
            (120.0, 0xFF5A92, 0.86),
        ]
        .map(|(speed, color, cover)| (wind_part(speed), rgb(color), cover))
        .into(),
        // Dry ground to wet.
        Kind::Humidity => [
            (0.2, 0x9C7B55, 0.62),
            (0.4, 0xAA9E70, 0.62),
            (0.6, 0x84AA8C, 0.62),
            (0.75, 0x4E9AA0, 0.64),
            (0.88, 0x3E78B0, 0.66),
            (1.0, 0x5454A8, 0.7),
        ]
        .map(|(part, color, cover)| (part, rgb(color), cover))
        .into(),
    }
}

/// A colour and how much it covers, in 256 steps over the scale.
fn table(kind: Kind, style: Style) -> Vec<[f32; 4]> {
    let stops = ramp(kind, style);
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
pub fn legend(kind: Kind, style: Style) -> impl Fn(f32) -> Rgb {
    let (table, land) = (table(kind, style), if style.is_light() { street::LAND } else { LAND });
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

/// The temperature at a point in the world, the speed of the wind in km/h, or the humidity in
/// percent.
pub fn number(kind: Kind, weather: &Moment, at: [f64; 2]) -> Option<f32> {
    let [lon, lat] = degrees(at);
    match kind {
        Kind::Temperature => Some(HEAT[0] + weather.at::<1>(lon, lat)[0] * (HEAT[1] - HEAT[0])),
        Kind::Wind => {
            let [east, north] = blow(weather, at);
            Some(east.hypot(north) * 3.6)
        }
        Kind::Humidity => Some(weather.at::<1>(lon, lat)[0] * 100.0),
        Kind::Rain | Kind::Clouds => None,
    }
}

/// Drops in the wind.
pub fn streak(style: Style) -> Rgb {
    if style.is_light() { rgb(0x24344A) } else { rgb(0xFFFFFF) }
}

/// The wind at a point in the world: to the east and to the north, in m/s.
pub fn blow(wind: &Moment, at: [f64; 2]) -> [f32; 2] {
    let [lon, lat] = degrees(at);
    wind.at::<2>(lon, lat).map(|v| (v - 0.5) * 2.0 * WIND)
}

/// What goes over the weather and under the lines.
#[derive(Default)]
pub struct Over<'a> {
    pub clouds: Option<&'a Moment>,
    /// The time to show night at.
    pub night: Option<i64>,
}

/// Where the sun is right overhead, as longitude and latitude. Good to a hundredth of a degree or
/// two, by the short formula of the Astronomical Almanac.
fn sun(time: i64) -> [f32; 2] {
    let days = (time - 946_728_000) as f64 / 86_400.0;
    let turn = |at: f64, each: f64| (at + each * days).rem_euclid(360.0).to_radians();
    let anomaly = turn(357.528, 0.985_600_3);
    let along = turn(280.46, 0.985_647_4) + (1.915 * anomaly.sin() + 0.02 * (2.0 * anomaly).sin()).to_radians();
    let tilt = (23.439 - 4e-7 * days).to_radians();
    let east = (tilt.cos() * along.sin()).atan2(along.cos()).to_degrees();
    let lon = east - turn(280.460_618_37, 360.985_647_366_29).to_degrees();
    [((lon + 540.0).rem_euclid(360.0) - 180.0) as f32, (tilt.sin() * along.sin()).asin().to_degrees() as f32]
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

    /// Without coasts and borders, which are too thick once the picture is made larger.
    pub fn without_lines(mut self) -> Ground {
        self.lines.fill(0);
        self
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
    pub fn paint(&self, weather: Option<(Kind, &Moment)>, over: &Over) -> Vec<u8> {
        let [width, height] = self.canvas.pixels().map(|v| v as usize);
        // They would hide the colours that a map is about, so there they are an outline.
        let is_veil = weather.is_some_and(|(kind, _)| kind != Kind::Rain);
        let sheets = Sheets {
            weather: weather.map(|(kind, moment)| Weather::new(&self.canvas, kind, self.style, moment)),
            clouds: over
                .clouds
                .filter(|_| !is_veil)
                .map(|moment| Weather::new(&self.canvas, Kind::Clouds, self.style, moment)),
            veil: over.clouds.filter(|_| is_veil).map(|moment| Veil::new(&self.canvas, self.style, moment)),
            night: over.night.map(|time| Night::new(&self.canvas, time, if is_veil { 0.6 } else { 1.0 })),
        };
        let mut picture = vec![255; width * height * 4];
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
        let share = height.div_ceil(threads);
        std::thread::scope(|scope| {
            for (i, part) in picture.chunks_mut(share * width * 4).enumerate() {
                let sheets = &sheets;
                scope.spawn(move || {
                    for (row, line) in part.chunks_exact_mut(width * 4).enumerate() {
                        self.paint_row(i * share + row, line, sheets);
                    }
                });
            }
        });
        picture
    }

    fn paint_row(&self, y: usize, line: &mut [u8], sheets: &Sheets) {
        let width = line.len() / 4;
        let (down, view) = (y as f32 / self.canvas.scale - self.canvas.size[1] / 2.0, self.canvas.view);
        if !(0.0..1.0).contains(&(view.center[1] + f64::from(down) / view.zoom)) {
            let Rgb(color) = space(self.style);
            let [r, g, b] = color.map(|v| (v * 255.0) as u8);
            line.as_chunks_mut::<4>().0.fill([r, g, b, 255]);
            return;
        }
        let (base, traces) = (self.base[y * width * 4..].as_chunks::<4>().0, &self.lines[y * width..]);
        let (ink, strength) = lines(self.style);
        let ink = ink.0.map(|v| v * 255.0);
        let row = |sheet: &Option<Weather>| sheet.as_ref().map(|sheet| sheet.row(y));
        let (clouds, weather) = (row(&sheets.clouds), row(&sheets.weather));
        let veil = sheets.veil.as_ref().map(|veil| (veil, [veil.0.row(y), veil.0.row(y + 1)]));
        let night = sheets.night.as_ref().map(|night| (night, night.row(self.canvas.degrees(0.0, y as f32)[1])));
        let color = |sheet: &Option<Weather>, row: &Option<Vec<f32>>, x: usize| {
            sheet.as_ref().zip(row.as_ref()).map_or([0.0; 4], |(sheet, row)| sheet.color(row, x))
        };
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let over = [
                color(&sheets.clouds, &clouds, x),
                color(&sheets.weather, &weather, x),
                veil.as_ref().map_or([0.0; 4], |(veil, rows)| veil.color(rows, x)),
                night.as_ref().map_or([0.0; 4], |(night, row)| night.color(row, x)),
                [ink[0], ink[1], ink[2], f32::from(traces[x]) / 255.0 * strength],
            ];
            for (i, value) in pixel.iter_mut().take(3).enumerate() {
                *value = over.iter().fold(f32::from(base[x][i]), |v, over| v + (over[i] - v) * over[3]) as u8;
            }
        }
    }
}

/// All that is painted on the ground, from the lowest to the highest.
struct Sheets {
    clouds: Option<Weather>,
    weather: Option<Weather>,
    veil: Option<Veil>,
    night: Option<Night>,
}

/// Clouds over a map of something else: lighter where they are thin and where they are thick, each
/// with an edge, so that the colours under them can still be read.
struct Veil(Weather, [f32; 3]);

impl Veil {
    /// Where thin clouds and thick ones begin, from 0 to 255, and how much more they cover from there
    /// on, with their edges.
    const STEPS: [(f32, f32, f32); 2] = [(82.0, 0.13, 0.3), (158.0, 0.13, 0.16)];

    fn new(canvas: &Canvas, style: Style, clouds: &Moment) -> Veil {
        let mut sheet = Weather::new(canvas, Kind::Clouds, style, clouds);
        // Specks would only be noise.
        sheet.soften((5.0 * canvas.scale / sheet.coarse as f32).round() as usize);
        Veil(sheet, if style.is_light() { rgb(0x2B3C55) } else { WHITE }.0.map(|v| v * 255.0))
    }

    /// From this row of pixels and the next.
    fn color(&self, [row, below]: &[Vec<f32>; 2], x: usize) -> [f32; 4] {
        let value = self.0.value(row, x);
        let slope = (self.0.value(row, x + 1) - value).hypot(self.0.value(below, x) - value).max(0.12);
        let cover = Veil::STEPS.iter().fold(0.0, |cover: f32, (from, fill, edge)| {
            // In pixels, from the edge inwards.
            let depth = (value - from) / slope;
            let line = (1.6 - depth.abs()).clamp(0.0, 1.0) * edge;
            let fill = (depth + 0.5).clamp(0.0, 1.0) * fill;
            cover + (1.0 - cover) * fill.max(line)
        });
        let [r, g, b] = self.1;
        [r, g, b, cover]
    }
}

/// The side of the world that the sun does not shine on.
struct Night {
    /// The sine and cosine of the sun's latitude.
    sun: (f32, f32),
    /// The cosine of how far every column is from the sun.
    columns: Vec<f32>,
    /// Colours that mean something have to stay close to what they are on the scale.
    strength: f32,
}

impl Night {
    fn new(canvas: &Canvas, time: i64, strength: f32) -> Night {
        let [lon, lat] = sun(time);
        let away = |x: u32| (canvas.degrees(x as f32, 0.0)[0] - lon).to_radians().cos();
        Night { sun: lat.to_radians().sin_cos(), columns: (0..canvas.pixels()[0]).map(away).collect(), strength }
    }

    fn row(&self, lat: f32) -> [f32; 2] {
        let (sin, cos) = lat.to_radians().sin_cos();
        [sin * self.sun.0, cos * self.sun.1]
    }

    fn color(&self, [flat, steep]: &[f32; 2], x: usize) -> [f32; 4] {
        // The sine of how far the sun is below the horizon. The first step is the boundary, and then
        // dusk goes on.
        let below = -(flat + steep * self.columns[x]);
        let cover = (below / 0.008).clamp(0.0, 1.0) * 0.18 + (below / 0.25).clamp(0.0, 1.0) * 0.2;
        [4.0, 9.0, 22.0, cover * self.strength]
    }
}

/// A kind of weather laid out on a canvas.
struct Weather {
    table: Vec<[f32; 4]>,
    /// Values on some of the pixels, from 0 to 255. In between, they are blended.
    values: Vec<f32>,
    across: usize,
    /// How many pixels share a value.
    coarse: usize,
}

impl Weather {
    fn new(canvas: &Canvas, kind: Kind, style: Style, moment: &Moment) -> Weather {
        let [width, height] = canvas.pixels().map(|v| v as usize);
        // Every fourth will do, unless the field has more to show, as when the whole world is on
        // screen.
        let pixel = 360.0 / (canvas.view.zoom * f64::from(canvas.scale)) as f32;
        let finest = moment.0.iter().map(|(field, _)| field.step).fold(f32::MAX, f32::min);
        let coarse = ((finest / pixel).round() as usize).clamp(1, 4);
        let (across, down) = (width / coarse + 2, height / coarse + 2);
        let lons: Vec<f32> = (0..across).map(|x| canvas.degrees((x * coarse) as f32, 0.0)[0]).collect();
        let lats: Vec<f32> = (0..down).map(|y| canvas.degrees(0.0, (y * coarse) as f32)[1]).collect();
        let lay_out = |plane: usize| {
            let mut values = vec![0.0; across * down];
            let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
            let share = down.div_ceil(threads);
            for (field, weight) in &moment.0 {
                let columns: Vec<_> = lons.iter().map(|&lon| field.column(lon)).collect();
                std::thread::scope(|scope| {
                    for (part, lats) in values.chunks_mut(share * across).zip(lats.chunks(share)) {
                        let columns = &columns;
                        scope.spawn(move || {
                            // Nothing shows past the edges of the world.
                            let lines = part.chunks_exact_mut(across).zip(lats).filter(|(_, lat)| lat.abs() < 85.6);
                            for (line, &lat) in lines {
                                let row = field.row(lat);
                                for (value, column) in line.iter_mut().zip(columns) {
                                    *value += field.at(plane, column, &row) * weight * 255.0;
                                }
                            }
                        });
                    }
                });
            }
            values
        };
        let mut values = lay_out(0);
        if kind == Kind::Wind {
            for (east, north) in values.iter_mut().zip(lay_out(1)) {
                *east = (2.0 * (*east - 127.5).hypot(north - 127.5)).min(255.0);
            }
        }
        Weather { table: table(kind, style), values, across, coarse }
    }

    /// The values along a row of pixels, still on some of them only.
    fn row(&self, y: usize) -> Vec<f32> {
        let part = (y % self.coarse) as f32 / self.coarse as f32;
        let (above, below) = self.values[y / self.coarse * self.across..].split_at(self.across);
        above.iter().zip(below).map(|(a, b)| a + (b - a) * part).collect()
    }

    fn value(&self, row: &[f32], x: usize) -> f32 {
        let part = (x % self.coarse) as f32 / self.coarse as f32;
        let (a, b) = (row[x / self.coarse], row[x / self.coarse + 1]);
        a + (b - a) * part
    }

    /// Averages every value with those around it, twice, which comes close to a soft blur.
    fn soften(&mut self, reach: usize) {
        let (across, down) = (self.across, self.values.len() / self.across);
        for _ in 0..2 {
            for (count, length, step, jump) in [(down, across, 1, across), (across, down, across, 1)] {
                let mut line = vec![0.0; length];
                for i in 0..count {
                    let at = |k: usize| i * jump + k * step;
                    line.iter_mut().enumerate().for_each(|(k, v)| *v = self.values[at(k)]);
                    let near = |k: isize| line[k.clamp(0, length as isize - 1) as usize];
                    let reach = reach as isize;
                    let mut sum: f32 = (-reach..=reach).map(near).sum();
                    for k in 0..length {
                        self.values[at(k)] = sum / (2 * reach + 1) as f32;
                        sum += near(k as isize + reach + 1) - near(k as isize - reach);
                    }
                }
            }
        }
    }

    fn color(&self, row: &[f32], x: usize) -> [f32; 4] {
        let value = self.value(row, x).clamp(0.0, 255.0);
        let (low, part) = (value as usize, value.fract());
        let (a, b) = (self.table[low], self.table[(low + 1).min(255)]);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
    }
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
        let plain = ground.paint(None, &Over::default());
        assert!(near(at(&plain, -3.9, 57.0), LAND) && near(at(&plain, -10.0, 56.0), SEA));
        // Loch Ness is no wider than a pixel or two, but Lough Neagh is water.
        assert!(near(at(&plain, -6.42, 54.6), SEA));
        // The same downpour everywhere.
        let wet = moment(vec![vec![255; 12]]);
        assert!(near(
            at(&ground.paint(Some((Kind::Rain, &wet)), &Over::default()), -10.0, 56.0),
            SEA.mix(rgb(0xFF5A78), 0.98)
        ));
    }

    #[test]
    fn reads_numbers() {
        let mild = moment(vec![vec![(heat_part(12.0) * 255.0).round() as u8; 12]]);
        assert!((number(Kind::Temperature, &mild, [0.3, 0.4]).unwrap() - 12.0).abs() < 0.5);
        let windy = moment(vec![vec![255; 12], vec![128; 12]]);
        assert!((number(Kind::Wind, &windy, [0.3, 0.4]).unwrap() - 216.0).abs() < 2.0);
        assert_eq!(number(Kind::Rain, &mild, [0.3, 0.4]), None);
    }

    #[test]
    fn night_is_where_the_sun_is_not() {
        let at = |text: &str| sun(text.parse::<jiff::Timestamp>().unwrap().as_second());
        // Midsummer at noon, and an equinox at midnight, on the other side of the world. The sun is
        // a few minutes early or late, which is the equation of time.
        let ([a, b], [c, d]) = (at("2026-06-21T12:00:00Z"), at("2026-03-20T14:46:00Z"));
        assert!(a.abs() < 1.0 && (b - 23.44).abs() < 0.02, "{a} {b}");
        assert!((c + 39.6).abs() < 0.5 && d.abs() < 0.02, "{c} {d}");
        let view = View { center: [0.5; 2], zoom: 360.0 };
        let ground = Ground::new(Canvas { view, size: [360.0; 2], scale: 1.0 }, Style::Night, &[]);
        let time = "2026-03-20T12:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let (day, dark) =
            (ground.paint(None, &Over::default()), ground.paint(None, &Over { clouds: None, night: Some(time) }));
        let pixel = |x: usize| (180 * 360 + x) * 4 + 2;
        assert!(day[pixel(180)] == dark[pixel(180)] && dark[pixel(5)] < day[pixel(5)] - 8);
    }

    #[test]
    fn clouds_are_an_outline_over_colours() {
        let view = View { center: [0.5; 2], zoom: 360.0 };
        let canvas = Canvas { view, size: [360.0; 2], scale: 1.0 };
        let sheet = |values: Vec<u8>| Veil::new(&canvas, Style::Night, &moment(vec![values]));
        let cover = |veil: &Veil| veil.color(&[veil.0.row(180), veil.0.row(181)], 180)[3];
        // None, thin and thick.
        let [none, thin, thick] = [40, 120, 220].map(|v| cover(&sheet(vec![v; 12])));
        assert!(none == 0.0 && (thin - 0.13).abs() < 0.01 && thick > 0.22, "{none} {thin} {thick}");
    }

    #[test]
    fn a_photo_lands_on_its_place() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let canvas = Canvas { view, size: [360.0, 400.0], scale: 1.0 };
        let red = Arc::new(Tile::Photo([200, 30, 20].repeat(tiles::SIDE * tiles::SIDE)));
        // The north-west quarter of the world, which ends at Greenwich.
        let id = TileId { style: Style::Satellite, z: 1, x: 0, y: 0 };
        let picture = Ground::new(canvas, Style::Satellite, &[(id, red)]).paint(None, &Over::default());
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
            let picture = Ground::new(canvas, style, &[]).paint(None, &Over::default());
            let near = |y: usize| {
                let pixel = &picture[(y * 360 + 180) * 4..];
                (0..3).all(|i| (f32::from(pixel[i]) - space(style).0[i] * 255.0).abs() < 2.0)
            };
            assert!(near(20) && near(195) && !near(205), "{style:?}");
        }
    }
}

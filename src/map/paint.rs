use super::bands::in_parallel_bands;
use super::colors::{COVER, Ramp};
use super::field::Moment;
use super::ground::{Drawn, Ground, Outlines, Site};
use super::look::Facts;
use super::world::Canvas;
use super::{Element, Kind, Style};
use crate::interpolation::lerp;
use crate::ui::palette::Rgb;

const CLOUDS_LEFT_OVER_A_MAP_FULL_OF_COLOR: f32 = 0.7;
const LATITUDE_THAT_IS_SURELY_OFF_THE_MAP: f32 = 85.6;
const MOST_PIXELS_BETWEEN_VALUES: f32 = 4.0;

type Weather<'a> = Option<(Kind, &'a [&'a Moment])>;

pub fn paint_weather(canvas: &Canvas, style: Style, map: Weather, clouds: Option<&Moment>) -> Vec<u8> {
    paint_rows(canvas, style, &sheets_from_the_lowest(canvas, style, map, clouds), None)
}

pub struct PaintedGround {
    pub ground: Vec<u8>,
    pub streets: Option<Vec<u8>>,
}

impl Ground {
    pub fn paint(&self, map: Weather, clouds: Option<&Moment>) -> PaintedGround {
        let Site { canvas, style, .. } = &self.site;
        match &self.drawn {
            Drawn::Facts(Facts { land, streets }) => {
                let bytes = |facts: &Vec<[u8; 4]>| facts.as_flattened().to_vec();
                PaintedGround { ground: bytes(land), streets: streets.as_ref().map(bytes) }
            }
            Drawn::Picture { base, outlines } => {
                let sheets = sheets_from_the_lowest(canvas, *style, map, clouds);
                let below_and_above = Some((base.as_slice(), outlines.as_ref()));
                PaintedGround { ground: paint_rows(canvas, *style, &sheets, below_and_above), streets: None }
            }
        }
    }
}

impl Outlines {
    fn lay_over_row(&self, y: usize, colors: &mut [Premultiplied]) {
        let Outlines { cover, color: Rgb(ink), strength } = self;
        let first = y * colors.len();
        let [r, g, b] = ink.map(|v| v * 255.0);
        for (color, &cover) in colors.iter_mut().zip(&cover[first..]).filter(|(_, cover)| **cover > 0) {
            lay_over(color, [r, g, b, f32::from(cover) / 255.0 * strength]);
        }
    }
}

fn sheets_from_the_lowest(canvas: &Canvas, style: Style, map: Weather, clouds: Option<&Moment>) -> Vec<Sheet> {
    let map = map.map(|(kind, moments)| {
        let reading = |parts: &[f32]| kind.reading(parts);
        (kind, Sheet::new(canvas, Ramp::of_map(kind, style), kind.made_of(), moments, reading))
    });
    let clouds = clouds
        .map(|moment| Sheet::new(canvas, Ramp::of_clouds(style), &[Element::Clouds], &[moment], |parts| parts[0]));
    match map {
        Some((kind, map)) if kind != Kind::Rain => {
            let thin = clouds.map(|sheet| Sheet { opacity: CLOUDS_LEFT_OVER_A_MAP_FULL_OF_COLOR, ..sheet });
            [Some(map), thin].into_iter().flatten().collect()
        }
        rain => [clouds, rain.map(|(_, rain)| rain)].into_iter().flatten().collect(),
    }
}

type BelowAndAbove<'a> = (&'a [[u8; 4]], Option<&'a Outlines>);

fn paint_rows(
    canvas: &Canvas,
    style: Style,
    sheets_from_the_lowest: &[Sheet],
    below_and_above: Option<BelowAndAbove>,
) -> Vec<u8> {
    let [width, height] = canvas.pixels().map(|v| v as usize);
    let mut picture = vec![[0; 4]; width * height];
    in_parallel_bands(&mut picture, width, |first_row, band| {
        let (mut colors, mut values) = (vec![SEE_THROUGH; width], Vec::new());
        for (i, line) in band.chunks_exact_mut(width).enumerate() {
            let y = first_row + i;
            if canvas.is_row_past_a_pole(y) {
                line.fill(opaque(style.space_past_the_poles().0.map(|v| v * 255.0)));
                continue;
            }
            match below_and_above {
                Some((base, _)) => {
                    let base = &base[y * width..][..width];
                    colors.iter_mut().zip(base).for_each(|(color, base)| *color = base.map(f32::from));
                }
                None => colors.fill(SEE_THROUGH),
            }
            sheets_from_the_lowest.iter().for_each(|sheet| sheet.lay_over_row(y, &mut colors, &mut values));
            if let Some((_, Some(outlines))) = below_and_above {
                outlines.lay_over_row(y, &mut colors);
            }
            line.iter_mut().zip(&colors).for_each(|(pixel, &color)| *pixel = straight(color));
        }
    });
    picture.into_flattened()
}

type Premultiplied = [f32; 4];

const SEE_THROUGH: Premultiplied = [0.0; 4];
const FULL_COVER: f32 = 255.0;

fn opaque([r, g, b]: [f32; 3]) -> [u8; 4] {
    [r as u8, g as u8, b as u8, u8::MAX]
}

fn straight([r, g, b, cover]: Premultiplied) -> [u8; 4] {
    if cover == 0.0 {
        return [0; 4];
    }
    let [r, g, b] = [r, g, b].map(|v| (v * FULL_COVER / cover) as u8);
    [r, g, b, cover as u8]
}

#[inline(always)]
fn lay_over(color: &mut Premultiplied, [r, g, b, cover]: [f32; 4]) {
    for (value, above) in color.iter_mut().zip([r, g, b, FULL_COVER]) {
        *value += (above - *value) * cover;
    }
}

struct Sheet {
    ramp: Ramp,
    opacity: f32,
    steps: Vec<f32>,
    across: usize,
    pixels_apart: usize,
}

impl Sheet {
    fn new(
        canvas: &Canvas,
        ramp: Ramp,
        made_of: &[Element],
        moments: &[&Moment],
        reading: impl Fn(&[f32]) -> f32 + Sync,
    ) -> Sheet {
        let [width, height] = canvas.pixels().map(|v| v as usize);
        let finest_step = moments.iter().map(|moment| moment.finest_step()).fold(f32::MAX, f32::min);
        let degrees_between_pixels = 360.0 / (canvas.view.zoom * f64::from(canvas.scale)) as f32;
        let pixels_apart = (finest_step / degrees_between_pixels).round();
        let pixels_apart = pixels_apart.clamp(1.0, MOST_PIXELS_BETWEEN_VALUES) as usize;
        let (across, down) = (width / pixels_apart + 2, height / pixels_apart + 2);
        let lons: Vec<f32> = (0..across).map(|x| canvas.degrees_at_pixel((x * pixels_apart) as f32, 0.0)[0]).collect();
        let lats: Vec<f32> = (0..down).map(|y| canvas.degrees_at_pixel(0.0, (y * pixels_apart) as f32)[1]).collect();
        let planes: Vec<(&Moment, usize)> = made_of
            .iter()
            .zip(moments)
            .flat_map(|(element, moment)| (0..element.planes()).map(move |plane| (*moment, plane)))
            .collect();
        let mut steps = vec![0.0; across * down];
        in_parallel_bands(&mut steps, across, |first_row, band| {
            let lats = &lats[first_row..];
            let (first, others) = planes.split_first().expect("weather is made of something");
            read_plane(*first, &lons, lats, band);
            if others.is_empty() {
                return;
            }
            let mut other_bands = vec![vec![0.0; band.len()]; others.len()];
            others.iter().zip(&mut other_bands).for_each(|(plane, band)| read_plane(*plane, &lons, lats, band));
            let mut parts = vec![0.0; planes.len()];
            for (i, step) in band.iter_mut().enumerate() {
                parts[0] = *step / Ramp::LAST_STEP;
                parts[1..].iter_mut().zip(&other_bands).for_each(|(part, band)| *part = band[i] / Ramp::LAST_STEP);
                *step = reading(&parts) * Ramp::LAST_STEP;
            }
        });
        Sheet { ramp, opacity: 1.0, steps, across, pixels_apart }
    }

    fn lay_over_row(&self, y: usize, colors: &mut [Premultiplied], between_rows: &mut Vec<f32>) {
        let apart = self.pixels_apart;
        let down = (y % apart) as f32 / apart as f32;
        let (above, below) = self.steps[y / apart * self.across..].split_at(self.across);
        between_rows.clear();
        between_rows.extend(above.iter().zip(below).map(|(a, b)| lerp(*a, *b, down)));
        for (colors, ends) in colors.chunks_mut(apart).zip(between_rows.windows(2)) {
            for (i, color) in colors.iter_mut().enumerate() {
                let step = lerp(ends[0], ends[1], i as f32 / apart as f32);
                let mut paint = self.ramp.between_steps(step);
                paint[COVER] *= self.opacity;
                lay_over(color, paint);
            }
        }
    }
}

fn read_plane((moment, plane): (&Moment, usize), lons: &[f32], lats: &[f32], band: &mut [f32]) {
    for (field, weight) in &moment.0 {
        let columns: Vec<_> = lons.iter().map(|&lon| field.column(lon)).collect();
        let mut sampler = field.sampler(plane, &columns);
        for (line, &lat) in band.chunks_exact_mut(lons.len()).zip(lats) {
            if lat.abs() < LATITUDE_THAT_IS_SURELY_OFF_THE_MAP {
                sampler.row(&field.row(lat), |x, value| line[x] += value * weight * Ramp::LAST_STEP);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::field::Field;
    use super::super::world::{Point, View, world};
    use super::*;
    use crate::map::Finish;
    use crate::map::{STREETS_BY_DAY, STREETS_BY_NIGHT};
    use crate::ui::palette::rgb;
    use std::sync::Arc;

    const GLASGOW: [f64; 2] = [-4.25, 55.86];

    fn everywhere(value: u8) -> Moment {
        let planes = vec![vec![value; 12]];
        Moment(vec![(Arc::new(Field { width: 4, height: 3, west: 0.0, north: 90.0, step: 90.0, planes }), 1.0)])
    }

    fn ground(center: Point, zoom: f64, style: Style) -> Ground {
        let canvas = Canvas { view: View { center, zoom }, size: [360.0, 400.0], scale: 1.0 };
        Ground::new(Site { canvas, style, tiles: Vec::new(), finish: Finish::PictureWithOutlines }, &[])
    }

    fn is_near(picture: &[u8], [x, y]: [usize; 2], color: Rgb) -> bool {
        let pixel = &picture[(y * 360 + x) * 4..];
        (0..3).all(|i| (f32::from(pixel[i]) - color.0[i] * 255.0).abs() < 2.0)
    }

    #[test]
    fn paints_land_sea_and_weather() {
        let ground = ground(world(GLASGOW[0], GLASGOW[1]), 9000.0, Style::Night);
        let pixel = |lon: f64, lat: f64| ground.site.canvas.pixel(world(lon, lat)).map(|v| v as usize);
        let (land, sea) = (Style::Night.land(), Style::Night.water());
        let (highlands, atlantic, lough_neagh) = (pixel(-3.9, 57.0), pixel(-10.0, 56.0), pixel(-6.42, 54.6));
        let plain = ground.paint(None, None).ground;
        assert!(is_near(&plain, highlands, land) && is_near(&plain, atlantic, sea));
        assert!(is_near(&plain, lough_neagh, sea), "lakes are water");
        let downpour = everywhere(255);
        let wet = ground.paint(Some((Kind::Rain, &[&downpour])), None).ground;
        assert!(is_near(&wet, atlantic, sea.mix(rgb(0xFF5A78), 0.98)));
    }

    #[test]
    fn rain_falls_out_of_clouds_that_lie_thinly_over_other_maps() {
        let ground = ground(world(GLASGOW[0], GLASGOW[1]), 9000.0, Style::Night);
        let atlantic = ground.site.canvas.pixel(world(-10.0, 56.0)).map(|v| v as usize);
        let (full, clouds) = (everywhere(255), rgb(0xF4F8FC));
        let rain = ground.paint(Some((Kind::Rain, &[&full])), Some(&full)).ground;
        assert!(is_near(&rain, atlantic, Style::Night.water().mix(clouds, 0.82).mix(rgb(0xFF5A78), 0.98)));
        let humidity = ground.paint(Some((Kind::Humidity, &[&full])), Some(&full)).ground;
        let wet_air = Style::Night.water().mix(rgb(0x5454A8), 0.7);
        assert!(is_near(&humidity, atlantic, wet_air.mix(clouds, 0.82 * CLOUDS_LEFT_OVER_A_MAP_FULL_OF_COLOR)));
    }

    #[test]
    fn weather_alone_covers_what_lies_below_it_as_much_as_when_both_are_painted_at_once() {
        let ground = ground(world(GLASGOW[0], GLASGOW[1]), 9000.0, Style::Night);
        let atlantic = ground.site.canvas.pixel(world(-10.0, 56.0)).map(|v| v as usize);
        let half = everywhere(90);
        let map: Option<(Kind, &[&Moment])> = Some((Kind::Rain, &[&half]));
        let at_once = ground.paint(map, Some(&half)).ground;
        let alone = paint_weather(&ground.site.canvas, Style::Night, map, Some(&half));
        let [r, g, b, cover] = alone.as_chunks::<4>().0[atlantic[1] * 360 + atlantic[0]].map(|v| f32::from(v) / 255.0);
        assert!(cover > 0.1 && cover < 0.9, "{cover}");
        assert!(is_near(&at_once, atlantic, Style::Night.water().mix(Rgb([r, g, b]), cover)));
    }

    #[test]
    fn there_is_space_past_the_poles() {
        for style in [Style::Night, Style::Street(&STREETS_BY_DAY), Style::Street(&STREETS_BY_NIGHT), Style::Satellite]
        {
            let north_pole_in_the_middle = [0.5, 0.0];
            let picture = ground(north_pole_in_the_middle, 360.0, style).paint(None, None).ground;
            let is_space = |y: usize| is_near(&picture, [180, y], style.space_past_the_poles());
            assert!(is_space(20) && is_space(195) && !is_space(205), "{style:?}");
        }
    }
}

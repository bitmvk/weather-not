use super::paper::{SIDE, STRENGTH, TEXELS_IN_A_POINT, fibres};
use crate::ui::design::numbers_in_pixels::{CONSTANTS, light_of_levels, number};
use crate::ui::palette::Rgb;
use crate::ui::shader::{Parameters, Source};
use crate::units::ZeroToOne;
use rune::{El, ImageFilter, Live, Pixels, el};
use std::f32::consts::PI;

static SHEETS: Source = Source::new(
    concat!(include_str!("../numbers_in_pixels.wgsl"), include_str!("sheets.wgsl")),
    &[
        ("TEXELS_BEFORE_THE_OUTLINE", TEXELS_BEFORE_THE_OUTLINE as f32),
        ("BETWEEN_COLUMNS", BETWEEN_COLUMNS),
        ("HALF_OF_THE_OUTLINE", HALF_OF_THE_OUTLINE),
        ("EYE", EYE),
        ("LEVEL", LEVEL),
        ("STEEPEST", STEEPEST),
        CONSTANTS[0],
        CONSTANTS[1],
        CONSTANTS[2],
        ("SIDE", SIDE as f32),
        ("TEXELS_IN_A_POINT", TEXELS_IN_A_POINT),
        ("STRENGTH", STRENGTH),
    ],
)
.telling_apart(&[
    ("WHOLE", WHOLE),
    ("BELOW", BELOW),
    ("ABOVE", ABOVE),
    ("ROUND_HOLE", ROUND_HOLE),
    ("CRESCENT", CRESCENT),
    ("RIBBON", RIBBON),
    ("TORN", TORN),
    ("MIST", MIST),
]);

const WHOLE: u32 = 0;
const BELOW: u32 = 1;
const ABOVE: u32 = 2;
const ROUND_HOLE: u32 = 3;
const CRESCENT: u32 = 4;
const RIBBON: u32 = 5;
const TORN: u32 = 6;
const MIST: u32 = 7;

const TEXELS_BEFORE_THE_OUTLINE: usize = 2 + MOST_NUMBERS;
const BETWEEN_COLUMNS: f32 = 1.5;
pub const HALF_OF_THE_OUTLINE: f32 = 420.0;
const MOST_NUMBERS: usize = 12;
const COLUMNS: usize = (2.0 * HALF_OF_THE_OUTLINE / BETWEEN_COLUMNS) as usize + 1;
const MOST_SHEETS: usize = 18;
const EYE: f32 = 2400.0;
const LEVEL: f32 = 0.4;
const STEEPEST: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub middle: [f32; 2],
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    Whole,
    Below(Vec<f32>),
    Above(Vec<f32>),
    RoundHole(Circle),
    Crescent(Circle, Circle),
    Ribbon { middle: Vec<f32>, half: f32 },
    Torn([[f32; 2]; 6]),
    Mist { middle: Vec<f32>, half: f32 },
}

impl Circle {
    fn covers(&self, [x, y]: [f32; 2]) -> bool {
        (x - self.middle[0]).hypot(y - self.middle[1]) < self.radius
    }
}

impl Cut {
    fn covers(&self, at: [f32; 2]) -> bool {
        let [x, y] = at;
        let edge = |outline: &[f32]| {
            let column = (x - 180.0 + HALF_OF_THE_OUTLINE) / BETWEEN_COLUMNS;
            outline[(column.max(0.0) as usize).min(outline.len() - 1)]
        };
        match self {
            Cut::Whole | Cut::Torn(_) => true,
            Cut::Below(outline) => y > edge(outline),
            Cut::Above(outline) => y < edge(outline),
            Cut::RoundHole(hole) => !hole.covers(at),
            Cut::Crescent(moon, bite) => !moon.covers(at) || bite.covers(at),
            Cut::Ribbon { middle, half } | Cut::Mist { middle, half } => (y - edge(middle)).abs() < *half,
        }
    }
}

pub fn outline(y: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..COLUMNS).map(|i| y(180.0 - HALF_OF_THE_OUTLINE + i as f32 * BETWEEN_COLUMNS)).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub cut: Cut,
    pub behind_the_front: f32,
    pub paper: Rgb,
    pub light_through_it: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: [f32; 3],
    pub towards: [f32; 3],
    pub wide: f32,
    pub light: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Box {
    pub from_back_to_front: Vec<Sheet>,
    pub lamps: [Lamp; 2],
    pub air: [f32; 3],
    pub light_behind: Rgb,
    pub falling: Falling,
    pub frost: ZeroToOne,
    pub stars: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Falling {
    pub rain: ZeroToOne,
    pub size_of_the_rain: ZeroToOne,
    pub snow: ZeroToOne,
}

impl Lamp {
    fn light_at(&self, [x, y]: [f32; 2], behind_the_front: f32) -> [f32; 3] {
        let away = [self.at[0] + 180.0 - x, self.at[1] - y, self.at[2] + behind_the_front].map(|points| points / 100.0);
        let length = |way: [f32; 3]| way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let way: [f32; 3] = std::array::from_fn(|i| self.towards[i] - self.at[i]);
        let (far, dot) = (length(away), (0..3).map(|i| away[i] * way[i]).sum::<f32>());
        let facing = (-dot / far / length(way)).max(0.0) * away[2] / far;
        self.light.map(|light| light / PI.powi(2) * facing / far.powi(2))
    }
}

impl Box {
    pub fn left_of_the_sun(&self) -> Option<f32> {
        let left = self.from_back_to_front.iter().filter_map(|sheet| match sheet.cut {
            Cut::RoundHole(hole) => Some(hole.middle[0] - hole.radius),
            _ => None,
        });
        left.reduce(f32::min)
    }

    pub fn color_at(&self, at: [f32; 2]) -> Rgb {
        let nearest = self.from_back_to_front.iter().rev().find(|sheet| sheet.cut.covers(at));
        nearest.map_or(self.light_behind, |sheet| self.color_without_shadows(sheet, at))
    }

    pub fn color_of_the_front(&self, at: [f32; 2]) -> Rgb {
        self.color_without_shadows(&self.from_back_to_front[self.from_back_to_front.len() - 1], at)
    }

    pub fn color_of_the_nearest_hill(&self) -> Rgb {
        const ON_THE_HILL: [f32; 2] = [180.0, 520.0];
        self.color_without_shadows(&self.from_back_to_front[self.from_back_to_front.len() - 2], ON_THE_HILL)
    }

    fn color_without_shadows(&self, sheet: &Sheet, at: [f32; 2]) -> Rgb {
        let light = self.lamps.iter().fold(self.air, |all, lamp| {
            let light = lamp.light_at(at, sheet.behind_the_front);
            std::array::from_fn(|i| all[i] + light[i])
        });
        let (paper, through) = (sheet.paper.linear(), sheet.light_through_it.linear());
        Rgb::from_linear(std::array::from_fn(|i| paper[i] * light[i] + through[i]))
    }

    fn falling_paper(&self) -> [f32; 3] {
        const SHARE_THAT_COMES_BACK: f32 = 0.92;
        const WATTS_FROM_AFAR: f32 = 1500.0;
        let light = self
            .lamps
            .iter()
            .fold(self.air, |all, lamp| std::array::from_fn(|i| all[i] + lamp.light[i] / WATTS_FROM_AFAR));
        light.map(|light| light * SHARE_THAT_COMES_BACK)
    }
}

fn level_of(light: f32) -> u8 {
    let lights = light_of_levels();
    let above = lights.partition_point(|&other| other < light).clamp(1, lights.len() - 1);
    let is_the_lower_nearer = light - lights[above - 1] < lights[above] - light;
    (above - usize::from(is_the_lower_nearer)) as u8
}

fn row_of(sheet: &Sheet) -> Vec<u8> {
    let color = |color: Rgb| {
        let [r, g, b] = color.bytes();
        [r, g, b, u8::MAX]
    };
    let of_a_circle = |Circle { middle: [x, y], radius }: Circle| [x, y, radius];
    let mut numbers = match &sheet.cut {
        Cut::Whole | Cut::Below(_) | Cut::Above(_) => vec![],
        Cut::RoundHole(circle) => of_a_circle(*circle).to_vec(),
        Cut::Crescent(moon, bite) => [of_a_circle(*moon), of_a_circle(*bite)].concat(),
        Cut::Ribbon { half, .. } | Cut::Mist { half, .. } => vec![*half],
        Cut::Torn(corners) => corners.concat(),
    };
    numbers.resize(MOST_NUMBERS, 0.0);
    let mut row: Vec<u8> = color(sheet.paper).into_iter().chain(color(sheet.light_through_it)).collect();
    row.extend(numbers.into_iter().flat_map(number));
    match &sheet.cut {
        Cut::Below(outline)
        | Cut::Above(outline)
        | Cut::Ribbon { middle: outline, .. }
        | Cut::Mist { middle: outline, .. } => {
            let climb = |i: usize| (outline.get(i + 1).unwrap_or(&outline[i]) - outline[i]) / BETWEEN_COLUMNS;
            row.extend(outline.iter().enumerate().flat_map(|(i, &y)| {
                let [red, green, _, opacity] = number(y);
                [red, green, level_of(LEVEL + climb(i) / STEEPEST), opacity]
            }));
        }
        Cut::Whole | Cut::RoundHole(_) | Cut::Crescent(..) | Cut::Torn(_) => {
            row.resize(row.len() + COLUMNS * 4, u8::MAX);
        }
    }
    row
}

pub fn pixels(all: &Box) -> Pixels {
    let wide = (TEXELS_BEFORE_THE_OUTLINE + COLUMNS) as u32;
    let sheets = &all.from_back_to_front;
    Pixels::from_rgba(wide, sheets.len() as u32, sheets.iter().flat_map(row_of).collect())
}

pub struct Window<'a> {
    pub size: [f32; 2],
    pub zoom: f32,
    pub top: f32,
    pub words: [f32; 2],
    pub scrolled: &'a Live<f32>,
    pub is_moving: bool,
}

pub fn view(all: &Box, pixels: &Pixels, window: Window) -> El {
    let Window { size: [wide, tall], zoom, top, words, scrolled, is_moving } = window;
    let from = [180.0 - wide / zoom / 2.0, top];
    assert!(all.from_back_to_front.len() <= MOST_SHEETS, "the shader knows too few sheets");
    let mut cuts_and_depths = [0.0; MOST_SHEETS];
    for (packed, sheet) in cuts_and_depths.iter_mut().zip(&all.from_back_to_front) {
        const DEEPER_THAN_ANY: f32 = 10_000.0;
        let kind = match sheet.cut {
            Cut::Whole => WHOLE,
            Cut::Below(_) => BELOW,
            Cut::Above(_) => ABOVE,
            Cut::RoundHole(_) => ROUND_HOLE,
            Cut::Crescent(..) => CRESCENT,
            Cut::Ribbon { .. } => RIBBON,
            Cut::Torn(_) => TORN,
            Cut::Mist { .. } => MIST,
        };
        *packed = kind as f32 * DEEPER_THAN_ANY + sheet.behind_the_front;
    }
    let lamp = |lamp: &Lamp| -> [f32; 10] {
        let long = lamp.at.iter().zip(lamp.towards).map(|(a, b)| (b - a).powi(2)).sum::<f32>().sqrt();
        let [r, g, b] = lamp.light.map(|v| v / PI.powi(2));
        let way: [f32; 3] = std::array::from_fn(|i| (lamp.towards[i] - lamp.at[i]) / long);
        [lamp.at[0], lamp.at[1], lamp.at[2], way[0], way[1], way[2], lamp.wide, r, g, b]
    };
    let hills = all.from_back_to_front.iter().filter_map(|sheet| match &sheet.cut {
        Cut::Below(outline) => Some(outline),
        _ => None,
    });
    let highest_hill = hills.flatten().copied().fold(f32::INFINITY, f32::min) - 2.0;
    let is_no_hill = |sheet: &Sheet| !matches!(sheet.cut, Cut::Below(_));
    let nearest_that_is_no_hill = all.from_back_to_front.iter().rposition(is_no_hill).unwrap_or(0);
    let shader = Parameters::default()
        .with("COUNT", &[all.from_back_to_front.len() as f32])
        .with("FROM", &from)
        .with("ZOOM", &[zoom])
        .with("CUTS_AND_DEPTHS", &cuts_and_depths)
        .with("LAMPS", &all.lamps.iter().flat_map(lamp).collect::<Vec<_>>())
        .with("AIR", &all.air)
        .with("LIGHT_BEHIND", &all.light_behind.linear())
        .with("HIGHEST_HILL", &[highest_hill])
        .with("NEAREST_THAT_IS_NO_HILL", &[nearest_that_is_no_hill as f32])
        .with("RAIN", &[all.falling.rain])
        .with("SIZE_OF_THE_RAIN", &[all.falling.size_of_the_rain])
        .with("FROST", &[all.frost])
        .with("SNOW", &[all.falling.snow])
        .with("WORDS", &[from[0] + words[0] / zoom, from[1] + words[1] / zoom])
        .with("STARS", &[f32::from(u8::from(all.stars))])
        .with("FALLING", &all.falling_paper())
        .with_live("SCROLLED", scrolled)
        .of(&SHEETS)
        .texture(pixels)
        .texture(&fibres());
    let falls = all.falling != Falling::default();
    let shader = if is_moving && falls { shader.with_clock() } else { shader };
    el().size(wide, tall).image_filter(ImageFilter::Nearest).shader(shader)
}

mod land;
mod sky;
mod water;

use super::dots::{DARKEST, Tone};
use crate::ui::design::noise::{grain, noise_with_smaller_waves};
use crate::ui::design::sight::{Sight, Weather};
use std::f32::consts::PI;
use std::rc::Rc;

const HEIGHT_THAT_ALL_SIZES_ARE_FOR: f32 = 220.0;
const WIDTH_THAT_ALL_COUNTS_ARE_FOR: f32 = 176.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub beat: u32,
    pub is_still: bool,
}

impl Moment {
    const BEAT_WITH_THE_NICEST_CLOUDS: u32 = 9;
    pub const STILL: Moment = Moment { beat: Moment::BEAT_WITH_THE_NICEST_CLOUDS, is_still: true };

    pub fn after(beats: u32, is_still: bool) -> Moment {
        Moment { beat: Moment::BEAT_WITH_THE_NICEST_CLOUDS + beats, is_still }
    }
}

#[derive(Clone, Copy, Default)]
struct Air {
    has_clouds_with_gaps: bool,
    overcast: f32,
    drops: f32,
    flakes: f32,
    has_lightning: bool,
    is_white_on_the_ground: bool,
    is_foggy: bool,
    is_windy: bool,
    is_hot: bool,
}

impl Air {
    fn of(weather: Weather) -> Air {
        let air = Air::default();
        match weather {
            Weather::Clear => air,
            Weather::Partly => Air { has_clouds_with_gaps: true, ..air },
            Weather::Cloudy => Air { overcast: 0.85, ..air },
            Weather::Drizzle => Air { overcast: 0.95, drops: 35.0, ..air },
            Weather::Rain => Air { overcast: 1.0, drops: 90.0, ..air },
            Weather::Storm => Air { overcast: 1.0, drops: 130.0, has_lightning: true, ..air },
            Weather::Snow => Air { overcast: 0.8, flakes: 126.0, is_white_on_the_ground: true, ..air },
            Weather::Ice => Air { overcast: 0.95, drops: 60.0, is_white_on_the_ground: true, ..air },
            Weather::Fog => Air { is_foggy: true, ..air },
            Weather::Wind => Air { has_clouds_with_gaps: true, is_windy: true, ..air },
            Weather::Hot => Air { is_hot: true, ..air },
            Weather::Cold => Air { is_white_on_the_ground: true, ..air },
        }
    }
}

struct Light {
    is_dark: bool,
    is_morning: bool,
    from_noon_to_the_horizon: f32,
    visible_sun: Option<[f32; 2]>,
    visible_moon: Option<[f32; 2]>,
}

impl Light {
    fn new(loch: &Loch, sight: &Sight, air: Air) -> Light {
        const THICKEST_THE_SUN_SHINES_THROUGH: f32 = 0.7;
        const RIGHT_OF_THE_TEMPERATURE: f32 = 0.3;
        let (wide, shore) = (loch.size[0] as f32, loch.shore as f32);
        let (day, night) = (sight.from_sunrise_to_sunset, sight.from_sunset_to_sunrise);
        let up = (PI * day.clamp(0.0, 1.0)).sin();
        let sun = [wide * (RIGHT_OF_THE_TEMPERATURE + 0.6 * day), shore - up * shore * 0.72 - 3.0];
        let moon = [wide * (0.55 + 0.35 * night), shore * (0.42 - 0.2 * (PI * night).sin())];
        let is_open = air.overcast < THICKEST_THE_SUN_SHINES_THROUGH;
        Light {
            is_dark: sight.is_dark,
            is_morning: day < 0.5,
            from_noon_to_the_horizon: 1.0 - up,
            visible_sun: (is_open && !sight.is_dark).then_some(sun),
            visible_moon: (is_open && sight.is_dark).then_some(moon),
        }
    }
}

struct Sheet {
    wide: i32,
    tall: i32,
    tones: Vec<Tone>,
}

impl Sheet {
    fn dark([wide, tall]: [usize; 2]) -> Sheet {
        Sheet { wide: wide as i32, tall: tall as i32, tones: vec![DARKEST; wide * tall] }
    }

    fn put(&mut self, x: i32, y: i32, tone: Tone) {
        if (0..self.wide).contains(&x) && (0..self.tall).contains(&y) {
            *self.at(x, y) = tone;
        }
    }

    fn put_near(&mut self, x: f32, y: f32, tone: Tone) {
        self.put(x as i32, y as i32, tone);
    }

    fn at(&mut self, x: i32, y: i32) -> &mut Tone {
        &mut self.tones[(y * self.wide + x) as usize]
    }
}

struct Backdrop {
    sight: Sight,
    sky: Vec<Tone>,
    land: Vec<Tone>,
}

struct Pine {
    middle: i32,
    tall: i32,
}

pub struct Loch {
    size: [usize; 2],
    cabin: Option<f32>,
    has_reeds: bool,
    unit: f32,
    shore: i32,
    peak: f32,
    tops_of_the_mountain: Vec<f32>,
    tops_of_the_far_hills: Vec<f32>,
    tops_of_the_near_hill: Vec<f32>,
    tops_of_the_land: Vec<i32>,
    tops_of_the_grass: Vec<f32>,
    pines: Vec<Pine>,
    backdrops: Vec<Rc<Backdrop>>,
}

impl Loch {
    pub const CABIN: f32 = 0.14;

    pub fn whole(size: [usize; 2]) -> Loch {
        Loch::new(size, Some(Loch::CABIN), true)
    }

    pub fn small(size: [usize; 2], cabin: Option<f32>) -> Loch {
        Loch::new(size, cabin, false)
    }

    fn new([wide, tall]: [usize; 2], cabin: Option<f32>, has_reeds: bool) -> Loch {
        const PINES: i32 = 26;
        let (w, h) = (wide as f32, tall as f32);
        let (unit, shore, peak) = (h / HEIGHT_THAT_ALL_SIZES_ARE_FOR, (h * 0.66).round(), w * 0.46);
        let columns = |top: &dyn Fn(i32) -> f32| (0..wide as i32).map(top).collect::<Vec<f32>>();
        let mountain = columns(&|x| {
            let away = (x as f32 - peak).abs() / unit;
            let slope = if away < 14.0 { away * 1.7 } else { away * 1.02 + 9.5 };
            let rock = (noise_with_smaller_waves(x as f32 / 9.0 / unit, 3.0) - 0.5) * 13.0;
            shore - (92.0 - slope + rock) * unit
        });
        let far = columns(&|x| {
            let hills = 22.0 * noise_with_smaller_waves(x as f32 / 30.0 / unit, 9.0);
            shore - (13.0 + hills + 4.0 * grain(x, 1)) * unit
        });
        let near = columns(&|x| {
            let away = (x as f32 - w * 0.86) / (w * 0.3);
            shore - (5.0 + 34.0 * (-away * away * 2.4).exp() + 4.0 * grain(x, 2) * unit) * unit
        });
        let grass = columns(&|x| {
            let from_the_middle = (x as f32 / w - 0.5).abs() * 2.0;
            h * 0.94 - from_the_middle * from_the_middle * 9.0 * unit - grain(x, 3).powi(3) * 13.0 * unit
        });
        let highest = |((mountain, far), near): ((&f32, &f32), &f32)| mountain.min(*far).min(*near).floor() as i32;
        let pine = |i| {
            let is_left = grain(i, 20) < 0.5;
            let x = if is_left { grain(i, 21) * w * 0.42 } else { w * 0.6 + grain(i, 22) * w * 0.42 };
            let taller_at_the_sides = if x > w * 0.88 {
                14.0
            } else if x < w * 0.07 {
                10.0
            } else {
                0.0
            };
            let tall = (9.0 + grain(i, 23) * 13.0 + taller_at_the_sides) * unit;
            Pine { middle: x.round() as i32, tall: tall.round() as i32 }
        };
        Loch {
            size: [wide, tall],
            cabin,
            has_reeds,
            unit,
            shore: shore as i32,
            peak,
            tops_of_the_land: mountain.iter().zip(&far).zip(&near).map(highest).collect(),
            tops_of_the_mountain: mountain,
            tops_of_the_far_hills: far,
            tops_of_the_near_hill: near,
            tops_of_the_grass: grass,
            pines: (0..PINES).map(pine).collect(),
            backdrops: Vec::new(),
        }
    }

    pub fn paint(&mut self, sight: &Sight, moment: Moment, tone_of_the_page: Tone) -> Vec<Tone> {
        const BEATS_FROM_BOLT_TO_BOLT: u32 = 34;
        const BEATS_OF_THE_LAMP: u32 = 14;
        let Moment { beat, is_still } = moment;
        let backdrop = self.backdrop(sight);
        let [wide, tall] = self.size.map(|size| size as i32);
        let mut picture = Picture::new(self, sight, Sheet { wide, tall, tones: backdrop.sky.clone() }, beat);
        let strikes_twice_in_a_row = matches!(beat % BEATS_FROM_BOLT_TO_BOLT, 0 | 1 | 4);
        let has_lightning = picture.air.has_lightning;
        let is_flash = has_lightning && strikes_twice_in_a_row && !is_still;
        picture.stars_and_overcast(is_flash);
        picture.clouds();
        picture.land_in_front_of_the_sky(&backdrop.land);
        picture.fog();
        picture.mast(is_still || beat % BEATS_OF_THE_LAMP < 8);
        picture.pines();
        picture.cabin();
        picture.waterline();
        picture.water();
        picture.boat();
        picture.rain();
        picture.snow();
        picture.wind();
        if is_flash || (has_lightning && is_still) {
            picture.bolt(beat / BEATS_FROM_BOLT_TO_BOLT);
        }
        picture.grass_and_reeds(tone_of_the_page);
        picture.sheet.tones
    }

    fn backdrop(&mut self, sight: &Sight) -> Rc<Backdrop> {
        const MOST_AS_ONE_WEATHER_TAKES_OVER_FROM_ANOTHER: usize = 2;
        if let Some(known) = self.backdrops.iter().find(|backdrop| backdrop.sight == *sight) {
            return known.clone();
        }
        let still = Moment::STILL.beat;
        let mut sky = Picture::new(self, sight, Sheet::dark(self.size), still);
        sky.sky();
        let mut land = Picture::new(self, sight, Sheet::dark(self.size), still);
        land.mountain();
        land.hills();
        let backdrop = Rc::new(Backdrop { sight: *sight, sky: sky.sheet.tones, land: land.sheet.tones });
        self.backdrops.truncate(MOST_AS_ONE_WEATHER_TAKES_OVER_FROM_ANOTHER - 1);
        self.backdrops.insert(0, backdrop.clone());
        backdrop
    }

    fn rows_above_the_water(&self) -> std::ops::RangeInclusive<i32> {
        0..=self.shore.min(self.size[1] as i32 - 1)
    }
}

struct Picture<'a> {
    loch: &'a Loch,
    sheet: Sheet,
    air: Air,
    light: Light,
    time: f32,
}

impl<'a> Picture<'a> {
    fn new(loch: &'a Loch, sight: &Sight, sheet: Sheet, beat: u32) -> Picture<'a> {
        let air = Air::of(sight.weather);
        Picture { loch, sheet, air, light: Light::new(loch, sight, air), time: beat as f32 }
    }

    fn is_dim(&self) -> bool {
        self.light.is_dark || self.air.overcast > 0.0
    }

    fn count_for_this_size(&self, count: f32) -> i32 {
        let area = self.sheet.wide as f32 * self.sheet.tall as f32;
        (count * (area / (WIDTH_THAT_ALL_COUNTS_ARE_FOR * HEIGHT_THAT_ALL_SIZES_ARE_FOR))) as i32
    }
}

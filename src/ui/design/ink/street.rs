use super::look::{INK, PAPER};
use crate::interpolation::lerp;
use crate::map::webp::{self, Picture};
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::palette::{Rgb, rgb};
use crate::ui::shader::{Parameters, Source};
use crate::units::ZeroToOne;
use rune::{El, ImageFilter, Pixels, el};

pub const WIDE: f32 = 344.0;
pub const TALL: f32 = 420.0;
pub const TALL_OF_THE_ROOFS: f32 = 226.0;
pub const X_ABOVE_THE_ROAD: f32 = 168.0;

static STREET: Source = Source::new(concat!(include_str!("hills_of_chance.wgsl"), include_str!("street.wgsl")), &[]);

pub const SUNLIGHT: Rgb = rgb(0xDDA93F);
const LAMPLIGHT: Rgb = rgb(0xE3B24A);
const PENCIL: Rgb = rgb(0x85827A);
const FAINT_PENCIL: Rgb = rgb(0x5B5954);
const SKY_IN_MIST: Rgb = rgb(0xABAAA5);
const SKY_IN_MIST_AT_NIGHT: Rgb = rgb(0x363638);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawing {
    Sunny,
    Dull,
    Wet,
    Icy,
    Snowy,
    Misty,
    Night,
    WetNight,
    IcyNight,
    SnowyNight,
    MistyNight,
}

impl Drawing {
    pub fn under(sight: &Sight) -> Drawing {
        let is_dark = sight.is_dark;
        let of_the_time = |by_day, at_night| if is_dark { at_night } else { by_day };
        match sight.weather {
            Weather::Clear | Weather::Partly | Weather::Hot | Weather::Cold => {
                of_the_time(Drawing::Sunny, Drawing::Night)
            }
            Weather::Cloudy | Weather::Wind => of_the_time(Drawing::Dull, Drawing::Night),
            Weather::Drizzle | Weather::Rain | Weather::Storm => of_the_time(Drawing::Wet, Drawing::WetNight),
            Weather::Ice => of_the_time(Drawing::Icy, Drawing::IcyNight),
            Weather::Snow => of_the_time(Drawing::Snowy, Drawing::SnowyNight),
            Weather::Fog => of_the_time(Drawing::Misty, Drawing::MistyNight),
        }
    }

    pub fn picture(self) -> Picture {
        let file: &[u8] = match self {
            Drawing::Sunny => include_bytes!("../../../../assets/ink/sunny.webp"),
            Drawing::Dull => include_bytes!("../../../../assets/ink/dull.webp"),
            Drawing::Wet => include_bytes!("../../../../assets/ink/wet.webp"),
            Drawing::Icy => include_bytes!("../../../../assets/ink/icy.webp"),
            Drawing::Snowy => include_bytes!("../../../../assets/ink/snowy.webp"),
            Drawing::Misty => include_bytes!("../../../../assets/ink/misty.webp"),
            Drawing::Night => include_bytes!("../../../../assets/ink/night.webp"),
            Drawing::WetNight => include_bytes!("../../../../assets/ink/wet-night.webp"),
            Drawing::IcyNight => include_bytes!("../../../../assets/ink/icy-night.webp"),
            Drawing::SnowyNight => include_bytes!("../../../../assets/ink/snowy-night.webp"),
            Drawing::MistyNight => include_bytes!("../../../../assets/ink/misty-night.webp"),
        };
        unpacked(file)
    }
}

pub fn roofs() -> Picture {
    unpacked(include_bytes!("../../../../assets/ink/roofs.webp"))
}

fn unpacked(file: &[u8]) -> Picture {
    let picture = webp::unpack(file).expect("a drawing that ships with the app");
    let (dots, _) = picture.bytes.as_chunks::<3>();
    let (pairs, _) = dots.as_chunks::<2>();
    let bytes = pairs.iter().flat_map(|&pair| texel_of_two_dots(pair)).collect();
    Picture { width: picture.width / 2, height: picture.height, channels: 4, bytes }
}

const SHADES_AFTER_THE_FIRST: u32 = 60;
const STEPS_OF_THE_SKY_AND_THE_SPOT: u32 = 7;

fn texel_of_two_dots(pair: [[u8; 3]; 2]) -> [u8; 4] {
    let level = |value: u8, levels: u32| (u32::from(value) * levels + 127) / 255;
    let [left, right] = pair.map(|[shade, sky, spot]| {
        let [sky, spot] = [sky, spot].map(|share| level(share, STEPS_OF_THE_SKY_AND_THE_SPOT));
        level(shade, SHADES_AFTER_THE_FIRST) << 6 | sky << 3 | spot
    });
    let [_, first, second, third] = (left << 12 | right).to_be_bytes();
    [first, second, third, u8::MAX]
}

#[derive(Clone, Copy, Debug)]
struct Disc {
    middle: [f32; 2],
    radius: f32,
    rings: usize,
    first_ring: f32,
}

fn spot(sight: &Sight) -> Rgb {
    const EVENING: Rgb = rgb(0xCF6A42);
    if sight.is_dark {
        return LAMPLIGHT;
    }
    let by_day = match sight.weather {
        Weather::Clear | Weather::Partly => SUNLIGHT,
        Weather::Cloudy => rgb(0x91948B),
        Weather::Drizzle => rgb(0x8C9CA1),
        Weather::Rain => rgb(0x7C8B91),
        Weather::Storm => rgb(0x4C4C68),
        Weather::Snow => rgb(0x7F93A0),
        Weather::Ice => rgb(0x7FA4A0),
        Weather::Fog => rgb(0xD9B45E),
        Weather::Wind => rgb(0x8C9C7B),
        Weather::Hot => rgb(0xDE6F3C),
        Weather::Cold => rgb(0x96AFBA),
    };
    by_day.mix(EVENING, sight.warmth_of_the_evening())
}

fn sky(sight: &Sight) -> Rgb {
    match (sight.weather, sight.is_dark) {
        (Weather::Fog, false) => SKY_IN_MIST,
        (Weather::Fog, true) => SKY_IN_MIST_AT_NIGHT,
        (_, true) => INK,
        (_, false) => spot(sight),
    }
}

pub fn ink_on_the_sky(sight: &Sight) -> Rgb {
    let sky = sky(sight);
    if INK.contrast(sky) > PAPER.contrast(sky) { INK } else { PAPER }
}

fn sun_or_moon(sight: &Sight) -> Option<Disc> {
    const HIGHEST: f32 = 200.0;
    const ON_THE_HORIZON: f32 = 243.0;
    const SUN: f32 = 31.0;
    const MOON: Disc = Disc { middle: [188.0, 150.0], radius: 27.0, rings: 0, first_ring: 0.0 };
    const BETWEEN_TWO_BANKS_OF_CLOUD: f32 = 188.0;
    if sight.is_dark {
        return match sight.weather {
            Weather::Partly => Some(Disc { middle: [186.0, BETWEEN_TWO_BANKS_OF_CLOUD - 6.0], ..MOON }),
            Weather::Clear | Weather::Hot | Weather::Wind => Some(MOON),
            Weather::Cold => Some(Disc { middle: [186.0, 164.0], radius: 21.0, rings: 1, first_ring: 15.0 }),
            _ => None,
        };
    }
    let middle = [X_ABOVE_THE_ROAD, lerp(ON_THE_HORIZON, HIGHEST, sight.height_of_the_sun())];
    let sun = Disc { middle, radius: SUN, rings: 0, first_ring: 0.0 };
    match sight.weather {
        Weather::Clear => Some(sun),
        Weather::Partly => {
            Some(Disc { middle: [X_ABOVE_THE_ROAD, middle[1].max(BETWEEN_TWO_BANKS_OF_CLOUD)], radius: 27.0, ..sun })
        }
        Weather::Hot => Some(Disc { radius: 41.0, rings: 3, first_ring: 10.0, ..sun }),
        Weather::Cold => Some(Disc { radius: 19.0, rings: 1, first_ring: 20.0, ..sun }),
        _ => None,
    }
}

const FAR_AWAY: [f32; 4] = [-1000.0; 4];

pub struct Window<'a> {
    pub size: [f32; 2],
    pub zoom: f32,
    pub seen_from: [f32; 2],
    pub drawn_from: [f32; 2],
    pub times_the_sun: f32,
    pub has_streaks: bool,
    pub drawing: &'a Pixels,
    pub temperature: Option<[f32; 4]>,
    pub is_moving: bool,
}

pub fn view(sight: &Sight, window: Window) -> El {
    let Window {
        size: [wide, tall],
        zoom,
        seen_from,
        drawn_from,
        times_the_sun,
        has_streaks,
        drawing,
        temperature,
        is_moving,
    } = window;
    let (weather, is_dark) = (sight.weather, sight.is_dark);
    let share = |is_there: bool| -> [ZeroToOne; 1] { [f32::from(u8::from(is_there))] };
    let disc = sun_or_moon(sight);
    let sun = disc.map_or([0.0; 3], |disc| [disc.middle[0], disc.middle[1], disc.radius * times_the_sun]);
    let (rain, size_of_the_rain) = match weather {
        Weather::Rain => (1.0, 1.0),
        Weather::Storm => (0.9, 1.25),
        Weather::Drizzle => (0.85, 0.5),
        Weather::Ice => (0.9, 0.38),
        _ => (0.0, 1.0),
    };
    let has_an_open_night_sky =
        is_dark && matches!(weather, Weather::Clear | Weather::Partly | Weather::Hot | Weather::Cold | Weather::Wind);
    let lines_in_the_sky = match weather {
        _ if !is_dark => PAPER,
        Weather::Partly => PENCIL,
        _ => FAINT_PENCIL,
    };
    let shader = Parameters::default()
        .with("ZOOM", &[zoom])
        .with("SHADES", &[SHADES_AFTER_THE_FIRST as f32])
        .with("STEPS", &[STEPS_OF_THE_SKY_AND_THE_SPOT as f32])
        .with("SEEN_FROM", &seen_from)
        .with("DRAWN_FROM", &drawn_from)
        .with("INK", &INK.0)
        .with("PAPER", &PAPER.0)
        .with("SPOT", &spot(sight).0)
        .with("SKY", &sky(sight).0)
        .with("LINES_IN_THE_SKY", &lines_in_the_sky.0)
        .with("SUN", &sun)
        .with("RINGS", &[disc.map_or(0.0, |disc| disc.rings as f32)])
        .with("FIRST_RING", &[disc.map_or(0.0, |disc| disc.first_ring)])
        .with("STARS", &share(has_an_open_night_sky))
        .with(
            "STREAKS",
            &share(has_streaks && matches!(weather, Weather::Cloudy | Weather::Snow | Weather::Ice | Weather::Drizzle)),
        )
        .with("BANKS", &share(weather == Weather::Partly))
        .with("IS_A_BROKEN_HALO", &share(weather == Weather::Cold && is_dark))
        .with("TEMPERATURE", &temperature.unwrap_or(FAR_AWAY))
        .with("GLOOM", &share(weather == Weather::Storm && !is_dark))
        .with("BOLT", &share(weather == Weather::Storm))
        .with("WIND", &share(weather == Weather::Wind))
        .with("MIST", &[if weather == Weather::Fog { 0.55 } else { 0.0 }])
        .with("RAIN", &[rain * if is_dark { 0.75 } else { 1.0 }])
        .with("SIZE_OF_THE_RAIN", &[size_of_the_rain])
        .with("SNOW", &share(weather == Weather::Snow))
        .of(&STREET)
        .texture(drawing);
    let has_something_that_moves = !matches!(weather, Weather::Clear | Weather::Hot | Weather::Cold);
    let shader = if is_moving && has_something_that_moves { shader.with_clock() } else { shader };
    el().size(wide, tall).image_filter(ImageFilter::Nearest).shader(shader)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_WEATHER: [Weather; 12] = [
        Weather::Clear,
        Weather::Partly,
        Weather::Cloudy,
        Weather::Drizzle,
        Weather::Rain,
        Weather::Storm,
        Weather::Snow,
        Weather::Ice,
        Weather::Fog,
        Weather::Wind,
        Weather::Hot,
        Weather::Cold,
    ];

    fn at_noon(weather: Weather) -> Sight {
        Sight { weather, from_sunrise_to_sunset: 0.5, from_sunset_to_sunrise: 0.0, is_dark: false }
    }

    #[test]
    fn the_temperature_is_readable_under_every_sky() {
        let hours = [0.0, 0.02, 0.05, 0.1, 0.5, 0.9, 0.95, 0.98, 1.0];
        for weather in EVERY_WEATHER {
            for from_sunrise_to_sunset in hours {
                for is_dark in [false, true] {
                    let sight = Sight { from_sunrise_to_sunset, is_dark, ..at_noon(weather) };
                    let contrast = ink_on_the_sky(&sight).contrast(sky(&sight));
                    assert!(contrast >= 4.5, "{weather:?} at {from_sunrise_to_sunset}, dark {is_dark}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn the_paper_stands_out_from_every_sky() {
        const LEAST: f32 = 1.45;
        for weather in EVERY_WEATHER {
            let contrast = PAPER.contrast(sky(&at_noon(weather)));
            assert!(contrast >= LEAST, "{weather:?}: {contrast}");
        }
    }
}

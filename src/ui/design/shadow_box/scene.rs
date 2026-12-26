use super::look::FOOT_OF_THE_SCENE;
use super::outline::{foot_of_a_cloud, front, hill, long_cloud, ribbon};
use super::sheets::{Box, Circle, Cut, Falling, Lamp, Sheet, outline};
use crate::ui::design::sight::{Sight, Weather};
use crate::ui::palette::{Rgb, WHITE, rgb};
use crate::units::ZeroToOne;

#[derive(Clone, Copy)]
struct Papers {
    sky: u32,
    clouds: [u32; 2],
    hills: [u32; 3],
    front: u32,
}

const CLEAR: Papers =
    Papers { sky: 0xDCE4E0, clouds: [0xF4F3EC, 0xFBFAF4], hills: [0xD9E0DB, 0x8FA6AB, 0x35525F], front: 0xEDEFEA };
const HOT: Papers =
    Papers { sky: 0xF2DDBB, clouds: [0xFBEEDA, 0xFFF6E8], hills: [0xF3D6A4, 0xD8935A, 0x7E3F2E], front: 0xF8ECDB };
const COLD: Papers =
    Papers { sky: 0xDCE7F1, clouds: [0xEEF4F9, 0xFAFCFE], hills: [0xEAF1F7, 0xA3BED4, 0x3D6484], front: 0xEEF3F8 };
const WINDY: Papers =
    Papers { sky: 0xD3E0E2, clouds: [0xF4F7F4, 0xD9E6E6], hills: [0xCFDDD8, 0x7FA3A3, 0x2C5358], front: 0xE9EFEC };
const CLOUDY: Papers =
    Papers { sky: 0xD5DCDD, clouds: [0xEEF1EF, 0xD0D8DA], hills: [0xC6CECD, 0x8495A0, 0x3A4C58], front: 0xE2E6E6 };
const RAINY: Papers =
    Papers { sky: 0xB9C6CC, clouds: [0xA9B6BC, 0x4A5962], hills: [0xA3B0B6, 0x5F7079, 0x24323A], front: 0xCBD2D5 };
const DRIZZLY: Papers =
    Papers { sky: 0xC8D2D5, clouds: [0xC5CED1, 0x6B7A83], hills: [0xB4C0C2, 0x6E828A, 0x2C3E47], front: 0xD6DCDD };
const STORMY: Papers =
    Papers { sky: 0x9FA3B4, clouds: [0x9094A8, 0x393B4E], hills: [0x8C91A6, 0x4E5268, 0x1F2131], front: 0xC3C6D2 };
const SNOWY: Papers =
    Papers { sky: 0xD4DEE6, clouds: [0xE9EFF4, 0xD6E0E8], hills: [0xFBFCFD, 0xDCE6EE, 0x9DB4C6], front: 0xF4F7F9 };
const ICY: Papers =
    Papers { sky: 0xC2D2DA, clouds: [0xB9C8D0, 0x647985], hills: [0xDDEBF0, 0x9CBBC8, 0x426677], front: 0xDCE7EC };
const FOGGY: Papers =
    Papers { sky: 0xE4E5E1, clouds: [0xE9EAE6, 0xD6D9D6], hills: [0xDFE2DF, 0xC2CAC9, 0x8E9D9F], front: 0xE8EAE7 };
const NIGHT: Papers =
    Papers { sky: 0x28344D, clouds: [0x34425F, 0x1B2438], hills: [0x66758F, 0x38465F, 0x192133], front: 0x141C2E };

const NO_LIGHT: Rgb = rgb(0x000000);
const HILLS: usize = 11;

fn papers_of(weather: Weather) -> Papers {
    match weather {
        Weather::Clear | Weather::Partly => CLEAR,
        Weather::Hot => HOT,
        Weather::Cold => COLD,
        Weather::Wind => WINDY,
        Weather::Cloudy => CLOUDY,
        Weather::Rain => RAINY,
        Weather::Drizzle => DRIZZLY,
        Weather::Storm => STORMY,
        Weather::Snow => SNOWY,
        Weather::Ice => ICY,
        Weather::Fog => FOGGY,
    }
}

impl Papers {
    fn at_night(self) -> Papers {
        const SHARE_OF_THE_NIGHT: ZeroToOne = 0.78;
        let dark = |by_day: u32, by_night: u32| -> u32 {
            let [r, g, b] = rgb(by_day).mix(rgb(by_night), SHARE_OF_THE_NIGHT).bytes();
            u32::from_be_bytes([0, r, g, b])
        };
        Papers {
            sky: dark(self.sky, 0x101829),
            clouds: [dark(self.clouds[0], 0x434F6E), dark(self.clouds[1], 0x141C30)],
            hills: std::array::from_fn(|i| dark(self.hills[i], NIGHT.hills[i])),
            front: NIGHT.front,
        }
    }
}

fn letting_through(paper: Rgb, share: ZeroToOne) -> Rgb {
    Rgb::from_linear(paper.linear().map(|light| light * (1.0 - share)))
}

struct Light {
    lamps: [Lamp; 2],
    air: [f32; 3],
}

fn lamp(at: [f32; 3], towards: [f32; 3], wide: f32, watts: f32, color: u32) -> Lamp {
    let place = |[x, y, z]: [f32; 3]| [x * 100.0, 400.0 - y * 100.0, z * 100.0];
    Lamp {
        at: place(at),
        towards: place(towards),
        wide: wide * 100.0,
        light: rgb(color).linear().map(|light| light * watts),
    }
}

fn air(color: u32, strength: f32) -> [f32; 3] {
    rgb(color).linear().map(|light| light * strength)
}

fn light_of(sight: &Sight) -> Light {
    if sight.is_dark {
        return Light {
            lamps: [
                lamp([5.5, -3.5, 9.0], [0.0, -0.2, -2.0], 2.4, 1050.0, 0xB9C9EC),
                lamp([-3.0, 8.0, 7.0], [0.0, 0.0, -2.0], 5.0, 150.0, 0x8FA5D6),
            ],
            air: air(0x33415F, 0.55),
        };
    }
    match sight.weather {
        Weather::Clear | Weather::Partly | Weather::Hot | Weather::Cold | Weather::Wind => Light {
            lamps: [
                lamp([-6.0, -3.0, 6.0], [0.0, 0.0, -2.0], 2.0, 520.0, 0xFFF3E0),
                lamp([3.0, 7.0, 8.0], [0.0, 1.0, -2.0], 4.0, 260.0, 0xEAF3FA),
            ],
            air: air(0xDCE8F0, 0.5),
        },
        _ => Light {
            lamps: [
                lamp([-6.0, -3.0, 7.0], [0.0, 0.0, -2.0], 4.0, 330.0, 0xE4EEF5),
                lamp([-3.0, 8.0, 7.0], [0.0, 0.0, -2.0], 6.0, 300.0, 0xE4EEF5),
            ],
            air: air(0xB9C8D2, 0.5),
        },
    }
}

fn hills(papers: &Papers, warmth: ZeroToOne, through: Rgb) -> impl Iterator<Item = Sheet> {
    const EVENING: [Rgb; 3] = [rgb(0xF2C2A0), rgb(0xA7788A), rgb(0x3B3A5C)];
    let ends: [Rgb; 3] = std::array::from_fn(|i| rgb(papers.hills[i]).mix(EVENING[i], warmth));
    (0..HILLS).map(move |i| {
        let near = i as f32 / (HILLS - 1) as f32;
        let paper = if near < 0.5 { ends[0].mix(ends[1], near * 2.0) } else { ends[1].mix(ends[2], near * 2.0 - 1.0) };
        Sheet {
            cut: Cut::Below(outline(|x| hill(near, i as f32, x))),
            behind_the_front: 370.0 - 300.0 * near,
            paper: letting_through(paper, 0.09),
            light_through_it: through,
        }
    })
}

fn front_sheet(paper: Rgb, light_through_it: Rgb) -> Sheet {
    let cut = Cut::Below(outline(front));
    Sheet { cut, behind_the_front: 0.0, paper: letting_through(paper, 0.08), light_through_it }
}

const X_OF_THE_SUN: f32 = 246.0;

fn rings_of_the_sun(sight: &Sight, papers: &Papers, warmth: ZeroToOne) -> Vec<Sheet> {
    const USUAL: [f32; 4] = [43.0, 60.0, 82.0, 110.0];
    const LIGHT: [u32; 4] = [0xBC7612, 0x5A3900, 0x424227, 0x4A554D];
    const LIGHT_OF_THE_EVENING: [u32; 4] = [0xD0591C, 0x7A2F12, 0x4A2A1C, 0x3A2A28];
    const PAPERS: [u32; 3] = [0xFBE3B0, 0xF1E3C2, 0xE6E5D6];
    const OF_A_HOT_SUN_CLEAR_OF_THE_WORDS: [f32; 4] = [55.0, 76.0, 97.0, 114.0];
    let radii = match sight.weather {
        Weather::Hot => OF_A_HOT_SUN_CLEAR_OF_THE_WORDS,
        Weather::Cold => USUAL.map(|radius| radius * 0.74),
        _ => USUAL,
    };
    let middle = [X_OF_THE_SUN, height_of_the_sun(sight)];
    let outer = rgb(PAPERS[2]).mix(rgb(papers.sky), if sight.weather == Weather::Hot { 0.85 } else { 0.0 });
    let papers = [rgb(PAPERS[0]), rgb(PAPERS[1]), outer, rgb(papers.sky)];
    (0..radii.len())
        .map(|i| {
            let light = rgb(LIGHT[i]).mix(rgb(LIGHT_OF_THE_EVENING[i]), warmth);
            let light = if sight.weather == Weather::Hot && i > 1 { rgb(0x664C2E) } else { light };
            let light = if sight.weather == Weather::Cold { light.mix(rgb(0x4C5A64), 0.75) } else { light };
            Sheet {
                cut: Cut::RoundHole(Circle { middle, radius: radii[i] }),
                behind_the_front: 500.0 - 30.0 * i as f32,
                paper: letting_through(papers[i].mix(rgb(0xF0B79A), warmth * 0.7), 0.35),
                light_through_it: light,
            }
        })
        .collect()
}

fn height_of_the_sun(sight: &Sight) -> f32 {
    const HIGHEST: f32 = 196.0;
    const ON_THE_HORIZON: f32 = 306.0;
    ON_THE_HORIZON + (HIGHEST - ON_THE_HORIZON) * sight.height_of_the_sun()
}

fn sky_with_the_moon(papers: &Papers) -> Sheet {
    const MOON: Circle = Circle { middle: [252.0, 170.0], radius: 46.0 };
    const BITE: Circle = Circle { middle: [272.8, 158.0], radius: 39.7 };
    Sheet {
        cut: Cut::Crescent(MOON, BITE),
        behind_the_front: 490.0,
        paper: letting_through(rgb(papers.sky), 0.16),
        light_through_it: rgb(0x030406),
    }
}

fn clouds(papers: &Papers, count: usize) -> Vec<Sheet> {
    let last = 4;
    (last + 1 - count..=last)
        .map(|i| {
            let near = i as f32 / last as f32;
            Sheet {
                cut: Cut::Above(outline(|x| foot_of_a_cloud(i, x))),
                behind_the_front: 460.0 - 36.0 * i as f32,
                paper: letting_through(rgb(papers.clouds[0]).mix(rgb(papers.clouds[1]), near), 0.24),
                light_through_it: NO_LIGHT,
            }
        })
        .collect()
}

fn closed_sky(sight: &Sight, papers: &Papers) -> Sheet {
    let light = match sight.weather {
        _ if sight.is_dark => 0x0A0E18,
        Weather::Fog => 0x868A86,
        Weather::Storm => 0x3B3A4C,
        _ => 0x30444D,
    };
    Sheet {
        cut: Cut::Whole,
        behind_the_front: 500.0,
        paper: letting_through(rgb(papers.sky), 0.45),
        light_through_it: rgb(light),
    }
}

fn torn_by_lightning(sky: Sheet) -> Sheet {
    const TEAR: [[f32; 2]; 6] =
        [[270.0, 160.0], [262.0, 212.0], [276.0, 246.0], [250.0, 279.0], [255.0, 312.0], [228.0, 362.0]];
    Sheet { cut: Cut::Torn(TEAR), ..sky }
}

fn mist(papers: &Papers, is_dark: bool) -> [Sheet; 2] {
    [0, 1].map(|i| Sheet {
        cut: Cut::Mist {
            middle: outline(|x| [352.0, 446.0][i] + 0.4 * (ribbon(i, x) - ribbon(i, 180.0))),
            half: [40.0, 46.0][i],
        },
        behind_the_front: [265.0, 145.0][i],
        paper: letting_through(if is_dark { rgb(0x2A303B) } else { rgb(papers.clouds[i]) }, 0.1),
        light_through_it: rgb(if is_dark { 0x2B313B } else { 0x3E423F }),
    })
}

fn brightness_of(sight: &Sight, is_dimmed: bool) -> f32 {
    match sight.weather {
        Weather::Cloudy if sight.is_dark => 1.5,
        Weather::Rain | Weather::Drizzle | Weather::Storm | Weather::Ice | Weather::Fog if sight.is_dark => 1.3,
        _ if sight.is_dark => 1.0,
        Weather::Cold | Weather::Fog | Weather::Snow if is_dimmed => 0.76 * brightness_of(sight, false),
        Weather::Cloudy => 1.6,
        Weather::Fog => 1.8,
        Weather::Snow => 1.72,
        Weather::Ice => 1.08,
        Weather::Drizzle => 1.05,
        _ => 1.0,
    }
}

const FROM_THE_SUN_UP_TO_THE_MOON: f32 = 20.0;
const SHARE_OF_THE_LIGHT_IN_DARK_MODE: [f32; 3] = [0.24, 0.30, 0.40];
const FRONT_IN_DARK_MODE: u32 = 0x56656D;

fn in_dark_mode(light: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| light[i] * SHARE_OF_THE_LIGHT_IN_DARK_MODE[i])
}

pub fn scene(sight: &Sight, is_in_dark_mode: bool) -> Box {
    let is_dark = sight.is_dark;
    let is_dimmed = is_in_dark_mode && !is_dark;
    let by_day = papers_of(sight.weather);
    let papers = match sight.weather {
        Weather::Clear | Weather::Hot | Weather::Cold if is_dark => NIGHT,
        _ if is_dark => by_day.at_night(),
        _ => by_day,
    };
    let (warmth, brightness) = (sight.warmth_of_the_evening(), brightness_of(sight, is_dimmed));
    let has_an_open_sky =
        matches!(sight.weather, Weather::Clear | Weather::Partly | Weather::Hot | Weather::Cold | Weather::Wind);
    let mut sheets = match sight.weather {
        Weather::Storm => vec![torn_by_lightning(closed_sky(sight, &papers))],
        _ if !has_an_open_sky => vec![closed_sky(sight, &papers)],
        _ if is_dark => vec![sky_with_the_moon(&papers)],
        _ => rings_of_the_sun(sight, &papers, warmth),
    };
    let lift = if is_dark { FROM_THE_SUN_UP_TO_THE_MOON } else { 0.0 };
    match sight.weather {
        Weather::Partly => sheets.extend([0, 1].map(|i| Sheet {
            cut: Cut::Ribbon { middle: outline(|x| long_cloud(i, x) - lift), half: [25.0, 13.0][i] },
            behind_the_front: 405.0 - 18.0 * i as f32,
            paper: letting_through(rgb(papers.clouds[i]).mix(rgb(0xF6C9B0), warmth * 0.6), 0.06),
            light_through_it: NO_LIGHT,
        })),
        Weather::Wind => sheets.extend([0, 1].map(|i| Sheet {
            cut: Cut::Ribbon { middle: outline(|x| ribbon(i, x)), half: [9.0, 5.0][i] },
            behind_the_front: 405.0 - 18.0 * i as f32,
            paper: letting_through(rgb(papers.clouds[i]), 0.06),
            light_through_it: NO_LIGHT,
        })),
        Weather::Cloudy | Weather::Rain | Weather::Drizzle | Weather::Ice => sheets.extend(clouds(&papers, 5)),
        Weather::Snow | Weather::Storm => sheets.extend(clouds(&papers, 3)),
        Weather::Fog => {
            sheets.extend(clouds(&papers, 1));
            sheets.extend(mist(&papers, is_dark));
        }
        Weather::Clear | Weather::Hot | Weather::Cold => {}
    }
    let through = match sight.weather {
        _ if is_dark => rgb(0x020303),
        Weather::Fog => rgb(0x5E625F),
        _ => NO_LIGHT,
    };
    sheets.extend(hills(&papers, warmth, through));
    let of_the_front = rgb(if is_dimmed { FRONT_IN_DARK_MODE } else { papers.front });
    let of_the_front = Rgb::from_linear(of_the_front.linear().map(|light| light / brightness));
    sheets.push(front_sheet(of_the_front, if is_dark { rgb(0x070808) } else { NO_LIGHT }));
    const NARROWEST_RING_OF_THE_SKY: f32 = 78.0;
    if is_dimmed {
        const LIGHT_AROUND_THE_LAMP: f32 = 0.42;
        for sheet in &mut sheets {
            let light = sheet.light_through_it.linear();
            let light = match &sheet.cut {
                Cut::RoundHole(hole) if hole.radius < NARROWEST_RING_OF_THE_SKY => light,
                Cut::RoundHole(_) => light.map(|light| light * LIGHT_AROUND_THE_LAMP),
                _ => in_dark_mode(light),
            };
            sheet.light_through_it = Rgb::from_linear(light);
        }
    }
    sheets.sort_by(|a, b| b.behind_the_front.total_cmp(&a.behind_the_front));
    let falling = match sight.weather {
        Weather::Rain | Weather::Storm => Falling { rain: 1.0, size_of_the_rain: 1.0, snow: 0.0 },
        Weather::Ice => Falling { rain: 0.5, size_of_the_rain: 0.5, snow: 0.0 },
        Weather::Drizzle => Falling { rain: 0.5, size_of_the_rain: 0.3, snow: 0.0 },
        Weather::Snow => Falling { snow: 1.0, ..Falling::default() },
        _ => Falling::default(),
    };
    let Light { lamps, air } = light_of(sight);
    let light_on = |light: [f32; 3]| {
        let light = light.map(|light| light * brightness);
        if is_dimmed { in_dark_mode(light) } else { light }
    };
    let lamps = lamps.map(|lamp| Lamp { light: light_on(lamp.light), ..lamp });
    let air = light_on(air);
    Box {
        from_back_to_front: sheets,
        lamps,
        air,
        light_behind: if sight.weather == Weather::Storm { rgb(0xFFEFD2) } else { WHITE },
        falling,
        frost: if sight.weather == Weather::Ice { 0.75 } else { 0.0 },
        stars: is_dark && has_an_open_sky,
    }
}

pub fn relief(of: &Box) -> Box {
    const HILLS: usize = 3;
    const BETWEEN: f32 = 24.0;
    const SHARE_OF_THEIR_HEIGHT: f32 = 0.46;
    const SHARE_WITHOUT_SHADOWS_SO_WORDS_STAY_READABLE: f32 = 0.68;
    let foot = FOOT_OF_THE_SCENE;
    let front = &of.from_back_to_front[of.from_back_to_front.len() - 1];
    let even = of.color_of_the_front([180.0, foot]).linear();
    let paper = Sheet {
        paper: letting_through(front.paper, SHARE_WITHOUT_SHADOWS_SO_WORDS_STAY_READABLE),
        light_through_it: Rgb::from_linear(even.map(|light| light * SHARE_WITHOUT_SHADOWS_SO_WORDS_STAY_READABLE)),
        ..front.clone()
    };
    let hills = (0..HILLS).map(|i| {
        let near = i as f32 / (HILLS - 1) as f32;
        let up = move |x: f32| foot - (foot - hill(near, 3.0 * i as f32, x)) * SHARE_OF_THEIR_HEIGHT;
        let behind_the_front = BETWEEN * (HILLS - 1 - i) as f32;
        Sheet { cut: Cut::Below(outline(up)), behind_the_front, ..paper.clone() }
    });
    let back = Sheet { cut: Cut::Whole, behind_the_front: BETWEEN * HILLS as f32, ..paper.clone() };
    let from_back_to_front = std::iter::once(back).chain(hills).collect();
    Box { from_back_to_front, falling: Falling::default(), frost: 0.0, stars: false, ..of.clone() }
}

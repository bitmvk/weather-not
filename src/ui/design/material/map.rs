use crate::map::look::{Drawing, Lettering, Look, Paint, StandsOut, Terrain, part, width_of_a_line};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};

struct Tones {
    deep_sea: Rgb,
    sea: Rgb,
    shallows: Rgb,
    land: Rgb,
    green: Rgb,
    built: Rgb,
    road: Rgb,
    main_road: Rgb,
    line: Rgb,
}

const LIGHT_TONES: Tones = Tones {
    deep_sea: rgb(0xC4D9F8),
    sea: rgb(0xD2E3FB),
    shallows: rgb(0xE1ECFD),
    land: rgb(0xF8F6FF),
    green: rgb(0xD5E8D6),
    built: rgb(0xECE8F6),
    road: rgb(0xFFFFFF),
    main_road: rgb(0xC9BEF2),
    line: rgb(0x8E88A8),
};

const DARK_TONES: Tones = Tones {
    deep_sea: rgb(0x0A2338),
    sea: rgb(0x0F2D47),
    shallows: rgb(0x173A59),
    land: rgb(0x2F2E3B),
    green: rgb(0x2C4038),
    built: rgb(0x393748),
    road: rgb(0x55526A),
    main_road: rgb(0x8577C4),
    line: rgb(0x9A94B6),
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_TONES.land,
    water: LIGHT_TONES.sea,
    space_past_the_poles: LIGHT_TONES.deep_sea,
    lettering: lettering(rgb(0x1D1B26), rgb(0xFFFFFF)),
    draw: |terrain| draw(terrain, &LIGHT_TONES),
    lens: None,
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_TONES.land,
    water: DARK_TONES.sea,
    space_past_the_poles: DARK_TONES.deep_sea,
    lettering: lettering(rgb(0xECE6F5), rgb(0x14131C)),
    draw: |terrain| draw(terrain, &DARK_TONES),
    lens: None,
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let (font, stands_out) = (family::MATERIAL, StandsOut::ByItsOutline);
    Lettering { ink, around, font, times_the_size: 1.04, heaviest: 700.0, stands_out }
}

fn draw(terrain: &Terrain, tones: &Tones) -> Drawing {
    const SEA_STARTS: f32 = -26.0;
    const SHALLOWS_START: f32 = -9.0;
    let scale = terrain.pixels_per_point;
    let (is_close, streets) = (terrain.is_close(), terrain.streets.as_ref());
    let inland = terrain.points_inland();
    let rounded = inland.blurred(if is_close { 0.6 } else { 1.7 } * scale);
    let depths = inland.blurred(7.0 * scale);
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let here = terrain.pixel(x, y);
        let far_inland = rounded.at(x as f32, y as f32);
        let is_land = (far_inland * scale + 0.5).clamp(0.0, 1.0);
        let mut ground = tones.land;
        let mut over = Paint::NONE;
        if let Some(streets) = streets {
            ground = ground.mix(tones.built, part(&streets.built, here)).mix(tones.green, part(&streets.green, here));
            over = over.under(tones.road, part(&streets.small, here) * 0.8);
            over = over.under(tones.road, part(&streets.side, here));
            over = over.under(tones.main_road, part(&streets.main, here) * 0.75);
            over = over.under(tones.main_road, part(&streets.motorway, here)).times(is_land);
        } else {
            over = over.under(tones.line, width_of_a_line(far_inland, 0.35, scale) * 0.5);
        }
        over = over.under(tones.line, part(&terrain.borders, here) * 0.8);
        if is_land < 1.0 {
            let depth = depths.at(x as f32, y as f32);
            let is_past = |start: f32| ((depth - start) * scale + 0.5).clamp(0.0, 1.0);
            let sea = tones.deep_sea.mix(tones.sea, is_past(SEA_STARTS)).mix(tones.shallows, is_past(SHALLOWS_START));
            ground = sea.mix(ground, is_land);
        }
        (ground, over)
    })
}

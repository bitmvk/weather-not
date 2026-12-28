use crate::map::look::{Drawing, Lettering, Look, Paint, StandsOut, Terrain, part, rises, width_of_a_line};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, rgb};

struct Tones {
    sea: Rgb,
    shallows: Rgb,
    land: Rgb,
    inland: Rgb,
    green: Rgb,
    road: Rgb,
    main_road: Rgb,
    line: Rgb,
}

const LIGHT_TONES: Tones = Tones {
    sea: rgb(0xBCD6F2),
    shallows: rgb(0xD7E6F8),
    land: rgb(0xFCFCFD),
    inland: rgb(0xF0F1F4),
    green: rgb(0xDDEEDD),
    road: rgb(0xD9DCE3),
    main_road: rgb(0xB9C6DA),
    line: rgb(0x7D93B0),
};

const DARK_TONES: Tones = Tones {
    sea: rgb(0x050A11),
    shallows: rgb(0x10202F),
    land: rgb(0x2E2E33),
    inland: rgb(0x242428),
    green: rgb(0x23342B),
    road: rgb(0x45454C),
    main_road: rgb(0x5B6C85),
    line: rgb(0x8CA0BC),
};

pub static LIGHT: Look = Look {
    is_light: true,
    land: LIGHT_TONES.land,
    water: LIGHT_TONES.sea,
    space_past_the_poles: LIGHT_TONES.sea,
    lettering: lettering(rgb(0x17171A), rgb(0xFFFFFF)),
    draw: |terrain| draw(terrain, &LIGHT_TONES),
    lens: None,
};

pub static DARK: Look = Look {
    is_light: false,
    land: DARK_TONES.land,
    water: DARK_TONES.sea,
    space_past_the_poles: DARK_TONES.sea,
    lettering: lettering(rgb(0xFAFAFA), rgb(0x000000)),
    draw: |terrain| draw(terrain, &DARK_TONES),
    lens: None,
};

const fn lettering(ink: Rgb, around: Rgb) -> Lettering {
    let (font, stands_out) = (family::ONE_UI, StandsOut::ByItsOutline);
    Lettering { ink, around, font, times_the_size: 0.98, heaviest: 700.0, stands_out }
}

fn draw(terrain: &Terrain, tones: &Tones) -> Drawing {
    const SHALLOWS_START: f32 = -24.0;
    const WIDTH_OF_THE_BRIGHT_SHORE: f32 = 22.0;
    let scale = terrain.pixels_per_point;
    let streets = terrain.streets.as_ref();
    let inland = terrain.points_inland();
    let soft = inland.blurred(5.0 * scale);
    Drawing::pixel_by_pixel(terrain, |x, y| {
        let here = terrain.pixel(x, y);
        let is_land = part(&terrain.land, here);
        let softly_inland = soft.at(x as f32, y as f32);
        let sea = tones.sea.mix(tones.shallows, rises(SHALLOWS_START, 1.0, softly_inland));
        let mut over = Paint::NONE;
        let land = if let Some(streets) = streets {
            over = over.under(tones.road, part(&streets.small, here) * 0.7);
            over = over.under(tones.road, part(&streets.side, here));
            let main_road = part(&streets.main, here).max(part(&streets.motorway, here));
            over = over.under(tones.main_road, main_road).times(is_land);
            tones.land.mix(tones.inland, part(&streets.built, here)).mix(tones.green, part(&streets.green, here))
        } else {
            let coast = width_of_a_line(inland.at(x as f32, y as f32), 0.35, scale);
            over = over.under(tones.line, coast * 0.7);
            tones.land.mix(tones.inland, rises(0.0, WIDTH_OF_THE_BRIGHT_SHORE, softly_inland))
        };
        over = over.under(tones.line, part(&terrain.borders, here) * 0.7);
        (sea.mix(land, is_land), over)
    })
}

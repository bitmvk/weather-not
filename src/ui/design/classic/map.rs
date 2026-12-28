use crate::map::look::{Drawing, Lettering, Look, Paint, StandsOut, Terrain, part, rises, stripe, width_of_a_line};
use crate::ui::design::noise::{noise, noise_with_smaller_waves};
use crate::ui::fonts::family;
use crate::ui::palette::{Rgb, WHITE, rgb};

const SEA: Rgb = rgb(0x2A435C);
const PALER_SEA: Rgb = rgb(0x4B6986);
const LAND: Rgb = rgb(0x47627A);
const PALER_LAND: Rgb = rgb(0x6E8AA2);
const CHALK: Rgb = rgb(0xF2F6FA);
const GREEN_CHALK: Rgb = rgb(0x9CC7A6);
const YELLOW_CHALK: Rgb = rgb(0xFFD98F);
const BUILT_UP: Rgb = rgb(0x90A5B8);

pub static LOOK: Look = Look {
    is_light: false,
    land: LAND,
    water: SEA,
    space_past_the_poles: rgb(0x1C3044),
    lettering: Lettering {
        ink: WHITE,
        around: rgb(0x0E1C2C),
        font: family::BARRYS_NEATEST_HAND,
        times_the_size: 1.12,
        heaviest: 400.0,
        stands_out: StandsOut::ByItsOutline,
    },
    draw,
    lens: None,
};

const FURTHEST_THE_HAND_STRAYS: f32 = 1.6;
const REACH_OF_CHALK_FROM_THE_COAST: f32 = 3.0;

fn shake(x: f32, y: f32, which: f32) -> f32 {
    (noise(x / 7.0 + which, y / 7.0) - 0.5) * 2.4 + (noise(x / 2.6, y / 2.6 + which) - 0.5) * 0.7
}

fn draw(terrain: &Terrain) -> Drawing {
    const STEEPNESS_OF_THE_SCRIBBLE: f32 = 0.62;
    const BETWEEN_SCRIBBLES: f32 = 5.2;
    const BETWEEN_GREEN_LINES: f32 = 4.4;
    let scale = terrain.pixels_per_point;
    let (is_close, streets) = (terrain.is_close(), terrain.streets.as_ref());
    let inland = terrain.points_inland().blurred(if is_close { 0.0 } else { 0.8 * scale });
    let [aside, down] = [3.0, 43.0].map(|which| terrain.smooth(2, |x, y| shake(x, y, which) * scale));
    let strokes = terrain.smooth(4, |x, y| shake(x, y, 9.0));
    let clouds = terrain.smooth(16, |x, y| noise_with_smaller_waves(x / 90.0, y / 60.0) - 0.5);
    let press = terrain.smooth(4, |x, y| 0.62 + 0.38 * noise(x / 11.0 + 5.0, y / 11.0));
    let breadth = terrain.smooth(8, |x, y| if is_close { 0.0 } else { 0.5 } + 0.5 * noise(x / 16.0, y / 16.0 + 8.0));
    let strength_of_the_coast = if is_close { 0.35 } else { 1.0 };

    Drawing::pixel_by_pixel(terrain, |x, y| {
        let (left, top) = (x as f32, y as f32);
        let [px, py] = terrain.points_in_the_world(left, top);
        let (at_x, at_y) = (left + aside.at(left, top), top + down.at(left, top));
        let here = terrain.pixel_near(at_x, at_y);
        let far_inland = inland.at(at_x, at_y);
        let cloud = clouds.at(left, top);
        let is_land = rises(-0.6, 0.6, far_inland);

        let mut ground = SEA.mix(PALER_SEA, 0.28 + 0.5 * cloud);
        if is_land > 0.0 {
            let slope = (px + py * STEEPNESS_OF_THE_SCRIBBLE) / BETWEEN_SCRIBBLES + strokes.at(left, top) * 0.12;
            let scribble = stripe(slope, BETWEEN_SCRIBBLES, 0.55, scale);
            let mut land = LAND.mix(PALER_LAND, 0.12 + 0.25 * cloud);
            if scribble > 0.0 {
                let along = noise((px * STEEPNESS_OF_THE_SCRIBBLE - py) / 34.0, slope.floor() * 1.7);
                land = land.mix(CHALK, scribble * rises(0.34, 0.6, along) * 0.15);
            }
            if let Some(streets) = streets {
                let (green, built) = (part(&streets.green, here), part(&streets.built, here));
                if green > 0.0 {
                    let across = (px - py * 0.7) / BETWEEN_GREEN_LINES + strokes.at(left, top) * 0.1;
                    let green_lines = stripe(across, BETWEEN_GREEN_LINES, 0.5, scale);
                    land = land.mix(GREEN_CHALK, green * (0.10 + 0.32 * green_lines));
                }
                if built > 0.0 {
                    land = land.mix(BUILT_UP, built * 0.16);
                }
            }
            ground = ground.mix(land, is_land);
        }

        let press = press.at(left, top);
        let mut chalk = Paint::NONE;
        if far_inland.abs() < REACH_OF_CHALK_FROM_THE_COAST {
            let coast = width_of_a_line(far_inland, breadth.at(left, top), scale);
            chalk = chalk.under(CHALK, coast * press * strength_of_the_coast);
        }
        if !is_close && far_inland.abs() < REACH_OF_CHALK_FROM_THE_COAST + 2.0 * FURTHEST_THE_HAND_STRAYS {
            let strays_the_other_way = inland.at(left + (at_y - top), top + (at_x - left));
            let drawn_again = width_of_a_line(strays_the_other_way - 1.1, 0.35, scale);
            chalk = chalk.under(CHALK, drawn_again * 0.32 * press);
        }
        let border = part(&terrain.borders, here);
        if border > 0.0 {
            let dash = rises(0.36, 0.44, noise(px / 4.2, py / 4.2));
            chalk = chalk.under(CHALK, border * 0.75 * dash);
        }
        if let Some(streets) = streets {
            chalk = chalk.under(CHALK, part(&streets.small, here) * 0.26);
            chalk = chalk.under(CHALK, part(&streets.side, here) * 0.42 * press);
            chalk = chalk.under(CHALK, part(&streets.main, here) * 0.62 * press);
            chalk = chalk.under(YELLOW_CHALK, part(&streets.motorway, here) * 0.85);
        }
        (ground, chalk)
    })
}

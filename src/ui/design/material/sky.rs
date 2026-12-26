use super::shapes::Outline;
use crate::appearance::Appearance;
use crate::ui::design::chart::mesh_as_a_fill_leaves_notches_in_a_tall_curve;
use crate::ui::design::grouped::Climate;
use crate::ui::palette::{Mood, Rgb, rgb};
use crate::ui::sky;
use crate::units::ZeroToOne;
use rune::{Color, El, LineCap, Shape, canvas, el};
use std::f32::consts::{PI, TAU};

const LIGHT: Climate<5> = Climate {
    clear: [0xA9D5FF, 0xDFF0FF, 0x7DBBFF, 0xFFD143, 0xFFFFFF],
    hot: [0xFFC48A, 0xFFEBD4, 0xFFA05A, 0xFFD143, 0xFFFFFF],
    grey: [0xA8CBEE, 0xDCEAF8, 0x7FAEDF, 0xF1F8FF, 0x2F74BD],
    fog: [0xB8D6D4, 0xE1F0ED, 0x8FBAB5, 0xF3FBF9, 0xFFFFFF],
    snow: [0xB5CDFF, 0xE4EDFF, 0x8FB0F8, 0xF4F8FF, 0xFFFFFF],
    storm: [0xBDB3EA, 0xE6E0FA, 0x9183DB, 0xFFD143, 0x5B49B8],
    sun_on_the_horizon: [0xFFB59F, 0xFFE4D0, 0xFF8C73, 0xFFD143, 0xFFFFFF],
    night: [0xAAB0F8, 0xDBDDFF, 0x7F88EE, 0xFFF0B8, 0x5F6AE0],
};

const DARK: Climate<5> = Climate {
    clear: [0x005590, 0x083A5E, 0x0A62A6, 0xFFC54A, 0xDCEEFF],
    hot: [0x742E0C, 0x28150C, 0xB5501A, 0xFFC54A, 0xFFE6D0],
    grey: [0x1F4263, 0x0F1D2A, 0x3F78AD, 0x9CC3E8, 0x8CCBFF],
    fog: [0x2F4643, 0x131D1C, 0x55807A, 0xA9CCC6, 0xCFE6E2],
    snow: [0x26428A, 0x101A34, 0x4E74CC, 0xC2D3FF, 0xF2F6FF],
    storm: [0x3A2E70, 0x18132E, 0x6D5BC4, 0xFFC54A, 0xB9ABFF],
    sun_on_the_horizon: [0x7A2B42, 0x29121D, 0xB84A60, 0xFFC54A, 0xFFE0D6],
    night: [0x1A1C66, 0x0C0E2B, 0x3E43B0, 0xFFE9A8, 0xD5D8FF],
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub top: Rgb,
    pub foot: Rgb,
    pub shape: Rgb,
    pub bright_shape: Rgb,
    pub falling: Rgb,
    pub cloud: Rgb,
    pub far_cloud: Rgb,
    pub ring: Color,
}

impl Colours {
    pub fn of(appearance: &Appearance, look: &sky::Look) -> Colours {
        const TONE_WITH_THE_MOST_COLOUR: f32 = 40.0;
        let climate = if appearance.is_dark { &DARK } else { &LIGHT };
        let wallpaper = appearance.palettes.primary.at(TONE_WITH_THE_MOST_COLOUR);
        let [top, foot, shape, bright_shape, falling] = climate.under(look);
        let [top, foot, shape] = [top, foot, shape].map(|color| color.with_its_hue_nearer_to(wallpaper));
        let ring = rgb(0xFFFFFF).alpha(if appearance.is_dark { 0.05 } else { 0.16 });
        Colours {
            top,
            foot,
            shape,
            bright_shape,
            falling,
            cloud: top.mix(shape, 0.5),
            far_cloud: top.mix(shape, 0.26),
            ring,
        }
    }
}

pub fn ground(colours: &Colours) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(PI, [(0.0, colours.top.into()), (0.7, colours.foot.into()), (1.0, colours.foot.into())])
}

fn round(shape: Shape, [x, y]: [f32; 2], across: f32, color: Rgb) -> Shape {
    shape.line([x, y], [x, y + 0.01], across, LineCap::Round, color.into())
}

fn cookie(shape: Shape, centre: [f32; 2], across: f32, color: Rgb) -> Shape {
    shape.fill(Outline::COOKIE_OF_NINE.around(centre, across), color.into())
}

fn cloud(shape: Shape, [x, y]: [f32; 2], wide: f32, color: Rgb) -> Shape {
    let foot = [y + wide * 0.13; 2];
    let shape = round(shape, [x - wide * 0.14, y], wide * 0.4, color);
    let shape = round(shape, [x + wide * 0.14, y - wide * 0.06], wide * 0.52, color);
    shape.line([x - wide * 0.34, foot[0]], [x + wide * 0.36, foot[1]], wide * 0.28, LineCap::Round, color.into())
}

fn sparkle(shape: Shape, [x, y]: [f32; 2], across: f32, color: Rgb) -> Shape {
    const POINTS: usize = 8;
    const WAIST: f32 = 0.3;
    let edge = |i: usize| {
        let turn = i as f32 / POINTS as f32 * TAU;
        let radius = across / 2.0 * if i.is_multiple_of(2) { 1.0 } else { WAIST };
        [x + radius * turn.sin(), y - radius * turn.cos()]
    };
    shape.fill((0..POINTS).map(edge).collect::<Vec<_>>(), color.into())
}

fn crescent(shape: Shape, [x, y]: [f32; 2], across: f32, color: Rgb) -> Shape {
    const STEPS: usize = 40;
    const BITE: f32 = 0.86;
    const FROM_THE_MOON_TO_THE_BITE: f32 = 0.5;
    const TOWARDS_THE_BITE: f32 = -0.2 * PI;
    let (radius, away) = (across / 2.0, FROM_THE_MOON_TO_THE_BITE);
    let horn_on_the_moon = ((1.0 + away * away - BITE * BITE) / (2.0 * away)).acos();
    let horn_on_the_bite = ((1.0 - away * away - BITE * BITE) / (2.0 * away * BITE)).acos();
    let arc = |from: f32, i: usize| from + (TAU - 2.0 * from) * i as f32 / STEPS as f32 + TOWARDS_THE_BITE;
    let short_of_the_tips_where_a_triangle_has_no_width = 1..STEPS;
    let outside = short_of_the_tips_where_a_triangle_has_no_width
        .clone()
        .map(|i| arc(horn_on_the_moon, i))
        .map(|turn| [turn.cos(), turn.sin()]);
    let inside = short_of_the_tips_where_a_triangle_has_no_width.map(|i| arc(horn_on_the_bite, i)).map(|turn| {
        [away * TOWARDS_THE_BITE.cos() + BITE * turn.cos(), away * TOWARDS_THE_BITE.sin() + BITE * turn.sin()]
    });
    let place = |[dx, dy]: [f32; 2]| [x + dx * radius, y + dy * radius];
    let [outside, inside] = [outside.map(place).collect::<Vec<_>>(), inside.map(place).collect()];
    shape.triangles(mesh_as_a_fill_leaves_notches_in_a_tall_curve(&outside, &inside, |_| true), [color.into()])
}

fn bolt(shape: Shape, [x, y]: [f32; 2], tall: f32, color: Rgb) -> Shape {
    const EDGE: [[f32; 2]; 6] =
        [[0.12, -0.5], [-0.26, 0.08], [-0.02, 0.08], [-0.12, 0.5], [0.26, -0.12], [0.02, -0.12]];
    shape.fill(EDGE.map(|[dx, dy]| [x + dx * tall, y + dy * tall]).to_vec(), color.into())
}

#[derive(Clone, Copy)]
pub struct RoomAroundTheReading {
    pub width: f32,
    pub at_each_side: f32,
}

impl RoomAroundTheReading {
    const NARROWEST_SIDE: f32 = 30.0;
    const STRIP_ABOVE: f32 = 116.0;

    pub fn strip_above(&self) -> f32 {
        if self.at_each_side >= Self::NARROWEST_SIDE { 0.0 } else { Self::STRIP_ABOVE }
    }
}

pub fn shapes(look: &sky::Look, colours: &Colours, room: RoomAroundTheReading, top_of_the_reading: f32) -> El {
    const HEIGHT_OF_THE_READING: f32 = 220.0;
    const FROM_THE_READING: f32 = 12.0;
    const SHARE_OF_THE_STRIP: ZeroToOne = 0.44;
    const HEIGHT_OF_THE_STRIP: f32 = 96.0;
    const RINGS_AROUND_THE_SUN: [f32; 2] = [330.0, 240.0];
    const FALLING: [[f32; 2]; 6] = [[0.62, 0.38], [0.2, 0.46], [0.88, 0.56], [0.42, 0.66], [0.74, 0.8], [0.14, 0.86]];
    const STARS: [[f32; 3]; 5] =
        [[0.3, 0.02, 14.0], [0.7, 0.2, 22.0], [0.16, 0.44, 24.0], [0.62, 0.66, 14.0], [0.3, 0.9, 18.0]];
    const MOST_CLOUD_THAT_THE_SUN_SHINES_THROUGH: f32 = 0.12;
    let Colours { shape: plain, bright_shape: bright, falling, cloud: pale, .. } = *colours;
    let (width, effects) = (room.width, &look.effects);
    let [side, height] = if room.strip_above() > 0.0 {
        [width * SHARE_OF_THE_STRIP, HEIGHT_OF_THE_STRIP]
    } else {
        [room.at_each_side - FROM_THE_READING, HEIGHT_OF_THE_READING]
    };
    let size_at_a_side = (side / 70.0).clamp(0.4, 1.0);
    let at_the_sides = |[along, down]: [f32; 2]| {
        let y = top_of_the_reading + down * height;
        [[along * side, y], [width - along * side, y + 0.12 * height]]
    };
    let both_sides =
        |spots: &[[f32; 2]]| -> Vec<[f32; 2]> { spots.iter().flat_map(|&spot| at_the_sides(spot)).collect() };
    let middle_of_the_sun = [width - 6.0, top_of_the_reading + 48.0];
    let mut shape = Shape::new();
    let is_overcast = !matches!(look.mood, Mood::Clear | Mood::Hot);
    if effects.sun > 0.0 && !look.sun.is_down() {
        shape = RINGS_AROUND_THE_SUN.iter().fold(shape, |shape, &across| {
            shape.fill(Outline::COOKIE_OF_TWELVE.around(middle_of_the_sun, across), colours.ring)
        });
        shape = cookie(shape, middle_of_the_sun, (side * 1.7).min(150.0).min(height * 1.1), bright);
    }
    if effects.stars > 0.0 {
        shape = STARS.iter().fold(shape, |shape, &[along, down, across]| {
            both_sides(&[[along, down]])
                .into_iter()
                .fold(shape, |shape, spot| sparkle(shape, spot, across * size_at_a_side, falling))
        });
    }
    if look.has_the_moon_out() {
        const MOON: Rgb = rgb(0xFFE9A8);
        shape = crescent(shape, [width - 104.0, top_of_the_reading - 46.0], 62.0, MOON);
    }
    if look.mood == Mood::Fog {
        const BANDS: [[f32; 2]; 5] = [[0.9, 0.05], [0.55, 0.22], [1.0, 0.42], [0.6, 0.62], [0.85, 0.82]];
        let thick = 18.0 * size_at_a_side;
        for (i, &band) in BANDS.iter().enumerate() {
            let color = if i.is_multiple_of(2) { plain } else { bright };
            for [x, y] in both_sides(&[band]) {
                let (edge, x) =
                    if x < width / 2.0 { (-20.0, x - thick / 2.0) } else { (width + 20.0, x + thick / 2.0) };
                shape = shape.line([edge, y], [x, y], thick, LineCap::Round, color.into());
            }
        }
        return on_the_whole_top(shape);
    }
    if is_overcast {
        let wide = (side * 1.5).min(130.0).min(height);
        let mut clouds = vec![([0.3, 0.2], 0.9, colours.far_cloud), ([-0.3, 0.12], 1.0, pale)];
        if !has_something_falling(look) {
            clouds.extend([([0.28, 0.8], 1.0, pale), ([-0.3, 0.6], 0.9, colours.far_cloud)]);
        }
        for ([from_the_edge, down], times, color) in clouds {
            let from_the_left = (from_the_edge * side).rem_euclid(width);
            let place = [from_the_left, top_of_the_reading + down * height];
            shape = cloud(shape, place, wide * times, color);
        }
        if effects.lightning > 0.0 {
            let tall = (side * 1.5).min(100.0).min(height * 0.5);
            shape = bolt(shape, [width - side * 0.5, top_of_the_reading + 52.0 + tall / 2.0], tall, bright);
        }
        let falls = both_sides(&FALLING);
        let is_clear_of_the_bolt =
            |&[x, y]: &[f32; 2]| effects.lightning == 0.0 || x < width / 2.0 || y > top_of_the_reading + 160.0;
        let falls = falls.into_iter().filter(is_clear_of_the_bolt);
        if effects.rain > 0.0 {
            let (long, slant) = (24.0 * size_at_a_side, 0.25 + effects.slant_of_the_rain);
            shape = falls.clone().fold(shape, |shape, [x, y]| {
                shape.line([x, y], [x - long * slant, y + long], 8.0 * size_at_a_side, LineCap::Round, falling.into())
            });
        }
        if effects.snow > 0.0 {
            shape = falls.enumerate().fold(shape, |shape, (i, spot)| {
                cookie(shape, spot, size_at_a_side * if i.is_multiple_of(2) { 18.0 } else { 25.0 }, falling)
            });
        }
    } else if effects.cloud > MOST_CLOUD_THAT_THE_SUN_SHINES_THROUGH {
        shape = cloud(shape, [width - side * 0.38, top_of_the_reading + 84.0], side * 1.15, falling);
        shape = cloud(shape, [side * 0.26, top_of_the_reading + 168.0], side * 1.1, falling);
    }
    if effects.wind > 0.3 {
        for [reach, down] in [[0.95, 0.12], [0.6, 0.24], [0.8, 0.94]] {
            for [x, y] in at_the_sides([reach, down]) {
                let edge = if x < width / 2.0 { -10.0 } else { width + 10.0 };
                shape = shape.line([edge, y], [x, y], 7.0 * size_at_a_side, LineCap::Round, bright.into());
            }
        }
    }
    on_the_whole_top(shape)
}

fn has_something_falling(look: &sky::Look) -> bool {
    look.effects.rain > 0.0 || look.effects.snow > 0.0
}

fn on_the_whole_top(shape: Shape) -> El {
    canvas(shape).key("shapes").absolute(0.0, 0.0).w_full().h(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{PALETTES_BEFORE_ANDROID_12, Palettes};
    use crate::barry::Scene;
    use crate::ui::design::grouped::OnIts;
    use crate::ui::design::material::look::Roles;
    use crate::weather::sun::SunHeight;

    #[test]
    fn words_stay_readable_on_every_sky_with_every_wallpaper() {
        const LEAST: f32 = 4.5;
        const SKIES: [Scene; 7] =
            [Scene::Sunny, Scene::Hot, Scene::Cloudy, Scene::Rain, Scene::Fog, Scene::Snow, Scene::Storm];
        let wallpapers = [0x3E7D32, 0xB85C00, 0xB3261E, 0x757575, 0x1565C0].map(|hex| Palettes::sample(rgb(hex)));
        for (palettes, is_dark) in
            wallpapers.into_iter().chain([PALETTES_BEFORE_ANDROID_12]).flat_map(|p| [(p, false), (p, true)])
        {
            let appearance = Appearance { is_dark, palettes };
            for (scene, degrees) in SKIES.into_iter().flat_map(|scene| (-20..50).step_by(2).map(move |d| (scene, d))) {
                let sun = SunHeight { degrees: degrees as f32, is_climbing: true };
                let look = sky::Look::sample_under(scene, sun);
                let roles = Roles::of(&appearance, &look);
                let Colours { top, foot, cloud, .. } = Colours::of(&appearance, &look);
                let what = format!("{scene:?} {degrees} dark {is_dark} {:?}", appearance.palettes.primary.at(40.0));
                for ground in [top, foot, cloud, roles.page, roles.item, roles.card, roles.sheet] {
                    for ink in [roles.on_surface, roles.on_surface_variant] {
                        assert!(ink.contrast(ground) >= LEAST, "{what}: {ground:?} {}", ink.contrast(ground));
                    }
                }
                let containers = [
                    roles.primary,
                    roles.primary_container,
                    roles.secondary_container,
                    roles.tertiary_container,
                    roles.sun_container,
                    roles.barry,
                    roles.warning,
                ];
                for OnIts { ground, ink } in containers {
                    assert!(ink.contrast(ground) >= LEAST, "{what}: {ink:?} on {ground:?} {}", ink.contrast(ground));
                }
            }
        }
    }
}

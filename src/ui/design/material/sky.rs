use super::shapes::edge_of_a_cookie;
use crate::appearance::Appearance;
use crate::ui::design::grouped::Climate;
use crate::ui::palette::{Mood, Rgb};
use crate::ui::sky;
use rune::{El, LineCap, Shape, canvas, el};
use std::f32::consts::{PI, TAU};

const LIGHT: Climate<5> = Climate {
    clear: [0xA9D5FF, 0xDFF0FF, 0x7DBBFF, 0xFFD143, 0xFFFFFF],
    hot: [0xFFC48A, 0xFFEBD4, 0xFFA05A, 0xFFD143, 0xFFFFFF],
    grey: [0xA8CBEE, 0xDCEAF8, 0x7FAEDF, 0xF1F8FF, 0x2F74BD],
    fog: [0xB8D6D4, 0xE1F0ED, 0x8FBAB5, 0xF3FBF9, 0xFFFFFF],
    snow: [0xB5CDFF, 0xE4EDFF, 0x8FB0F8, 0xF4F8FF, 0xFFFFFF],
    storm: [0xBDB3EA, 0xE6E0FA, 0x9183DB, 0xFFD143, 0x5B49B8],
    sun_on_the_horizon: [0xFFB59F, 0xFFE4D0, 0xFF8C73, 0xFFD143, 0xFFFFFF],
    night: [0xAAB0F8, 0xDBDDFF, 0x7F88EE, 0xFFF0B8, 0xFFFFFF],
};

const DARK: Climate<5> = Climate {
    clear: [0x0B437E, 0x0C1E33, 0x1C6CB8, 0xFFC54A, 0xDCEEFF],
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
}

impl Colours {
    pub fn of(appearance: &Appearance, look: &sky::Look) -> Colours {
        const TONE_WITH_THE_MOST_COLOUR: f32 = 40.0;
        let climate = if appearance.is_dark { &DARK } else { &LIGHT };
        let wallpaper = appearance.palettes.primary.at(TONE_WITH_THE_MOST_COLOUR);
        let [top, foot, shape, bright_shape, falling] = climate.under(look);
        let [top, foot, shape] = [top, foot, shape].map(|color| color.with_its_hue_nearer_to(wallpaper));
        Colours { top, foot, shape, bright_shape, falling }
    }
}

pub fn ground(colours: &Colours) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(PI, [(0.0, colours.top.into()), (0.7, colours.foot.into()), (1.0, colours.foot.into())])
}

fn round(shape: Shape, [x, y]: [f32; 2], across: f32, color: Rgb) -> Shape {
    shape.line([x, y], [x, y + 0.01], across, LineCap::Round, color.into())
}

fn cookie(shape: Shape, [x, y]: [f32; 2], across: f32, color: Rgb) -> Shape {
    let points: Vec<_> =
        edge_of_a_cookie(across).into_iter().map(|[dx, dy]| [x + dx - across / 2.0, y + dy - across / 2.0]).collect();
    shape.fill(points, color.into())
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
    let outside = (0..=STEPS).map(|i| arc(horn_on_the_moon, i)).map(|turn| [turn.cos(), turn.sin()]);
    let inside = (0..=STEPS).rev().map(|i| arc(horn_on_the_bite, i)).map(|turn| {
        [away * TOWARDS_THE_BITE.cos() + BITE * turn.cos(), away * TOWARDS_THE_BITE.sin() + BITE * turn.sin()]
    });
    let points: Vec<_> = outside.chain(inside).map(|[dx, dy]| [x + dx * radius, y + dy * radius]).collect();
    shape.fill(points, color.into())
}

fn bolt(shape: Shape, [x, y]: [f32; 2], tall: f32, color: Rgb) -> Shape {
    const EDGE: [[f32; 2]; 6] =
        [[0.12, -0.5], [-0.26, 0.08], [-0.02, 0.08], [-0.12, 0.5], [0.26, -0.12], [0.02, -0.12]];
    shape.fill(EDGE.map(|[dx, dy]| [x + dx * tall, y + dy * tall]).to_vec(), color.into())
}

pub const HEIGHT_OF_THE_SHAPES: f32 = 136.0;

pub fn shapes(look: &sky::Look, colours: &Colours, [width, height]: [f32; 2]) -> El {
    const STARS: [[f32; 3]; 6] = [
        [0.1, 0.34, 0.2],
        [0.24, 0.72, 0.11],
        [0.36, 0.22, 0.12],
        [0.48, 0.58, 0.22],
        [0.6, 0.2, 0.1],
        [0.63, 0.86, 0.11],
    ];
    const UNDER_THE_CLOUD: [[f32; 2]; 7] =
        [[-0.56, 0.7], [-0.34, 0.8], [-0.12, 0.7], [0.1, 0.82], [0.32, 0.7], [0.54, 0.8], [0.72, 0.68]];
    const MOST_CLOUD_THAT_THE_SUN_SHINES_THROUGH: f32 = 0.12;
    let Colours { shape: plain, bright_shape: bright, falling, .. } = *colours;
    let effects = &look.effects;
    let has_something_falling = effects.rain > 0.0 || effects.snow > 0.0;
    let mut shape = Shape::new();
    if effects.sun > 0.0 {
        let centre = [width - height * 0.62, height * 0.5];
        shape = cookie(shape, centre, height * 0.98, plain);
        shape = cookie(shape, centre, height * 0.68, bright);
    }
    if effects.stars > 0.0 {
        shape = STARS
            .iter()
            .fold(shape, |shape, &[x, y, across]| sparkle(shape, [x * width, y * height], across * height, falling));
        shape = crescent(shape, [width - height * 0.58, height * 0.52], height * 0.82, bright);
    }
    if look.mood == Mood::Fog {
        const BANDS: [[f32; 3]; 4] = [[0.42, 0.9, 0.14], [0.14, 0.7, 0.38], [0.34, 1.1, 0.62], [-0.1, 0.5, 0.86]];
        return canvas(BANDS.iter().enumerate().fold(shape, |shape, (i, &[from, to, y])| {
            let color = if i.is_multiple_of(2) { plain } else { bright };
            shape.line(
                [from * width, y * height],
                [to * width, y * height],
                height * 0.17,
                LineCap::Round,
                color.into(),
            )
        }));
    }
    let is_overcast = !matches!(look.mood, Mood::Clear | Mood::Hot);
    if is_overcast {
        let (y, wide) = if has_something_falling { (0.3, 1.25) } else { (0.44, 1.5) };
        let middle = width - height * 0.92;
        shape =
            cloud(shape, [middle - height * 1.15, height * (y - 0.06)], height * wide * 0.56, bright.mix(plain, 0.35));
        shape = cloud(shape, [middle, height * y], height * wide, plain);
        if effects.lightning > 0.0 {
            shape = bolt(shape, [middle, height * 0.7], height * 0.62, bright);
        }
        let falls = UNDER_THE_CLOUD.map(|[x, y]| [middle + x * height * 0.8, y * height]);
        if effects.rain > 0.0 {
            let (long, slant) = (height * 0.15, 0.25 + effects.slant_of_the_rain);
            shape = falls.iter().fold(shape, |shape, &[x, y]| {
                shape.line([x, y], [x - long * slant, y + long], height * 0.055, LineCap::Round, falling.into())
            });
        }
        if effects.snow > 0.0 {
            shape = falls.iter().enumerate().fold(shape, |shape, (i, &[x, y])| {
                cookie(shape, [x, y + height * 0.06], height * if i.is_multiple_of(2) { 0.13 } else { 0.18 }, falling)
            });
        }
    } else if effects.cloud > MOST_CLOUD_THAT_THE_SUN_SHINES_THROUGH {
        shape = cloud(shape, [width - height * 1.05, height * 0.7], height * 0.8, falling);
    }
    if effects.wind > 0.3 {
        const GUSTS: [[f32; 3]; 3] = [[-0.1, 0.3, 0.3], [0.05, 0.42, 0.52], [-0.1, 0.24, 0.74]];
        shape = GUSTS.iter().fold(shape, |shape, &[from, to, y]| {
            let ends = [from, to].map(|x| [x * width, y * height]);
            shape.line(ends[0], ends[1], height * 0.06, LineCap::Round, bright.into())
        });
    }
    canvas(shape)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{PALETTES_BEFORE_ANDROID_12, Palettes};
    use crate::barry::Scene;
    use crate::ui::design::grouped::OnIts;
    use crate::ui::design::material::look::Roles;
    use crate::ui::palette::rgb;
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
                let Colours { top, foot, .. } = Colours::of(&appearance, &look);
                let what = format!("{scene:?} {degrees} dark {is_dark} {:?}", appearance.palettes.primary.at(40.0));
                for ground in [top, foot, roles.page, roles.item, roles.sheet] {
                    for ink in [roles.on_surface, roles.on_surface_variant] {
                        assert!(ink.contrast(ground) >= LEAST, "{what}: {ground:?} {}", ink.contrast(ground));
                    }
                }
                let containers = [
                    roles.primary,
                    roles.primary_container,
                    roles.secondary_container,
                    roles.tertiary_container,
                    roles.error_container,
                ];
                for OnIts { ground, ink } in containers {
                    assert!(ink.contrast(ground) >= LEAST, "{what}: {ink:?} on {ground:?} {}", ink.contrast(ground));
                }
            }
        }
    }
}

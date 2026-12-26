use super::look::{BODY, FULLY_ROUND, HEADLINE, LABEL, Roles, SECTION, TITLE, TITLE_LARGE};
use super::shapes::cookie;
use super::sky::{Colours, ground, shapes};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, Reading, number_beside_its_sky};
use crate::ui::design::grouped::{Letters, OnIts, Pair, Size};
use crate::ui::parts::{SkyInks, family, sky_icon_in};
use crate::ui::widget::Widget;
use rune::{El, col, el};

const HEADLINES: &[Size] = &[
    Size::new(57.0, 64.0, 500.0),
    Size::new(45.0, 52.0, 500.0),
    Size::new(36.0, 44.0, 500.0),
    HEADLINE,
    Size::new(28.0, 36.0, 500.0),
    SECTION,
    TITLE_LARGE,
    TITLE,
    BODY.weighing(700.0),
];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let sky = widget::sky_over(widget);
    let roles = Roles::of(&widget.phone.appearance, &sky);
    let colours = Colours::of(&widget.phone.appearance, &sky);
    let words_on = |OnIts { ground, ink }| Pair { ground, ink, quiet: ink };
    let look = widget::Look {
        letters: Letters { family: family::MATERIAL, times: 1.0 },
        ground: roles.page,
        weather: &|size| {
            let whole = |part: El| part.absolute(0.0, 0.0).size(size[0], size[1]);
            whole(el()).child(ground(&colours)).child(whole(shapes(&sky, &colours, size)))
        },
        inks: Pair { ground: roles.page, ink: roles.on_surface, quiet: roles.on_surface_variant },
        accent: roles.primary.ground,
        track: roles.secondary_container.ground.into(),
        sky: roles.icons,
        warning: words_on(roles.error_container),
        now: Some(words_on(roles.primary_container)),
        headlines_from_the_largest: HEADLINES,
        number: HEADLINE.weighing(700.0),
        body: BODY,
        small: LABEL,
        weight_of_a_name: 500.0,
        thickness_of_a_line: 5.0,
        emblem: &|look, reading, room| {
            const LEAST_FOR_A_COOKIE: f32 = 64.0;
            let size = room[0].min(room[1]);
            if size < LEAST_FOR_A_COOKIE {
                number_beside_its_sky(look, reading, room)
            } else {
                flower(&roles, look.letters, reading, size)
            }
        },
    };
    widget::view(widget, size, look)
}

fn flower(roles: &Roles, letters: Letters, Reading { temperature, sky, is_dark }: Reading, size: f32) -> El {
    const PART_OF_THE_PETAL: f32 = 0.38;
    const PART_OF_THE_ICON: f32 = 0.62;
    let petal = size * PART_OF_THE_PETAL;
    let OnIts { ground, ink } = roles.tertiary_container;
    let tall = size * if temperature.chars().count() > 3 { 0.28 } else { 0.36 };
    let number = letters.say(temperature, Size::new(tall, tall * 1.2, 700.0), roles.primary.ink);
    el().size(size, size)
        .child(cookie(size, roles.primary.ground).absolute(0.0, 0.0))
        .child(col().absolute(0.0, 0.0).size(size, size).center().child(number))
        .child(
            col()
                .absolute(size - petal, size - petal)
                .size(petal, petal)
                .radius(FULLY_ROUND)
                .center()
                .fill(ground.into())
                .child(sky_icon_in(
                    SkyInks { cloud: ink, rain: ink, gold: ink },
                    sky,
                    is_dark,
                    petal * PART_OF_THE_ICON,
                )),
        )
}

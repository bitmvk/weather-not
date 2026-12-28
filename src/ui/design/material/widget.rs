use super::look::{BODY, HEADLINE, LABEL, Roles, SECTION, TITLE, TITLE_LARGE};
use super::shapes::{Outline, filled};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, Reading, number_beside_its_sky};
use crate::ui::design::grouped::{Letters, OnIts, Pair, Size};
use crate::ui::design::sight::WeatherInSight;
use crate::ui::parts::{SkyInks, family, sky_icon_in};
use crate::ui::widget::Widget;
use rune::{El, col, el};

const HEADLINES: &[Size] = &[
    Size::new(57.0, 64.0, 500.0),
    Size::new(45.0, 52.0, 500.0),
    Size::new(36.0, 44.0, 500.0),
    HEADLINE,
    SECTION,
    TITLE_LARGE,
    TITLE,
    BODY.weighing(700.0),
];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let sky = WeatherInSight::of_a_widget(widget).sky();
    let roles = Roles::of(&widget.phone.appearance, &sky);
    let words_on = |OnIts { ground, ink }| Pair { ground, ink, quiet: ink };
    let look = widget::Look {
        letters: Letters { family: family::MATERIAL, times: 1.0 },
        letters_of_a_headline: Letters { family: family::MATERIAL, times: 1.0 },
        ground: roles.page,
        weather: &|[width, height]| el().absolute(0.0, 0.0).size(width, height).fill(roles.page.into()),
        inks: Pair { ground: roles.page, ink: roles.on_surface, quiet: roles.on_surface_variant },
        accent: roles.primary.ground,
        track: roles.secondary_container.ground.into(),
        sky: roles.icons,
        warning: words_on(roles.warning),
        now: Some(words_on(roles.barry)),
        headlines_from_the_largest: HEADLINES,
        number: Size::new(36.0, 44.0, 700.0),
        body: BODY,
        small: LABEL,
        weight_of_a_name: 500.0,
        thickness_of_a_line: 5.0,
        roundness: 1.0,
        brush: None,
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
        .child(filled(Outline::COOKIE_OF_NINE, size, roles.primary.ground).absolute(0.0, 0.0))
        .child(col().absolute(0.0, 0.0).size(size, size).center().child(number))
        .child(
            col()
                .absolute(size - petal, size - petal)
                .size(petal, petal)
                .radius(petal / 2.0)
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

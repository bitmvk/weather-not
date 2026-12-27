use super::look::{BODY, BRUSH, CALM_BRUSH, INK, PAPER, QUIET_ON_INK, WARNING};
use super::pages::{WindowOnTheStreet, street_with_the_temperature};
use super::street::{self, Drawing};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, Reading, number_beside_its_sky};
use crate::ui::design::grouped::{Letters, Pair, Size};
use crate::ui::design::sight::Sight;
use crate::ui::face::Face;
use crate::ui::parts::{SkyInks, family};
use crate::ui::widget::Widget;
use rune::{El, el};

const HEADLINES: &[Size] = &[
    Size::new(64.0, 62.0, 400.0),
    Size::new(52.0, 51.0, 400.0),
    Size::new(42.0, 42.0, 400.0),
    Size::new(34.0, 35.0, 400.0),
    Size::new(28.0, 29.0, 400.0),
    Size::new(23.0, 25.0, 400.0),
    Size::new(19.0, 21.0, 400.0),
];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let sight = Face::once_there_is_a_forecast(widget, size)
        .map_or_else(|| Sight::sample(crate::barry::Scene::Night), |face| Sight::of_report(&face.report));
    let letters = |family| Letters { family, times: 1.0 };
    let look = widget::Look {
        letters: letters(family::BOOK),
        letters_of_a_headline: letters(family::POSTER),
        ground: INK,
        weather: &|_| el(),
        inks: Pair { ground: INK, ink: PAPER, quiet: QUIET_ON_INK },
        accent: PAPER,
        track: PAPER.alpha(0.3),
        sky: SkyInks { cloud: PAPER, rain: PAPER, gold: street::SUNLIGHT },
        warning: Pair { ground: WARNING, ink: PAPER, quiet: PAPER },
        now: None,
        headlines_from_the_largest: HEADLINES,
        number: Size::new(56.0, 60.0, 400.0),
        body: BODY,
        small: Size::new(14.0, 18.0, 500.0),
        weight_of_a_name: 600.0,
        thickness_of_a_line: 3.0,
        roundness: 0.0,
        brush: Some(CALM_BRUSH.without_dry_hairs()),
        emblem: &|look, reading, room| emblem(look, &sight, reading, room),
    };
    widget::view(widget, size, look)
}

fn emblem(look: &widget::Look, sight: &Sight, reading: Reading, [wide, tall]: [f32; 2]) -> El {
    const ROOM_FOR_THE_SKY_AND_SOME_ROOFS: f32 = 190.0;
    const LEAST_FOR_A_STREET: f32 = 64.0;
    if tall < LEAST_FOR_A_STREET {
        return number_beside_its_sky(look, reading, [wide, tall]);
    }
    let zoom = (wide / street::WIDE).max(tall / street::TALL).min(tall / ROOM_FOR_THE_SKY_AND_SOME_ROOFS);
    let window = WindowOnTheStreet {
        size: [wide.min(street::WIDE * zoom), tall],
        zoom,
        drawing: &Drawing::under(sight).picture().into_pixels(),
        is_moving: false,
        brush: BRUSH.without_dry_hairs(),
    };
    street_with_the_temperature(look.letters_of_a_headline, sight, window, &reading.temperature)
}

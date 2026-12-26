use super::look::{
    BODY, FOOT_OF_THE_SCENE, HEADLINE, Inks, Look, NAME, SMALLEST_HEADLINE, Shown, TITLE, TITLE_OF_THE_WEEK,
};
use super::scene::relief;
use super::sheets::{self, Box, Window};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, number_beside_its_sky};
use crate::ui::design::grouped::{Pair, Size};
use crate::ui::design::sight::Sight;
use crate::ui::face::Face;
use crate::ui::palette::rgb;
use crate::ui::parts::SkyInks;
use crate::ui::widget::Widget;
use rune::{El, Live};

const HEADLINES: &[Size] = &[
    Size::new(52.0, 56.0, 400.0),
    Size::new(42.0, 46.0, 400.0),
    HEADLINE,
    TITLE_OF_THE_WEEK,
    TITLE,
    SMALLEST_HEADLINE,
];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let sight = Face::once_there_is_a_forecast(widget, size)
        .map_or_else(|| Sight::sample(crate::barry::Scene::Night), |face| Sight::of_report(&face.report));
    let shown = Shown::of(&sight, widget.phone.appearance.is_dark);
    let look = Look::with_letters(shown.colours, size[0], 1.0);
    let colours = look.colours;
    let relief = relief(&shown.scene);
    let in_a_shadow_of_the_relief = colours.front.mix(rgb(0x000000), 0.14);
    let on_the_relief = Inks::on(&[colours.front, in_a_shadow_of_the_relief], colours.tint);
    let inks = Pair { ground: colours.front, ink: on_the_relief.ink, quiet: on_the_relief.quiet };
    let sky = SkyInks { cloud: inks.ink, rain: inks.ink, gold: inks.ink };
    let look_of_the_widget = widget::Look {
        letters: look.news,
        letters_of_a_headline: look.news,
        ground: colours.front,
        weather: &|size| paper(&relief, size),
        inks,
        accent: inks.ink,
        track: inks.ink.alpha(0.26),
        sky,
        warning: Pair { ground: colours.warning, ink: colours.on_a_warning.ink, quiet: colours.on_a_warning.ink },
        now: None,
        headlines_from_the_largest: HEADLINES,
        number: Size::new(56.0, 60.0, 400.0),
        body: BODY,
        small: NAME,
        weight_of_a_name: 500.0,
        thickness_of_a_line: 2.0,
        roundness: 1.0,
        brush: None,
        emblem: &number_beside_its_sky,
    };
    widget::view(widget, size, look_of_the_widget)
}

fn paper(relief: &Box, size: [f32; 2]) -> El {
    const NARROWEST: f32 = 200.0;
    let zoom = size[0].max(NARROWEST) / 360.0;
    let window = Window {
        size,
        zoom,
        top: FOOT_OF_THE_SCENE - size[1] / zoom,
        words: [0.0, 0.0],
        scrolled: &Live::new(0.0),
        is_moving: false,
    };
    sheets::view(relief, &sheets::pixels(relief), window)
}

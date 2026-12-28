use super::look::{BODY, Colours, SMALL, SUB_HEADER, TITLE, TITLE_IN_THE_BAR, TITLE_OF_THE_PAGE, VALUE};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, number_beside_its_sky};
use crate::ui::design::grouped::{Letters, Pair, Size};
use crate::ui::design::sight::WeatherInSight;
use crate::ui::parts::family;
use crate::ui::sky::SoftSky;
use crate::ui::widget::Widget;
use rune::{El, Live};

const HEADLINES: &[Size] = &[
    Size::new(52.0, 60.0, 600.0),
    Size::new(42.0, 50.0, 600.0),
    Size::new(34.0, 42.0, 600.0),
    VALUE,
    TITLE_OF_THE_PAGE,
    TITLE_IN_THE_BAR,
    TITLE,
    SUB_HEADER,
];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let sky = WeatherInSight::of_a_widget(widget).sky();
    let colours = Colours::of(&widget.phone.appearance, &sky);
    let Colours { page, ink, quiet, .. } = colours;
    let on_the_sky = Pair { ground: page, ink, quiet };
    let look = widget::Look {
        letters: Letters { family: family::ONE_UI, times: 1.0 },
        letters_of_a_headline: Letters { family: family::ONE_UI, times: 1.0 },
        ground: page,
        weather: &|_| {
            sky.draw_in_soft_colours(
                SoftSky { from_the_top: colours.sky, share_in_sight: &Live::new(0.0), below_the_clock: 0.0 },
                false,
            )
        },
        inks: on_the_sky,
        accent: colours.rain_in_words,
        track: colours.track.into(),
        sky: colours.icons,
        warning: Pair { ground: page, ink: colours.warning, quiet },
        now: None,
        headlines_from_the_largest: HEADLINES,
        number: Size::new(52.0, 60.0, 400.0),
        body: BODY,
        small: SMALL,
        weight_of_a_name: 600.0,
        thickness_of_a_line: 3.0,
        roundness: 1.0,
        brush: None,
        emblem: &number_beside_its_sky,
    };
    widget::view(widget, size, look)
}

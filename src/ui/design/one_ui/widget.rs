use super::look::{BODY, Colours, SMALL, SUB_HEADER, TITLE, TITLE_IN_THE_BAR, TITLE_OF_THE_PAGE, VALUE};
use crate::ui::design::PixelsPerPoint;
use crate::ui::design::grouped::widget::{self, number_beside_its_sky};
use crate::ui::design::grouped::{Letters, Pair, Size};
use crate::ui::parts::{SkyInks, family};
use crate::ui::widget::Widget;
use rune::El;

const HEADLINES_WHEN_HE_IS_ALONE: &[Size] = &[Size::new(52.0, 60.0, 600.0), Size::new(42.0, 50.0, 600.0)];
const HEADLINES: &[Size] =
    &[Size::new(34.0, 42.0, 600.0), TITLE_OF_THE_PAGE, VALUE, TITLE_IN_THE_BAR, TITLE, SUB_HEADER];

pub fn view(widget: &Widget, size: [f32; 2], _: PixelsPerPoint) -> El {
    let colours = Colours::of(&widget.phone.appearance);
    let Colours { block, ink, quiet, accent, .. } = colours;
    let on_a_block = Pair { ground: block, ink, quiet };
    let look = widget::Look {
        letters: Letters { family: family::ONE_UI, times: 1.0 },
        ground: block,
        inks: on_a_block,
        accent,
        track: colours.track.into(),
        sky: SkyInks { cloud: quiet, rain: accent, gold: colours.gold },
        warning: Pair { ground: block, ink: colours.warning, quiet },
        now: None,
        headlines_when_he_is_alone: HEADLINES_WHEN_HE_IS_ALONE,
        headlines_from_the_largest: HEADLINES,
        number: Size::new(52.0, 60.0, 400.0),
        body: BODY,
        small: SMALL,
        thickness_of_a_line: 3.0,
        emblem: &number_beside_its_sky,
    };
    widget::view(widget, size, look)
}

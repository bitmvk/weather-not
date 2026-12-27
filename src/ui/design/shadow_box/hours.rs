use super::hole::Hole;
use super::look::{HEAD_OF_A_COLUMN, Look, MARGIN, NAME};
use crate::report::Report;
use crate::ui::app::State;
use crate::ui::design::grouped::Size;
use crate::ui::design::hours_on_a_page::{
    self, BehindTheHours, CardOfAnHour, Drawn, Hours, InksOfARow, Print, WordsOfACard,
};
use crate::ui::design::kept::Kept;
use crate::ui::palette::{Rgb, rgb};
use rune::{Curve, El, Pixels, Spring, el};

const TIME: Size = Size::new(17.0, 22.0, 400.0);
const TEMPERATURE: Size = Size::new(25.0, 28.0, 400.0);
const SMALL: Size = Size::new(16.0, 21.0, 400.0);
const FACT: Size = Size::new(16.0, 23.0, 400.0);
const ABOVE_THE_ROWS: f32 = 58.0;
const BELOW_THE_ROWS: f32 = 40.0;
const LAMP: Rgb = rgb(0xFFF3DA);

pub fn view(s: &State, look: Look, report: &Report, hours: Hours, kept: &Kept<Hole, Pixels>) -> El {
    const DOT: f32 = 26.0;
    let colours = look.colours;
    let (front, inside) = (colours.on_the_front, colours.on_the_box);
    let inks = InksOfARow { ink: front.ink, quiet: front.quiet, rain: inside.ink, wind: inside.quiet };
    let dot = el().fill(LAMP.into()).border(1.0, colours.edge.into()).shadow(5.0, 10.0, colours.shadow(0.5));
    let news = |size: Size| Print::new(look.news, size);
    let look_of_the_hours = hours_on_a_page::Look {
        width: look.width,
        left: MARGIN,
        right: 16.0,
        time: news(TIME),
        temperature: news(TEMPERATURE),
        time_and_temperature_that_stand_out: [TIME, TEMPERATURE].map(|size| news(size.weighing(600.0))),
        small: news(SMALL),
        rain: news(SMALL),
        head: Print::new(look.label, HEAD_OF_A_COLUMN),
        inks_of_the_heads: inks,
        inks: &|_| inks,
        above_the_rows: ABOVE_THE_ROWS,
        below_the_rows: BELOW_THE_ROWS,
        glide: Curve::Spring(Spring::new(0.3, 0.0)),
        picked: &|[wide, tall]| el().size(wide, tall).fill(front.ink.alpha(0.05)),
        dot,
        size_of_the_dot: DOT,
        card: CardOfAnHour {
            look: look.floating(),
            inks: [colours.on_the_card.ink, colours.on_the_card.quiet],
            words: WordsOfACard {
                title: news(TIME.weighing(600.0)),
                name: Print::new(look.label, NAME),
                value: news(FACT),
            },
        },
    };
    hours_on_a_page::view(s, look_of_the_hours, report, hours, |drawn| {
        let hole = hole(look.width, drawn);
        let pixels = kept.get(&hole, Hole::pixels);
        BehindTheHours { picture: hole.view(&look, &pixels), marks_on_it: Box::new(|marks| marks.el) }
    })
}

fn hole(width: f32, Drawn { rows, line, likely, above_the_rows, .. }: Drawn) -> Hole {
    let lower = |edge: Vec<[f32; 2]>| edge.into_iter().map(|[y, x]| [y + above_the_rows, x]).collect();
    Hole { width, tall: above_the_rows + rows.height + BELOW_THE_ROWS, front: lower(line), likely: lower(likely) }
}

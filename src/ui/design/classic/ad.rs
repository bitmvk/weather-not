use super::colours::Colours;
use super::home::written_by;
use crate::barry::read_aloud;
use crate::ui::app::{AdBreak, State};
use crate::ui::palette::{Paper, Rgb, rgb};
use crate::ui::parts::print;
use crate::ui::sky::Look;
use rune::{Beat, Color, Easing, El, LineCap, Sequence, Shape, canvas, col, el};
use std::f32::consts::TAU;

const SIGN: [f32; 2] = [160.0, 96.0];
const NAIL_THROUGH_THE_SIGN: [f32; 2] = [14.0, 9.0];
const NAIL: f32 = 10.0;
const BRASS: Rgb = rgb(0xFFD98F);
const TUMBLEWEED: f32 = 42.0;

const LOSES_A_NAIL_AND_SWINGS_TO_REST: &[Beat] = &[
    Beat::new(0.0),
    Beat::new(0.6),
    Beat::new(0.85).rotate(0.33),
    Beat::new(1.05).rotate(0.14),
    Beat::new(1.25).rotate(0.25),
    Beat::new(1.45).rotate(0.21),
];

const BOUNCES_ACROSS_AND_TURNS: &[Beat] = &[
    Beat::new(0.0),
    Beat::new(0.65).translate(130.0, -18.0).rotate(TAU / 2.0).easing(Easing::LINEAR),
    Beat::new(1.3).translate(260.0, 0.0).rotate(TAU).easing(Easing::LINEAR),
    Beat::new(1.95).translate(390.0, -10.0).rotate(TAU * 1.5).easing(Easing::LINEAR),
    Beat::new(2.6).translate(520.0, 0.0).rotate(TAU * 2.0).easing(Easing::LINEAR),
];

const A_CIRCLE_THREE_ELLIPSES_AND_TWO_TWIGS: &str = "M3 21A18 18 0 1 0 39 21A18 18 0 1 0 3 21Z\
    M5.4 12A18 8 30 1 0 36.6 30A18 8 30 1 0 5.4 12Z\
    M24.1 3.3A18 7 100 1 0 17.9 38.7A18 7 100 1 0 24.1 3.3Z\
    M14.5 9.7A13 17 60 1 0 27.5 32.3A13 17 60 1 0 14.5 9.7Z\
    M6 14L34 32M10 33L30 5";

pub fn view(
    s: &State,
    ad: &AdBreak,
    look: &Look,
    colours: &Colours,
    [width, height]: [f32; 2],
    [top, bottom]: [f32; 2],
) -> El {
    let words = written_by(s.hand_of(ad.hand), ad.writing, &ad.said.head, &ad.said.tail, look, [width, top]);
    let (clear_of_the_bar, under_the_remark) = (height - bottom - 250.0, top + 500.0);
    let top_of_the_sign = clear_of_the_bar.max(under_the_remark);
    let left = (width - SIGN[0]) / 2.0;
    let ground = top_of_the_sign + 154.0;
    let [nail_x, nail_y] = NAIL_THROUGH_THE_SIGN.map(|along| along - NAIL / 2.0);
    let nail = el().size(NAIL, NAIL).radius(NAIL / 2.0).fill(BRASS.into());
    el().size(width, height)
        .label(read_aloud(&ad.said.head, &ad.said.tail))
        .child(words.absolute(0.0, 0.0))
        .child(el().absolute(0.0, ground).size(width, (height - ground).max(0.0)).fill(rgb(0).alpha(0.25)))
        .child(sign_that_falls(ad.writing, colours.ink).absolute(left, top_of_the_sign))
        .child(nail.absolute(left + nail_x, top_of_the_sign + nail_y))
        .child(tumbleweed(colours.paper).absolute(-50.0, ground - 40.0))
}

fn sign_that_falls(writing: u64, ink: Rgb) -> El {
    let [width, height] = SIGN;
    let print = |words| print(words, 21.0, 800.0, ink.alpha(0.9));
    let words = col().absolute(0.0, 0.0).size(width, height).center().child(print("YOUR AD")).child(print("HERE"));
    el().key(format!("sign{writing}"))
        .size(width, height)
        .origin(NAIL_THROUGH_THE_SIGN[0] / width, NAIL_THROUGH_THE_SIGN[1] / height)
        .sequence(Sequence::new(LOSES_A_NAIL_AND_SWINGS_TO_REST))
        .child(canvas(dashes_around_the_sign(ink.alpha(0.55))).size(width, height))
        .child(words)
}

fn dashes_around_the_sign(pale: Color) -> Shape {
    const DASH: f32 = 9.0;
    const CORNER: f32 = 10.0;
    const INSIDE_THE_EDGE: f32 = 2.0;
    let starts = |length: f32, count: usize| {
        let way = length - 2.0 * CORNER - DASH;
        (0..count).map(move |k| CORNER + way * k as f32 / (count - 1) as f32)
    };
    let [width, height] = SIGN;
    let mut dashes = Shape::new();
    for y in [INSIDE_THE_EDGE, height - INSIDE_THE_EDGE] {
        for x in starts(width, 9) {
            dashes = dashes.line([x, y], [x + DASH, y], 3.0, LineCap::Round, pale);
        }
    }
    for x in [INSIDE_THE_EDGE, width - INSIDE_THE_EDGE] {
        for y in starts(height, 5) {
            dashes = dashes.line([x, y], [x, y + DASH], 3.0, LineCap::Round, pale);
        }
    }
    dashes
}

fn tumbleweed(paper: Paper) -> El {
    let straw = match paper {
        Paper::Light => rgb(0x6B5222),
        Paper::Dark => rgb(0xD9C08A),
    }
    .into();
    let weed = Shape::new()
        .stroke_svg(A_CIRCLE_THREE_ELLIPSES_AND_TWO_TWIGS, 1.3, LineCap::Round, straw)
        .view_box(TUMBLEWEED, TUMBLEWEED);
    el().size(TUMBLEWEED, TUMBLEWEED)
        .sequence(Sequence::new(BOUNCES_ACROSS_AND_TURNS).repeating())
        .child(canvas(weed).size(TUMBLEWEED, TUMBLEWEED))
}

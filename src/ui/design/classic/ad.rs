//! The ad break: Barry's words over a billboard nobody has bought, while the forecast is fetched.

use super::home::written_by;
use crate::ui::app::{AdBreak, State};
use crate::ui::palette::{WHITE, rgb};
use crate::ui::parts::print;
use crate::ui::sky::Look;
use rune::{Beat, Color, Easing, El, LineCap, Sequence, Shape, canvas, col, el};
use std::f32::consts::TAU;

const SIGN: [f32; 2] = [160.0, 96.0];
/// Where the nail that holds the sign up goes through it, from its top left.
const NAIL: [f32; 2] = [14.0, 9.0];

/// The sign loses its other nail, swings down and comes to rest.
const DROP: &[Beat] = &[
    Beat::new(0.0),
    Beat::new(0.6),
    Beat::new(0.85).rotate(0.33),
    Beat::new(1.05).rotate(0.14),
    Beat::new(1.25).rotate(0.25),
    Beat::new(1.45).rotate(0.21),
];

/// A tumbleweed bounces across, turning as it goes.
const ROLL: &[Beat] = &[
    Beat::new(0.0),
    Beat::new(0.65).translate(130.0, -18.0).rotate(TAU / 2.0).easing(Easing::LINEAR),
    Beat::new(1.3).translate(260.0, 0.0).rotate(TAU).easing(Easing::LINEAR),
    Beat::new(1.95).translate(390.0, -10.0).rotate(TAU * 1.5).easing(Easing::LINEAR),
    Beat::new(2.6).translate(520.0, 0.0).rotate(TAU * 2.0).easing(Easing::LINEAR),
];

/// A circle, three ellipses at different turns, and two twigs.
const TUMBLEWEED: &str = "M3 21A18 18 0 1 0 39 21A18 18 0 1 0 3 21Z\
    M5.4 12A18 8 30 1 0 36.6 30A18 8 30 1 0 5.4 12Z\
    M24.1 3.3A18 7 100 1 0 17.9 38.7A18 7 100 1 0 24.1 3.3Z\
    M14.5 9.7A13 17 60 1 0 27.5 32.3A13 17 60 1 0 14.5 9.7Z\
    M6 14L34 32M10 33L30 5";

pub fn view(s: &State, ad: &AdBreak, look: &Look, [width, height]: [f32; 2], [top, bottom]: [f32; 2]) -> El {
    let words = written_by(s.hand_of(ad.hand), ad.writing, &ad.said.head, &ad.said.tail, look, [width, top]);
    // Under the remark, and clear of the bottom bar where the screen is tall enough.
    let under = (height - bottom - 250.0).max(top + 500.0);
    let left = (width - SIGN[0]) / 2.0;
    let ground = under + 154.0;

    let [w, h] = SIGN;
    let mut dashes = Shape::new();
    let pale: Color = WHITE.alpha(0.55);
    for (from, to) in [([10.0, 2.0], [w - 10.0, 2.0]), ([10.0, h - 2.0], [w - 10.0, h - 2.0])] {
        for k in 0..9 {
            let x = from[0] + (to[0] - from[0] - 9.0) * k as f32 / 8.0;
            dashes = dashes.line([x, from[1]], [x + 9.0, to[1]], 3.0, LineCap::Round, pale);
        }
    }
    for x in [2.0, w - 2.0] {
        for k in 0..5 {
            let y = 10.0 + (h - 29.0) * k as f32 / 4.0;
            dashes = dashes.line([x, y], [x, y + 9.0], 3.0, LineCap::Round, pale);
        }
    }
    let sign = el()
        .key(format!("sign{}", ad.writing))
        .size(w, h)
        .origin(NAIL[0] / w, NAIL[1] / h)
        .sequence(Sequence::new(DROP))
        .child(canvas(dashes).size(w, h))
        .child(
            col()
                .absolute(0.0, 0.0)
                .size(w, h)
                .center()
                .child(print("YOUR AD", 21.0, 800.0, WHITE.alpha(0.9)))
                .child(print("HERE", 21.0, 800.0, WHITE.alpha(0.9))),
        );

    let weed = Shape::new().stroke_svg(TUMBLEWEED, 1.3, LineCap::Round, rgb(0xD9C08A).into()).view_box(42.0, 42.0);
    let weed = el().size(42.0, 42.0).sequence(Sequence::new(ROLL).repeating()).child(canvas(weed).size(42.0, 42.0));

    el().size(width, height)
        .label(format!("{} {}", ad.said.head.join(" "), ad.said.tail))
        .child(words.absolute(0.0, 0.0))
        .child(el().absolute(0.0, ground).size(width, (height - ground).max(0.0)).fill(rgb(0).alpha(0.25)))
        .child(sign.absolute(left, under))
        .child(el().size(10.0, 10.0).radius(5.0).fill(rgb(0xFFD98F).into()).absolute(left + 9.0, under + 4.0))
        .child(weed.absolute(-50.0, ground - 40.0))
}

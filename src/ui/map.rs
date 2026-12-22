//! The map. It exists so its place in the app is settled; radar comes later.

use super::app::State;
use super::palette::{WHITE, YELLOW, rgb};
use super::parts::Press;
use crate::barry::lines;
use rune::{Cx, El, LineCap, Shape, canvas, el};

pub fn view(s: &State, cx: &Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let top = cx.safe_area()[0];
    let (x, y) = (width / 2.0, height * 0.5);
    let words = lines::MAP[s.level() as usize];
    // The same words until he writes again.
    let words = words[s.writing as usize % words.len()];

    let mut shape = Shape::new();
    let line = rgb(0x9DBBD6).alpha(0.14);
    for k in -4..=4 {
        let k = k as f32 * 96.0;
        shape = shape.line([x + k, 0.0], [x + k, height], 1.0, LineCap::Butt, line);
        shape = shape.line([0.0, y + k], [width, y + k], 1.0, LineCap::Butt, line);
    }
    let dot = |shape: Shape, size: f32, color| shape.line([x, y], [x, y + 0.01], size, LineCap::Round, color);
    let shape = dot(dot(dot(shape, 26.0, WHITE.alpha(0.28)), 17.0, rgb(0x10233A).into()), 12.0, WHITE.into());
    let arrow = format!(
        "M{} {}C{} {} {} {} {} {}M{} {}L{} {}L{} {}",
        x - 62.0,
        y - 158.0,
        x - 84.0,
        y - 104.0,
        x - 62.0,
        y - 44.0,
        x - 20.0,
        y - 14.0,
        x - 37.0,
        y - 15.0,
        x - 19.0,
        y - 13.0,
        x - 24.0,
        y - 31.0,
    );
    let shape = shape.stroke_svg(&arrow, 3.0, LineCap::Round, YELLOW.into());
    el().key("map")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgb(0x17304A).into())
        // Keeps taps from reaching the forecast underneath.
        .tap(|s, _| s.rewrite_hand())
        .child(canvas(shape).absolute(0.0, 0.0).size(width, height))
        .child(
            el().absolute(x - 140.0, (y - 300.0).max(top + 10.0))
                .size(280.0, 130.0)
                .items_end()
                .child(s.hand().remark(words, [280.0, 130.0], 1.5, YELLOW.into())),
        )
}

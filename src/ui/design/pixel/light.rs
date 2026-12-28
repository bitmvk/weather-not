use super::dots::{Dots, threshold};
use super::hours::{Hours, ROW, Row};
use crate::units::ZeroToOne;

const REACH: i32 = 42;
pub const TALL: i32 = 2 * REACH;

pub fn top_of_the_light(middle: f32) -> i32 {
    middle.round() as i32 - REACH
}

pub fn light_around(hours: &Hours, middle: f32) -> Dots {
    let top = top_of_the_light(middle);
    let mut dots = Dots::see_through(hours.look.raster.dots_to_cover(hours.look.width), TALL as usize);
    let (here, next, share_of_the_next) = hours_that_mix(hours, middle);
    let painted = hours.painted_from_to();
    for y in top.max(painted.start)..(top + TALL).min(painted.end) {
        let from_the_row = ((y as f32 + 0.5 - middle).abs() - ROW as f32 / 2.0).max(0.0);
        let (glow, rim) = if from_the_row == 0.0 {
            (1.0, 0.0)
        } else {
            (0.85 * bell(from_the_row, 15.0), 0.62 * bell(from_the_row, 3.6))
        };
        let line = hours.line_without_gaps(y);
        for x in (0..dots.wide).filter(|&x| !hours.is_dissolved_into_the_page(x, y)) {
            let threshold_here = threshold(x, y);
            let is_rim = rim > threshold_here && !hours.has_words_below_the_numbers(x, y);
            if line.contains(&x) || !(is_rim || glow > threshold_here) {
                continue;
            }
            let threshold_unlike_that_of_the_glow = threshold(x * 5 + 3, y * 3 + 1);
            let colors = if threshold_unlike_that_of_the_glow < share_of_the_next { next } else { here }.face.colors;
            dots.set(x, y - top, if is_rim { colors.quiet() } else { colors.deep() });
        }
    }
    dots
}

fn bell(far: f32, wide: f32) -> f32 {
    (-(far / wide).powi(2)).exp()
}

fn hours_that_mix(hours: &Hours, middle: f32) -> (&Row, &Row, ZeroToOne) {
    const STAYS_ITSELF_UNTIL: ZeroToOne = 0.3;
    const IS_THE_NEXT_FROM: ZeroToOne = 0.7;
    let rows = &hours.rows;
    let here = rows.iter().rposition(|row| row.middle_of_the_numbers() <= middle).unwrap_or(0);
    let next = (here + 1).min(rows.len() - 1);
    let [from, to] = [here, next].map(|i| rows[i].middle_of_the_numbers());
    let part = (middle - from) / (to - from).max(1.0);
    let share = (part - STAYS_ITSELF_UNTIL) / (IS_THE_NEXT_FROM - STAYS_ITSELF_UNTIL);
    (&rows[here], &rows[next], share.clamp(0.0, 1.0))
}

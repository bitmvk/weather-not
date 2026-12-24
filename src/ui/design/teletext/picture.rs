//! Pictures made of blocks, as on old televisions: the weather, and bars.

use super::{BLUE, CYAN, GREEN, RED, WHITE, YELLOW};
use crate::ui::palette::Rgb;
use crate::weather::Sky;
use rune::{El, Shape, canvas};

/// How many blocks a picture of the weather is wide and tall.
pub const SIZE: [usize; 2] = [16, 12];

/// The weather, with a block for every letter: its first is the colour's.
pub fn weather(sky: Sky, dark: bool, block: f32) -> El {
    const NONE: &str = "";
    const CLOUD: [&str; 7] = [
        "     WWWW",
        "   WWWWWWWW",
        "  WWWWWWWWWWW",
        " WWWWWWWWWWWWWW",
        "WWWWWWWWWWWWWWWW",
        "WWWWWWWWWWWWWWWW",
        " WWWWWWWWWWWWWW",
    ];
    /// What falls out of the cloud.
    fn under(rows: [&'static str; 5]) -> [&'static str; 12] {
        std::array::from_fn(|i| if i < 7 { CLOUD[i] } else { rows[i - 7] })
    }
    let rows = match sky {
        Sky::Clear if dark => [
            "     YYYYY",
            "   YYYYY",
            "  YYYYY",
            "  YYYY",
            " YYYYY",
            " YYYYY",
            " YYYYY",
            " YYYYYY",
            "  YYYYYYY   YY",
            "  YYYYYYYYYYYY",
            "   YYYYYYYYYY",
            "     YYYYYY",
        ],
        Sky::Clear => [
            "       YY",
            "  YY   YY   YY",
            "   YY      YY",
            "     YYYYYY",
            "    YYYYYYYY",
            "YYY YYYYYYYY YYY",
            "YYY YYYYYYYY YYY",
            "    YYYYYYYY",
            "     YYYYYY",
            "   YY      YY",
            "  YY   YY   YY",
            "       YY",
        ],
        Sky::Partly if dark => [
            "         YYYY",
            "       YYYY",
            "      YYYY",
            "      YYYY",
            "    WWWWYYY  YY",
            "  WWWWWWWWYYYYY",
            " WWWWWWWWWWYYY",
            " WWWWWWWWWWW",
            "WWWWWWWWWWWWWW",
            "WWWWWWWWWWWWWW",
            " WWWWWWWWWWWW",
            NONE,
        ],
        Sky::Partly => [
            "          Y",
            "      Y   Y   Y",
            "       YYYYYY",
            "       YYYYYYY",
            "    WWWWYYYYYYYY",
            "  WWWWWWWWYYYY",
            " WWWWWWWWWWYYY",
            " WWWWWWWWWWW  Y",
            "WWWWWWWWWWWWWW",
            "WWWWWWWWWWWWWW",
            " WWWWWWWWWWWW",
            NONE,
        ],
        Sky::Cloudy => under([NONE, "  CCCCCCCCCC", " CCCCCCCCCCCCC", NONE, NONE]),
        Sky::Fog => [
            NONE,
            "  WWWWWWWWWWWW",
            NONE,
            "CCCCCCCCCCCC",
            NONE,
            "   WWWWWWWWWWWWW",
            NONE,
            " CCCCCCCCCCCCC",
            NONE,
            "  WWWWWWWWWWWW",
            NONE,
            "CCCCCCCCCC",
        ],
        Sky::Drizzle => under([NONE, "    C     C", "    C     C", "       C     C", "       C     C"]),
        Sky::Rain => under(["", "   C   C   C", "  CC  CC  CC", "  C   C   C", " CC  CC  CC"]),
        Sky::Ice => under(["", "   C   W   C", "  CC  WWW CC", "  C   W   C", " CC      CC"]),
        Sky::Snow => under(["", "  W    W    W", " WWW  WWW  WWW", "  W    W    W", "    W    W"]),
        Sky::Thunder => under(["      YYY", "     YYY   C", "  C YYYYY CC", " CC   YY  C", "     YY"]),
    };
    let mut shape = Shape::new();
    for (y, row) in rows.iter().enumerate() {
        let letters = row.as_bytes();
        let mut x = 0;
        // Each run of one colour is one piece, so no seams show in it.
        while x < letters.len() {
            let run = letters[x..].iter().take_while(|&&letter| letter == letters[x]).count();
            let color = match letters[x] {
                b'W' => Some(WHITE),
                b'Y' => Some(YELLOW),
                b'C' => Some(CYAN),
                _ => None,
            };
            if let Some(color) = color {
                let [left, top, wide] = [x, y, run].map(|blocks| blocks as f32 * block);
                shape = shape.rounded_rect([left, top, wide, block + 0.3], 0.0, color.into());
            }
            x += run;
        }
    }
    let [wide, tall] = SIZE.map(|blocks| blocks as f32 * block);
    canvas(shape).size(wide, tall)
}

/// The nearest of the few colours to a temperature.
pub fn heat(celsius: f32) -> Rgb {
    match celsius {
        t if t < 0.0 => WHITE,
        t if t < 10.0 => CYAN,
        t if t < 19.0 => GREEN,
        t if t < 27.0 => YELLOW,
        _ => RED,
    }
}

/// How hard it rains in each step of time, as piles of blocks. The lowest are blue.
pub fn rain(rates: &[f32], [width, height]: [f32; 2]) -> El {
    const TALL: usize = 8;
    let (step, tall) = (width / rates.len().max(1) as f32, height / TALL as f32);
    let mut shape = Shape::new();
    for (i, &rate) in rates.iter().enumerate() {
        // From a drizzle to a downpour of 10 mm an hour.
        let pile = if rate < 0.05 { 0 } else { ((rate / 10.0).sqrt() * TALL as f32).ceil() as usize };
        for k in 0..pile.min(TALL) {
            let color = if k < 2 { BLUE } else { CYAN };
            let spot = [i as f32 * step, height - (k + 1) as f32 * tall, step - 3.0, tall - 1.5];
            shape = shape.rounded_rect(spot, 0.0, color.into());
        }
    }
    canvas(shape).size(width, height)
}

/// Where a day's temperatures lie among those of the week, a block for each part of the way.
pub fn range(from: f32, to: f32, [low, high]: [f32; 2], [width, height]: [f32; 2]) -> El {
    const BLOCKS: usize = 14;
    let (wide, degrees) = (width / BLOCKS as f32, (high - low).max(1.0) / BLOCKS as f32);
    let mut shape = Shape::new();
    for i in 0..BLOCKS {
        let middle = low + (i as f32 + 0.5) * degrees;
        let is_in = middle + degrees / 2.0 > from && middle - degrees / 2.0 < to;
        // A thin line where there is nothing.
        let (top, tall, color) = if is_in { (0.0, height, heat(middle)) } else { (height / 2.0 - 1.0, 2.0, BLUE) };
        shape = shape.rounded_rect([i as f32 * wide, top, wide - 1.0, tall], 0.0, color.into());
    }
    canvas(shape).size(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_and_heat_have_their_colours() {
        assert_eq!([-5.0, 5.0, 15.0, 22.0, 35.0].map(heat), [WHITE, CYAN, GREEN, YELLOW, RED]);
    }
}

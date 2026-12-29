use super::inks::Inks;
use super::{BLUE, CYAN, WHITE, YELLOW};
use crate::ui::palette::Rgb;
use crate::ui::parts::small_drawing;
use crate::units::{Celsius, Extent};
use crate::weather::Sky;
use rune::{El, Shape, el};

const BLOCKS_ACROSS: usize = 16;
const BLOCKS_DOWN: usize = 12;
const ROWS_OF_THE_CLOUD: usize = 7;

const CLOUD: [&str; ROWS_OF_THE_CLOUD] = [
    "     WWWW",
    "   WWWWWWWW",
    "  WWWWWWWWWWW",
    " WWWWWWWWWWWWWW",
    "WWWWWWWWWWWWWWWW",
    "WWWWWWWWWWWWWWWW",
    " WWWWWWWWWWWWWW",
];

pub fn size_of_the_weather(block: f32) -> [f32; 2] {
    [BLOCKS_ACROSS as f32 * block, BLOCKS_DOWN as f32 * block]
}

pub fn block_for_a_height(height: f32) -> f32 {
    height / BLOCKS_DOWN as f32
}

pub fn weather(sky: Sky, is_dark: bool, block: f32) -> El {
    const HIDES_THE_SEAM_BETWEEN_ROWS: f32 = 0.3;
    let mut shape = Shape::new();
    for (y, row) in rows_of(sky, is_dark).into_iter().enumerate() {
        let mut x = 0;
        for run in row.as_bytes().chunk_by(|a, b| a == b) {
            if let Some(color) = color_of(run[0]) {
                let [left, top, wide] = [x, y, run.len()].map(|blocks| blocks as f32 * block);
                let run = [left, top, wide, block + HIDES_THE_SEAM_BETWEEN_ROWS];
                shape = shape.rounded_rect(run, 0.0, color.into());
            }
            x += run.len();
        }
    }
    let [width, height] = size_of_the_weather(block);
    small_drawing(shape, [width, height])
}

pub fn on_its_ground(inks: Inks, picture: El, block: f32) -> El {
    match inks.ground_of_a_picture {
        Some(ground) => el().px(block).py(block).fill(ground.into()).child(picture),
        None => picture,
    }
}

fn color_of(letter: u8) -> Option<Rgb> {
    match letter {
        b'W' => Some(WHITE),
        b'Y' => Some(YELLOW),
        b'C' => Some(CYAN),
        b' ' => None,
        _ => panic!("no colour begins with {:?}", letter as char),
    }
}

fn cloud_over(falling: [&'static str; BLOCKS_DOWN - ROWS_OF_THE_CLOUD]) -> [&'static str; BLOCKS_DOWN] {
    std::array::from_fn(|i| if i < ROWS_OF_THE_CLOUD { CLOUD[i] } else { falling[i - ROWS_OF_THE_CLOUD] })
}

fn rows_of(sky: Sky, is_dark: bool) -> [&'static str; BLOCKS_DOWN] {
    match sky {
        Sky::Clear if is_dark => [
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
        Sky::Partly if is_dark => [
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
            "",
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
            "",
        ],
        Sky::Cloudy => cloud_over(["", "  CCCCCCCCCC", " CCCCCCCCCCCCC", "", ""]),
        Sky::Fog => [
            "",
            "  WWWWWWWWWWWW",
            "",
            "CCCCCCCCCCCC",
            "",
            "   WWWWWWWWWWWWW",
            "",
            " CCCCCCCCCCCCC",
            "",
            "  WWWWWWWWWWWW",
            "",
            "CCCCCCCCCC",
        ],
        Sky::Drizzle => cloud_over(["", "    C     C", "    C     C", "       C     C", "       C     C"]),
        Sky::Rain => cloud_over(["", "   C   C   C", "  CC  CC  CC", "  C   C   C", " CC  CC  CC"]),
        Sky::Ice => cloud_over(["", "   C   W   C", "  CC  WWW CC", "  C   W   C", " CC      CC"]),
        Sky::Snow => cloud_over(["", "  W    W    W", " WWW  WWW  WWW", "  W    W    W", "    W    W"]),
        Sky::Thunder => cloud_over(["      YYY", "     YYY   C", "  C YYYYY CC", " CC   YY  C", "     YY"]),
    }
}

pub fn heat(temp: Celsius, inks: Inks) -> Rgb {
    match temp {
        t if t < 0.0 => inks.words,
        t if t < 10.0 => inks.cyan,
        t if t < 19.0 => inks.green,
        t if t < 27.0 => inks.yellow,
        _ => inks.red,
    }
}

pub fn rain(inks: Inks, millimetres_per_hour: &[f32], [width, height]: [f32; 2]) -> El {
    const MOST_BLOCKS: usize = 8;
    const BLUE_BLOCKS: usize = 2;
    const LEAST_DRIZZLE: f32 = 0.05;
    const DOWNPOUR: f32 = 10.0;
    let (step, tall) = (width / millimetres_per_hour.len().max(1) as f32, height / MOST_BLOCKS as f32);
    let mut shape = Shape::new();
    for (i, &rate) in millimetres_per_hour.iter().enumerate() {
        let part = if rate < LEAST_DRIZZLE { 0.0 } else { (rate / DOWNPOUR).sqrt().min(1.0) };
        for k in 0..(part * MOST_BLOCKS as f32).ceil() as usize {
            let color = if k < BLUE_BLOCKS { BLUE } else { inks.cyan };
            let block = [i as f32 * step, height - (k + 1) as f32 * tall, step - 3.0, tall - 1.5];
            shape = shape.rounded_rect(block, 0.0, color.into());
        }
    }
    small_drawing(shape, [width, height])
}

const BLOCKS_OF_A_BAR: usize = 14;
const GAP_BETWEEN_BLOCKS_OF_A_BAR: f32 = 1.0;
const LEAST_WIDTH_OF_A_BLOCK: f32 = 0.25;
pub const LEAST_WIDTH_OF_A_BAR: f32 = BLOCKS_OF_A_BAR as f32 * (LEAST_WIDTH_OF_A_BLOCK + GAP_BETWEEN_BLOCKS_OF_A_BAR);

pub fn bar_from_to(inks: Inks, from: Celsius, to: Celsius, span: Extent, [width, height]: [f32; 2]) -> El {
    const THIN_LINE: f32 = 2.0;
    let (wide, degrees) = (width / BLOCKS_OF_A_BAR as f32, span.length().max(1.0) / BLOCKS_OF_A_BAR as f32);
    let mut shape = Shape::new();
    for i in 0..BLOCKS_OF_A_BAR {
        let middle = span.least + (i as f32 + 0.5) * degrees;
        let is_in = middle + degrees / 2.0 > from && middle - degrees / 2.0 < to;
        let (tall, color) = if is_in { (height, heat(middle, inks)) } else { (THIN_LINE, BLUE) };
        let block = [i as f32 * wide, (height - tall) / 2.0, wide - GAP_BETWEEN_BLOCKS_OF_A_BAR, tall];
        shape = shape.rounded_rect(block, 0.0, color.into());
    }
    small_drawing(shape, [width, height])
}

#[cfg(test)]
mod tests {
    use super::super::inks::{ON_BLACK, ON_WHITE};
    use super::*;

    #[test]
    fn every_heat_has_its_colour() {
        for inks in [ON_WHITE, ON_BLACK] {
            let Inks { words, cyan, green, yellow, red, .. } = inks;
            assert_eq!([-5.0, 5.0, 15.0, 22.0, 35.0].map(|temp| heat(temp, inks)), [words, cyan, green, yellow, red]);
        }
    }

    #[test]
    fn every_weather_fits_its_picture() {
        use Sky::*;
        for sky in [Clear, Partly, Cloudy, Fog, Drizzle, Rain, Ice, Snow, Thunder] {
            for row in [true, false].into_iter().flat_map(|is_dark| rows_of(sky, is_dark)) {
                assert!(row.len() <= BLOCKS_ACROSS, "{sky:?}: {row:?}");
                for letter in row.bytes() {
                    color_of(letter);
                }
            }
        }
    }
}

use super::face::{Drawing, Figure, Sign};
use crate::ui::design::letterpress::{Typeface, ink_of};
use rune::Pixels;
use std::collections::HashMap;
use std::sync::LazyLock;
use tiny_skia::{LineCap, Path, PathBuilder, Stroke, Transform};

pub const SIGNS_IN_A_TILE: usize = 3;
pub const TILES_ACROSS: usize = 16;
pub const SIGNS_IN_BETWEEN: &str = "0123456789ABCDEFGHIKLMNOPRSTUWY";
pub const COUNT_OF_DIGITS: usize = 10;
pub const FIRST_SIGN_IN_BETWEEN: usize = 1;

static LETTERS: LazyLock<Typeface> = LazyLock::new(|| Typeface::archivo(600.0));
static LETTERS_THAT_ARCHIVO_LACKS: LazyLock<Typeface> = LazyLock::new(|| Typeface::inter(600.0));
static LARGE_DIGITS: LazyLock<Typeface> = LazyLock::new(|| Typeface::inter(500.0));

#[derive(Default)]
pub struct Signs {
    width_of_a_flap: usize,
    places: HashMap<Sign, u16>,
    in_order: Vec<Sign>,
    has_new_ones: bool,
    rgba: Vec<u8>,
    sheet: Pixels,
}

impl Signs {
    pub fn cut_for_flaps_as_wide_as(&mut self, pixels: usize) {
        if self.width_of_a_flap == pixels {
            return;
        }
        self.width_of_a_flap = pixels;
        self.rgba.clear();
        if self.in_order.is_empty() {
            self.place_of(Sign::Blank);
            for letter in SIGNS_IN_BETWEEN.chars() {
                self.place_of(Sign::Letter(letter));
            }
            return;
        }
        for place in 0..self.in_order.len() {
            self.print(place);
        }
    }

    pub fn place_of(&mut self, sign: Sign) -> u16 {
        if let Some(&place) = self.places.get(&sign) {
            return place;
        }
        let place = self.in_order.len();
        self.in_order.push(sign);
        self.print(place);
        let place = u16::try_from(place).expect("fewer signs than a flap can name");
        self.places.insert(sign, place);
        place
    }

    pub fn sheet(&mut self) -> &Pixels {
        if std::mem::take(&mut self.has_new_ones) {
            let [wide, _] = self.size_of_a_flap();
            let across = wide * TILES_ACROSS;
            let down = self.rgba.len() / 4 / across;
            self.sheet.set(across as u32, down as u32, self.rgba.clone());
        }
        &self.sheet
    }

    fn size_of_a_flap(&self) -> [usize; 2] {
        [self.width_of_a_flap, 2 * self.width_of_a_flap]
    }

    fn print(&mut self, place: usize) {
        let [wide, tall] = self.size_of_a_flap();
        let (tile, channel) = (place / SIGNS_IN_A_TILE, place % SIGNS_IN_A_TILE);
        let [left, top] = [tile % TILES_ACROSS * wide, tile / TILES_ACROSS * tall];
        let across = wide * TILES_ACROSS;
        let whole_rows_of_tiles = (tile / TILES_ACROSS + 1) * tall * across;
        let bare_and_opaque = [[0, 0, 0, u8::MAX]];
        let missing = whole_rows_of_tiles.saturating_sub(self.rgba.len() / 4);
        self.rgba.extend(bare_and_opaque.iter().cycle().take(missing).flatten());
        let ink = ink_of(outline_of(self.in_order[place], [wide as f32, tall as f32]).as_ref(), [wide, tall]);
        for (k, ink) in ink.into_iter().enumerate() {
            self.rgba[4 * ((top + k / wide) * across + left + k % wide) + channel] = ink;
        }
        self.has_new_ones = true;
    }
}

enum Fit {
    Squeezed,
    Smaller,
}

struct Print<'a> {
    typeface: &'a Typeface,
    size: f32,
    widest: f32,
    fit: Fit,
}

fn letter_in_the_middle(letter: char, print: Print, [wide, tall]: [f32; 2]) -> Option<Path> {
    const FROM_THE_MIDDLE_TO_THE_FOOT_OF_A_CAPITAL: f32 = 0.36;
    let Print { typeface, size, widest, fit } = print;
    let (path, width) = typeface.write(&letter.to_string(), size, [0.0, 0.0]);
    let times = (widest / width.max(1.0)).min(1.0);
    let [across, down] = match fit {
        Fit::Squeezed => [times, 1.0],
        Fit::Smaller => [times, times],
    };
    let foot = tall / 2.0 + size * down * FROM_THE_MIDDLE_TO_THE_FOOT_OF_A_CAPITAL;
    path?.transform(Transform::from_row(across, 0.0, 0.0, down, (wide - width * across) / 2.0, foot))
}

fn typeface_with(letter: char) -> &'static Typeface {
    if LETTERS.has(letter) { &LETTERS } else { &LETTERS_THAT_ARCHIVO_LACKS }
}

fn outline_of(sign: Sign, flap: [f32; 2]) -> Option<Path> {
    match sign {
        Sign::Blank => None,
        Sign::Letter(letter) => {
            const SIZE_FOR_THE_HEIGHT: f32 = 19.0 / 24.0;
            const MOST_OF_THE_WIDTH: f32 = 0.86;
            let print = Print {
                typeface: typeface_with(letter),
                size: flap[1] * SIZE_FOR_THE_HEIGHT,
                widest: flap[0] * MOST_OF_THE_WIDTH,
                fit: Fit::Squeezed,
            };
            letter_in_the_middle(letter, print, flap)
        }
        Sign::Piece { drawing, column, row } => {
            let to_its_piece = Transform::from_translate(-f32::from(column) * flap[0], -f32::from(row) * flap[1]);
            outline_of_a_drawing(drawing, flap)?.transform(to_its_piece)
        }
    }
}

fn outline_of_a_drawing(drawing: Drawing, flap: [f32; 2]) -> Option<Path> {
    const SIZE_OF_A_LARGE_DIGIT: f32 = 92.0 / 96.0;
    let size = [flap[0] * f32::from(drawing.flaps_across), flap[1] * f32::from(drawing.flaps_down)];
    let [wide, tall] = size;
    match drawing.figure {
        Figure::Digit(digit) => {
            const BESIDE_A_DIGIT: f32 = 1.0 / 6.0;
            let print = Print {
                typeface: &LARGE_DIGITS,
                size: tall * SIZE_OF_A_LARGE_DIGIT,
                widest: wide - 2.0 * BESIDE_A_DIGIT * flap[0],
                fit: if digit == '−' { Fit::Squeezed } else { Fit::Smaller },
            };
            letter_in_the_middle(digit, print, size)
        }
        Figure::Degree => {
            const RADIUS: f32 = 0.105;
            const THICKNESS: f32 = 0.075;
            const ABOVE_THE_MIDDLE: f32 = 0.27;
            let digit = tall * SIZE_OF_A_LARGE_DIGIT;
            let radius = (digit * RADIUS).min(wide * 0.42);
            let ring = PathBuilder::from_circle(wide / 2.0, tall / 2.0 - digit * ABOVE_THE_MIDDLE, radius)?;
            stroked(&ring, digit * THICKNESS)
        }
        Figure::Letter(letter) => {
            const SIZE_FOR_THE_HEIGHT: f32 = 0.75;
            const MOST_OF_THE_WIDTH: f32 = 0.92;
            let print = Print {
                typeface: typeface_with(letter),
                size: tall * SIZE_FOR_THE_HEIGHT,
                widest: wide * MOST_OF_THE_WIDTH,
                fit: Fit::Squeezed,
            };
            letter_in_the_middle(letter, print, size)
        }
        Figure::Icon(icon) => {
            const FLAPS_ACROSS_AN_ICON: f32 = 2.0;
            const MOST_OF_THE_HEIGHT: f32 = 0.6;
            let side = (FLAPS_ACROSS_AN_ICON * flap[0]).min(MOST_OF_THE_HEIGHT * tall);
            let grid = icon.lines();
            let mut lines = PathBuilder::new();
            for part in &grid.path.subpaths {
                for (i, &[x, y]) in part.points.iter().enumerate() {
                    if i == 0 { lines.move_to(x, y) } else { lines.line_to(x, y) }
                }
                if part.closed {
                    lines.close();
                }
            }
            let to_the_middle = Transform::from_row(
                side / grid.side,
                0.0,
                0.0,
                side / grid.side,
                (wide - side) / 2.0,
                (tall - side) / 2.0,
            );
            stroked(&lines.finish()?, grid.thickness)?.transform(to_the_middle)
        }
    }
}

fn stroked(path: &Path, width: f32) -> Option<Path> {
    const FINE_ENOUGH_FOR_THE_LARGEST_LETTERS: f32 = 8.0;
    path.stroke(&Stroke { width, line_cap: LineCap::Round, ..Stroke::default() }, FINE_ENOUGH_FOR_THE_LARGEST_LETTERS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink_in(signs: &Signs, place: u16) -> usize {
        let tile = usize::from(place) / SIGNS_IN_A_TILE;
        let [wide, tall] = signs.size_of_a_flap();
        let pixels = (0..wide * tall).map(|k| {
            let row = tile / TILES_ACROSS * tall + k / wide;
            let column = tile % TILES_ACROSS * wide + k % wide;
            signs.rgba[4 * (row * wide * TILES_ACROSS + column) + usize::from(place) % SIGNS_IN_A_TILE]
        });
        pixels.filter(|&ink| ink > 0).count()
    }

    #[test]
    fn a_sign_keeps_its_place_when_the_flaps_get_another_size() {
        let mut signs = Signs::default();
        signs.cut_for_flaps_as_wide_as(12);
        let place = signs.place_of(Sign::Letter('É'));
        let small = ink_in(&signs, place);
        signs.cut_for_flaps_as_wide_as(36);
        assert_eq!(signs.place_of(Sign::Letter('É')), place);
        assert!(ink_in(&signs, place) > 4 * small, "{small} {}", ink_in(&signs, place));
    }

    #[test]
    fn the_board_can_print_every_letter_it_says() {
        for letter in "ABCXYZ0189°−±%:.,'’?!\"/–-&()…ÅÉÇŁŞḨẔʻ".chars() {
            assert!(typeface_with(letter).has(letter), "{letter}");
        }
    }

    #[test]
    fn the_signs_in_between_come_first() {
        let mut signs = Signs::default();
        signs.cut_for_flaps_as_wide_as(12);
        assert_eq!(usize::from(signs.place_of(Sign::Letter('0'))), FIRST_SIGN_IN_BETWEEN);
        assert_eq!(usize::from(signs.place_of(Sign::Letter('A'))), FIRST_SIGN_IN_BETWEEN + COUNT_OF_DIGITS);
    }
}

use crate::map::Texels;
use crate::ui::design::album::Album;
use crate::ui::design::letterpress::{Typeface, ink_of};
use crate::ui::palette::Rgb;
use crate::ui::shader::{Parameters, Source};
use rune::{El, ImageFilter, Live, Pixels, el};
use std::sync::LazyLock;

pub const WIDTH_OF_A_LETTER_PER_SIZE: f32 = 1229.0 / 2048.0;
pub const TALL_PER_WIDE: usize = 2;
pub const BASELINE: f32 = 0.765;

const FIRST_LETTER: char = ' ';
const LAST_LETTER: char = '~';
const PLAIN_LETTERS: usize = LAST_LETTER as usize - FIRST_LETTER as usize + 1;
const STRUCK_OVER_EACH_OTHER: [&str; 16] =
    ["MW", "HX", "O*", "#=", "@#", "8X", "N/", "W=", "%H", "MW#", "MW#@", "HX#OM", "MWX@$", "TIH", "LEH", "VWM"];
const COUNT_OF_SIGNS: usize = PLAIN_LETTERS + STRUCK_OVER_EACH_OTHER.len();
pub const SIGNS_IN_A_ROW: usize = 16;
pub const ROWS_OF_SIGNS: usize = COUNT_OF_SIGNS.div_ceil(SIGNS_IN_A_ROW);
pub const PIXELS_OF_A_LARGE_SIGN: [usize; 2] = [16, 16 * TALL_PER_WIDE];
pub const LEVELS_OF_INK: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Sign(u8);

impl Sign {
    pub const BLANK: Sign = Sign(0);

    pub const fn of(letter: char) -> Sign {
        assert!(FIRST_LETTER <= letter && letter <= LAST_LETTER, "a line printer has no such letter");
        Sign(letter as u8 - FIRST_LETTER as u8)
    }

    pub const fn place(self) -> u32 {
        self.0 as u32
    }

    fn letters(self) -> String {
        let place = usize::from(self.0);
        match place.checked_sub(PLAIN_LETTERS) {
            Some(place) => STRUCK_OVER_EACH_OTHER[place].to_owned(),
            None => char::from(FIRST_LETTER as u8 + self.0).to_string(),
        }
    }

    fn all() -> impl Iterator<Item = Sign> {
        (0..COUNT_OF_SIGNS as u8).map(Sign)
    }

    pub fn is_faint(self) -> bool {
        const FAINT: &str = " .'`,:-_\";!";
        FAINT.contains(&self.letters())
    }
}

pub fn ink_of_a_sign(typeface: &Typeface, sign: Sign, [wide, tall]: [usize; 2]) -> Vec<u8> {
    let size = wide as f32 / WIDTH_OF_A_LETTER_PER_SIZE;
    let baseline = tall as f32 * BASELINE;
    let mut ink = vec![0; wide * tall];
    for letter in sign.letters().chars() {
        let (path, _) = typeface.write(&letter.to_string(), size, [0.0, baseline]);
        for (all, one) in ink.iter_mut().zip(ink_of(path.as_ref(), [wide, tall])) {
            *all = (*all).max(one);
        }
    }
    ink
}

pub const ACROSS: usize = 4;
pub const DOWN: usize = ACROSS * TALL_PER_WIDE;
const POINTS: usize = ACROSS * DOWN;
type Shade = [f32; POINTS];

struct Shaded {
    sign: Sign,
    blurred: Shade,
    mean: f32,
}

struct Signs {
    all: Vec<Shaded>,
    darkest: f32,
}

fn shade_of(typeface: &Typeface, sign: Sign) -> Shade {
    const LARGER: usize = 8;
    let ink = ink_of_a_sign(typeface, sign, [ACROSS * LARGER, DOWN * LARGER]);
    std::array::from_fn(|i| {
        let (left, top) = (i % ACROSS * LARGER, i / ACROSS * LARGER);
        let rows = (top..top + LARGER).map(|y| &ink[y * ACROSS * LARGER + left..][..LARGER]);
        rows.flatten().map(|&ink| f32::from(ink)).sum::<f32>() / (LARGER * LARGER) as f32 / f32::from(u8::MAX)
    })
}

static SIGNS: LazyLock<Signs> = LazyLock::new(|| {
    const BLUR: f32 = 0.7;
    const PLAIN_AND_TWICE_STRUCK: usize = PLAIN_LETTERS + 9;
    let typeface = Typeface::cousine();
    let mean = |shade: &Shade| shade.iter().sum::<f32>() / POINTS as f32;
    let mut darkest: f32 = 0.0;
    let shaded = |sign: Sign| {
        let shade = shade_of(&typeface, sign);
        if usize::from(sign.0) < PLAIN_AND_TWICE_STRUCK {
            darkest = darkest.max(mean(&shade));
        }
        let mut blurred = shade;
        blur(&mut blurred, [ACROSS, DOWN], BLUR);
        Shaded { sign, mean: mean(&blurred), blurred }
    };
    let is_left_out = |sign: &Sign| *sign == Sign::of('`');
    let all = Sign::all().filter(|sign| !is_left_out(sign)).map(shaded).collect();
    Signs { all, darkest }
});

fn blur(shade: &mut [f32], [wide, tall]: [usize; 2], sigma: f32) {
    let beside = (-0.5 / (sigma * sigma)).exp();
    let sum = 1.0 + 2.0 * beside;
    let (middle, beside) = (1.0 / sum, beside / sum);
    let mix = |before: f32, here: f32, after: f32| here * middle + (before + after) * beside;
    for row in shade.chunks_exact_mut(wide) {
        let mut before = row[0];
        for x in 0..wide {
            let here = row[x];
            row[x] = mix(before, here, row[(x + 1).min(wide - 1)]);
            before = here;
        }
    }
    let mut above = shade[..wide].to_vec();
    for y in 0..tall {
        for (x, above) in above.iter_mut().enumerate() {
            let here = shade[y * wide + x];
            shade[y * wide + x] = mix(*above, here, shade[(y + 1).min(tall - 1) * wide + x]);
            *above = here;
        }
    }
}

pub fn signs_that_look_like(mut density: Vec<f32>, [wide, tall]: [usize; 2]) -> Vec<Sign> {
    const BLUR: f32 = 0.5;
    const MOST: f32 = 2.0;
    const DARKER_THAN_THE_DARKEST_SIGN: f32 = 1.12;
    const NOTHING_WORTH_PRINTING: f32 = 0.035;
    const WEIGHT_OF_THE_MEAN: f32 = 2.2;
    let Signs { all, darkest } = &*SIGNS;
    density.iter_mut().for_each(|v| *v = v.clamp(0.0, MOST) * darkest * DARKER_THAN_THE_DARKEST_SIGN);
    blur(&mut density, [wide, tall], BLUR);
    let sign_at = |column: usize, row: usize| {
        let wanted: Shade =
            std::array::from_fn(|i| density[(row * DOWN + i / ACROSS) * wide + column * ACROSS + i % ACROSS]);
        if wanted.iter().all(|v| *v < NOTHING_WORTH_PRINTING) {
            return Sign::BLANK;
        }
        let mean = wanted.iter().sum::<f32>() / POINTS as f32;
        let difference = |shaded: &Shaded| {
            let shape = shaded.blurred.iter().zip(&wanted).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / POINTS as f32;
            shape + WEIGHT_OF_THE_MEAN * (shaded.mean - mean).powi(2)
        };
        let nearest = all.iter().map(|shaded| (difference(shaded), shaded.sign)).min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map_or(Sign::BLANK, |(_, sign)| sign)
    };
    (0..tall / DOWN)
        .flat_map(|row| (0..wide / ACROSS).map(move |column| (column, row)))
        .map(|(c, r)| sign_at(c, r))
        .collect()
}

const BYTES: usize = 4;
const ROWS_OF_TEXELS_FOR_A_ROW: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub columns: usize,
    pub rows: usize,
    rgba: Vec<u8>,
}

impl Sheet {
    pub fn blank(columns: usize, rows: usize) -> Sheet {
        let (columns, rows) = (columns.max(1), rows.max(1));
        let clear_and_opaque = [0, 0, 0, u8::MAX];
        Sheet { columns, rows, rgba: clear_and_opaque.repeat(columns * rows * ROWS_OF_TEXELS_FOR_A_ROW) }
    }

    fn texels(&self, column: usize, row: usize) -> [usize; 2] {
        let start = (row * ROWS_OF_TEXELS_FOR_A_ROW * self.columns + column) * BYTES;
        [start, start + self.columns * BYTES]
    }

    pub fn put(&mut self, column: usize, row: usize, sign: Sign, ink: Rgb) {
        if column < self.columns && row < self.rows {
            let [sign_at, ink_at] = self.texels(column, row);
            self.rgba[sign_at] = sign.0;
            self.rgba[ink_at..ink_at + 3].copy_from_slice(&ink.bytes());
        }
    }

    pub fn write(&mut self, column: usize, row: usize, letters: &str, ink: Rgb) {
        let signs = letters.chars().map(Sign::of).enumerate().filter(|(_, sign)| *sign != Sign::BLANK);
        signs.for_each(|(i, sign)| self.put(column + i, row, sign, ink));
    }

    pub fn sign(&self, column: usize, row: usize) -> Sign {
        Sign(self.rgba[self.texels(column, row)[0]])
    }

    pub fn is_blank(&self) -> bool {
        self.rgba
            .chunks_exact(self.columns * BYTES)
            .step_by(ROWS_OF_TEXELS_FOR_A_ROW)
            .all(|row| row.as_chunks::<BYTES>().0.iter().all(|texel| Sign(texel[0]) == Sign::BLANK))
    }

    pub fn put_sheet(&mut self, first_row: usize, other: &Sheet) {
        assert_eq!(self.columns, other.columns, "sheets of the same paper");
        let start = self.texels(0, first_row)[0];
        self.rgba[start..start + other.rgba.len()].copy_from_slice(&other.rgba);
    }

    fn size_in_texels(&self) -> [usize; 2] {
        [self.columns, self.rows * ROWS_OF_TEXELS_FOR_A_ROW]
    }

    pub fn put_on(&self, pixels: &Pixels) {
        let [wide, tall] = self.size_in_texels();
        pixels.set(wide as u32, tall as u32, self.rgba.clone());
    }

    pub fn print(self, album: &Album, name: &str, letter: Letter) -> El {
        let [size, size_in_texels] = [[self.columns, self.rows], self.size_in_texels()];
        let all_rows = Live::new(self.rows as f32);
        let signs = album.upload_if_changed(name, size_in_texels, self.rgba);
        print_the_first_rows(&signs, size, album, letter, &all_rows)
    }
}

pub fn print_the_first_rows(
    signs: &Pixels,
    [columns, rows]: [usize; 2],
    album: &Album,
    letter: Letter,
    printed_rows: &Live<f32>,
) -> El {
    static SHADER: Source = Source::new(include_str!("signs.wgsl"), &[]);
    let shader = Parameters::default()
        .with("SHEET", &[columns as f32, rows as f32])
        .with("LETTER", &letter.pixels.map(|pixels| pixels as f32))
        .with("SIGNS", &[SIGNS_IN_A_ROW as f32, ROWS_OF_SIGNS as f32])
        .with_live("PRINTED_ROWS", printed_rows)
        .of(&SHADER)
        .texture(&letter.atlas(album))
        .texture(signs);
    let [wide, tall] = letter.points();
    el().size(columns as f32 * wide, rows as f32 * tall).image_filter(ImageFilter::Nearest).shader(shader)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    pub pixels: [usize; 2],
    pub pixels_per_point: f32,
}

impl Letter {
    pub fn points(self) -> [f32; 2] {
        self.pixels.map(|pixels| pixels as f32 / self.pixels_per_point)
    }

    pub fn smaller(self, times: usize) -> Letter {
        Letter { pixels: self.pixels.map(|pixels| (pixels / times).max(1)), ..self }
    }

    fn atlas(self, album: &Album) -> Pixels {
        let [wide, _] = self.pixels;
        let size = size_of_every_sign(self.pixels);
        album.upload_once(&format!("signs {wide} pixels wide"), size, || draw_every_sign(self.pixels))
    }
}

fn size_of_every_sign([wide, tall]: [usize; 2]) -> [usize; 2] {
    [wide * SIGNS_IN_A_ROW, tall * ROWS_OF_SIGNS]
}

fn draw_every_sign([wide, tall]: [usize; 2]) -> Vec<u8> {
    let size = size_of_every_sign([wide, tall]);
    let typeface = Typeface::cousine();
    let mut rgba = vec![u8::MAX; size[0] * size[1] * BYTES];
    for sign in Sign::all() {
        let place = usize::from(sign.0);
        let [left, top] = [place % SIGNS_IN_A_ROW * wide, place / SIGNS_IN_A_ROW * tall];
        for (i, ink) in ink_of_a_sign(&typeface, sign, [wide, tall]).into_iter().enumerate() {
            let at = (top + i / wide) * size[0] + left + i % wide;
            rgba[at * BYTES..at * BYTES + 3].fill(ink);
        }
    }
    rgba
}

pub fn every_large_sign() -> Texels {
    static LARGE_SIGNS: LazyLock<Texels> = LazyLock::new(|| {
        let size = size_of_every_sign(PIXELS_OF_A_LARGE_SIGN).map(|v| v as u32);
        Texels::new(size, draw_every_sign(PIXELS_OF_A_LARGE_SIGN))
    });
    LARGE_SIGNS.clone()
}

pub fn signs_by_their_ink() -> Texels {
    const PAIRS_OF_LEVELS: usize = LEVELS_OF_INK * LEVELS_OF_INK;
    static BY_THEIR_INK: LazyLock<Texels> = LazyLock::new(|| {
        let texel = |place: usize| {
            let (above, below) = (place % PAIRS_OF_LEVELS, place / PAIRS_OF_LEVELS);
            let quarters = [above, below].map(|pair| [pair / LEVELS_OF_INK, pair % LEVELS_OF_INK]);
            [sign_with_inks(quarters).0, 0, 0, u8::MAX]
        };
        let side = PAIRS_OF_LEVELS as u32;
        Texels::new([side; 2], (0..PAIRS_OF_LEVELS * PAIRS_OF_LEVELS).flat_map(texel).collect())
    });
    BY_THEIR_INK.clone()
}

fn sign_with_inks(quarters: [[usize; 2]; 2]) -> Sign {
    let level = |i: usize| quarters[i / ACROSS / (DOWN / 2)][i % ACROSS / (ACROSS / 2)];
    let ink = |i: usize| level(i) as f32 / (LEVELS_OF_INK - 1) as f32;
    signs_that_look_like((0..POINTS).map(ink).collect(), [ACROSS, DOWN])[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dark_spot_gets_a_dark_sign_and_a_light_one_a_light_sign() {
        let ink = |v: f32| {
            let [sign] = signs_that_look_like(vec![v; POINTS], [ACROSS, DOWN])[..] else { panic!("one sign") };
            SIGNS.all.iter().find(|shaded| shaded.sign == sign).expect("a sign").mean
        };
        assert_eq!(signs_that_look_like(vec![0.0; POINTS], [ACROSS, DOWN]), [Sign::BLANK]);
        let inks = [0.1, 0.3, 0.6, 1.0].map(ink);
        assert!(inks.windows(2).all(|pair| pair[1] > pair[0] * 1.2), "{inks:?}");
    }

    #[test]
    fn a_sign_is_darker_in_the_half_where_the_country_is_darker() {
        let [nothing, most] = [0, LEVELS_OF_INK - 1];
        let halves = |sign: Sign| {
            let shade = shade_of(&Typeface::cousine(), sign);
            let (above, below) = shade.split_at(POINTS / 2);
            [above, below].map(|half| half.iter().sum::<f32>())
        };
        assert_eq!(sign_with_inks([[nothing; 2]; 2]), Sign::BLANK);
        let [above, below] = halves(sign_with_inks([[most; 2], [nothing; 2]]));
        assert!(above > below, "{above} {below}");
        let [above, below] = halves(sign_with_inks([[nothing; 2], [most; 2]]));
        assert!(below > above, "{above} {below}");
    }

    #[test]
    fn a_sheet_knows_what_is_written_on_it() {
        let mut sheet = Sheet::blank(3, 2);
        assert!(sheet.is_blank());
        sheet.write(1, 1, "|/ past the edge", crate::ui::palette::rgb(0));
        assert_eq!([sheet.sign(0, 1), sheet.sign(1, 1), sheet.sign(2, 1)], [Sign::BLANK, Sign::of('|'), Sign::of('/')]);
        assert!(!sheet.is_blank());
    }
}

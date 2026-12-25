use super::picture::{LEAST_WIDTH_OF_A_BAR, bar_from_to, block_for_a_height, size_of_the_weather};
use super::widget::{
    ALARM, HEAD, PLAIN, alarm, banner_with_the_temperature, ground, ink, on_black_where_the_wallpaper_is_light, picture,
};
use super::{CYAN, Columns, Grid, WHITE, YELLOW};
use crate::ui::face::{Face, Part, SPACE_AT_THE_SIDES as SIDE, WIDE_FROM, on_tap};
use crate::ui::palette::Rgb;
use crate::units::Celsius;
use rune::{El, col, el, row};

const LEAST_HEIGHT_OF_A_ROW: f32 = 20.0;
const LEAST_WIDTH_OF_A_COLUMN: f32 = 46.0;

type Coldest = Celsius;
type Warmest = Celsius;

pub fn table(face: &Face, mut parts: Vec<Part>) -> El {
    let [width, height] = face.size;
    let warning = face.warning();
    let top = HEAD + if warning.is_some() { ALARM } else { 0.0 };
    let (inner, room) = (width - 2.0 * SIDE, height - top - 6.0);
    let rows = ((room / LEAST_HEIGHT_OF_A_ROW) as usize).min(parts.len());
    let columns = ((inner / LEAST_WIDTH_OF_A_COLUMN) as usize).min(parts.len());
    let are_one_under_the_other = rows >= columns;
    parts.truncate(rows.max(columns).max(1));
    let count = parts.len() as f32;
    let ends = ends_of_the_bars(&parts);
    let layout = RowLayout::new([inner, room / count], parts[0].low.is_some());
    let place = |(i, part): (usize, Part)| {
        let i = i as f32;
        let part_of_the_table = if are_one_under_the_other {
            let tall = room / count;
            layout.draw(face, &part, ends).absolute(SIDE, top + 2.0 + tall * i).size(inner, tall)
        } else {
            let wide = inner / count;
            column(face, &part, room).absolute(SIDE + wide * i, top + 2.0).size(wide, room)
        };
        on_tap(part_of_the_table, part.tap, part.label)
    };
    face.sheet_that_opens_the_app(ground)
        .child(banner_with_the_temperature(face))
        .children(warning.map(|title| alarm(title, [width, ALARM]).absolute(0.0, HEAD)))
        .children(parts.into_iter().enumerate().map(place))
}

fn ends_of_the_bars(parts: &[Part]) -> [Celsius; 2] {
    let warmest: Warmest = parts.iter().map(|part| part.high).fold(f32::MIN, f32::max);
    let coldest: Coldest = parts.iter().map(|part| part.low.unwrap_or(part.high)).fold(f32::MAX, f32::min);
    let bars_start_at_the_left_end = parts[0].low.is_none();
    if bars_start_at_the_left_end {
        let block_for_the_coldest = ((warmest - coldest) * 0.2).max(1.0);
        [coldest - block_for_the_coldest, warmest]
    } else {
        [coldest, warmest]
    }
}

struct RowLayout {
    letters: Grid,
    block: f32,
    sky: Option<f32>,
    rain: Option<Columns>,
    low: Columns,
    bar: Option<[f32; 2]>,
}

impl RowLayout {
    const NAME: Columns = 6.0;
    const RAIN: Columns = 4.0;
    const TEMPERATURE: Columns = 4.0;

    fn new([width, tall]: [f32; 2], has_low: bool) -> RowLayout {
        const AROUND_THE_BAR: Columns = 2.0;
        const BLACK_BESIDE_THE_BAR: f32 = 6.0;
        let is_wide = width + 2.0 * SIDE >= WIDE_FROM;
        let block = block_for_a_height((tall - 4.0).min(24.0));
        let sky = (width >= 130.0).then(|| size_of_the_weather(block)[0] + 6.0);
        let room = width - sky.unwrap_or(0.0);
        let gap = if is_wide { 1.0 } else { 0.0 };
        let rain = is_wide.then_some(Self::RAIN);
        let low = if has_low { Self::TEMPERATURE } else { 0.0 };
        let columns = Self::NAME + rain.unwrap_or(0.0) + low + gap + Self::TEMPERATURE;
        let as_tall_as_the_row = Grid::with_tall_letters_of_height(tall - 1.0).letter;
        let letters = Grid { letter: PLAIN.letter.min(as_tall_as_the_row).min(room / columns) };
        let left_for_the_bar = room - letters.x(columns + AROUND_THE_BAR) - BLACK_BESIDE_THE_BAR;
        let has_bar = is_wide && left_for_the_bar >= LEAST_WIDTH_OF_A_BAR;
        let bar = has_bar.then(|| [left_for_the_bar, (tall * 0.45).min(14.0)]);
        RowLayout { letters, block, sky, rain, low: Self::TEMPERATURE + gap, bar }
    }

    fn draw(&self, face: &Face, part: &Part, ends: [Celsius; 2]) -> El {
        let g = self.letters;
        let units = face.report.units;
        let color = |color| ink(face.widget, color);
        let cell = |columns: Columns, words: String, ink: Rgb| {
            row().w(g.x(columns)).justify_end().child(g.tall(words, color(ink)))
        };
        let sky = |width: f32| el().w(width).child(picture(face, part.sky, part.is_dark, self.block));
        let bar = |size: [f32; 2]| {
            let bar = bar_from_to(part.low.unwrap_or(ends[0]), part.high, ends, size);
            on_black_where_the_wallpaper_is_light(face.widget, bar).ml(g.letter)
        };
        row()
            .items_center()
            .child(el().w(g.x(Self::NAME)).child(g.tall(&part.name, color(YELLOW))))
            .children(self.sky.map(sky))
            .children(self.rain.map(|columns| cell(columns, part.chance_worth_saying().unwrap_or_default(), CYAN)))
            .children(part.low.map(|low| cell(self.low, units.temp(low), CYAN)))
            .children(self.bar.map(bar))
            .child(el().grow(1.0))
            .child(cell(Self::TEMPERATURE, units.temp(part.high), WHITE))
    }
}

fn column(face: &Face, part: &Part, tall: f32) -> El {
    const SMALLER: Grid = Grid { letter: 6.5 };
    let units = face.report.units;
    let color = |color| ink(face.widget, color);
    let room = tall - if part.low.is_some() { 20.0 } else { 0.0 };
    let rain = || PLAIN.say(part.chance_worth_saying().unwrap_or_default(), color(CYAN)).h(16.0);
    let numbers = if room >= 80.0 { PLAIN } else { SMALLER };
    col()
        .items_center()
        .justify_center()
        .gap(3.0)
        .child(PLAIN.say(&part.name, color(YELLOW)).h(16.0))
        .children((room >= 68.0).then(|| picture(face, part.sky, part.is_dark, 2.0)))
        .child(numbers.tall(units.temp(part.high), color(WHITE)))
        .children(part.low.map(|low| numbers.tall(units.temp(low), color(CYAN))))
        .children((room >= 98.0).then(rain))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_fits_its_width_and_has_a_bar_only_where_that_has_room() {
        for width in (110..=420).map(|width| width as f32 - 2.0 * SIDE) {
            for (tall, has_low) in (20..=80).flat_map(|tall| [(tall as f32, true), (tall as f32, false)]) {
                let layout = RowLayout::new([width, tall], has_low);
                let RowLayout { letters, sky, rain, low, bar, .. } = layout;
                let low = if has_low { low } else { 0.0 };
                let columns = RowLayout::NAME + rain.unwrap_or(0.0) + low + RowLayout::TEMPERATURE;
                let taken = letters.x(columns) + sky.unwrap_or(0.0) + bar.map_or(0.0, |[bar, _]| bar);
                assert!(taken <= width + 0.01, "{taken} at {width} by {tall}");
                assert!(bar.is_none_or(|[bar, _]| bar >= LEAST_WIDTH_OF_A_BAR), "{bar:?} at {width} by {tall}");
            }
        }
    }
}

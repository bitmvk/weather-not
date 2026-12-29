use super::board::{Board, FlapSize, Turning};
use super::colours::{Colours, Look};
use super::face::{Line, Side, bare, blank, lines_saying};
use super::signs::Signs;
use crate::ui::app::State;
use crate::ui::design::{PixelsPerPoint, times_the_letters};
use crate::ui::palette::Rgb;
use crate::ui::parts::{family, style};
use rune::tok::TextStyle;
use rune::{Cx, El, el, text};
use std::cell::RefCell;
use std::ops::Range;

pub const USUAL_WIDTH_OF_A_FLAP: f32 = 12.0;

fn how_many_fit(length: f32, room: f32) -> usize {
    const LOST_TO_ROUNDING: f32 = 0.01;
    (room / length + LOST_TO_ROUNDING).max(0.0) as usize
}

fn whole_pixels_in(points: f32, pixels_per_point: PixelsPerPoint) -> usize {
    how_many_fit(1.0, points * pixels_per_point).max(1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub flap: FlapSize,
    pub left: f32,
    pub width: f32,
}

impl Grid {
    pub fn of_the_window(cx: &Cx<State>) -> Grid {
        Grid::new(cx.window_size().0, cx.env().scale, times_the_letters(cx))
    }

    fn new(width: f32, pixels_per_point: PixelsPerPoint, times: f32) -> Grid {
        const WIDTH_OF_A_USUAL_PHONE: f32 = 360.0;
        const FEWEST_COLUMNS: usize = 14;
        let smaller = (width / WIDTH_OF_A_USUAL_PHONE).min(1.0);
        let pixels_wide = whole_pixels_in(USUAL_WIDTH_OF_A_FLAP * times * smaller, pixels_per_point);
        Grid::with(width, USUAL_WIDTH_OF_A_FLAP * smaller, FEWEST_COLUMNS, FlapSize { pixels_wide, pixels_per_point })
    }

    pub fn of_a_widget(width: f32, pixels_per_point: PixelsPerPoint) -> Grid {
        const LEAST_MARGIN: f32 = 12.0;
        let pixels_wide = whole_pixels_in(USUAL_WIDTH_OF_A_FLAP, pixels_per_point);
        Grid::with(width, LEAST_MARGIN, 1, FlapSize { pixels_wide, pixels_per_point })
    }

    fn with(width: f32, margin: f32, fewest_columns: usize, flap: FlapSize) -> Grid {
        let columns = how_many_fit(flap.wide(), width - 2.0 * margin).max(fewest_columns);
        let free = (width - columns as f32 * flap.wide()).max(0.0);
        let left = (free / 2.0 * flap.pixels_per_point).floor() / flap.pixels_per_point;
        Grid { columns, flap, left, width }
    }

    pub fn wide(&self) -> f32 {
        self.columns as f32 * self.flap.wide()
    }

    pub fn tall(&self, lines: usize) -> f32 {
        lines as f32 * self.flap.tall()
    }

    pub fn lines_that_fit(&self, height: f32) -> usize {
        how_many_fit(self.flap.tall(), height)
    }

    pub fn place(&self, view: El, columns: Range<usize>, lines: Range<usize>) -> El {
        view.absolute(self.left + columns.start as f32 * self.flap.wide(), self.tall(lines.start))
            .size(columns.len() as f32 * self.flap.wide(), self.tall(lines.len()))
    }

    pub fn painted(&self, words: &str, columns: Range<usize>, line: usize, side: Side, ink: Rgb) -> El {
        const SHARE_OF_THE_HEIGHT: f32 = 0.52;
        const BESIDE_THE_WORDS: f32 = 2.0;
        const SPACE_FOR_ROUNDING: f32 = 1.0;
        let room = columns.len() as f32 * self.flap.wide() - 2.0 * BESIDE_THE_WORDS;
        let print = |size: f32| TextStyle { line_height: self.flap.tall(), ..style(family::ONE_UI, size, 500.0) };
        let width_of = |size: f32| rune::text::measure(words, &[], print(size), None).0;
        let usual = SHARE_OF_THE_HEIGHT * self.flap.tall();
        let size = usual * (room.max(1.0) / width_of(usual).max(1.0)).min(1.0);
        let wide = width_of(size) + SPACE_FOR_ROUNDING;
        let free = (room - wide).max(0.0);
        let before = match side {
            Side::Left => 0.0,
            Side::Middle => free / 2.0,
            Side::Right => free,
        };
        let x = self.left + columns.start as f32 * self.flap.wide() + BESIDE_THE_WORDS + before;
        let words = text(words.to_owned()).font(print(size)).color(ink.into()).truncate();
        el().absolute(x, self.tall(line)).size(wide, self.flap.tall()).child(words)
    }
}

pub struct Stack {
    pub grid: Grid,
    pub colours: &'static Colours,
    top: f32,
    lines: Vec<Line>,
    over: Vec<El>,
}

impl Stack {
    pub fn new(grid: Grid, colours: &'static Colours, top: f32) -> Stack {
        Stack { grid, colours, top, lines: Vec::new(), over: Vec::new() }
    }

    pub fn next(&self) -> usize {
        self.lines.len()
    }

    pub fn lines(&mut self, lines: impl IntoIterator<Item = Line>) -> Range<usize> {
        let from = self.next();
        self.lines.extend(lines);
        from..self.next()
    }

    pub fn blank_line(&mut self) {
        self.lines([blank(self.grid.columns, self.colours.usual.ground)]);
    }

    pub fn blank_lines_down_to(&mut self, y: f32) {
        let free = self.grid.lines_that_fit(y - self.top).saturating_sub(self.next());
        self.lines(std::iter::repeat_n(blank(self.grid.columns, self.colours.usual.ground), free));
    }

    pub fn is_taller_than(&self, y: f32) -> bool {
        self.top + self.grid.tall(self.next()) > y
    }

    pub fn bare_lines(&mut self, count: usize) -> Range<usize> {
        self.lines(std::iter::repeat_n(bare(self.grid.columns), count))
    }

    pub fn say(&mut self, words: &str, look: Look) -> Range<usize> {
        self.lines(lines_saying(words, self.grid.columns, look))
    }

    pub fn say_aloud_too(&mut self, words: &str, look: Look) {
        let lines = self.say(words, look);
        self.read_aloud(words, lines);
    }

    pub fn over(&mut self, view: El, columns: Range<usize>, lines: Range<usize>) {
        self.over.push(self.grid.place(view, columns, lines));
    }

    pub fn press(&mut self, button: El, lines: Range<usize>) {
        self.over(button, 0..self.grid.columns, lines);
    }

    pub fn read_aloud(&mut self, words: &str, lines: Range<usize>) {
        self.press(el().label(words.to_owned()), lines);
    }

    pub fn across_the_page(&mut self, view: El, lines: Range<usize>) {
        let grid = self.grid;
        self.over.push(view.absolute(0.0, grid.tall(lines.start)).size(grid.width, grid.tall(lines.len())));
    }

    pub fn paint(&mut self, words: &str, columns: Range<usize>, line: usize, side: Side) {
        self.over.push(self.grid.painted(words, columns, line, side, self.colours.words_on_the_frame));
    }

    pub fn print(self, board: &RefCell<Board>, signs: &RefCell<Signs>, below: f32, turning: Turning) -> El {
        let Stack { grid, colours, top, lines, over } = self;
        let tall = grid.tall(lines.len());
        let flaps = board.borrow_mut().show(signs, &lines, grid.flap, colours, turning);
        let page = el().absolute(0.0, top).size(grid.width, tall).child(flaps.absolute(grid.left, 0.0)).children(over);
        el().size(grid.width, top + tall + below).instant_changes().child(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usual_phone_has_twenty_eight_flaps_across_whatever_its_screen() {
        for pixels_per_point in [1.0, 1.5, 2.0, 2.625, 2.8125, 3.0, 3.5, 4.0] {
            for width in [320.0, 360.0] {
                let grid = Grid::new(width, pixels_per_point, 1.0);
                assert!((28..=29).contains(&grid.columns), "{} at {width} x {pixels_per_point}", grid.columns);
                assert!(grid.wide() <= width - 2.0 * 10.0, "{}", grid.wide());
            }
        }
        assert_eq!(Grid::new(412.0, 3.0, 1.0).columns, 32);
        assert_eq!([1.3, 2.0].map(|times| Grid::new(360.0, 3.0, times).columns), [21, 14]);
    }

    #[test]
    fn a_flap_is_twice_as_tall_as_wide_in_whole_pixels() {
        let flap = Grid::new(393.0, 2.75, 1.0).flap;
        assert_eq!(flap.tall(), 2.0 * flap.wide());
        assert_eq!((flap.wide() * 2.75).fract(), 0.0);
    }
}

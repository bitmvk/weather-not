use super::card::{self, Card, Face};
use super::dots::{Dots, show};
use super::hours::{Hours, LINE_BELOW, ROW, WORDS_IN_A_ROW};
use super::light::{self, light_around, top_of_the_light};
use super::look::Look;
use crate::ui::app::State;
use crate::ui::design::{Seconds, details_of_the_hour, slide};
use crate::ui::tide::Side;
use crate::units::{UnixSeconds, ZeroToOne};
use rune::{Cx, El, Live, Pixels, RegionToken, RetainedRegion, Spring, Tx, el};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const MARKER: i32 = 9;
const GLIDE: Seconds = 0.26;
const DISSOLVE: Seconds = 0.16;
pub const FADE_OF_THE_NUMBERS: Spring = Spring::new(0.1, 0.0);

struct Picture {
    pixels: Pixels,
    place: Live<[f32; 2]>,
}

impl Default for Picture {
    fn default() -> Picture {
        Picture { pixels: Pixels::new(), place: Live::new([0.0; 2]) }
    }
}

impl Picture {
    fn draw(&self, size: [i32; 2], look: Look) -> El {
        show(&self.pixels, size, look.raster).absolute(0.0, 0.0).live_offset(&self.place)
    }
}

pub struct Marks {
    light: Picture,
    marker: Picture,
    card: Picture,
    place_of_the_picked_row: Live<[f32; 2]>,
    words_of_the_picked_row: RetainedRegion,
    opacity_of_the_words: RefCell<Vec<OpacityOfARow>>,
    shown: RefCell<Option<Shown>>,
}

impl Default for Marks {
    fn default() -> Marks {
        Marks {
            light: Picture::default(),
            marker: Picture::default(),
            card: Picture::default(),
            place_of_the_picked_row: Live::new([0.0; 2]),
            words_of_the_picked_row: RetainedRegion::new(),
            opacity_of_the_words: RefCell::default(),
            shown: RefCell::default(),
        }
    }
}

#[derive(Clone)]
pub struct OpacityOfARow {
    pub time_and_temperature: Live<f32>,
    pub feels: Live<f32>,
    pub numbers_at_the_right: Live<f32>,
}

impl OpacityOfARow {
    fn shown() -> OpacityOfARow {
        let [time_and_temperature, feels, numbers_at_the_right] = std::array::from_fn(|_| Live::new(1.0));
        OpacityOfARow { time_and_temperature, feels, numbers_at_the_right }
    }

    fn hide_under_the_picked_row(&self) {
        for words in [&self.time_and_temperature, &self.feels, &self.numbers_at_the_right] {
            words.snap(0.0);
        }
    }

    fn show_unless_covered(&self, is_feels_covered: bool, are_numbers_covered: bool) {
        let was_picked = self.time_and_temperature.get() == 0.0;
        self.time_and_temperature.snap(1.0);
        for (words, is_covered) in [(&self.feels, is_feels_covered), (&self.numbers_at_the_right, are_numbers_covered)]
        {
            let opacity = if is_covered { 0.0 } else { 1.0 };
            if was_picked {
                words.snap(opacity);
            } else {
                words.set(opacity);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Course {
    done: ZeroToOne,
    set_off_at: Option<Seconds>,
}

impl Course {
    const START: Course = Course { done: 0.0, set_off_at: None };
    const END: Course = Course { done: 1.0, set_off_at: None };

    fn has_arrived(self) -> bool {
        self.done >= 1.0
    }

    fn go_on(&mut self, clock: Seconds, lasts: Seconds) {
        let since = clock - *self.set_off_at.get_or_insert(clock);
        self.done = self.done.max((since / lasts).clamp(0.0, 1.0) as f32);
    }
}

#[derive(Clone, Copy)]
struct Way {
    whole: f32,
    course: Course,
}

impl Way {
    const NONE: Way = Way { whole: 0.0, course: Course::END };

    fn from(whole: f32) -> Way {
        Way { whole, course: Course::START }
    }

    fn left(self) -> f32 {
        self.whole * (1.0 - self.course.done).powi(3)
    }
}

struct Shown {
    hours: Rc<Hours>,
    row: usize,
    side: Side,
    y: f32,
    behind: Way,
    behind_with_the_card: Way,
    last_face: Face,
    dissolve: Course,
    painted_card: Option<Card>,
}

impl Shown {
    fn at(hours: Rc<Hours>, row: usize, side: Side, y: f32) -> Shown {
        let last_face = hours.rows[row].face;
        let (behind, behind_with_the_card, dissolve) = (Way::NONE, Way::NONE, Course::END);
        Shown { hours, row, side, y, behind, behind_with_the_card, last_face, dissolve, painted_card: None }
    }

    fn time(&self) -> UnixSeconds {
        self.hours.rows[self.row].time
    }

    fn now(&self) -> f32 {
        self.y + self.behind.left()
    }

    fn body(&self) -> i32 {
        card::body_that_cuts_no_words(&self.hours, self.row, self.side)
    }

    fn body_from_the_top_of_the_row(&self) -> i32 {
        Card::from_the_top_of_the_row(self.side) + Card::top_of_the_body(self.side, self.body())
    }

    fn go_on_from(&mut self, last: &Shown, follows_a_finger: bool) {
        self.behind = if follows_a_finger || last.y == self.y { last.behind } else { Way::from(last.now() - self.y) };
        self.behind_with_the_card = if last.side == self.side {
            last.behind_with_the_card
        } else {
            let moved = last.body_from_the_top_of_the_row() - self.body_from_the_top_of_the_row();
            Way::from(moved as f32 + last.behind_with_the_card.left())
        };
        let is_the_same_hour = last.hours.rows[last.row].time == self.hours.rows[self.row].time;
        (self.last_face, self.dissolve) = if is_the_same_hour {
            (last.last_face, last.dissolve)
        } else {
            (last.hours.rows[last.row].face, Course::START)
        };
    }

    fn is_moving(&self) -> bool {
        ![self.behind.course, self.behind_with_the_card.course, self.dissolve].into_iter().all(Course::has_arrived)
    }

    fn go_on(&mut self, clock: Seconds) {
        self.behind.course.go_on(clock, GLIDE);
        self.behind_with_the_card.course.go_on(clock, GLIDE);
        self.dissolve.go_on(clock, DISSOLVE);
    }
}

impl slide::Marks for Rc<Hours> {
    fn x_of_the_line(&self, y: f32) -> f32 {
        self.middle_of_the_line(self.dots_down(y)) * self.look.raster.dot
    }

    fn settle(&self, s: &State, y: f32) {
        s.designs.pixel.marks.move_to(s, self, y, false);
    }

    fn grab(&self, s: &mut State, y: f32, _: bool) {
        s.designs.pixel.marks.move_to(s, self, y, false);
    }

    fn follow(&self, s: &State, y: f32) {
        s.designs.pixel.marks.move_to(s, self, y, true);
    }

    fn also_shows_which_hour_it_is(&self, s: &State) -> Option<RegionToken> {
        Some(s.designs.pixel.marks.words_of_the_picked_row.token())
    }
}

impl Marks {
    fn move_to(&self, s: &State, hours: &Rc<Hours>, y_on_the_page: f32, follows_a_finger: bool) {
        let Some(row) = s.hour.and_then(|time| hours.rows.iter().position(|row| row.time == time)) else { return };
        let y = hours.dots_down(y_on_the_page);
        let mut next = Shown::at(hours.clone(), row, s.bubble.side_of_the_row, y);
        let last = self.shown.take();
        if let Some(last) = last.filter(|_| hours.is_moving) {
            next.go_on_from(&last, follows_a_finger);
            next.painted_card = last.painted_card;
        }
        self.hide_what_the_card_touches(&next);
        self.paint_the_marker(&next);
        self.paint(&mut next);
        self.shown.replace(Some(next));
    }

    #[cfg(test)]
    pub fn hours_shown(&self) -> Option<Rc<Hours>> {
        self.shown.borrow().as_ref().map(|shown| shown.hours.clone())
    }

    pub fn forget(&self) {
        self.shown.take();
        for words in self.opacity_of_the_words.borrow().iter() {
            words.show_unless_covered(false, false);
        }
    }

    pub fn step(&mut self, clock: Seconds, tx: &mut Tx) {
        let Some(mut shown) = self.shown.get_mut().take_if(|shown| shown.is_moving()) else { return };
        shown.go_on(clock);
        self.paint(&mut shown);
        if shown.is_moving() {
            tx.wake_after(Duration::ZERO);
        }
        self.shown.replace(Some(shown));
    }

    pub fn words_of_a_row(&self, row: usize) -> OpacityOfARow {
        let mut all = self.opacity_of_the_words.borrow_mut();
        while all.len() <= row {
            all.push(OpacityOfARow::shown());
        }
        all[row].clone()
    }

    fn hide_what_the_card_touches(&self, shown: &Shown) {
        let hours = &shown.hours;
        let dot = hours.look.raster.dot;
        let left = left_of_the_card(hours.look, hours.middle_of_the_line(shown.y));
        let reaches = |[from, to]: [f32; 2]| to > left as f32 * dot && from < (left + card::WIDE) as f32 * dot;
        let [reaches_feels, reaches_numbers] =
            [hours.feels_from_to(), hours.numbers_at_the_right_from_to()].map(reaches);
        let top_of_the_row = shown.y - ROW as f32 / 2.0;
        let top = top_of_the_row + shown.body_from_the_top_of_the_row() as f32;
        let bottom = top + shown.body() as f32;
        for (i, row) in hours.rows.iter().enumerate() {
            let words = self.words_of_a_row(i);
            if i == shown.row {
                words.hide_under_the_picked_row();
                continue;
            }
            let [from, to] = WORDS_IN_A_ROW.map(|dots| (row.top + dots) as f32);
            let is_beside_the_card = to > top && from < bottom;
            words.show_unless_covered(is_beside_the_card && reaches_feels, is_beside_the_card && reaches_numbers);
        }
    }

    fn paint_the_marker(&self, shown: &Shown) {
        let colors = shown.hours.rows[shown.row].face.colors;
        let marker = Dots::paint(MARKER as usize, MARKER as usize, |x, y| {
            let from_the_edge = x.min(y).min(MARKER - 1 - x).min(MARKER - 1 - y);
            Some(match from_the_edge {
                0 => colors.ground(),
                1 | 2 => colors.ink(),
                _ => colors.deep(),
            })
        });
        marker.put_on(&self.marker.pixels);
        let row = &shown.hours.rows[shown.row];
        self.place_of_the_picked_row.snap([0.0, shown.hours.y_on_the_page(row.top as f32)]);
    }

    fn paint(&self, shown: &mut Shown) {
        let (hours, y) = (shown.hours.clone(), shown.now());
        let raster = hours.look.raster;
        let on_the_page = |x: f32, y: f32| [x * raster.dot, hours.y_on_the_page(y)].map(|at| raster.whole_pixels(at));
        let half_a_row = ROW as f32 / 2.0;

        light_around(&hours, y).put_on(&self.light.pixels);
        self.light.place.snap(on_the_page(0.0, top_of_the_light(y) as f32));

        let x = hours.middle_of_the_line(y);
        self.marker.place.snap(on_the_page(x - MARKER as f32 / 2.0, y - half_a_row));

        let left = left_of_the_card(hours.look, x);
        let from_the_row = Card::from_the_top_of_the_row(shown.side) as f32 + shown.behind_with_the_card.left();
        self.card.place.snap(on_the_page(left as f32, y - half_a_row + from_the_row));
        let beside_the_tip = match shown.side {
            Side::Above => y - half_a_row / 2.0,
            Side::Below => y + half_a_row / 2.0,
        };
        let card = Card {
            side: shown.side,
            body: shown.body(),
            arrow: Card::nearest_place_for_the_arrow(hours.middle_of_the_line(beside_the_tip) - left as f32),
            face: hours.rows[shown.row].face,
            last_face: shown.last_face,
            share_of_the_new_face: shown.dissolve.done,
        };
        if shown.painted_card.replace(card) != Some(card) {
            card.paint().put_on(&self.card.pixels);
        }
    }

    pub fn light_and_picked_row(&self, look: Look) -> [El; 3] {
        const MOST_LINES_BELOW: i32 = 3;
        let words = self.words_of_the_picked_row.view("picked words", |s: &State, _: &mut Cx<State>| {
            let shown = s.designs.pixel.marks.shown.borrow();
            shown.as_ref().map_or_else(el, |shown| shown.hours.picked_row(shown.row))
        });
        let tall = ROW + MOST_LINES_BELOW * LINE_BELOW;
        let words = words
            .absolute(0.0, 0.0)
            .size(look.width, look.raster.points(tall))
            .live_offset(&self.place_of_the_picked_row);
        let marker = el()
            .key("picked")
            .absolute(0.0, 0.0)
            .size(look.raster.points(MARKER), look.raster.points(ROW))
            .live_offset(&self.marker.place)
            .child(
                show(&self.marker.pixels, [MARKER, MARKER], look.raster)
                    .absolute(0.0, look.raster.points((ROW - MARKER) / 2)),
            );
        let wide = look.raster.dots_to_cover(look.width) as i32;
        [self.light.draw([wide, light::TALL], look), words, marker]
    }

    pub fn card(&self, s: &State, look: Look) -> El {
        let size = [card::WIDE, card::TALL_WITH_ALL_IT_MAY_NEED];
        let [wide, tall] = size.map(|dots| look.raster.points(dots));
        let time_of_the_row_shown = |s: &State| s.designs.pixel.marks.shown.borrow().as_ref().map(Shown::time);
        let words = details_of_the_hour(s, time_of_the_row_shown, move |s, _, report, hour| {
            let shown = s.designs.pixel.marks.shown.borrow();
            let Some(shown) = shown.as_ref() else { return el() };
            card::words(look, report, hour, shown.hours.rows[shown.row].face.colors, shown.side, shown.body())
        });
        el().key("card")
            .absolute(0.0, 0.0)
            .size(wide, tall)
            .live_offset(&self.card.place)
            .child(show(&self.card.pixels, size, look.raster).absolute(0.0, 0.0))
            .child(words.absolute(0.0, 0.0).size(wide, tall))
    }
}

fn left_of_the_card(look: Look, x: f32) -> i32 {
    const CLEAR_OF_THE_TEMPERATURES: f32 = 114.0;
    const FROM_THE_RIGHT: f32 = 10.0;
    let most = (look.width - FROM_THE_RIGHT) / look.raster.dot - card::WIDE as f32;
    let least = (CLEAR_OF_THE_TEMPERATURES / look.raster.dot).min(most);
    (x - card::WIDE as f32 / 2.0).clamp(least, most).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::open_in_a_window;
    use std::time::Instant;

    #[test]
    #[ignore = "prints how long things take: cargo test time_a_finger -- --ignored --nocapture"]
    fn time_a_finger_on_the_hours() {
        const STEPS: usize = 400;
        let window_where_the_hour_is_on_screen = (411.0, 2400.0);
        let rt = open_in_a_window("pixel", "pixel-hour", window_where_the_hour_is_on_screen);
        let marks = &rt.state.designs.pixel.marks;
        let hours = marks.hours_shown().expect("an open hour");
        let median = |step: &dyn Fn(usize)| {
            let mut taken: Vec<Duration> = (0..STEPS)
                .map(|i| {
                    let started = Instant::now();
                    step(i);
                    started.elapsed()
                })
                .collect();
            taken.sort();
            taken[STEPS / 2]
        };
        let light = median(&|i| light_around(&hours, 60.0 + i as f32 * 0.5).put_on(&marks.light.pixels));
        let card = marks.shown.borrow().as_ref().and_then(|shown| shown.painted_card).expect("a card");
        let card = median(&|i| {
            let share_of_the_new_face = i as f32 / STEPS as f32;
            Card { share_of_the_new_face, ..card }.paint().put_on(&marks.card.pixels);
        });
        println!(
            "{} dots wide: the light {light:?}, the card {card:?}",
            hours.look.raster.dots_to_cover(hours.look.width)
        );
    }
}

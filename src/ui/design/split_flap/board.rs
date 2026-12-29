use super::colours::Colours;
use super::face::{Face, Line};
use super::pace::Pace;
use super::signs::{COUNT_OF_DIGITS, FIRST_SIGN_IN_BETWEEN, SIGNS_IN_A_TILE, SIGNS_IN_BETWEEN, Signs, TILES_ACROSS};
use crate::ui::design::noise::grain;
use crate::ui::design::rhythm::wakes_up_once;
use crate::ui::design::{PixelsPerPoint, Seconds};
use crate::ui::shader::{Parameters, Source};
use rune::{El, ImageFilter, Live, Pixels, Tx, el};
use std::cell::RefCell;
use std::time::Duration;

const SETTLES_FOR_TURNS: f32 = 0.9;
const TEXELS_OF_A_FACE: usize = 4;
const TEXELS_OF_A_TURN: usize = 2;
const TEXELS_OF_A_TURNING_FLAP: usize = 2 * TEXELS_OF_A_FACE + TEXELS_OF_A_TURN;
const THE_FRAME_IS_SEEN: f32 = 0.0;
const NOW_IN_MILLISECONDS: f32 = 30_000.0;

static FLAPS: Source = Source::new(
    include_str!("board.wgsl"),
    &[("SETTLES_FOR_TURNS", SETTLES_FOR_TURNS), ("NOW_IN_MILLISECONDS", NOW_IN_MILLISECONDS)],
)
.telling_apart(&[
    ("TEXELS_OF_A_FACE", TEXELS_OF_A_FACE as u32),
    ("SIGNS_IN_A_TILE", SIGNS_IN_A_TILE as u32),
    ("TILES_ACROSS", TILES_ACROSS as u32),
    ("FIRST_DIGIT", FIRST_SIGN_IN_BETWEEN as u32),
    ("COUNT_OF_DIGITS", COUNT_OF_DIGITS as u32),
    ("FIRST_LETTER", (FIRST_SIGN_IN_BETWEEN + COUNT_OF_DIGITS) as u32),
    ("COUNT_OF_LETTERS", (SIGNS_IN_BETWEEN.len() - COUNT_OF_DIGITS) as u32),
]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlapSize {
    pub pixels_wide: usize,
    pub pixels_per_point: PixelsPerPoint,
}

impl FlapSize {
    pub fn wide(self) -> f32 {
        self.pixels_wide as f32 / self.pixels_per_point
    }

    pub fn tall(self) -> f32 {
        2.0 * self.wide()
    }
}

pub type Turning = Option<&'static Pace>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    before: Face,
    starts: f32,
    seconds: f32,
    count: u8,
    seed: u8,
}

impl Turn {
    fn ends(&self) -> f32 {
        self.starts + (f32::from(self.count) + SETTLES_FOR_TURNS) * self.seconds
    }

    fn still_hides_the_last_face_at(&self, now: f32) -> bool {
        const SHARE_OF_A_TURN_UNTIL_THE_LEAF_IS_FLAT: f32 = 0.65;
        let shown_from = f32::from(self.count) - 1.0 + SHARE_OF_A_TURN_UNTIL_THE_LEAF_IS_FLAT;
        now < self.starts + shown_from * self.seconds
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Flap {
    face: Option<Face>,
    turn: Option<Turn>,
}

#[derive(Default)]
pub struct Board {
    flaps: Vec<Flap>,
    columns: usize,
    size: FlapSize,
    data: Pixels,
    now: Option<Live<f32>>,
    started: Option<Seconds>,
    ends: f32,
    changes: u32,
}

impl Board {
    pub fn is_blank(&self) -> bool {
        self.flaps.is_empty()
    }

    pub fn is_turning(&self) -> bool {
        self.ends > 0.0
    }

    pub fn show(
        &mut self,
        signs: &RefCell<Signs>,
        lines: &[Line],
        size: FlapSize,
        colours: &Colours,
        turning: Turning,
    ) -> El {
        self.turn_to(signs, lines, size, colours, turning);
        self.view(signs, colours)
    }

    pub fn turn_to(
        &mut self,
        signs: &RefCell<Signs>,
        lines: &[Line],
        size: FlapSize,
        colours: &Colours,
        turning: Turning,
    ) {
        let columns = lines.first().map_or(1, Vec::len);
        assert!(lines.iter().all(|line| line.len() == columns), "a board has lines of one length");
        let has_the_same_flaps = columns == self.columns && size == self.size;
        let turning = turning.filter(|_| has_the_same_flaps || self.is_blank());
        let faces = lines.iter().flatten().copied();
        let is_the_same = has_the_same_flaps && self.flaps.iter().map(|flap| flap.face).eq(faces.clone());
        if is_the_same && (turning.is_some() || !self.is_turning()) {
            return;
        }
        (self.columns, self.size) = (columns, size);
        self.flaps = match turning {
            Some(pace) => self.flaps_turning_to(faces, colours, pace),
            None => faces.map(|face| Flap { face, turn: None }).collect(),
        };
        self.changes = self.changes.wrapping_add(1);
        self.write_down(signs);
    }

    fn now(&mut self) -> &Live<f32> {
        self.now.get_or_insert_with(|| Live::new(0.0))
    }

    fn flaps_turning_to(
        &mut self,
        faces: impl Iterator<Item = Option<Face>>,
        colours: &Colours,
        pace: &'static Pace,
    ) -> Vec<Flap> {
        let now = self.now().get();
        let mut first_changed_line = None;
        let flap = |(place, face): (usize, Option<Face>)| {
            let before = self.flaps.get(place).copied();
            let Some(face) = face else { return Flap { face: None, turn: None } };
            let was = before.unwrap_or(Flap { face: Some(Face::blank(colours.usual.ground)), turn: None });
            let Some(face_before) = was.face.filter(|_| was.face != Some(face)) else {
                return Flap { face: Some(face), turn: was.turn };
            };
            if let Some(turn) = was.turn.filter(|turn| turn.still_hides_the_last_face_at(now)) {
                let has_not_begun_and_need_not = now <= turn.starts && turn.before == face;
                return Flap { face: Some(face), turn: (!has_not_begun_and_need_not).then_some(turn) };
            }
            let line = place / self.columns;
            let lines_later = line - *first_changed_line.get_or_insert(line);
            let turn = turn_from(face_before, &face, pace, [place % self.columns, line], lines_later, self.columns);
            Flap { face: Some(face), turn: Some(Turn { starts: now + turn.starts, ..turn }) }
        };
        faces.enumerate().map(flap).collect()
    }

    pub fn step(&mut self, signs: &RefCell<Signs>, clock: Seconds, tx: &mut Tx) {
        if !self.is_turning() {
            return;
        }
        let started = *self.started.get_or_insert(clock);
        let now = (clock - started) as f32;
        self.now().snap(now);
        if now < self.ends {
            tx.wake_after(Duration::ZERO);
        } else {
            self.write_down(signs);
        }
    }

    fn write_down(&mut self, signs: &RefCell<Signs>) {
        let passed = self.now().get();
        for flap in &mut self.flaps {
            flap.turn = flap.turn.filter(|turn| passed < turn.ends());
            if let Some(turn) = &mut flap.turn {
                turn.starts -= passed;
            }
        }
        let turns = self.flaps.iter().filter_map(|flap| flap.turn);
        self.ends = turns.map(|turn| turn.ends()).fold(0.0, f32::max);
        self.started = self.started.filter(|_| self.is_turning()).map(|started| started + Seconds::from(passed));
        self.now().snap(0.0);

        let mut signs = signs.borrow_mut();
        signs.cut_for_flaps_as_wide_as(self.size.pixels_wide);
        let texels_of_a_flap = if self.is_turning() { TEXELS_OF_A_TURNING_FLAP } else { TEXELS_OF_A_FACE };
        let mut texels = Vec::with_capacity(1 + self.flaps.len() * texels_of_a_flap);
        texels.push([texels_of_a_flap as u8, 0, 0]);
        for flap in &self.flaps {
            texels.extend(texels_of(flap.face, &mut signs));
            if self.is_turning() {
                texels.extend(texels_of_a_turn(flap));
                texels.extend(texels_of(flap.turn.map(|turn| turn.before), &mut signs));
            }
        }
        self.write_texels(texels);
    }

    fn write_texels(&self, mut texels: Vec<Texel>) {
        const TEXELS_ACROSS: usize = 512;
        let down = texels.len().div_ceil(TEXELS_ACROSS);
        texels.resize(down * TEXELS_ACROSS, [0; 3]);
        let rgba = texels.into_iter().flat_map(|[r, g, b]| [r, g, b, u8::MAX]).collect();
        self.data.set(TEXELS_ACROSS as u32, down as u32, rgba);
    }

    fn view(&mut self, signs: &RefCell<Signs>, colours: &Colours) -> El {
        let lines = self.flaps.len() / self.columns;
        let [wide, tall] = [self.columns as f32 * self.size.wide(), lines as f32 * self.size.tall()];
        let shader = Parameters::default()
            .with("COLUMNS", &[self.columns as f32])
            .with("LINES", &[lines as f32])
            .with("WIDTH_OF_A_FLAP", &[self.size.pixels_wide as f32])
            .with("LIGHT_LEFT_ON_THE_HINGE", &[colours.light_left_on_the_hinge])
            .with("LIGHT_LEFT_IN_A_GAP", &[colours.light_left_in_a_gap.unwrap_or(THE_FRAME_IS_SEEN)])
            .with("SHADE_OF_A_TURNING_LEAF", &[colours.shade_of_a_turning_leaf])
            .with_live("NOW", self.now())
            .of(&FLAPS)
            .texture(&self.data)
            .texture(signs.borrow_mut().sheet());
        let flaps = el().absolute(0.0, 0.0).size(wide, tall).image_filter(ImageFilter::Nearest).shader(shader);
        let wakes_up = self.is_turning().then(|| wakes_up_once(format!("turn {}", self.changes)));
        el().size(wide, tall).inert().instant_changes().child(flaps).child(el().absolute(0.0, 0.0).children(wakes_up))
    }

    #[cfg(test)]
    pub fn size(&self) -> Option<FlapSize> {
        (!self.is_blank()).then_some(self.size)
    }

    #[cfg(test)]
    pub fn faces(&self) -> Vec<Line> {
        self.flaps.chunks(self.columns.max(1)).map(|line| line.iter().map(|flap| flap.face).collect()).collect()
    }
}

fn turn_from(
    before: Face,
    after: &Face,
    pace: &Pace,
    [column, line]: [usize; 2],
    lines_later: usize,
    columns: usize,
) -> Turn {
    let chance = |salt: i32| grain(line as i32 * 31 + column as i32, salt * 17 + 3);
    let shows_more = pace.shows_signs_in_between && after.is_a_letter();
    let in_order = (lines_later as f32 * pace.every_line_later).min(pace.latest_line);
    let along = column as f32 / columns as f32 * pace.from_left_to_right;
    Turn {
        before,
        starts: in_order + along + chance(2) * pace.uneven,
        seconds: pace.seconds_of_a_turn,
        count: if shows_more { 2 + (chance(1) * 2.0) as u8 } else { 1 },
        seed: (chance(3) * 255.0) as u8,
    }
}

type Texel = [u8; 3];

fn number_and(number: u16, third: u8) -> Texel {
    let [low, high] = number.to_le_bytes();
    [low, high, third]
}

fn texels_of(face: Option<Face>, signs: &mut Signs) -> [Texel; TEXELS_OF_A_FACE] {
    let bare = [[0; 3]; TEXELS_OF_A_FACE];
    face.map_or(bare, |face| [face.top, face.foot, face.ink, number_and(signs.place_of(face.sign), 1)])
}

fn texels_of_a_turn(flap: &Flap) -> [Texel; TEXELS_OF_A_TURN] {
    let (Some(face), Some(turn)) = (flap.face, flap.turn) else { return [[0; 3]; TEXELS_OF_A_TURN] };
    let milliseconds = |seconds: f32| seconds * 1000.0;
    let is_a_number = face.is_a_number() || turn.before.is_a_number();
    [
        number_and((NOW_IN_MILLISECONDS + milliseconds(turn.starts)).max(0.0) as u16, turn.count),
        [milliseconds(turn.seconds) as u8, turn.seed, u8::from(is_a_number)],
    ]
}

#[cfg(test)]
mod tests {
    use super::super::colours::{BLACK_BOARD, Look};
    use super::super::face::{Side, line_saying};
    use super::super::pace::{CHANGING, TURNING};
    use super::*;

    const COLUMNS: usize = 10;
    const SIZE: FlapSize = FlapSize { pixels_wide: 24, pixels_per_point: 2.0 };

    #[derive(Default)]
    struct Hall {
        board: Board,
        signs: RefCell<Signs>,
    }

    impl Hall {
        fn show(&mut self, lines: &[&str], turning: Turning) {
            let lines: Vec<Line> =
                lines.iter().map(|words| line_saying(words, COLUMNS, Side::Left, Look::BLACK_FLAPS)).collect();
            self.board.turn_to(&self.signs, &lines, SIZE, &BLACK_BOARD, turning);
        }

        fn turning(&self) -> Vec<usize> {
            let flaps = self.board.flaps.iter().enumerate();
            flaps.filter(|(_, flap)| flap.turn.is_some()).map(|(place, _)| place).collect()
        }

        fn turn_of_the_first_flap(&self) -> Turn {
            self.board.flaps[0].turn.expect("a turning flap")
        }

        fn wait(&mut self, seconds: f32) {
            self.board.now().snap(seconds);
        }
    }

    #[test]
    fn only_a_changed_flap_turns() {
        let mut hall = Hall::default();
        hall.show(&["14:00 22°"], None);
        assert!(!hall.board.is_turning());
        hall.show(&["15:00 22°"], Some(&TURNING));
        assert_eq!(hall.turning(), [1]);
        hall.show(&["15:00 22°"], Some(&TURNING));
        assert_eq!(hall.turning(), [1], "building the page again starts nothing");
    }

    #[test]
    fn the_new_words_are_there_at_once_without_a_pace() {
        let mut hall = Hall::default();
        hall.show(&["14:00"], None);
        hall.show(&["15:00"], Some(&CHANGING));
        hall.show(&["16:00"], None);
        assert!(!hall.board.is_turning() && hall.turning().is_empty());
        assert_eq!(hall.board.faces(), [line_saying("16:00", COLUMNS, Side::Left, Look::BLACK_FLAPS)]);
    }

    #[test]
    fn a_whole_change_takes_less_than_a_second() {
        let mut hall = Hall::default();
        hall.show(&["Glasgow", "Rain"], Some(&CHANGING));
        assert!((0.2..1.0).contains(&hall.board.ends), "{}", hall.board.ends);
    }

    #[test]
    fn a_flap_changed_again_while_it_turns_brings_the_newest_face_in_the_same_turn() {
        let mut hall = Hall::default();
        hall.show(&["1"], None);
        hall.show(&["2"], Some(&TURNING));
        let first = hall.turn_of_the_first_flap();
        hall.wait(0.04);
        hall.show(&["3"], Some(&TURNING));
        let turn = hall.turn_of_the_first_flap();
        assert_eq!(Some(turn.before), line_saying("1", 1, Side::Left, Look::BLACK_FLAPS)[0]);
        assert!((turn.starts - (first.starts - 0.04)).abs() < 0.001, "started again at {}", turn.starts);
    }

    #[test]
    fn a_flap_that_already_shows_its_face_turns_on_from_it() {
        let mut hall = Hall::default();
        hall.show(&["1"], None);
        hall.show(&["2"], Some(&TURNING));
        let first = hall.turn_of_the_first_flap();
        hall.wait(0.11);
        hall.show(&["3"], Some(&TURNING));
        let turn = hall.turn_of_the_first_flap();
        assert_eq!(Some(turn.before), line_saying("2", 1, Side::Left, Look::BLACK_FLAPS)[0]);
        assert!((turn.starts - first.starts).abs() < 0.001, "a new turn starts at {}", turn.starts);
    }

    #[test]
    fn a_flap_that_need_not_turn_after_all_stays() {
        let mut hall = Hall::default();
        hall.show(&["Now"], None);
        hall.show(&["Not"], Some(&TURNING));
        hall.show(&["Now"], Some(&TURNING));
        assert!(hall.turning().is_empty());
        assert!(!hall.board.is_turning());
    }

    #[test]
    fn another_size_of_flap_is_there_at_once() {
        let mut hall = Hall::default();
        hall.show(&["14:00"], None);
        let larger = FlapSize { pixels_wide: 48, ..SIZE };
        let lines = [line_saying("15:00", COLUMNS / 2, Side::Left, Look::BLACK_FLAPS)];
        hall.board.turn_to(&hall.signs, &lines, larger, &BLACK_BOARD, Some(&CHANGING));
        assert!(!hall.board.is_turning());
    }
}

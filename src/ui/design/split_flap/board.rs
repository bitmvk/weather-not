use super::pace::{CHANGING, Pace};
use super::plate::{Ink, Plate, Row, Tone, WIDTH_OF_A_FLAP_FOR_EACH_POINT, Words};
use crate::ui::design::letterpress::{Typeface, ink_of};
use crate::ui::design::noise::grain;
use crate::ui::design::{PixelsPerPoint, Seconds};
use crate::ui::palette::rgb;
use crate::ui::shader::{Parameters, Source};
use rune::{BlendMode, Color, El, Live, Pixels, Tx, el};
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const SETTLES_FOR_TURNS: f32 = 0.9;
const SIZE_ON_THE_SHEET: f32 = 100.0;
const CELL: [usize; 2] = [96, 128];
const CELLS_IN_A_ROW: usize = 8;
const BASELINE_ON_THE_SHEET: f32 = 100.0;
const SIGNS: &str = "0123456789abcdefghiklmnopqrstuwy";
const DIGITS: u8 = 0;
const SMALL_LETTERS: u8 = 10;

static FLAPS: Source = Source::new(
    include_str!("board.wgsl"),
    &[
        ("SETTLES_FOR_TURNS", SETTLES_FOR_TURNS),
        ("WIDTH_OF_A_FLAP_FOR_EACH_POINT", WIDTH_OF_A_FLAP_FOR_EACH_POINT),
        ("SIZE_ON_THE_SHEET", SIZE_ON_THE_SHEET),
        ("HALF_A_CAPITAL", 0.3636),
        ("CELL_WIDE", CELL[0] as f32),
        ("CELL_TALL", CELL[1] as f32),
        ("BASELINE_ON_THE_SHEET", BASELINE_ON_THE_SHEET),
    ],
)
.telling_apart(&[
    ("DARK", Tone::Dark as u32),
    ("LIGHT", Tone::Light as u32),
    ("SIGNAL", Tone::Signal as u32),
    ("LIKELY", Tone::Likely as u32),
    ("BLANK", Tone::Blank as u32),
    ("BLANK_ON_LIGHT", Tone::BlankOnLight as u32),
    ("CARD", Tone::Card as u32),
    ("FACT", Tone::Fact as u32),
    ("NOTHING", Tone::Nothing as u32),
    ("LIT", Tone::Lit as u32),
    ("ALARM", Tone::Alarm as u32),
]);

static SHEET_OF_SIGNS: LazyLock<Pixels> = LazyLock::new(|| {
    const AS_HEAVY_AS_THE_WORDS: f32 = 500.0;
    let typeface = Typeface::inter(AS_HEAVY_AS_THE_WORDS);
    let size = [CELLS_IN_A_ROW * CELL[0], SIGNS.len().div_ceil(CELLS_IN_A_ROW) * CELL[1]];
    let mut rgba = vec![0; size[0] * size[1] * 4];
    for (i, sign) in SIGNS.chars().enumerate() {
        let (_, wide) = typeface.write(&sign.to_string(), SIZE_ON_THE_SHEET, [0.0, 0.0]);
        let at = [(CELL[0] as f32 - wide) / 2.0, BASELINE_ON_THE_SHEET];
        let (path, _) = typeface.write(&sign.to_string(), SIZE_ON_THE_SHEET, at);
        let [left, top] = [i % CELLS_IN_A_ROW * CELL[0], i / CELLS_IN_A_ROW * CELL[1]];
        for (k, ink) in ink_of(path.as_ref(), CELL).into_iter().enumerate() {
            let place = (top + k / CELL[0]) * size[0] + left + k % CELL[0];
            rgba[4 * place + 3] = ink;
        }
    }
    let sheet = Pixels::new();
    sheet.set(size[0] as u32, size[1] as u32, rgba);
    sheet
});

type Turning = Option<&'static Pace>;

struct Move {
    before: Plate,
    starts: f32,
    pace: &'static Pace,
}

#[derive(Default)]
pub struct Board {
    asked: Vec<Row>,
    rows: Vec<Row>,
    moves: HashMap<(String, usize), Move>,
    turning: Turning,
    size: [f32; 2],
    pixels_per_point: PixelsPerPoint,
    data: Pixels,
    first_column: usize,
    first_flap: usize,
    now: Option<Live<f32>>,
    started: Option<Seconds>,
    ends: f32,
    changes: u32,
}

impl Board {
    pub fn show(&mut self, rows: Vec<Row>, size: [f32; 2], pixels_per_point: PixelsPerPoint, turning: Turning) -> El {
        self.show_over(&[], rows, size, pixels_per_point, turning)
    }

    pub fn is_blank(&self) -> bool {
        self.asked.is_empty()
    }

    pub fn is_turning(&self) -> bool {
        self.turning.is_some()
    }

    pub fn show_over(
        &mut self,
        under: &[Row],
        rows: Vec<Row>,
        size: [f32; 2],
        pixels_per_point: PixelsPerPoint,
        turning: Turning,
    ) -> El {
        let is_the_same = rows == self.asked && size == self.size && pixels_per_point == self.pixels_per_point;
        if turning.is_none() {
            self.moves.clear();
            self.turning = None;
        }
        if !is_the_same || (turning.is_none() && self.ends > 0.0) {
            self.asked.clone_from(&rows);
            let rows = match turning {
                Some(pace) => self.turn_what_changed(under, rows, pace),
                None => rows,
            };
            (self.rows, self.size, self.pixels_per_point) = (rows, size, pixels_per_point);
            self.write_down();
        }
        self.view()
    }

    fn now(&mut self) -> &Live<f32> {
        self.now.get_or_insert_with(|| Live::new(0.0))
    }

    fn turn_what_changed(&mut self, under: &[Row], mut rows: Vec<Row>, pace: &'static Pace) -> Vec<Row> {
        if self.turning.is_none() {
            (self.started, self.ends) = (None, 0.0);
            self.moves.clear();
            self.now().snap(0.0);
        }
        let now = self.now().get();
        let mut plates: HashMap<(&str, usize), &Plate> = HashMap::new();
        let turns_back = |row: &&Row| {
            let is_shown = self.rows.iter().any(|shown| shown.key == row.key);
            is_shown && rows.iter().all(|asked| asked.key != row.key && !asked.touches(row))
        };
        let turning_back: Vec<Row> = under.iter().filter(turns_back).cloned().collect();
        rows.extend(turning_back);
        for row in under.iter().chain(&self.rows) {
            plates.extend(row.plates.iter().enumerate().map(|(i, plate)| ((row.key.as_str(), i), plate)));
        }
        let mut moves = HashMap::new();
        for row in &rows {
            for (i, plate) in row.plates.iter().enumerate() {
                let key = (row.key.clone(), i);
                let before = plates.get(&(row.key.as_str(), i));
                if before.is_some_and(|before| before.words == plate.words && before.tone == plate.tone) {
                    if let Some(already) = self.moves.remove(&key) {
                        moves.insert(key, already);
                    }
                    continue;
                }
                let blank = || Plate { words: Vec::new(), tone: blank(plate.tone), ..plate.clone() };
                let before =
                    before.map_or_else(blank, |before| Plate { x: plate.x, wide: plate.wide, ..(*before).clone() });
                moves.insert(key, Move { before, starts: now, pace });
            }
        }
        if !moves.is_empty() {
            self.turning = Some(pace);
        }
        self.moves = moves;
        rows
    }

    pub fn step(&mut self, clock: Seconds, tx: &mut Tx) -> bool {
        if self.turning.is_none() {
            return false;
        }
        let started = *self.started.get_or_insert(clock);
        let now = (clock - started) as f32;
        self.now().snap(now);
        if now < self.ends {
            tx.wake_after(Duration::ZERO);
            return false;
        }
        self.turning = None;
        self.moves.clear();
        self.ends = 0.0;
        self.rows.clone_from(&self.asked);
        self.write_down();
        true
    }

    fn pixels(&self, points: f32) -> usize {
        (points * self.pixels_per_point).round().max(0.0) as usize
    }

    fn write_down(&mut self) {
        let [wide, tall] = self.size.map(|points| self.pixels(points));
        let across = self.size[0];
        let mut ends: f32 = 0.0;
        let first_changed = self.rows.iter().position(|row| self.moves.keys().any(|(key, _)| *key == row.key));
        let mut sheet = Sheet::new(tall);
        let flaps_by_row: Vec<([usize; 2], Vec<Flap>)> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let rows_from_the_first = index.saturating_sub(first_changed.unwrap_or(index));
                let flaps_of_a_plate = |(i, plate): (usize, &Plate)| {
                    let moved = self.moves.get(&(row.key.clone(), i));
                    let before = moved.map_or(plate, |moved| &moved.before);
                    let strips = strips_of(plate);
                    let flap = |strip: usize| {
                        let sides = [strip, strip + 1].map(|k| plate.x + plate.wide * k as f32 / strips as f32);
                        let turn = moved
                            .and_then(|moved| {
                                turn_of(moved, plate, sides, [index, i + strip], rows_from_the_first, across)
                            })
                            .unwrap_or_default();
                        Flap {
                            sides: sides.map(|x| self.pixels(x).min(wide)),
                            tones: [before.tone, plate.tone],
                            inks: [before.ink, plate.ink],
                            is_first_and_last: [strip == 0, strip + 1 == strips],
                            turn,
                        }
                    };
                    (0..strips).map(flap).collect::<Vec<_>>()
                };
                let flaps: Vec<Flap> = row.plates.iter().enumerate().flat_map(flaps_of_a_plate).collect();
                let end =
                    |flap: &Flap| flap.turn.starts + (flap.turn.count as f32 + SETTLES_FOR_TURNS) * flap.turn.seconds;
                ends = flaps.iter().filter(|flap| flap.turn.count > 0).map(end).fold(ends, f32::max);
                ([self.pixels(row.y), self.pixels(row.y + row.tall).min(tall)], flaps)
            })
            .collect();
        let mut edges: Vec<usize> = flaps_by_row.iter().flat_map(|(rows, _)| *rows).collect();
        edges.sort_unstable();
        edges.dedup();
        for band in edges.windows(2) {
            let mut line = vec![NOTHING; wide];
            let first_flap = sheet.count_of_flaps();
            let in_the_band = flaps_by_row.iter().filter(|([top, bottom], _)| *top <= band[0] && *bottom >= band[1]);
            for (rows, flaps) in in_the_band {
                for flap in flaps {
                    line[flap.sides[0].min(flap.sides[1])..flap.sides[1]]
                        .fill((sheet.count_of_flaps() - first_flap) as u8);
                    sheet.write_flap(*rows, flap, self.pixels_per_point);
                }
            }
            sheet.write_band([band[0], band[1]], line, first_flap);
        }
        self.ends = ends;
        self.changes = self.changes.wrapping_add(1);
        let (size, rgba) = sheet.finish(&mut self.first_column, &mut self.first_flap);
        self.data.set(size[0] as u32, size[1] as u32, rgba);
    }

    fn view(&mut self) -> El {
        let is_turning = self.turning.is_some();
        let [wide, tall] = self.size;
        let board = self.size.map(|points| self.pixels(points) as f32);
        let seconds_of_a_turn = self.turning.unwrap_or(&CHANGING).seconds_of_a_turn;
        let now = self.now().clone();
        let shader = Parameters::default()
            .with("BOARD", &board)
            .with("FIRST_COLUMN", &[self.first_column as f32])
            .with("FIRST_FLAP", &[self.first_flap as f32])
            .with("SECONDS_OF_A_TURN", &[seconds_of_a_turn])
            .with("INKS", &Ink::ALL.map(|ink| ink.rgb().0).concat())
            .with("IS_TURNING", &[f32::from(is_turning)])
            .with_live("NOW", &now)
            .of(&FLAPS)
            .texture(&self.data)
            .texture(&SHEET_OF_SIGNS);
        let layer = || el().absolute(0.0, 0.0).size(wide, tall);
        let flaps = layer().shader(shader);
        if !is_turning {
            return layer()
                .inert()
                .instant_changes()
                .child(flaps)
                .child(layer().children(self.words()))
                .child(layer().children(self.hinges()));
        }
        let [red, green] = [0xFF0000, 0x00FF00].map(Color::srgb);
        let before = self.rows.iter().flat_map(|row| {
            let words = |(i, plate): (usize, &Plate)| {
                let moved = self.moves.get(&(row.key.clone(), i))?;
                Some(
                    moved
                        .before
                        .words
                        .iter()
                        .map(|words| words.view(plate, [row.y, row.tall], red))
                        .collect::<Vec<_>>(),
                )
            };
            row.plates.iter().enumerate().filter_map(words).flatten().collect::<Vec<_>>()
        });
        let after = self.rows.iter().flat_map(|row| {
            row.plates
                .iter()
                .flat_map(|plate| plate.words.iter().map(|words| words.view(plate, [row.y, row.tall], green)))
        });
        let wakes_up = el().key(format!("turn {}", self.changes)).size(0.0, 0.0).on_mount(
            |_: &mut crate::ui::app::State, tx: &mut Tx| {
                tx.live_only();
                tx.wake_after(Duration::ZERO);
            },
        );
        let faces =
            flaps.child(layer().children(before)).child(layer().blend_mode(BlendMode::PlusLighter).children(after));
        layer().inert().instant_changes().child(faces).child(wakes_up)
    }

    fn words(&self) -> impl Iterator<Item = El> {
        self.rows.iter().flat_map(|row| {
            row.plates.iter().flat_map(|plate| {
                plate.words.iter().map(|words| words.view(plate, [row.y, row.tall], plate.ink.color()))
            })
        })
    }

    fn hinges(&self) -> impl Iterator<Item = El> {
        const LETTERS_SO_LARGE_THAT_THE_HINGE_SHOWS: f32 = 56.0;
        const HINGE: f32 = 1.0;
        let is_large = |words: &Words| words.letters.size >= LETTERS_SO_LARGE_THAT_THE_HINGE_SHOWS;
        self.rows.iter().flat_map(move |row| {
            row.plates.iter().filter(move |plate| plate.words.iter().any(is_large)).map(|plate| {
                el().absolute(plate.x, row.y + (row.tall - HINGE) / 2.0).size(plate.wide, HINGE).fill(rgb(0).into())
            })
        })
    }
}

fn blank(tone: Tone) -> Tone {
    match tone {
        Tone::Dark | Tone::Fact | Tone::Nothing => tone,
        Tone::Light | Tone::Card | Tone::Alarm => Tone::Dark,
        Tone::Signal | Tone::Lit | Tone::Likely | Tone::Blank | Tone::BlankOnLight => Tone::Blank,
    }
}

fn strips_of(plate: &Plate) -> usize {
    let words = plate.words.first().filter(|_| plate.is_cut_into_strips);
    words.map_or(1, |words| ((plate.wide / words.letters.width_of_a_flap()).round() as usize).max(1))
}

struct Flap {
    sides: [usize; 2],
    tones: [Tone; 2],
    inks: [Ink; 2],
    is_first_and_last: [bool; 2],
    turn: Turn,
}

#[derive(Clone, Copy, Default)]
struct Turn {
    starts: f32,
    seconds: f32,
    count: usize,
    seed: u8,
    signs: usize,
    first_sign: f32,
    width_of_a_sign: f32,
    first_of_the_signs: u8,
}

fn turn_of(
    moved: &Move,
    plate: &Plate,
    [left, right]: [f32; 2],
    [row, flap]: [usize; 2],
    rows_from_the_first: usize,
    wide: f32,
) -> Option<Turn> {
    let said_here = |plate: &Plate| -> Vec<Words> {
        let is_here = |words: &&Words| {
            let [from, to] = words.reach(plate);
            from < right && to > left
        };
        plate.words.iter().filter(is_here).cloned().collect()
    };
    let (before, after) = (said_here(&moved.before), said_here(plate));
    if moved.before.tone == plate.tone && before == after {
        return None;
    }
    let chance = |salt: i32| grain(row as i32 * 31 + flap as i32, salt * 17 + 3);
    let pace = moved.pace;
    let count = if pace.shows_faces_in_between && !plate.words.is_empty() { 2 + (chance(1) * 2.0) as usize } else { 1 };
    let in_order = (rows_from_the_first as f32 * pace.every_row_later).min(pace.latest_row);
    let delay = in_order + left / wide * pace.from_left_to_right + chance(2) * pace.uneven;
    let mut turn = Turn {
        starts: moved.starts + delay,
        seconds: pace.seconds_of_a_turn,
        count,
        seed: (chance(3) * 255.0) as u8,
        ..Turn::default()
    };
    if let Some(words) = after.first().or(before.first()) {
        let is_a_number = words.words.starts_with(|letter: char| letter.is_ascii_digit() || letter == '−');
        turn.first_of_the_signs = if is_a_number { DIGITS } else { SMALL_LETTERS };
        turn.width_of_a_sign = words.letters.width_of_a_flap();
        if plate.is_cut_into_strips {
            const LEAST_SHARE_OF_A_FLAP_FOR_A_SIGN: f32 = 0.4;
            let [from, to] = words.reach(plate);
            let is_mostly_beside = to.min(right) - from.max(left) < LEAST_SHARE_OF_A_FLAP_FOR_A_SIGN * (right - left);
            turn.signs = usize::from(!is_mostly_beside);
            turn.first_sign = (left + right - turn.width_of_a_sign) / 2.0;
        } else {
            let [from, to] = words.reach(plate);
            turn.signs = ((to - from) / turn.width_of_a_sign).round().max(1.0) as usize;
            turn.first_sign = (from + to - turn.signs as f32 * turn.width_of_a_sign) / 2.0;
        }
    }
    Some(turn)
}

const NOTHING: u8 = 255;
const TEXELS_OF_A_FLAP: usize = 8;
const TEXELS_OF_A_SHEET_ACROSS: usize = 512;
type Texel = [u8; 3];

struct Sheet {
    band_at: Vec<u8>,
    bands: Vec<Texel>,
    lines: Vec<Vec<u8>>,
    flaps: Vec<Texel>,
}

fn number_and(number: usize, third: u8) -> Texel {
    let [low, high] = (number.min(usize::from(u16::MAX)) as u16).to_le_bytes();
    [low, high, third]
}

impl Sheet {
    fn new(tall: usize) -> Sheet {
        Sheet { band_at: vec![NOTHING; tall], bands: Vec::new(), lines: Vec::new(), flaps: Vec::new() }
    }

    fn count_of_flaps(&self) -> usize {
        self.flaps.len() / TEXELS_OF_A_FLAP
    }

    fn write_band(&mut self, [top, bottom]: [usize; 2], line: Vec<u8>, first_flap: usize) {
        if self.count_of_flaps() == first_flap {
            return;
        }
        self.band_at[top..bottom].fill(self.bands.len() as u8);
        let known = self.lines.iter().position(|other| *other == line);
        let line = known.unwrap_or_else(|| {
            self.lines.push(line);
            self.lines.len() - 1
        });
        self.bands.push(number_and(first_flap, line as u8));
    }

    fn write_flap(&mut self, [top, bottom]: [usize; 2], flap: &Flap, pixels_per_point: PixelsPerPoint) {
        const LEFT_CORNER: u8 = 16;
        const RIGHT_CORNER: u8 = 32;
        const SO_IT_IS_NEVER_NEGATIVE: f32 = 1000.0;
        let Flap { sides: [left, right], tones: [before, after], inks, is_first_and_last: [is_first, is_last], turn } =
            flap;
        let corners = u8::from(*is_first) * LEFT_CORNER + u8::from(*is_last) * RIGHT_CORNER;
        let first_sign = (turn.first_sign * pixels_per_point + SO_IT_IS_NEVER_NEGATIVE).max(0.0) as usize;
        self.flaps.extend([
            number_and(*left, *after as u8 | corners),
            number_and(*right, *before as u8),
            number_and(top, 0),
            number_and(bottom - top, 0),
            number_and((turn.starts * 1000.0) as usize, turn.count as u8),
            [inks[0] as u8, inks[1] as u8, turn.signs as u8],
            number_and(first_sign, (turn.width_of_a_sign * pixels_per_point).round().clamp(1.0, 255.0) as u8),
            [turn.seed, turn.first_of_the_signs, 0],
        ]);
    }

    fn finish(self, first_column: &mut usize, first_flap: &mut usize) -> ([usize; 2], Vec<u8>) {
        let mut texels: Vec<Texel> = self.band_at.into_iter().map(|band| [band, 0, 0]).collect();
        texels.extend(self.bands);
        *first_column = texels.len();
        texels.extend(self.lines.into_iter().flatten().map(|flap| [flap, 0, 0]));
        *first_flap = texels.len();
        texels.extend(self.flaps);
        let down = texels.len().div_ceil(TEXELS_OF_A_SHEET_ACROSS).max(1);
        texels.resize(down * TEXELS_OF_A_SHEET_ACROSS, [0; 3]);
        let rgba = texels.into_iter().flat_map(|[r, g, b]| [r, g, b, u8::MAX]).collect();
        ([TEXELS_OF_A_SHEET_ACROSS, down], rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::super::pace::SLIDING;
    use super::super::plate::{Letters, Side};
    use super::*;

    fn departures(words: [&str; 2]) -> Vec<Row> {
        let plate = |(i, words)| {
            let words = Words::new(words, Letters::new(17.0, 500.0), Side::Middle);
            Plate::new(i as f32 * 100.0, 98.0, Tone::Dark).saying(words)
        };
        vec![Row { key: "row".into(), y: 0.0, tall: 30.0, plates: words.into_iter().enumerate().map(plate).collect() }]
    }

    fn show(board: &mut Board, words: [&str; 2], turning: Turning) {
        board.show(departures(words), [200.0, 30.0], 2.0, turning);
    }

    #[test]
    fn only_a_changed_plate_turns() {
        let mut board = Board::default();
        show(&mut board, ["14:00", "22°"], None);
        assert!(!board.is_turning());
        show(&mut board, ["15:00", "22°"], Some(&SLIDING));
        assert_eq!(board.moves.keys().cloned().collect::<Vec<_>>(), [("row".to_owned(), 0)]);
        assert_eq!(board.moves[&("row".to_owned(), 0)].before.words[0].words, "14:00");
    }

    #[test]
    fn the_new_words_are_there_at_once_without_a_pace() {
        let mut board = Board::default();
        show(&mut board, ["14:00", "22°"], None);
        show(&mut board, ["15:00", "22°"], Some(&CHANGING));
        show(&mut board, ["16:00", "21°"], None);
        assert!(!board.is_turning());
        assert_eq!(board.rows, departures(["16:00", "21°"]));
    }

    #[test]
    fn a_whole_change_takes_less_than_a_second() {
        let mut board = Board::default();
        show(&mut board, ["", ""], None);
        show(&mut board, ["Glasgow", "Rain"], Some(&CHANGING));
        assert!((0.2..1.0).contains(&board.ends), "{}", board.ends);
    }
}

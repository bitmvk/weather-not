use super::paper::Paper;
use super::scene::{Pose, Scene};
use super::signs::{Sheet, Sign, print_the_first_rows};
use crate::ui::design::Seconds;
use crate::ui::design::album::Album;
use crate::ui::design::noise::grain;
use crate::ui::design::rhythm::Rhythm;
use crate::ui::design::sight::Weather;
use crate::ui::palette::Rgb;
use rune::{El, Live, Pixels, Tx, el};

const LINE_OF_THE_PRINTER: Seconds = 1.0 / 40.0;
const LINES_PRINTED_AT_ONCE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    None,
    OnlyTheWeather,
    PrintsInFirst,
}

pub struct Stage {
    set: Option<Set>,
    pub rhythm: Rhythm,
    signs: Pixels,
    printed_rows: Live<f32>,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage { set: None, rhythm: Rhythm::default(), signs: Pixels::new(), printed_rows: Live::new(0.0) }
    }
}

struct Set {
    scene: Scene,
    stars: Vec<Star>,
    poses: [Option<Sheet>; 2],
    printed: usize,
    beats: u32,
}

struct Star {
    column: usize,
    row: usize,
    twinkles_at: u32,
    shape: Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Point,
    Cross,
    Spark,
}

impl Shape {
    const SIZE: [usize; 2] = [5, 3];

    fn letters(self, twinkles: bool) -> [&'static str; Shape::SIZE[1]] {
        match self {
            Shape::Point if twinkles => ["", "  .", ""],
            Shape::Cross | Shape::Spark if twinkles => ["", "  *", ""],
            Shape::Point => ["", "  *", ""],
            Shape::Cross => ["  |", " -+-", "  |"],
            Shape::Spark => [r" \|/", "--*--", r" /|\"],
        }
    }
}

impl Stage {
    pub fn show(&mut self, scene: Scene, paper: Paper, motion: Motion, album: &Album) -> El {
        self.rhythm.is_moving = motion != Motion::None;
        let is_new = self.set.as_ref().is_none_or(|set| set.scene != scene);
        if is_new {
            self.set = Some(Set::new(scene));
        }
        let set = self.set.as_mut().expect("a set that was just made");
        if motion != Motion::PrintsInFirst {
            set.printed = set.scene.size[1];
        }
        self.printed_rows.snap(set.printed as f32);
        if is_new {
            set.picture().put_on(&self.signs);
        }
        let signs =
            print_the_first_rows(&self.signs, set.scene.size, album, paper.letter_of_a_sign(), &self.printed_rows);
        el().absolute(0.0, 0.0).child(signs.absolute(paper.x(0), 0.0)).children(self.rhythm.first_wake_up())
    }

    pub fn step(&mut self, clock: Seconds, tx: &mut Tx) {
        let Some(set) = &mut self.set else { return };
        let is_printing = set.printed < set.scene.size[1];
        let lasts = if is_printing { LINE_OF_THE_PRINTER } else { set.beat() };
        if !self.rhythm.has_a_new_beat(lasts, clock, tx) {
            return;
        }
        if is_printing {
            set.printed = (set.printed + LINES_PRINTED_AT_ONCE).min(set.scene.size[1]);
            self.printed_rows.snap(set.printed as f32);
        } else {
            set.beats = set.beats.wrapping_add(1);
            set.picture().put_on(&self.signs);
        }
    }
}

pub fn still(scene: Scene, paper: &Paper, album: &Album) -> El {
    Set::new(scene).picture().print(album, "picture", paper.letter_of_a_sign())
}

impl Set {
    fn new(scene: Scene) -> Set {
        let mut set = Set { scene, stars: Vec::new(), poses: [None, None], printed: 0, beats: 0 };
        if set.scene.has_stars() {
            set.hang_the_stars();
        }
        set
    }

    fn beat(&self) -> Seconds {
        match self.scene.weather {
            Weather::Rain | Weather::Storm => 1.0 / 8.0,
            Weather::Drizzle | Weather::Ice => 1.0 / 6.0,
            Weather::Snow => 1.0 / 3.0,
            _ => 0.8,
        }
    }

    fn pose(&mut self) -> &Sheet {
        const BEATS_BETWEEN_FLASHES: u32 = 40;
        const BEATS_WITHOUT_THE_BOLT: [u32; 3] = [31, 32, 35];
        let is_second = match self.scene.weather {
            _ if !self.scene.has_two_poses() => false,
            Weather::Storm => BEATS_WITHOUT_THE_BOLT.contains(&(self.beats % BEATS_BETWEEN_FLASHES)),
            _ => self.beats % 2 == 1,
        };
        let pose = if is_second { Pose::Second } else { Pose::First };
        self.poses[usize::from(is_second)].get_or_insert_with(|| self.scene.draw(pose))
    }

    fn hang_the_stars(&mut self) {
        const TRIED: i32 = 46;
        const SHAPES: [Shape; 4] = [Shape::Point, Shape::Spark, Shape::Cross, Shape::Point];
        const FROM_THE_SIDES: usize = 4;
        const ABOVE_THE_FOOT: usize = 12;
        const LARGE_ONES_APART: [usize; 2] = [12, 6];
        const APART: [usize; 2] = [4, 3];
        let [columns, rows] = self.scene.size;
        let [wide, tall] = Shape::SIZE;
        let mut picture = self.scene.draw(Pose::First);
        for i in 0..TRIED {
            let part_of = |salt: i32, signs: usize| (grain(i, salt) * signs as f32) as usize;
            let column = FROM_THE_SIDES + part_of(11, columns.saturating_sub(2 * FROM_THE_SIDES));
            let row = 2 + part_of(47, rows.saturating_sub(ABOVE_THE_FOOT));
            let around: Vec<_> =
                (0..wide * tall).map(|k| [column + k % wide - wide / 2, row + k / wide - tall / 2]).collect();
            let is_nearer_to_another_than = |[across, down]: [usize; 2]| {
                let is_near = |star: &Star| star.column.abs_diff(column) < across && star.row.abs_diff(row) < down;
                self.stars.iter().any(is_near)
            };
            let has_an_empty_sky = around.iter().all(|&[column, row]| picture.sign(column, row).is_faint());
            if !has_an_empty_sky || is_nearer_to_another_than(APART) {
                continue;
            }
            let is_crowded = is_nearer_to_another_than(LARGE_ONES_APART);
            let shape = if is_crowded { Shape::Point } else { SHAPES[i as usize % SHAPES.len()] };
            let behind_it = if shape == Shape::Point { vec![[column, row]] } else { around };
            for [column, row] in behind_it {
                picture.put(column, row, Sign::BLANK, self.scene.inks.black);
            }
            self.stars.push(Star { column, row, twinkles_at: i as u32 % 7, shape });
        }
        self.poses[0] = Some(picture);
    }

    fn picture(&mut self) -> Sheet {
        let mut sheet = self.pose().clone();
        self.let_the_stars_shine(&mut sheet);
        self.let_it_fall(&mut sheet);
        sheet
    }

    fn let_the_stars_shine(&self, sheet: &mut Sheet) {
        const BEATS_BETWEEN_TWINKLES: u32 = 7;
        let [wide, tall] = Shape::SIZE;
        for star in &self.stars {
            let twinkles = self.beats > 0 && self.beats % BEATS_BETWEEN_TWINKLES == star.twinkles_at;
            for (i, letters) in star.shape.letters(twinkles).into_iter().enumerate() {
                sheet.write(star.column - wide / 2, star.row + i - tall / 2, letters, self.scene.inks.black);
            }
        }
    }

    fn let_it_fall(&self, sheet: &mut Sheet) {
        let Some(Fall { for_a_thousand_letters, long, signs, leans }) = Fall::of(self.scene.weather) else { return };
        const UNDER_THE_CLOUDS: f32 = 0.40;
        const HOLES: usize = 4;
        let [columns, rows] = self.scene.size;
        let (top, bottom) = ((rows as f32 * UNDER_THE_CLOUDS) as usize, rows.saturating_sub(3));
        let (left, right) = (HOLES, columns.saturating_sub(HOLES));
        if right <= left || bottom <= top {
            return;
        }
        let (wide, tall) = (right - left, bottom - top);
        let ink: Rgb = self.scene.inks.blue;
        let beats = self.beats as usize;
        for i in 0..wide * tall * for_a_thousand_letters / 1000 {
            let of_this_one = |salt: i32| grain(i as i32 * 3 + salt, salt * 29 + i as i32 / 80);
            let length = long[0] + (of_this_one(1) * (long[1] - long[0] + 1) as f32) as usize;
            let start_row = (of_this_one(2) * tall as f32) as usize;
            let start_column = (of_this_one(3) * wide as f32) as usize;
            let sways = if leans { beats % wide } else { [0, 1, 1, 0][(beats + i) % 4] };
            for k in 0..length {
                let row = (start_row + beats + k) % tall;
                let column = (start_column + 2 * wide - sways - if leans { k } else { 0 }) % wide;
                let (column, row) = (left + column, top + row);
                if sheet.sign(column, row).is_faint() {
                    sheet.put(column, row, Sign::of(signs[(i + k) % signs.len()]), ink);
                }
            }
        }
    }
}

struct Fall {
    for_a_thousand_letters: usize,
    long: [usize; 2],
    signs: &'static [char],
    leans: bool,
}

impl Fall {
    fn of(weather: Weather) -> Option<Fall> {
        let fall =
            |for_a_thousand_letters, long, signs, leans| Some(Fall { for_a_thousand_letters, long, signs, leans });
        match weather {
            Weather::Rain => fall(58, [3, 6], &['/'], true),
            Weather::Storm => fall(44, [3, 6], &['/'], true),
            Weather::Drizzle => fall(48, [1, 2], &['/'], true),
            Weather::Snow => fall(90, [1, 1], &['*', '+', '*', 'o', '.'], false),
            Weather::Ice => fall(70, [1, 1], &['o', '/', '/', 'O'], true),
            _ => None,
        }
    }
}

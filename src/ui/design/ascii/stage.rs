use super::paper::Paper;
use super::scene::{Pose, Scene};
use super::signs::{Letter, Sheet, Sign, print_the_first_rows};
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
    stars: Pixels,
    printed_rows: Live<f32>,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            set: None,
            rhythm: Rhythm::default(),
            signs: Pixels::new(),
            stars: Pixels::new(),
            printed_rows: Live::new(0.0),
        }
    }
}

struct Set {
    scene: Scene,
    stars: Vec<Star>,
    poses: [Option<Sheet>; 2],
    finer: usize,
    printed: usize,
    beats: u32,
}

struct Star {
    column: usize,
    row: usize,
    twinkles_at: u32,
    sign: Sign,
}

impl Stage {
    pub fn show(&mut self, scene: Scene, paper: Paper, motion: Motion, album: &Album) -> El {
        self.rhythm.is_moving = motion != Motion::None;
        let is_new = self.set.as_ref().is_none_or(|set| set.scene != scene);
        if is_new {
            self.set = Some(Set::new(scene, paper.finer()));
        }
        let set = self.set.as_mut().expect("a set that was just made");
        if motion != Motion::PrintsInFirst {
            set.printed = set.scene.size[1];
        }
        self.printed_rows.snap(set.printed as f32);
        if is_new {
            set.put_on(&self.signs, &self.stars);
        }
        let small = paper.letter.smaller(set.finer);
        let [columns, rows] = set.scene.size;
        let sheet = |pixels: &Pixels, size: [usize; 2], letter: Letter, printed: &Live<f32>| {
            print_the_first_rows(pixels, size, album, letter, printed).absolute(paper.x(0), 0.0)
        };
        let stars = (!set.stars.is_empty()).then(|| {
            let size = [columns / set.finer, rows / set.finer];
            sheet(&self.stars, size, paper.letter, &Live::new(size[1] as f32))
        });
        el().absolute(0.0, 0.0)
            .child(el().absolute(0.0, 0.0).children(stars))
            .child(sheet(&self.signs, [columns, rows], small, &self.printed_rows))
            .children(self.rhythm.first_wake_up())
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
            set.put_on(&self.signs, &self.stars);
        }
    }
}

pub fn still(scene: Scene, paper: &Paper, album: &Album) -> El {
    let mut set = Set::new(scene, paper.finer());
    let sky = (!set.stars.is_empty()).then(|| set.starry_sky().print(album, "stars", paper.letter));
    let picture = set.picture().print(album, "picture", paper.letter.smaller(set.finer));
    el().child(el().absolute(0.0, 0.0).children(sky)).child(picture.absolute(0.0, 0.0))
}

impl Set {
    fn new(scene: Scene, finer: usize) -> Set {
        let mut set = Set { scene, stars: Vec::new(), poses: [None, None], finer, printed: 0, beats: 0 };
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
        let finer = self.finer;
        let [columns, rows] = self.scene.size.map(|small| small / finer);
        let mut picture = self.scene.draw(Pose::First);
        let lowest = rows.saturating_sub(6);
        for i in 0..TRIED {
            let column = 2 + (grain(i, 11) * columns.saturating_sub(4) as f32) as usize;
            let row = 1 + (grain(i, 47) * lowest as f32) as usize;
            let below: Vec<[usize; 2]> = (0..finer * finer)
                .map(|k| [column * finer + k % finer, row * finer + k / finer])
                .filter(|&[column, row]| column < picture.columns && row < picture.rows)
                .collect();
            if below.iter().all(|&[column, row]| picture.sign(column, row).is_faint()) {
                for [column, row] in below {
                    picture.put(column, row, Sign::BLANK, self.scene.inks.black);
                }
                let sign = Sign::of([".", "*", "+", "."][i as usize % 4].chars().next().expect("a star"));
                self.stars.push(Star { column, row, twinkles_at: i as u32 % 7, sign });
            }
        }
        self.poses[0] = Some(picture);
    }

    fn picture(&mut self) -> Sheet {
        let mut sheet = self.pose().clone();
        self.let_it_fall(&mut sheet);
        sheet
    }

    fn put_on(&mut self, signs: &Pixels, stars: &Pixels) {
        self.picture().put_on(signs);
        if !self.stars.is_empty() {
            self.starry_sky().put_on(stars);
        }
    }

    fn starry_sky(&self) -> Sheet {
        const BEATS_BETWEEN_TWINKLES: u32 = 7;
        let [columns, rows] = self.scene.size.map(|small| small / self.finer);
        let mut sky = Sheet::blank(columns, rows);
        for star in &self.stars {
            let twinkles = self.beats > 0 && self.beats % BEATS_BETWEEN_TWINKLES == star.twinkles_at;
            let sign = if twinkles { Sign::of(if star.sign == Sign::of('.') { '*' } else { '.' }) } else { star.sign };
            sky.put(star.column, star.row, sign, self.scene.inks.black);
        }
        sky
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

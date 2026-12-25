use super::camera::Camera;
use super::marks::{Inks, dot, pinned};
use super::names::{GROUPS, NameGroup};
use crate::map::Town;
use rune::{El, row};

const WIDTH_OF_A_LETTER: f32 = 6.7;
const WIDTH_OF_A_DIGIT: f32 = 7.2;

#[derive(Clone, Copy, PartialEq)]
struct Room {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Room {
    fn overlaps(&self, other: &Room) -> bool {
        let meet = |a: f32, long: f32, b: f32, other_long: f32| a < b + other_long && b < a + long;
        meet(self.left, self.width, other.left, other.width) && meet(self.top, self.height, other.top, other.height)
    }

    fn of_the_city([x, y]: [f32; 2]) -> Room {
        Room { left: x - 12.0, top: y - 14.0, width: 116.0, height: 28.0 }
    }
}

pub struct Sign<'a> {
    town: &'a Town,
    is_named: bool,
    temp: Option<String>,
    is_left_of_its_dot: bool,
    room: Room,
}

pub struct Signpost<'a> {
    pub camera: &'a Camera,
    pub city: Option<[f32; 2]>,
    pub are_named: bool,
    pub temp: &'a dyn Fn(&Town) -> Option<String>,
    pub left_edge_of_the_tape: f32,
    pub height_of_the_tape: std::ops::Range<f32>,
}

impl<'a> Signpost<'a> {
    pub fn signs(&self, groups: &'a [NameGroup; GROUPS]) -> [Vec<Sign<'a>>; GROUPS] {
        let mut signs = groups.each_ref().map(|group| {
            group.towns.iter().filter(|town| !self.is_under_the_city(town)).map(|town| self.sign(town)).collect()
        });
        self.turn_away_from_the_tape(&mut signs);
        for signs in &mut signs {
            signs.retain(|sign| !(self.runs_under_the_tape(sign) && self.is_beside_the_tape(sign)));
        }
        signs
    }

    fn is_under_the_city(&self, town: &Town) -> bool {
        const ROOM_FOR_ITS_MARK_AND_NUMBER: [f32; 2] = [70.0, 20.0];
        let [x, y] = self.camera.place_on_page(town.at);
        let [width, height] = ROOM_FOR_ITS_MARK_AND_NUMBER;
        self.city.is_some_and(|[a, b]| (x - a).abs() < width && (y - b).abs() < height)
    }

    fn sign(&self, town: &'a Town) -> Sign<'a> {
        let temp = (self.temp)(town);
        let letters = if self.are_named { town.name.chars().count() } else { 0 };
        let width_of_the_temp = temp.as_ref().map_or(0.0, |temp| 4.0 + temp.chars().count() as f32 * WIDTH_OF_A_DIGIT);
        let width = letters as f32 * WIDTH_OF_A_LETTER + width_of_the_temp + 11.0;
        let [x, y] = self.camera.place_on_page(town.at);
        let room = Room { left: x - 4.0, top: y - 8.0, width, height: 16.0 };
        Sign { town, is_named: self.are_named, temp, is_left_of_its_dot: false, room }
    }

    fn turn_away_from_the_tape(&self, signs: &mut [Vec<Sign>; GROUPS]) {
        let mut taken: Vec<Room> = signs.iter().flatten().map(|sign| sign.room).collect();
        taken.extend(self.city.map(Room::of_the_city));
        for sign in signs.iter_mut().flatten().filter(|sign| self.runs_under_the_tape(sign)) {
            let left = Room { left: sign.room.left + 8.0 - sign.room.width, ..sign.room };
            let is_free = taken.iter().all(|other| *other == sign.room || !other.overlaps(&left));
            if is_free && self.camera.place_on_screen(sign.town.at)[0] < self.left_edge_of_the_tape {
                taken.push(left);
                (sign.room, sign.is_left_of_its_dot) = (left, true);
            }
        }
    }

    fn runs_under_the_tape(&self, sign: &Sign) -> bool {
        let [x, _] = self.camera.place_on_screen(sign.town.at);
        !sign.is_left_of_its_dot && x < self.camera.size[0] && x + sign.room.width > self.left_edge_of_the_tape
    }

    fn is_beside_the_tape(&self, sign: &Sign) -> bool {
        self.height_of_the_tape.contains(&self.camera.place_on_screen(sign.town.at)[1])
    }
}

impl Sign<'_> {
    pub fn draw(&self, camera: &Camera, inks: &Inks) -> El {
        const SIZE: f32 = 12.5;
        let ink = inks.at(self.town.at);
        let words = row()
            .gap(4.0)
            .children(self.is_named.then(|| ink.words(&self.town.name, SIZE, 600.0)))
            .children(self.temp.as_ref().map(|temp| ink.words(temp, SIZE, 850.0)));
        let words = if self.is_left_of_its_dot {
            words.pin(None, Some(-9.0), Some(8.0), None)
        } else {
            words.absolute(7.0, -9.0)
        };
        pinned(camera, self.town.at)
            .key(format!("town {} {:.4}", self.town.name, self.town.at[0]))
            .child(dot(6.0, ink.around.alpha(0.5)))
            .child(dot(4.0, ink.ink))
            .child(words)
    }
}

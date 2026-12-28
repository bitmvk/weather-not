use super::camera::Camera;
use super::marks::{FROM_A_TOWN_TO_ITS_NAME, Inks, dot, pinned, write_a_name_and_a_number};
use crate::map::look::{Lettering, StandsOut};
use crate::map::world::{Canvas, EVERY_COPY_IN_REACH};
use crate::map::{Town, towns_from_the_largest};
use rune::{El, Live};
use std::ops::Range;

pub const GROUPS: usize = 3;
const LEAST_SCALE_WITHOUT_OVERLAPS: [f32; GROUPS] = [0.25, 0.5, 0.85];
const ROOM_FOR_A_NAME: [f32; 2] = [96.0, 44.0];
const ROOM_WHERE_NAMES_DECIDE_WHICH_ONES_FIT_ON_THE_PICTURE: [f32; 2] =
    [2.0 * ROOM_FOR_A_NAME[0], 2.0 * ROOM_FOR_A_NAME[1]];
const WIDTH_OF_A_LETTER: f32 = 6.7;
const WIDTH_OF_A_DIGIT: f32 = 7.2;

pub struct NameGroup {
    pub towns: Vec<Town>,
    pub opacity: Live<f32>,
}

impl Default for NameGroup {
    fn default() -> NameGroup {
        NameGroup { towns: Vec::new(), opacity: Live::new(1.0) }
    }
}

pub fn fade(groups: &[NameGroup; GROUPS], scale: f32) {
    for (group, least) in groups.iter().zip(LEAST_SCALE_WITHOUT_OVERLAPS) {
        group.opacity.snap(((scale - least) / (0.15 * least) + 1.0).clamp(0.0, 1.0));
    }
}

pub fn spread(camera: &Camera, canvas: &Canvas, towns_of_tiles: Option<&[Town]>) -> [Vec<Town>; GROUPS] {
    let (towns, smallest_rank) = match towns_of_tiles {
        Some(towns) => (towns, u8::MAX),
        None => (towns_from_the_largest(), (canvas.view.zoom / 256.0).log2() as u8 + 2),
    };
    let edge = std::array::from_fn::<f32, 2, _>(|i| (canvas.size[i] - camera.size[i]) / 2.0);
    let lies_on_picture = |at: [f32; 2], room: [f32; 2]| {
        (0..2).all(|i| (-edge[i] - room[i]..camera.size[i] + edge[i] + room[i]).contains(&at[i]))
    };
    let around_the_world = camera.base.zoom as f32;
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let mut groups: [Vec<Town>; GROUPS] = Default::default();
    for town in towns.iter().filter(|town| town.rank_from_largest <= smallest_rank) {
        let at = camera.place_on_page(town.at);
        if !lies_on_picture(at, ROOM_WHERE_NAMES_DECIDE_WHICH_ONES_FIT_ON_THE_PICTURE) {
            continue;
        }
        let scale_where_they_meet = |larger: &[f32; 2]| {
            let across = (at[0] - larger[0]).abs();
            let away = [across.min((around_the_world - across).abs()), (at[1] - larger[1]).abs()];
            let [across, down] = std::array::from_fn(|i| ROOM_FOR_A_NAME[i] / away[i]);
            across.min(down)
        };
        let least_scale = taken.iter().map(scale_where_they_meet).fold(0.0, f32::max);
        if least_scale < 1.0 {
            taken.push(at);
            let group = LEAST_SCALE_WITHOUT_OVERLAPS.iter().position(|&group| least_scale <= group);
            let copies = EVERY_COPY_IN_REACH.map(|turns| [town.at[0] + turns, town.at[1]]);
            let on_picture =
                copies.into_iter().filter(|copy| lies_on_picture(camera.place_of_this_copy_on_page(*copy), [0.0; 2]));
            groups[group.unwrap_or(GROUPS - 1)].extend(on_picture.map(|copy| Town { at: copy, ..town.clone() }));
        }
    }
    groups
}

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
}

fn padding_of_a_plate(letters: &Lettering) -> f32 {
    if let StandsOut::OnAPlate { padding, .. } = letters.stands_out { padding } else { 0.0 }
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
    pub letters: &'a Lettering,
    pub temp: &'a dyn Fn(&Town) -> Option<String>,
    pub left_edge_of_the_tape: f32,
    pub height_of_the_tape: Range<f32>,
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
        let [x, y] = self.camera.place_of_this_copy_on_page(town.at);
        let [width, height] = ROOM_FOR_ITS_MARK_AND_NUMBER;
        self.city.is_some_and(|[a, b]| (x - a).abs() < width && (y - b).abs() < height)
    }

    fn sign(&self, town: &'a Town) -> Sign<'a> {
        let temp = (self.temp)(town);
        let letters = if self.are_named { town.name.chars().count() } else { 0 };
        let width_of_the_temp = temp.as_ref().map_or(0.0, |temp| 4.0 + temp.chars().count() as f32 * WIDTH_OF_A_DIGIT);
        let width = (letters as f32 * WIDTH_OF_A_LETTER + width_of_the_temp) * self.letters.times_the_size;
        let width = width + 2.0 * padding_of_a_plate(self.letters) + 11.0;
        let [x, y] = self.camera.place_of_this_copy_on_page(town.at);
        let room = Room { left: x - 4.0, top: y - 8.0, width, height: 16.0 };
        Sign { town, is_named: self.are_named, temp, is_left_of_its_dot: false, room }
    }

    fn turn_away_from_the_tape(&self, signs: &mut [Vec<Sign>; GROUPS]) {
        let mut taken: Vec<Room> = signs.iter().flatten().map(|sign| sign.room).collect();
        let room_of_the_city = |[x, y]: [f32; 2]| Room { left: x - 12.0, top: y - 14.0, width: 116.0, height: 28.0 };
        taken.extend(self.city.map(room_of_the_city));
        for sign in signs.iter_mut().flatten().filter(|sign| self.runs_under_the_tape(sign)) {
            let left = Room { left: sign.room.left + 8.0 - sign.room.width, ..sign.room };
            let is_free = taken.iter().all(|other| *other == sign.room || !other.overlaps(&left));
            if is_free && self.place_on_screen(sign)[0] < self.left_edge_of_the_tape {
                taken.push(left);
                (sign.room, sign.is_left_of_its_dot) = (left, true);
            }
        }
    }

    fn place_on_screen(&self, sign: &Sign) -> [f32; 2] {
        self.camera.from_page_to_screen(self.camera.place_of_this_copy_on_page(sign.town.at))
    }

    fn runs_under_the_tape(&self, sign: &Sign) -> bool {
        let [x, _] = self.place_on_screen(sign);
        !sign.is_left_of_its_dot && x < self.camera.size[0] && x + sign.room.width > self.left_edge_of_the_tape
    }

    fn is_beside_the_tape(&self, sign: &Sign) -> bool {
        self.height_of_the_tape.contains(&self.place_on_screen(sign)[1])
    }
}

impl Sign<'_> {
    pub fn draw(&self, camera: &Camera, inks: &Inks) -> El {
        let letters = inks.at(self.town.at);
        let name = self.is_named.then_some(&*self.town.name);
        let words = write_a_name_and_a_number(letters, name, self.temp.as_deref());
        let words = if self.is_left_of_its_dot {
            words.pin(None, Some(-9.0), Some(8.0), None)
        } else {
            words.absolute(FROM_A_TOWN_TO_ITS_NAME, -9.0)
        };
        pinned(camera.place_of_this_copy_on_page(self.town.at))
            .key(format!("town {} {:.4}", self.town.name, self.town.at[0]))
            .child(dot(6.0, letters.around.alpha(0.5)))
            .child(dot(4.0, letters.ink))
            .child(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::world::View;

    const SIZE: [f32; 2] = [400.0, 800.0];

    fn names_around(x: f64, zoom: f64) -> Vec<(String, [f32; 2])> {
        let view = View { center: [x, 0.4], zoom };
        let mut camera = Camera::new(view.center, 1e6);
        camera.set_size(SIZE);
        camera.jump(view);
        camera.rebase(view);
        let canvas = Canvas { view, size: SIZE.map(|v| v * 1.5), scale: 1.0 };
        let towns = spread(&camera, &canvas, None).into_iter().flatten();
        towns.map(|town| (town.name.to_string(), camera.place_of_this_copy_on_page(town.at))).collect()
    }

    #[test]
    fn a_name_stands_on_every_copy_of_the_world_in_the_picture() {
        let width_of_the_world = 500.0;
        let names = names_around(0.95, f64::from(width_of_the_world));
        for (name, [x, y]) in names.iter().filter(|(_, [x, _])| *x < 0.0) {
            let has_a_copy = names.iter().any(|(other, at)| {
                other == name && (at[0] - x - width_of_the_world).abs() < 0.1 && (at[1] - y).abs() < 0.1
            });
            assert!(has_a_copy, "{name}");
        }
        assert!(names.iter().any(|(_, [x, _])| *x < 0.0));
    }

    #[test]
    fn panning_around_the_world_changes_no_name() {
        let names = |x: f64| {
            let mut names: Vec<String> = names_around(x, 450.0).into_iter().map(|(name, _)| name).collect();
            names.sort();
            names.dedup();
            names
        };
        let first = names(0.0);
        assert!(first.len() > 5);
        for step in 1..20 {
            assert_eq!(names(f64::from(step) / 20.0), first, "{step}");
        }
    }
}

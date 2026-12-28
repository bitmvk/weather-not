use super::camera::Camera;
use super::marks::{FROM_A_TOWN_TO_ITS_NAME, Inks, dot, pinned, write_a_name_and_a_number};
use crate::map::look::{Lettering, StandsOut};
use crate::map::world::{Canvas, EVERY_COPY_IN_REACH};
use crate::map::{Town, towns_from_the_largest};
use rune::{El, Live};
use std::collections::VecDeque;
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
        let towns =
            groups.iter().enumerate().flat_map(|(group, names)| names.towns.iter().map(move |town| (group, town)));
        let mut waiting: VecDeque<(usize, Sign)> = towns
            .filter(|(_, town)| !self.is_under_the_city(town))
            .map(|(group, town)| (group, self.sign(town)))
            .collect();
        waiting.make_contiguous().sort_by_key(|(_, sign)| sign.town.rank_from_largest);
        let mut placed: [Vec<Sign>; GROUPS] = Default::default();
        while let Some((group, sign)) = waiting.pop_front() {
            if !self.runs_under_the_tape(&sign) {
                placed[group].push(sign);
                continue;
            }
            let would_vanish = self.is_beside_the_tape(&sign);
            let gives_way = |other: &Sign| would_vanish && other.town.rank_from_largest > sign.town.rank_from_largest;
            let turned = sign.turned_to_the_left();
            let is_in_the_way = |other: &Sign| other.room.overlaps(&turned.room);
            let has_room = self.can_stand_left_of_the_tape(&turned)
                && !placed.iter().flatten().any(is_in_the_way)
                && waiting.iter().all(|(_, other)| !is_in_the_way(other) || gives_way(other));
            if has_room {
                waiting.retain(|(_, other)| !is_in_the_way(other));
                placed[group].push(turned);
            } else if !would_vanish {
                placed[group].push(sign);
            }
        }
        placed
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

    fn can_stand_left_of_the_tape(&self, turned: &Sign) -> bool {
        let room_of_the_city = |[x, y]: [f32; 2]| Room { left: x - 12.0, top: y - 14.0, width: 116.0, height: 28.0 };
        self.place_on_screen(turned)[0] < self.left_edge_of_the_tape
            && !self.city.map(room_of_the_city).is_some_and(|city| city.overlaps(&turned.room))
    }

    fn place_on_screen(&self, sign: &Sign) -> [f32; 2] {
        self.camera.from_page_to_screen(self.camera.place_of_this_copy_on_page(sign.town.at))
    }

    fn runs_under_the_tape(&self, sign: &Sign) -> bool {
        let [x, _] = self.place_on_screen(sign);
        x < self.camera.size[0] && x + sign.room.width > self.left_edge_of_the_tape
    }

    fn is_beside_the_tape(&self, sign: &Sign) -> bool {
        self.height_of_the_tape.contains(&self.place_on_screen(sign)[1])
    }
}

impl<'a> Sign<'a> {
    fn turned_to_the_left(&self) -> Sign<'a> {
        let room = Room { left: self.room.left + 8.0 - self.room.width, ..self.room };
        Sign { is_left_of_its_dot: true, room, temp: self.temp.clone(), ..*self }
    }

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
    use crate::ui::design::DESIGNS;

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

    const LEFT_EDGE_OF_THE_TAPE: f32 = 330.0;
    const HEIGHT_OF_THE_TAPE: Range<f32> = 300.0..700.0;
    const BESIDE_THE_TAPE: f32 = 400.0;
    const ABOVE_THE_TAPE: f32 = 100.0;
    const JUST_LEFT_OF_THE_TAPE: f32 = 300.0;
    const WHERE_A_TURNED_NAME_STANDS: f32 = 240.0;
    const CITY: u8 = 2;
    const VILLAGE: u8 = 11;

    fn names_shown(towns: &[(&'static str, u8, [f32; 2])]) -> Vec<(&'static str, bool)> {
        let view = View { center: [0.5, 0.4], zoom: 40_000.0 };
        let mut camera = Camera::new(view.center, 1e6);
        camera.set_size(SIZE);
        camera.jump(view);
        camera.rebase(view);
        let on_the_world = |on_screen: [f32; 2]| {
            std::array::from_fn(|i| view.center[i] + f64::from(on_screen[i] - SIZE[i] / 2.0) / view.zoom)
        };
        let mut groups: [NameGroup; GROUPS] = Default::default();
        groups[0].towns = towns
            .iter()
            .map(|&(name, rank_from_largest, at)| Town { name: name.into(), at: on_the_world(at), rank_from_largest })
            .collect();
        let signpost = Signpost {
            camera: &camera,
            city: None,
            are_named: true,
            letters: &DESIGNS[0].map(false).lettering,
            temp: &|_| None,
            left_edge_of_the_tape: LEFT_EDGE_OF_THE_TAPE,
            height_of_the_tape: HEIGHT_OF_THE_TAPE,
        };
        let name_of = |sign: &Sign| towns.iter().find(|(name, ..)| *name == sign.town.name).unwrap().0;
        signpost.signs(&groups).iter().flatten().map(|sign| (name_of(sign), sign.is_left_of_its_dot)).collect()
    }

    #[test]
    fn a_smaller_name_gives_way_to_a_larger_one_that_turns_away_from_the_tape() {
        let village = ("Village", VILLAGE, [WHERE_A_TURNED_NAME_STANDS, BESIDE_THE_TAPE]);
        let city = ("Great City", CITY, [JUST_LEFT_OF_THE_TAPE, BESIDE_THE_TAPE]);
        assert_eq!(names_shown(&[village, city]), [("Great City", true)]);
    }

    #[test]
    fn a_name_never_pushes_out_one_as_large_or_larger() {
        for rank in [CITY, VILLAGE] {
            let in_the_way = ("In the way", rank, [WHERE_A_TURNED_NAME_STANDS, BESIDE_THE_TAPE]);
            let village = ("Village", VILLAGE, [JUST_LEFT_OF_THE_TAPE, BESIDE_THE_TAPE]);
            assert_eq!(names_shown(&[village, in_the_way]), [("In the way", false)], "{rank}");
        }
    }

    #[test]
    fn a_name_that_would_not_vanish_pushes_out_no_other() {
        let village = ("Village", VILLAGE, [WHERE_A_TURNED_NAME_STANDS, ABOVE_THE_TAPE]);
        let city = ("Great City", CITY, [JUST_LEFT_OF_THE_TAPE, ABOVE_THE_TAPE]);
        assert_eq!(names_shown(&[village, city]), [("Great City", false), ("Village", false)]);
    }
}

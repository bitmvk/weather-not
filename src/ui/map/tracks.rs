use super::camera::Camera;
use super::marks::{Dot, Inks, pinned, write};
use super::page::{FROM_THE_SIDES, Layout, pill};
use super::{day_in_short, tape};
use crate::map::look::Lettering;
use crate::map::world::Point;
use crate::map::{Fix, Layer, Storm};
use crate::ui::app::State;
use crate::ui::parts::{FeltPress, print, storm_mark};
use crate::ui::theme::Theme;
use rune::{Color, El, Shape, StrokeStyle, canvas, row};
use std::ops::Range;

const LINE: f32 = 2.0;
const LINE_AROUND: f32 = 4.4;
const STRENGTH_AROUND: f32 = 0.45;
const HEIGHT_OF_A_TAG: f32 = 30.0;
const HEIGHT_OF_A_TAG_WITH_ITS_GAP: f32 = 34.0;
const ROOM_FOR_A_LONG_NAME: f32 = 180.0;
const ROOM_FOR_THE_FOOT: f32 = 145.0;
const ROOM_FOR_THE_BUTTONS_OVER_THE_TAPE: f32 = 130.0;

pub fn marks(s: &State, inks: &Inks) -> Vec<El> {
    let map = &s.map;
    let on_card = map.storm_on_card().map(|storm| &storm.id);
    let mark = |(storm, fix): (&Storm, Fix)| {
        let is_on_card = on_card == Some(&storm.id);
        let size = if is_on_card { 34.0 } else { 26.0 };
        let is_south = fix.lat < 0.0;
        let letters = inks.at(fix.at());
        let halo = is_on_card.then(|| Dot::new(44.0, letters.ink.alpha(0.2)));
        pinned(map.camera.place_on_page(fix.at()), halo.as_slice())
            .key(format!("storm {}", storm.id))
            .child(storm_mark(size, is_south, letters.ink, letters.around).absolute(-size / 2.0, -size / 2.0))
            .children((!is_on_card).then(|| write(letters, &storm.name, 12.5, 750.0).absolute(13.0, -9.0)))
    };
    map.storms(s.now).into_iter().map(mark).collect()
}

pub fn track(s: &State, layout: &Layout, storm: &Storm, inks: &Inks) -> El {
    let camera = &s.map.camera;
    let day = |(at, day): (Point, &str)| {
        pinned(camera.place_on_page(at), &[]).child(write(inks.at(at), day, 11.5, 700.0).absolute(9.0, -7.5))
    };
    let line = canvas(line(camera, storm, inks.on_ground)).absolute(0.0, 0.0).size(layout.width, layout.height);
    layout.sheet().key("track").child(line).children(first_place_of_each_day_ahead(s, storm).into_iter().map(day))
}

fn places_in_a_row_over_the_edge_of_the_world(camera: &Camera, storm: &Storm) -> Vec<[f32; 2]> {
    let width_of_the_world = camera.base.zoom as f32;
    let mut last_x = None;
    let place = |fix: &Fix| {
        let [x, y] = camera.place_on_page(fix.at());
        let turns = ((last_x.unwrap_or(x) - x) / width_of_the_world).round();
        let x = x + turns * width_of_the_world;
        last_x = Some(x);
        [x, y]
    };
    storm.fixes().map(place).collect()
}

fn line(camera: &Camera, storm: &Storm, &Lettering { ink, around, .. }: &Lettering) -> Shape {
    let places = places_in_a_row_over_the_edge_of_the_world(camera, storm);
    let (mut unfinished, expected) = places.split_at(storm.seen.len());
    let seen = unfinished;
    let mut shape = Shape::new();
    for leg in storm.legs_without_gaps() {
        let (places, rest) = unfinished.split_at(leg.len());
        unfinished = rest;
        shape = shape.stroke(places.to_vec(), LINE_AROUND, around.alpha(STRENGTH_AROUND));
        shape = shape.stroke(places.to_vec(), LINE, ink.into());
    }
    if !expected.is_empty() {
        let from_where_it_was: Vec<_> = seen.last().into_iter().chain(expected).copied().collect();
        let dashes = StrokeStyle::default().with_dash_array([5.0, 5.0]);
        for (width, color) in [(LINE_AROUND, around.alpha(STRENGTH_AROUND)), (LINE, ink.into())] {
            shape = shape.stroke_styled(from_where_it_was.clone(), false, width, dashes.clone(), color);
        }
    }
    for at in seen {
        shape = disc(disc(shape, *at, 6.4, around.alpha(0.5)), *at, 4.4, ink.into());
    }
    for at in expected {
        shape = disc(disc(shape, *at, 7.6, ink.into()), *at, 4.4, around.into());
    }
    shape
}

fn disc(shape: Shape, [x, y]: [f32; 2], size: f32, color: Color) -> Shape {
    shape.rounded_rect([x - size / 2.0, y - size / 2.0, size, size], size / 2.0, color)
}

fn first_place_of_each_day_ahead(s: &State, storm: &Storm) -> Vec<(Point, &'static str)> {
    let Some(zone) = s.place().map(|place| place.zone()) else { return Vec::new() };
    let mut last_day = storm.seen.last().map(|fix| zone.midnight(fix.time));
    let mut places = Vec::new();
    for fix in &storm.expected {
        let day = Some(zone.midnight(fix.time));
        if day != last_day {
            places.push((fix.at(), day_in_short(&zone, fix.time)));
        }
        last_day = day;
    }
    places
}

#[derive(Clone, Copy)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

impl Way {
    fn arrow(self) -> &'static str {
        match self {
            Way::Left => "‹",
            Way::Right => "›",
            Way::Up => "↑",
            Way::Down => "↓",
        }
    }
}

struct Tag<'a> {
    storm: &'a Storm,
    at: [f32; 2],
    screens_away: f32,
}

fn screens_away([x, y]: [f32; 2], layout: &Layout) -> f32 {
    let past_an_edge = |v: f32, size: f32| (-v).max(v - size).max(0.0) / size;
    past_an_edge(x, layout.width).max(past_an_edge(y, layout.height))
}

pub fn tags(s: &State, t: &Theme, layout: &Layout) -> Option<El> {
    let map = &s.map;
    let is_covered = map.picture.shown.is_none() || map.open.is_some();
    if is_covered || !s.settings.map_layers.has(Layer::Tropical, map.kind.topic()) {
        return None;
    }
    let tag = |(storm, fix): (_, Fix)| {
        let at = map.camera.place_on_screen(fix.at());
        Tag { storm, at, screens_away: screens_away(at, layout) }
    };
    let mut tags: Vec<Tag> = map.storms(s.now).into_iter().map(tag).collect();
    tags.retain(|tag| tag.screens_away > 0.0 && tag.screens_away < 1.0);
    tags.sort_by(|a, b| a.screens_away.total_cmp(&b.screens_away));
    tags.truncate(2);
    let sheet = layout.sheet().key("tags").live_opacity(&map.opacity_of_what_is_laid_out_for_a_view);
    (!tags.is_empty()).then(|| sheet.children(tags.iter().enumerate().map(|(i, tag)| tag.draw(t, layout, i))))
}

impl Tag<'_> {
    fn draw(&self, t: &Theme, layout: &Layout, index: usize) -> El {
        let Range { start: top_of_the_tape, end: bottom } = layout.height_of_the_tape();
        let [x, y] = self.at;
        let (highest, lowest) = (layout.under_the_key() + 8.0, bottom - ROOM_FOR_THE_FOOT);
        let y = (y - HEIGHT_OF_A_TAG / 2.0).min(lowest).max(highest);
        let y_below_the_other = y + HEIGHT_OF_A_TAG_WITH_ITS_GAP * index as f32;
        let way = match x {
            _ if x < 0.0 => Way::Left,
            _ if x > layout.width => Way::Right,
            _ if y_below_the_other < layout.height / 2.0 => Way::Up,
            _ => Way::Down,
        };
        let button = self.button(t, way);
        match way {
            Way::Left => button.pin(Some(FROM_THE_SIDES), Some(y), None, None),
            Way::Right => {
                let is_beside_the_tape = y > top_of_the_tape - ROOM_FOR_THE_BUTTONS_OVER_THE_TAPE;
                let from_the_right = if is_beside_the_tape { tape::WIDTH + 40.0 } else { FROM_THE_SIDES };
                button.pin(None, Some(y), Some(from_the_right), None)
            }
            Way::Up | Way::Down => {
                let rightmost = layout.width - ROOM_FOR_A_LONG_NAME;
                button.absolute(x.min(rightmost).max(FROM_THE_SIDES), y_below_the_other)
            }
        }
    }

    fn button(&self, t: &Theme, way: Way) -> El {
        let id = self.storm.id.clone();
        let words = |words: &str| print(words, 12.0, 700.0, t.ink);
        let (name, arrow) = (words(&self.storm.name), words(way.arrow()));
        let [first, last] = if let Way::Right = way { [name, arrow] } else { [arrow, name] };
        pill(t, &format!("tag {id}"), row().px(9.0).gap(5.0), HEIGHT_OF_A_TAG)
            .label(format!("Go to {}", self.storm.name))
            .press_scale(0.94)
            .tap(move |s, tx| s.go_to_storm(id.clone(), tx))
            .child(first)
            .child(last)
    }
}

use crate::map::world::Point;
use crate::map::{Fix, Storm};
use crate::ui::app::State;
use crate::ui::map::camera::Camera;
use crate::ui::map::day_in_short;
use crate::ui::map::marks::{Ink, Inks, dot, pinned};
use crate::ui::map::page::Layout;
use crate::ui::parts::storm_mark;
use rune::{Color, El, Shape, StrokeStyle, canvas};

const LINE: f32 = 2.0;
const LINE_AROUND: f32 = 4.4;
const STRENGTH_AROUND: f32 = 0.45;

pub fn marks(s: &State, inks: &Inks) -> Vec<El> {
    let map = &s.map;
    let on_card = map.storm_on_card().map(|storm| &storm.id);
    let mark = |(storm, fix): (&Storm, Fix)| {
        let is_on_card = on_card == Some(&storm.id);
        let size = if is_on_card { 34.0 } else { 26.0 };
        let is_south = fix.lat < 0.0;
        let ink = inks.at(fix.at());
        pinned(&map.camera, fix.at())
            .key(format!("storm {}", storm.id))
            .children(is_on_card.then(|| dot(44.0, ink.ink.alpha(0.2))))
            .child(storm_mark(size, is_south, ink.ink, ink.around).absolute(-size / 2.0, -size / 2.0))
            .children((!is_on_card).then(|| ink.words(&storm.name, 12.5, 750.0).absolute(13.0, -9.0)))
    };
    map.storms(s.now).into_iter().map(mark).collect()
}

pub fn track(s: &State, layout: &Layout, storm: &Storm, inks: &Inks) -> El {
    let camera = &s.map.camera;
    let day =
        |(at, day): (Point, &str)| pinned(camera, at).child(inks.at(at).words(day, 11.5, 700.0).absolute(9.0, -7.5));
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

fn line(camera: &Camera, storm: &Storm, Ink { ink, around }: Ink) -> Shape {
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

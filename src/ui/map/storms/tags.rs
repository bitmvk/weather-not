use crate::map::{Layer, Storm};
use crate::ui::app::State;
use crate::ui::map::page::{FROM_THE_SIDES, Layout};
use crate::ui::map::tape;
use crate::ui::parts::{FeltPress, print};
use rune::{El, row};
use std::ops::Range;

const MOST_TAGS: usize = 2;
const HEIGHT: f32 = 30.0;
const HEIGHT_WITH_GAP: f32 = 34.0;
const ROOM_FOR_A_LONG_NAME: f32 = 180.0;
const ROOM_FOR_THE_FOOT: f32 = 145.0;
const ROOM_FOR_THE_BUTTONS_OVER_THE_TAPE: f32 = 130.0;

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

pub fn tags(s: &State, layout: &Layout) -> Option<El> {
    let map = &s.map;
    let is_covered = map.picture.painted.is_none() || map.open.is_some();
    if is_covered || !s.settings.map_layers.has(Layer::Tropical, map.kind.topic()) {
        return None;
    }
    let tag = |(storm, fix): (_, crate::map::Fix)| {
        let at = map.camera.place_on_screen(fix.at());
        Tag { storm, at, screens_away: screens_away(at, layout) }
    };
    let mut tags: Vec<Tag> = map.storms(s.now).into_iter().map(tag).collect();
    tags.retain(|tag| tag.screens_away > 0.0 && tag.screens_away < 1.0);
    tags.sort_by(|a, b| a.screens_away.total_cmp(&b.screens_away));
    tags.truncate(MOST_TAGS);
    let sheet = layout.sheet().key("tags").live_opacity(&map.opacity_of_what_is_laid_out_for_a_view);
    (!tags.is_empty()).then(|| sheet.children(tags.iter().enumerate().map(|(i, tag)| tag.draw(s, layout, i))))
}

impl Tag<'_> {
    fn draw(&self, s: &State, layout: &Layout, index: usize) -> El {
        let Range { start: top_of_the_tape, end: bottom } = layout.height_of_the_tape();
        let [x, y] = self.at;
        let (highest, lowest) = (layout.under_the_key() + 8.0, bottom - ROOM_FOR_THE_FOOT);
        let y = (y - HEIGHT / 2.0).min(lowest).max(highest);
        let y_below_the_other = y + HEIGHT_WITH_GAP * index as f32;
        let way = match x {
            _ if x < 0.0 => Way::Left,
            _ if x > layout.width => Way::Right,
            _ if y_below_the_other < layout.height / 2.0 => Way::Up,
            _ => Way::Down,
        };
        let button = self.button(s, way);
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

    fn button(&self, s: &State, way: Way) -> El {
        let t = s.theme();
        let id = self.storm.id.clone();
        let words = |words: &str| print(words, 12.0, 700.0, t.ink);
        let (name, arrow) = (words(&self.storm.name), words(way.arrow()));
        let [first, last] = if let Way::Right = way { [name, arrow] } else { [arrow, name] };
        row()
            .key(format!("tag {id}"))
            .h(HEIGHT)
            .px(9.0)
            .gap(5.0)
            .items_center()
            .radius(t.corner(HEIGHT / 2.0))
            .fill(t.panel_over_the_map.into())
            .border(1.0, t.panel_edge())
            .role("button")
            .label(format!("Go to {}", self.storm.name))
            .press_scale(0.94)
            .tap(move |s, tx| s.go_to_storm(id.clone(), tx))
            .child(first)
            .child(last)
    }
}

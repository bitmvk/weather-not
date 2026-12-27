use super::camera::Camera;
use super::page::round_button;
use super::{Map, Panel, day_in_short};
use crate::map::{Fix, Layer, Storm};
use crate::ui::app::State;
use crate::ui::parts::{FeltPress, Icon, Slides, small_drawing};
use crate::ui::theme::{Surface, Theme};
use crate::units::{Kilometres, UnixSeconds, compass};
use rune::{Edge, El, LineCap, ScrollSpec, Shape, Tx, col, el, row};
use std::ops::RangeInclusive;
use std::sync::Arc;

const ZOOM_TO_SEE_A_STORM: RangeInclusive<f64> = 3000.0..=Camera::HOME_ZOOM;
const ROOM_FOR_THE_CARD: f32 = 240.0;

fn height_of_a_row(t: &Theme) -> f32 {
    t.tall_enough(t.with_room_for(14.0 + 11.0, 46.0))
}

impl Map {
    pub fn storms(&self, now: UnixSeconds) -> Vec<(&Storm, Fix)> {
        let time = self.time_shown(now);
        self.stock.index.storms.iter().filter_map(|storm| Some((storm, storm.at(time)?))).collect()
    }

    pub fn storm_on_card(&self) -> Option<&Storm> {
        let Some(Panel::Storm { id, .. }) = &self.open else { return None };
        self.stock.index.storms.iter().find(|storm| storm.id == *id)
    }

    fn fix_shown(&self, id: &str, now: UnixSeconds) -> Option<Fix> {
        self.storms(now).into_iter().find(|(storm, _)| &*storm.id == id).map(|(_, fix)| fix)
    }
}

impl State {
    pub fn show_storm(&mut self, id: Arc<str>) {
        let map = &mut self.map;
        let Some(fix) = map.fix_shown(&id, self.now) else { return };
        let ([x, y], [width, height]) = (map.camera.place_on_screen(fix.at()), map.camera.size);
        let would_be_under_its_card = y > height - ROOM_FOR_THE_CARD && x < width * 0.75;
        map.open = Some(Panel::Storm { id, is_card_on_top: would_be_under_its_card });
    }

    pub fn go_to_storm(&mut self, id: Arc<str>, tx: &mut Tx) {
        let map = &mut self.map;
        let Some(fix) = map.fix_shown(&id, self.now) else { return };
        let zoom = map.camera.view.zoom.clamp(*ZOOM_TO_SEE_A_STORM.start(), *ZOOM_TO_SEE_A_STORM.end());
        map.camera.go_to(fix.at(), zoom, tx.clock());
        tx.wake_at(tx.clock());
        map.open = Some(Panel::Storm { id, is_card_on_top: false });
    }
}

pub fn has_button(s: &State) -> bool {
    let map = &s.map;
    let has_layer = s.settings.map_layers.has(Layer::Tropical, map.kind.topic());
    has_layer && map.open.is_none() && map.picture.painted.is_some()
}

pub fn button(s: &State, t: &Theme) -> Option<El> {
    if !has_button(s) {
        return None;
    }
    let count = s.map.storms(s.now).len();
    let has_two_digits = count > 9;
    let badge = el()
        .pin(None, Some(-3.0), Some(-3.0), None)
        .h(18.0)
        .px(if has_two_digits { 4.0 } else { 6.0 })
        .center()
        .radius(t.corner(9.0));
    let badge = t.painted(badge, "count of storms", Surface::filled(t.picked)).child(t.title(
        count.to_string(),
        11.0,
        800.0,
        t.ink_on_picked_over_the_map(),
    ));
    let button = round_button(t, Icon::Storm, "Tropical systems", |s, _| s.toggle_panel(Panel::AllStorms));
    Some(button.child(badge).slides(Edge::Leading))
}

fn head(t: &Theme, title: El) -> El {
    let height = t.tall_enough(t.with_room_for(16.0, 36.0));
    let close = el()
        .key("Close")
        .size(height, height)
        .center()
        .role("button")
        .label("Close")
        .press_scale(0.9)
        .tap(|s, _| {
            s.map.close();
        })
        .child(Icon::Close.draw(16.0, t.ink));
    row().w_full().h(height).pl(12.0).items_center().justify_between().child(title).child(close)
}

fn kilometres_from_the_city(s: &State, fix: &Fix) -> Option<Kilometres> {
    s.place().map(|city| city.kilometres_to(fix.lat, fix.lon) as Kilometres)
}

fn about_how_far_from_the_city(s: &State, fix: &Fix) -> Option<String> {
    let km = kilometres_from_the_city(s, fix)?;
    let to_the_nearest = if km > 1000.0 { 100.0 } else { 10.0 };
    Some(s.units().distance((km / to_the_nearest).round() * to_the_nearest))
}

pub fn card(s: &State, t: &Theme, width: f32) -> Option<El> {
    let storm = s.map.storm_on_card()?;
    let time = s.map.time_shown(s.now);
    let here = storm.at(time);
    let title = here.map_or("Tropical system", |fix| storm.title(fix.metres_per_second));
    let name = row()
        .gap(6.0)
        .items_center()
        .child(t.title(storm.name.as_str(), 16.0, 800.0, t.ink))
        .child(t.smallest_print(title));
    let now = here.map_or("Not there at this hour".into(), |fix| {
        let wind = s.units().wind_with_unit(fix.kmh());
        match storm.heading_from_north(time) {
            Some(heading) => format!("{wind}, moving {}", compass(heading)),
            None => format!("{wind}, standing still"),
        }
    });
    let away = here.and_then(|fix| Some((about_how_far_from_the_city(s, &fix)?, &s.place()?.name)));
    let ahead = storm.expected.iter().filter(|fix| fix.time > time);
    let strongest = ahead.max_by(|a, b| a.metres_per_second.total_cmp(&b.metres_per_second));
    let strongest = strongest.zip(s.place()).map(|(fix, city)| {
        let (wind, day) = (s.units().wind_with_unit(fix.kmh()), day_in_short(&city.zone(), fix.time));
        t.smallest_print(format!("Strongest ahead: {wind}, {day}"))
    });
    let lines = if width < 240.0 { col().gap(3.0) } else { row().gap(12.0) };
    let solid = [[0.0, 21.0]];
    let dashed = [[0.0, 5.0], [8.0, 13.0], [16.0, 21.0]];
    let lines = lines
        .child(sample_of_a_line(t, &solid, "past, NOAA"))
        .children((!storm.expected.is_empty()).then(|| sample_of_a_line(t, &dashed, "expected, ECMWF")));
    let body = col()
        .px(12.0)
        .pb(10.0)
        .gap(3.0)
        .child(t.print(now, 13.0, 650.0, t.ink))
        .children(away.map(|(far, city)| t.smallest_print(format!("{far} from {city}"))))
        .children(strongest)
        .child(lines);
    Some(t.panel("storm card").w(width.min(250.0 * t.times_the_letters.max(1.0))).child(head(t, name)).child(body))
}

fn sample_of_a_line(t: &Theme, dashes: &[[f32; 2]], words: &str) -> El {
    let dash =
        |shape: Shape, [from, to]: &[f32; 2]| shape.line([*from, 1.5], [*to, 1.5], 2.0, LineCap::Butt, t.ink.into());
    let line = small_drawing(dashes.iter().fold(Shape::new(), dash), [21.0, 3.0]);
    row().gap(5.0).items_center().child(line).child(t.smallest_print(words))
}

pub fn list(s: &State, t: &Theme, only: Option<&[Arc<str>]>, width: f32) -> El {
    const MOST_ROWS: usize = 4;
    let mut storms = s.map.storms(s.now);
    storms.retain(|(storm, _)| only.is_none_or(|only| only.contains(&storm.id)));
    let far = |fix: &Fix| kilometres_from_the_city(s, fix).unwrap_or_default();
    storms.sort_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
    let title = match storms.len() {
        _ if only.is_some() => "Which one?".into(),
        0 => "Tropical systems".into(),
        1 => "1 tropical system".into(),
        count => format!("{count} tropical systems"),
    };
    let nothing = || el().px(12.0).pb(12.0).child(t.smallest_print("None at this hour. The layer stays on."));
    let rows = || {
        let half_a_row_shows_that_more_follow = if storms.len() > MOST_ROWS { height_of_a_row(t) / 2.0 } else { 0.0 };
        let height = storms.len().min(MOST_ROWS) as f32 * height_of_a_row(t) - half_a_row_shows_that_more_follow;
        let has_to_go_there = only.is_none();
        let rows = storms.iter().map(|(storm, fix)| line(s, t, storm, fix, has_to_go_there));
        el().key("storms").w_full().h(height).scroll(ScrollSpec::default()).child(col().w_full().children(rows))
    };
    t.panel("storm list").w(width).child(head(t, t.title(title, 14.5, 800.0, t.ink))).child(if storms.is_empty() {
        nothing()
    } else {
        rows()
    })
}

fn line(s: &State, t: &Theme, storm: &Storm, fix: &Fix, has_to_go_there: bool) -> El {
    let id = storm.id.clone();
    let names = col()
        .gap(1.0)
        .child(t.print(storm.name.as_str(), 14.0, 750.0, t.ink))
        .child(t.smallest_print(storm.title(fix.metres_per_second)));
    let facts = col()
        .items_end()
        .gap(1.0)
        .child(t.print(s.units().wind_with_unit(fix.kmh()), 13.0, 700.0, t.ink))
        .children(about_how_far_from_the_city(s, fix).map(|far| t.smallest_print(far)));
    row()
        .key(format!("row {}", storm.id))
        .w_full()
        .h(height_of_a_row(t))
        .px(12.0)
        .items_center()
        .justify_between()
        .role("button")
        .label(storm.name.clone())
        .tap(move |s, tx| if has_to_go_there { s.go_to_storm(id.clone(), tx) } else { s.show_storm(id.clone()) })
        .child(names)
        .child(facts)
}

mod home_screen;
mod link;

pub use super::offscreen::Painter;
pub use crate::widget_choice::{Choice, Kind, Placed, Spot};
pub use home_screen::{ToDraw, draw_every_widget, fetch_what_is_due_blocking, on_placed, placed};
pub use link::{Tap, read_link};

use super::design::Design;
use super::desk::{self, Desk};
use super::hand::Hand;
use super::parts::family;
use super::{FONTS, offscreen};
use crate::place::Place;
use crate::units::{Units, UnixSeconds};
use crate::weather::Forecast;
use rune::{Cx, El, Env, Runtime};
use serde::Serialize;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureSize {
    pub pixels: [u32; 2],
    pub pixels_per_point: f32,
}

impl PictureSize {
    pub fn in_points(&self) -> [f32; 2] {
        self.pixels.map(|pixels| pixels as f32 / self.pixels_per_point)
    }
}

type PixelsFromLeftTopRightAndBottom = [i32; 4];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zone {
    pub inset: PixelsFromLeftTopRightAndBottom,
    pub label: String,
    pub link: String,
}

pub struct Picture {
    pub pixels: Vec<u8>,
    pub zones_from_the_lowest_up: Vec<Zone>,
}

pub struct Widget {
    pub design: &'static Design,
    pub always_print: bool,
    pub units: Units,
    pub choice: Choice,
    pub now: UnixSeconds,
    pub place: Option<Place>,
    pub forecast: Option<Rc<Forecast>>,
    pub desk: Desk,
    pub on_light: bool,
}

impl Widget {
    pub fn place_to_name(&self) -> Option<&Place> {
        self.place.as_ref().filter(|_| !self.choice.spot.goes_with_the_app())
    }

    pub fn stands_on_a_light_wallpaper(&self) -> bool {
        self.choice.see_through && self.on_light
    }

    pub fn hand(&self) -> &'static Hand {
        desk::hand(self.desk.hand, self.always_print)
    }

    pub fn draw(self: &Rc<Self>, painter: &mut Painter, size: &PictureSize) -> Picture {
        let mut runtime = self.lay_out(size, |runtime| painter.tell_text_which_glyph_shaders_exist(runtime));
        let zones_from_the_lowest_up = zones(&runtime, size);
        let mut pixels = painter.paint(&mut runtime, size.pixels);
        if self.choice.see_through {
            offscreen::shade_what_has_no_background(&mut pixels, size.pixels, size.pixels_per_point, self.on_light);
        }
        Picture { pixels, zones_from_the_lowest_up }
    }

    fn lay_out(
        self: &Rc<Self>,
        size: &PictureSize,
        before_the_first_frame: impl FnOnce(&mut Runtime<Rc<Widget>>),
    ) -> Runtime<Rc<Widget>> {
        let mut runtime =
            Runtime::new(self.clone(), view, size.in_points().into(), Env::new(true, size.pixels_per_point));
        for font in FONTS {
            runtime.add_static_font(font);
        }
        runtime.set_font_families(family::PRINT, "ui-monospace");
        let shows_the_home_screen_around_its_round_corners = true;
        runtime.set_transparent(shows_the_home_screen_around_its_round_corners);
        before_the_first_frame(&mut runtime);
        land_every_animation(&mut runtime);
        runtime
    }
}

fn land_every_animation(runtime: &mut Runtime<Rc<Widget>>) {
    runtime.frame(0.0);
    runtime.settle_all();
    runtime.frame(1.0 / 60.0);
}

fn view(widget: &Rc<Widget>, cx: &mut Cx<Rc<Widget>>) -> El {
    (widget.design.widget)(widget, cx.window_size().into())
}

fn zones(runtime: &Runtime<Rc<Widget>>, size: &PictureSize) -> Vec<Zone> {
    let place = runtime.state.place_to_name();
    let [width, height] = size.pixels.map(|pixels| pixels as i32);
    let zone = |e: rune::ElementInfo| {
        let tap = Tap::read(e.key.as_deref()?)?;
        let [left, top, w, h] = e.rect.map(|v| (v * size.pixels_per_point).round() as i32);
        let inset = [left, top, width - left - w, height - top - h].map(|v| v.max(0));
        Some(Zone { inset, label: e.label.unwrap_or_default(), link: tap.link_in(place) })
    };
    runtime.elements().into_iter().filter_map(zone).collect()
}

#[cfg(debug_assertions)]
pub fn sample(scene: &str, design_id: &str, choice: Choice) -> Option<Widget> {
    let mut state = super::app::State::new(None, crate::store::Settings::default());
    let (_, set) = super::demo::SCENES.iter().find(|(name, _)| *name == scene)?;
    set(&mut state);
    let hand_the_scene_is_made_for = state.desk.hand;
    if let Some(level) = choice.level {
        state.desk.write(level, None);
        state.desk.hand = hand_the_scene_is_made_for;
    }
    Some(Widget {
        design: super::design::find_or_first(design_id),
        always_print: state.settings.always_print,
        units: state.units(),
        choice,
        now: state.now,
        place: state.place().cloned(),
        forecast: state.forecast().cloned(),
        desk: state.desk,
        on_light: false,
    })
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::ui::design::{DESIGNS, Design};
    use crate::ui::face::ROUND;

    const SIZES_FROM_THE_SMALLEST: [[u32; 2]; 6] =
        [[110, 110], [170, 110], [250, 110], [110, 220], [170, 180], [360, 215]];

    fn of(kind: Kind) -> Choice {
        Choice { kind: Some(kind), ..Choice::default() }
    }

    fn zones_of(design: &Design, scene: &str, choice: Choice, size: [u32; 2]) -> Vec<Zone> {
        let size = one_pixel_per_point(size);
        zones(&Rc::new(sample(scene, design.id, choice).unwrap()).lay_out(&size, |_| ()), &size)
    }

    fn one_pixel_per_point(pixels: [u32; 2]) -> PictureSize {
        PictureSize { pixels, pixels_per_point: 1.0 }
    }

    #[test]
    fn every_size_has_its_zones_side_by_side() {
        let sizes = [([250, 110], 4), ([360, 180], 7), ([411, 300], 8), ([800, 150], 8)];
        for (design, (size, count)) in DESIGNS.iter().flat_map(|design| sizes.map(|size| (design, size))) {
            let zones = zones_of(design, "rain", of(Kind::Forecast), size);
            assert_eq!(zones[0].inset, [0; 4], "the app opens from anywhere else");
            assert_eq!(zones[0].link, Tap::Open.link());
            assert_eq!(zones[1].link, Tap::Open.link(), "his line opens it too");
            let hours = &zones[2..];
            assert_eq!(hours.len(), count, "{size:?}");
            assert!(hours[0].label.starts_with("Now, 10°"), "{}", hours[0].label);
            for pair in hours.windows(2) {
                let end = size[0] as i32 - pair[0].inset[2];
                assert!((end - pair[1].inset[0]).abs() <= 1, "a gap or an overlap: {pair:?}");
                assert_eq!(pair[0].inset[3], 0, "reaches the bottom");
            }
            assert!(size[1] as i32 - zones[1].inset[3] <= hours[0].inset[1], "his line covers the hours");
        }
    }

    #[test]
    fn every_kind_opens_what_it_shows() {
        for design in DESIGNS {
            let count = |kind, size, link: &str| {
                let zones = zones_of(design, "rain", of(kind), size);
                assert_eq!(zones[0].inset, [0; 4], "{kind:?}");
                zones.iter().filter(|zone| zone.link.starts_with(link)).count()
            };
            assert_eq!(count(Kind::Week, [360, 180], "weathernot://day/"), 7);
            assert!(count(Kind::Week, [170, 180], "weathernot://day/") >= 3);
            assert!(count(Kind::Hours, [360, 180], "weathernot://hour/") >= 7);
            assert_eq!(count(Kind::Graph, [360, 180], "weathernot://hour/"), 8);
            for kind in [Kind::Barry, Kind::Small] {
                assert_eq!(count(kind, [360, 180], "weathernot://open"), 2);
            }
        }
    }

    #[test]
    fn a_warning_opens_the_warnings() {
        for (design, kind) in DESIGNS.iter().flat_map(|design| Kind::ALL.map(|kind| (design, kind))) {
            for size in SIZES_FROM_THE_SMALLEST {
                let zones = zones_of(design, "warning", of(kind), size);
                let warning = zones.iter().find(|zone| zone.link == Tap::Alerts.link()).expect("no warning");
                assert!(warning.label.starts_with("Winter Storm Warning"), "{kind:?} {size:?}: {}", warning.label);
            }
            assert_eq!(zones_of(design, "loading", of(kind), [360, 180]).len(), 1);
        }
    }

    #[test]
    fn a_widget_of_another_city_opens_that_one() {
        let widget = sample("rain", "", Choice::default()).unwrap();
        let place = widget.place.unwrap();
        let choice = Choice { spot: Spot::of(&place), ..of(Kind::Week) };
        for zone in zones_of(&DESIGNS[0], "rain", choice, [360, 180]) {
            assert_eq!(read_link(&zone.link).unwrap().1, Some(&*place.key()));
        }
    }

    #[test]
    fn a_widget_names_the_place_that_was_chosen_for_it() {
        let scenes = ["rain", "warning", "loading"];
        for (design, scene) in DESIGNS.iter().flat_map(|design| scenes.map(|scene| (design, scene))) {
            for (kind, size) in Kind::ALL.into_iter().flat_map(|kind| SIZES_FROM_THE_SMALLEST.map(|size| (kind, size)))
            {
                let city = sample("rain", "", Choice::default()).unwrap().place.unwrap();
                for spot in [Spot::App, Spot::Here, Spot::City(city)] {
                    let (is_chosen, is_here) = (spot != Spot::App, spot == Spot::Here);
                    let mut widget = sample(scene, design.id, Choice { spot, ..of(kind) }).unwrap();
                    let place = widget.place.as_mut().unwrap();
                    (place.name, place.follows_the_phone) = ("San Pedro de Atacama".into(), is_here);
                    let runtime = Rc::new(widget).lay_out(&one_pixel_per_point(size), |_| ());
                    let name = runtime.elements().into_iter().find(|e| e.key.as_deref() == Some("place"));
                    assert_eq!(name.is_some(), is_chosen, "{scene} {kind:?} {size:?}");
                    let Some([left, top, wide, tall]) = name.map(|e| e.rect) else { continue };
                    let [right, bottom] = [size[0] as f32 - left - wide, size[1] as f32 - top - tall];
                    let what = format!("{} {scene} {kind:?} {size:?}", design.name);
                    assert!(wide >= 70.0, "{what}: cut to {wide}");
                    let depth = |x: f32, y: f32| (ROUND - x).max(0.0).hypot((ROUND - y).max(0.0));
                    let space_around_letters = 3.0;
                    let is_in = depth(left.min(right), top.min(bottom)) <= ROUND + space_around_letters;
                    assert!([left, top, right, bottom].into_iter().all(|v| v >= 0.0) && is_in, "{what}: in a corner");
                }
            }
        }
    }

    #[test]
    fn android_lists_every_kind_by_the_same_name() {
        let strings = include_str!("../../../android/res/values/strings.xml");
        for kind in Kind::ALL {
            let id = format!("{kind:?}").to_lowercase();
            for (name, words) in [(format!("widget_{id}"), kind.name()), (format!("widget_{id}_about"), kind.about())] {
                assert!(strings.contains(&format!("<string name=\"{name}\">{words}</string>")), "{name}");
            }
        }
        let provider = include_str!("../../../android/src/ForecastWidget.kt");
        let places = Kind::ALL.map(|kind| provider.find(&format!("{kind:?}Widget::class.java")).expect("a provider"));
        assert!(places.is_sorted(), "Kotlin sends the place in this order");
    }
}

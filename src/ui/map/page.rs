use super::{Map, Panel, foot, ground, key, storms, tape};
use crate::ui::app::State;
use crate::ui::parts::{FeltPress, Icon, Slides};
use crate::ui::theme::Theme;
use rune::{Cx, Drag, Edge, El, MagnifyEvent, Tx, WheelEvent, col, el};
use std::ops::Range;

pub const GAP: f32 = 6.0;
pub const FROM_THE_SIDES: f32 = 10.0;
pub const HEIGHT_FOR_A_THUMB: f32 = 46.0;
const HEIGHT_OF_A_SMALL_BUTTON: f32 = 38.0;

pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    bottom_inset: f32,
}

impl Layout {
    fn new((width, height): (f32, f32), [top, _, bottom, _]: [f32; 4]) -> Layout {
        const MARGIN: f32 = 8.0;
        const LEAST_AT_THE_BOTTOM: f32 = 4.0;
        Layout { width, height, top: top + MARGIN, bottom_inset: bottom.max(LEAST_AT_THE_BOTTOM) + MARGIN }
    }

    pub fn sheet(&self) -> El {
        el().absolute(0.0, 0.0).size(self.width, self.height)
    }

    fn width_of_the_foot(&self) -> f32 {
        self.width - 2.0 * FROM_THE_SIDES
    }

    pub fn under_the_key(&self) -> f32 {
        self.top + key::HEIGHT
    }

    fn length_of_the_tape(&self) -> f32 {
        const MOST_OF_THE_SCREEN: f32 = 0.45;
        let key_and_buttons_over_it = key::HEIGHT + HEIGHT_OF_A_SMALL_BUTTON + HEIGHT_FOR_A_THUMB + 3.0 * GAP;
        let what_is_left = self.height - self.top - self.bottom_inset - key_and_buttons_over_it - tape::HEIGHT_OF_PLAY;
        (self.height * MOST_OF_THE_SCREEN).min(what_is_left)
    }

    pub fn height_of_the_tape(&self) -> Range<f32> {
        let bottom = self.height - self.bottom_inset;
        bottom - self.length_of_the_tape() - tape::HEIGHT_OF_PLAY..bottom
    }
}

fn over_everything(layer: El) -> El {
    layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

pub fn view(s: &State) -> El {
    over_everything(s.map.region.view("map", |s: &State, cx: &mut Cx<State>| page(s, cx)))
}

fn page(s: &State, cx: &Cx<State>) -> El {
    s.map.has_reduced_motion.set(cx.is_reduced_motion());
    let layout = Layout::new(cx.window_size(), cx.safe_area());
    let (side, bottom) = (Some(FROM_THE_SIDES), Some(layout.bottom_inset));
    let times = (s.map.open != Some(Panel::Sheet)).then(|| times(s, &layout).pin(None, None, Some(0.0), bottom));
    let bottom_of_the_storm_button = Some(layout.bottom_inset + HEIGHT_FOR_A_THUMB + GAP);
    let storm_button = storms::button(s).map(|button| button.pin(side, None, None, bottom_of_the_storm_button));
    let card_on_top = match &s.map.open {
        Some(Panel::Storm { is_card_on_top: true, .. }) => storms::card(s, layout.width_of_the_foot()),
        _ => None,
    };
    let card_on_top =
        card_on_top.map(|card| card.slides(Edge::Leading).absolute(FROM_THE_SIDES, layout.under_the_key() + GAP));
    over_everything(el().key("map"))
        .fill(s.settings.map_style.space_past_the_poles().into())
        .child(surface().child(ground::view(s, &layout)))
        .children(storms::tags(s, &layout))
        .children(times)
        .children(storm_button)
        .child(foot::view(s, layout.width_of_the_foot()).pin(side, None, None, bottom))
        .children(card_on_top)
        .child(key::view(s).pin(None, Some(layout.top), side, None))
}

fn surface() -> El {
    over_everything(el().key("world"))
        .label("Map")
        .on_layout(|s: &mut State, [_, _, width, height]| {
            if s.map.camera.size != [width, height] {
                s.map.camera.set_size([width, height]);
                s.tend_map();
            }
        })
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.drag_map(drag, tx))
        .on_wheel(|s: &mut State, wheel: WheelEvent, tx: &mut Tx| {
            s.wheel_map(wheel, tx);
            true
        })
        .on_magnify(|s: &mut State, pinch: MagnifyEvent, tx: &mut Tx| {
            s.pinch_map(pinch, tx);
            true
        })
}

fn times(s: &State, layout: &Layout) -> El {
    let t = s.theme();
    col()
        .key("timeline")
        .pr(FROM_THE_SIDES)
        .items_center()
        .gap(GAP)
        .slides(Edge::Trailing)
        .children(is_city_out_of_the_middle(s).then(|| {
            round_button(&t, Icon::Pin, "Back to your city", |s, tx| {
                if let Some(city) = s.city_on_map() {
                    s.map.camera.go_to(city, s.map.camera.view.zoom, tx.clock());
                    tx.wake_at(tx.clock());
                }
            })
        }))
        .children(back_to_now(s, &t))
        .child(tape::view(s, layout.length_of_the_tape()))
}

fn is_city_out_of_the_middle(s: &State) -> bool {
    let Map { camera, picture, .. } = &s.map;
    s.city_on_map().filter(|_| picture.painted.is_some()).is_some_and(|city| {
        let at = camera.place_on_page(city);
        (0..2).any(|i| (at[i] - camera.size[i] / 2.0).abs() > camera.size[i] / 4.0)
    })
}

fn back_to_now(s: &State, t: &Theme) -> Option<El> {
    let map = &s.map;
    let now = map.times().closest_to_now(s.now);
    let is_away = !map.tape.is_playing() && map.tape.goal().unwrap_or(map.time_shown(s.now)) != now;
    is_away.then(|| {
        pill(t, el().w(tape::WIDTH).center().press_scale(0.9), HEIGHT_OF_A_SMALL_BUTTON)
            .key("Now")
            .label("Back to now")
            .tap(move |s, tx| s.glide_to(now, tx))
            .child(t.print("Now", 13.0, 700.0, t.ink))
    })
}

pub fn pill(t: &Theme, content: El, height: f32) -> El {
    content
        .h(height)
        .items_center()
        .radius(t.corner(height / 2.0))
        .fill(t.panel_over_the_map.into())
        .border(1.0, t.panel_edge())
        .role("button")
}

pub fn round_button(t: &Theme, icon: Icon, label: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    pill(t, el().w(HEIGHT_FOR_A_THUMB).center().press_scale(0.9), HEIGHT_FOR_A_THUMB)
        .key(label.to_owned())
        .label(label)
        .tap(press)
        .child(icon.draw(20.0, t.ink))
}

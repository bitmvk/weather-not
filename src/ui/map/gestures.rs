use super::motion::POINTS_OF_A_TAP;
use super::{IsPageNew, Panel};
use crate::map::Layer;
use crate::ui::app::State;
use rune::{Drag, GesturePhase, Haptic, MagnifyEvent, Phase, Tx, WheelEvent};
use std::sync::Arc;

const REACH_OF_A_FINGERTIP: f32 = 26.0;
const DOUBLE_TAP_ZOOMS_BY: f32 = 3.0;
const POINTS_OF_DRAG_TO_ZOOM_TWICE: f32 = 90.0;
const POINTS_OF_WHEEL_TO_ZOOM_BY_E: f32 = 300.0;

#[derive(Default)]
pub struct Fingers {
    dragged: [f32; 2],
    pub are_zooming: bool,
    zoom_before_double_tap: Option<f64>,
}

impl super::Map {
    fn zoom_in_or_back_out(&mut self, at: [f32; 2], clock: f64) {
        let zoom = self.camera.view.zoom;
        let zoom_before = self.fingers.zoom_before_double_tap.take().filter(|before| *before < zoom);
        let factor = match zoom_before {
            Some(before) => (before / zoom) as f32,
            None if self.camera.is_at_the_deepest() => 1.0 / DOUBLE_TAP_ZOOMS_BY,
            None => {
                self.fingers.zoom_before_double_tap = Some(zoom);
                DOUBLE_TAP_ZOOMS_BY
            }
        };
        self.camera.approach(self.camera.zoomed(factor, at), clock);
    }

    fn follow_a_finger(&mut self, drag: &Drag, step: [f32; 2]) {
        let is_zoom_with_one_finger = is_second_tap(drag);
        if !is_zoom_with_one_finger {
            return self.camera.follow(step, drag.velocity());
        }
        if self.fingers.are_zooming {
            self.camera.zoom((step[1] / POINTS_OF_DRAG_TO_ZOOM_TWICE).exp2(), [drag.start_x, drag.start_y]);
        }
        (self.fingers.are_zooming, self.fingers.zoom_before_double_tap) = (true, None);
    }
}

fn is_second_tap(drag: &Drag) -> bool {
    drag.clicks.is_multiple_of(2)
}

fn is_still_a_tap(drag: &Drag) -> bool {
    drag.dx.hypot(drag.dy) < POINTS_OF_A_TAP
}

impl State {
    pub(super) fn show_the_map_after(&mut self, IsPageNew(is_page_new): IsPageNew, tx: &mut Tx) {
        if self.tend_map() | is_page_new {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
    }

    pub fn drag_map(&mut self, drag: &mut Drag, tx: &mut Tx) {
        match drag.phase {
            Phase::Down => {
                self.map.camera.stop();
                self.map.fingers.dragged = [0.0; 2];
                tx.live_only();
            }
            Phase::Move => {
                let map = &mut self.map;
                if is_second_tap(drag) && is_still_a_tap(drag) && !map.fingers.are_zooming {
                    return tx.live_only();
                }
                let [x, y] = std::mem::replace(&mut map.fingers.dragged, [drag.dx, drag.dy]);
                map.follow_a_finger(drag, [drag.dx - x, drag.dy - y]);
                self.show_the_map_after(IsPageNew(false), tx);
            }
            Phase::Up => self.let_go_of_the_map(drag, tx),
        }
    }

    fn let_go_of_the_map(&mut self, drag: &Drag, tx: &mut Tx) {
        let map = &mut self.map;
        let has_zoomed = std::mem::take(&mut map.fingers.are_zooming);
        let is_tap = !has_zoomed && is_still_a_tap(drag) && !drag.cancelled();
        let at = [drag.x, drag.y];
        tx.wake_at(tx.clock());
        if is_tap && !is_second_tap(drag) && self.tap_map(at, tx) {
            self.tend_map();
            tx.retained_only(self.map.region.token());
            return tx.animated();
        }
        let map = &mut self.map;
        if is_tap && is_second_tap(drag) {
            map.zoom_in_or_back_out(at, tx.clock());
        } else if !is_tap && !has_zoomed && !drag.cancelled() {
            map.camera.coast(drag.velocity(), tx.clock());
        }
        self.show_the_map_after(IsPageNew(false), tx);
    }

    fn tap_map(&mut self, at: [f32; 2], tx: &mut Tx) -> bool {
        let under_the_finger = self.storms_under(at);
        if under_the_finger.is_empty() {
            return self.map.close();
        }
        tx.haptic(Haptic::Selection);
        match <[Arc<str>; 1]>::try_from(under_the_finger) {
            Ok([only]) => self.show_storm(only),
            Err(several) => self.map.open = Some(Panel::StormsUnderAFinger(several)),
        }
        true
    }

    fn storms_under(&self, [x, y]: [f32; 2]) -> Vec<Arc<str>> {
        let map = &self.map;
        if !self.settings.map_layers.has(Layer::Tropical, map.kind.topic()) {
            return Vec::new();
        }
        let storms = map.storms(self.now).into_iter();
        let is_near = |at: [f32; 2]| (at[0] - x).hypot(at[1] - y) < REACH_OF_A_FINGERTIP;
        storms
            .filter(|(_, fix)| is_near(map.camera.place_on_screen(fix.at())))
            .map(|(storm, _)| storm.id.clone())
            .collect()
    }

    pub fn pinch_map(&mut self, pinch: MagnifyEvent, tx: &mut Tx) {
        let map = &mut self.map;
        map.camera.stop();
        map.fingers.zoom_before_double_tap = None;
        map.fingers.are_zooming = pinch.phase != GesturePhase::Ended && !pinch.wheel;
        map.camera.zoom(1.0 + pinch.delta, [pinch.x, pinch.y]);
        self.show_the_map_after(IsPageNew(false), tx);
    }

    pub fn wheel_map(&mut self, wheel: WheelEvent, tx: &mut Tx) {
        let map = &mut self.map;
        map.camera.stop();
        let is_two_fingers_side_by_side = wheel.touch;
        if is_two_fingers_side_by_side {
            map.camera.pan([wheel.dx, wheel.dy]);
        } else {
            map.fingers.zoom_before_double_tap = None;
            map.camera.zoom((wheel.dy / POINTS_OF_WHEEL_TO_ZOOM_BY_E).exp(), [wheel.x, wheel.y]);
        }
        self.show_the_map_after(IsPageNew(false), tx);
    }
}

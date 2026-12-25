mod cards;
mod marks;
mod tags;

pub use cards::{button, card, has_button, list};
pub use marks::{marks, track};
pub use tags::tags;

use super::camera::Camera;
use super::{Map, Panel};
use crate::map::{Fix, Storm};
use crate::ui::app::State;
use crate::units::UnixSeconds;
use rune::Tx;
use std::sync::Arc;

const ZOOM_TO_SEE_A_STORM: std::ops::RangeInclusive<f64> = 3000.0..=Camera::HOME_ZOOM;
const ROOM_FOR_THE_CARD: f32 = 240.0;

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

    fn go_to_storm(&mut self, id: Arc<str>, tx: &mut Tx) {
        let map = &mut self.map;
        let Some(fix) = map.fix_shown(&id, self.now) else { return };
        let zoom = map.camera.view.zoom.clamp(*ZOOM_TO_SEE_A_STORM.start(), *ZOOM_TO_SEE_A_STORM.end());
        map.camera.go_to(fix.at(), zoom, tx.clock());
        tx.wake_at(tx.clock());
        map.open = Some(Panel::Storm { id, is_card_on_top: false });
    }
}

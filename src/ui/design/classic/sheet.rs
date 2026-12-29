use super::colours::Colours;
use crate::ui::app::State;
use crate::ui::design::scroll::Scroll;
use crate::ui::design::slide::Screen;
use crate::ui::sky::{Look, ROUND_TOP_OF_THE_GROUND};
use rune::{El, el};

pub const LIP: f32 = ROUND_TOP_OF_THE_GROUND;

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub scroll: Scroll,
    pub width: f32,
    pub y_on_screen: f32,
    pub start_of_the_hours: f32,
    pub visible_from_top_to_bottom: [f32; 2],
    pub is_covered: bool,
}

impl Sheet {
    pub fn screen(&self) -> Screen {
        Screen {
            scroll: self.scroll,
            visible_from_top_to_bottom: self.visible_from_top_to_bottom.map(|y| self.y_on_screen + y),
            is_covered: self.is_covered,
        }
    }
}

pub fn view(
    s: &State,
    sheet: Sheet,
    look: &Look,
    colours: &Colours,
    is_moving: bool,
    content_filled_below_the_hero: El,
) -> El {
    let tall = sheet.start_of_the_hours - sheet.visible_from_top_to_bottom[0];
    let scroll = sheet.scroll.past_the_scene_at_the_top(tall).child(content_filled_below_the_hero);
    let is_hidden = !sheet.is_covered && s.designs.scene_at_the_top_of(sheet.scroll).is_out_of_sight();
    let seen_when_pulled_past_the_end = colours.ground;
    el().w_full()
        .h_full()
        .fill(seen_when_pulled_past_the_end.into())
        .children((!is_hidden).then(|| look.draw(is_moving && !sheet.is_covered)))
        .child(scroll)
}

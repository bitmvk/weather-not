use crate::ui::app::State;
use crate::ui::design::slide::Screen;
use crate::ui::sky::{Look, ROUND_TOP_OF_THE_GROUND};
use rune::{El, ScrollPos, ScrollSpec, Tx, col, el};

pub const LIP: f32 = ROUND_TOP_OF_THE_GROUND;

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub key: &'static str,
    pub width: f32,
    pub y_on_screen: f32,
    pub start_of_the_hours: f32,
    pub visible_from_top_to_bottom: [f32; 2],
    pub is_covered: bool,
}

impl Sheet {
    pub fn screen(&self) -> Screen {
        Screen {
            key: self.key,
            visible_from_top_to_bottom: self.visible_from_top_to_bottom.map(|y| self.y_on_screen + y),
            is_covered: self.is_covered,
        }
    }
}

pub fn view(s: &State, sheet: Sheet, look: &Look, is_moving: bool, content_filled_below_the_hero: El) -> El {
    let mut scroll =
        col().key(sheet.key).w_full().h_full().scroll(ScrollSpec::default()).child(content_filled_below_the_hero);
    if !sheet.is_covered {
        scroll = scroll.on_scroll_offset_state(move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            let is_hidden = at.offset[1] > sheet.start_of_the_hours - sheet.visible_from_top_to_bottom[0];
            if std::mem::replace(&mut s.designs.classic.sky_hidden, is_hidden) == is_hidden {
                tx.live_only();
            }
        });
    }
    let seen_when_pulled_past_the_end = look.mood.foot();
    el().w_full()
        .h_full()
        .fill(seen_when_pulled_past_the_end.into())
        .children((sheet.is_covered || !s.designs.classic.sky_hidden).then(|| look.draw(is_moving && !sheet.is_covered)))
        .child(scroll)
}

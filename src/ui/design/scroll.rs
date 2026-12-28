use crate::ui::app::State;
use rune::{Cx, El, Live, ScrollPos, ScrollSpec, Tx, col};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scroll {
    Forecast,
    AdBreak,
    Day,
    Example,
}

impl Scroll {
    pub const fn key(self) -> &'static str {
        match self {
            Scroll::Forecast => "forecast",
            Scroll::AdBreak => "break",
            Scroll::Day => "day",
            Scroll::Example => "example",
        }
    }

    pub fn view(self) -> El {
        col().key(self.key()).w_full().scroll(ScrollSpec::default())
    }

    pub fn past_the_scene_at_the_top(self, tall: f32) -> El {
        self.view().h_full().on_scroll_offset_state(move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            if !s.designs.scene_at_the_top_of_mut(self).follow(at.offset[1], tall) {
                tx.live_only();
            }
        })
    }
}

pub struct SceneAtTheTop {
    pub scrolled_into_it: Live<f32>,
    pub share_in_sight: Live<f32>,
    pub share_of_the_bar_over_the_page: Live<f32>,
    is_out_of_sight: bool,
}

impl Default for SceneAtTheTop {
    fn default() -> SceneAtTheTop {
        SceneAtTheTop {
            scrolled_into_it: Live::new(0.0),
            share_in_sight: Live::new(1.0),
            share_of_the_bar_over_the_page: Live::new(0.0),
            is_out_of_sight: false,
        }
    }
}

impl SceneAtTheTop {
    pub fn is_out_of_sight(&self) -> bool {
        self.is_out_of_sight
    }

    pub fn moves(&self, cx: &Cx<State>, is_covered: bool) -> bool {
        !is_covered && !self.is_out_of_sight && !cx.is_reduced_motion()
    }

    fn follow(&mut self, scrolled: f32, tall: f32) -> bool {
        const THE_BAR_IS_OVER_THE_PAGE_AFTER: f32 = 24.0;
        let into_it = scrolled.clamp(0.0, tall);
        self.scrolled_into_it.set(into_it);
        self.share_in_sight.set(1.0 - into_it / tall);
        self.share_of_the_bar_over_the_page.set((scrolled / THE_BAR_IS_OVER_THE_PAGE_AFTER).clamp(0.0, 1.0));
        let is_out_of_sight = scrolled > tall;
        std::mem::replace(&mut self.is_out_of_sight, is_out_of_sight) != is_out_of_sight
    }
}

//! A sheet of forecast that slides up over a still sky. The forecast and the day pages share it.

use super::app::State;
use super::sky::Look;
use super::strip::{BUBBLE, ROW};
use rune::{El, Haptic, ScrollPos, ScrollSpec, Tx, col, el};

/// How far the sheet reaches up over the sky.
pub const LIP: f32 = 28.0;

/// The hour whose details are open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picked {
    /// When it starts, Unix seconds.
    pub time: i64,
    /// Whether its bubble is above the row or below it.
    pub above: bool,
    /// While the temperature line is held: how far down the strip the finger is. The bubble
    /// follows it, and settles on the hour once let go.
    pub held: Option<f32>,
}

/// One scrolling page: where its parts are, so the rows and the scrolling agree.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    /// Key of the part that scrolls.
    pub key: &'static str,
    pub width: f32,
    /// How far down the content the hours begin.
    pub start: f32,
    /// The top and bottom of what can be seen of the scrolling part, clear of the phone's own
    /// icons and the bottom bar.
    pub room: [f32; 2],
}

impl Sheet {
    /// Which side of a row its bubble goes, with the row's top `y` points down the room's own
    /// screen. It stays where it is while it fits. `None` once the row is out of sight.
    fn side(&self, y: f32, above: bool) -> Option<bool> {
        let [top, bottom] = self.room;
        if y + ROW <= top || y >= bottom {
            return None;
        }
        let fits = |above: bool| if above { y - BUBBLE >= top } else { y + ROW + BUBBLE <= bottom };
        Some(if fits(above) || !fits(!above) { above } else { !above })
    }
}

impl State {
    /// Opens the bubble of the hour that starts at `time`, whose row is `y` points down the
    /// content. Picking the hour again closes it.
    pub fn pick_hour(&mut self, time: i64, y: f32, sheet: Sheet, tx: &mut Tx) {
        if self.hour.is_some_and(|picked| picked.time == time) {
            self.hour = None;
        } else {
            show_hour(time, y, None, sheet, tx);
        }
    }

    /// Takes the bubble along with a finger that is `at` down the strip, over the hour that starts
    /// at `time`. `at` is `None` when it lets go.
    pub fn hold_hour(&mut self, time: i64, y: f32, at: Option<f32>, sheet: Sheet, tx: &mut Tx) {
        // A drag's changes land at once unless told otherwise, and a frame can bring several
        // moves, so each has to ask.
        tx.animated();
        show_hour(time, y, at, sheet, tx);
    }
}

/// Shows an hour's bubble. An hour that is out of sight is not gone to.
fn show_hour(time: i64, y: f32, held: Option<f32>, sheet: Sheet, tx: &mut Tx) {
    tx.read_scroll_offset(sheet.key, move |s: &mut State, at, tx| {
        tx.animated();
        let y = y - at.map_or(0.0, |at| at.offset[1]);
        if let Some(above) = sheet.side(y, true) {
            if held.is_some() && s.hour.is_some_and(|picked| picked.time != time) {
                tx.haptic(Haptic::Selection);
            }
            s.hour = Some(Picked { time, above, held });
        } else if held.is_none()
            && let Some(picked) = &mut s.hour
        {
            picked.held = None;
        }
    });
}

/// The page: the sky stays put, `content` scrolls over it. `picked` is how far
/// down the content the row of the open bubble is. Fill the parts below the sky, or it shows through them.
pub fn view(s: &State, sheet: Sheet, look: &Look, moving: bool, picked: Option<f32>, covered: bool, content: El) -> El {
    let mut scroll = col().key(sheet.key).w_full().h_full().scroll(ScrollSpec::default()).child(content);
    // A page that is covered must not speak for the one on top.
    if !covered {
        scroll = scroll.on_scroll_offset_state(move |s: &mut State, at: ScrollPos, tx: &mut Tx| {
            let hidden = at.offset[1] > sheet.start - sheet.room[0];
            let hour = match (s.hour, picked) {
                (Some(open), Some(y)) => sheet.side(y - at.offset[1], open.above).map(|above| Picked { above, ..open }),
                (open, _) => open,
            };
            if (hidden, hour) == (s.sky_hidden, s.hour) {
                tx.live_only();
            } else {
                // What changes during a scroll lands at once unless told otherwise, and the bubble
                // is meant to glide.
                tx.animated();
            }
            (s.sky_hidden, s.hour) = (hidden, hour);
        });
    }
    // Pulling the page past either end shows what is behind it: the sky at the top, the ground
    // once the sky is gone.
    el().w_full()
        .h_full()
        .fill(look.mood.foot().into())
        .children((covered || !s.sky_hidden).then(|| look.draw(moving && !covered)))
        .child(scroll)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bubble_stays_on_screen_while_its_hour_does() {
        let sheet = Sheet { key: "", width: 360.0, start: 700.0, room: [30.0, 730.0] };
        let side = |y, above| sheet.side(y, above);
        assert_eq!(side(400.0, true), Some(true));
        assert_eq!(side(400.0, false), Some(false));
        assert_eq!(side(100.0, true), Some(false));
        assert_eq!(side(650.0, false), Some(true));
        assert_eq!(side(4.0, false), None);
        assert_eq!(side(731.0, true), None);
        // Everywhere the row can be, the bubble fits.
        for y in 6..730 {
            for before in [true, false] {
                let y = y as f32;
                let above = side(y, before).unwrap();
                assert!(if above { y - BUBBLE >= 30.0 } else { y + ROW + BUBBLE <= 730.0 }, "{y} {before}");
            }
        }
    }
}

//! What marks the picked hour: a band over its row, a dot on the temperature line, and the bubble.
//!
//! A finger can drag them along the line, so where they are is kept apart from the page: moving
//! them only draws them somewhere else, and the page is not built again.

use super::palette::{WHITE, heat};
use super::sky::Blend;
use super::strip::ROW;
use rune::{Color, Live, RetainedRegion, Spring, Tween};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Height of an hour's bubble with the gap to its row.
pub const BUBBLE: f32 = 110.0;
pub const SIZE: [f32; 2] = [222.0, BUBBLE - 6.0];
pub const RADIUS: f32 = 18.0;
/// The side of the square whose corner is the bubble's arrow.
pub const ARROW: f32 = 15.0;
/// How the marks move by themselves.
pub const GLIDE: Spring = Spring::new(0.32, 0.0);
/// How long they take to reach a finger that grabs the line elsewhere.
const REACH: Duration = Duration::from_millis(140);

/// The temperature line of one strip.
#[derive(Clone)]
pub struct Line {
    /// Height down the strip, how far across, and the temperature there.
    pub points: Rc<[[f32; 3]]>,
    pub width: f32,
    /// How far down the page's content the strip begins.
    pub start: f32,
}

impl Line {
    /// How far across it is at a height, and the temperature.
    pub fn at(&self, y: f32) -> [f32; 2] {
        let next = self.points.partition_point(|p| p[0] < y).clamp(1, self.points.len() - 1);
        let ([y0, x0, t0], [y1, x1, t1]) = (self.points[next - 1], self.points[next]);
        let part = ((y - y0) / (y1 - y0)).clamp(0.0, 1.0);
        [x0 + (x1 - x0) * part, t0 + (t1 - t0) * part]
    }
}

/// Where each mark is, all in points from the top left of what holds it.
pub struct Marks {
    pub band: Live<[f32; 2]>,
    pub dot: Live<[f32; 2]>,
    /// The colour of its rim, which is the line's there.
    pub rim: Live<Color>,
    /// The bubble if it had no side: with its top at the top of the row.
    pub bubble: Live<[f32; 2]>,
    /// From there to its own side of the row.
    pub side: Live<[f32; 2]>,
    /// The arrow along the bubble's edge, and which edge.
    pub arrow: Live<[f32; 2]>,
    pub edge: Live<[f32; 2]>,
    /// The arrow's colour: the water's where the water reaches it.
    pub tail: Live<Color>,
    /// The card inside the bubble, and how far it is from the last one to the next. What draws
    /// the bubble sets its course, and `State::poll` moves it along.
    pub blend: RefCell<Blend>,
    pub share: Live<f32>,
    /// What is left of the way to a finger that grabbed the line elsewhere.
    pub lead: Tween<[f32; 2]>,
    /// What the bubble says. It can be built again without the rest of the page.
    pub details: RetainedRegion,
}

impl Marks {
    pub fn new() -> Self {
        let live = || Live::new([0.0; 2]);
        let lead = Tween::linear([0.0; 2], [0.0; 2], REACH);
        Self {
            band: live(),
            dot: live(),
            bubble: live(),
            side: live(),
            arrow: live(),
            edge: live(),
            lead,
            rim: Live::new(WHITE.into()),
            tail: Live::new(WHITE.into()),
            blend: RefCell::default(),
            share: Live::new(1.0),
            details: RetainedRegion::new(),
        }
    }

    /// Puts the card's colours and progress on screen.
    pub fn show_card(&self) {
        let (share, edge) = self.blend.borrow().now();
        self.share.snap(share);
        self.tail.set(edge.into());
    }

    /// Glides to a height down the strip, or starts there if nothing is shown yet.
    pub fn rest(&self, line: &Line, y: f32) {
        self.put(line, y, Live::set);
    }

    /// Goes exactly where the finger is.
    pub fn follow(&self, line: &Line, y: f32) {
        self.put(line, y, Live::snap);
    }

    /// Starts to follow a finger. Marks that are shown somewhere else take a moment to reach it.
    pub fn grab(&mut self, line: &Line, y: f32, shown: bool) {
        let behind = if shown { self.dot.get()[1] + 6.0 - y } else { 0.0 };
        self.lead = Tween::linear([0.0, behind], [0.0; 2], REACH);
        self.follow(line, y);
    }

    fn put(&self, line: &Line, y: f32, to: fn(&Live<[f32; 2]>, [f32; 2]) -> bool) {
        let ([x, temp], top) = (line.at(y), y - ROW / 2.0);
        // Clear of the times and temperatures, where the screen is wide enough.
        let most = line.width - SIZE[0] - 12.0;
        let left = (x - SIZE[0] / 2.0).clamp(most.min(104.0), most);
        to(&self.band, [10.0, top]);
        to(&self.dot, [x - 6.0, y - 6.0]);
        self.rim.set(heat(temp).into());
        to(&self.bubble, [left, line.start + top]);
        to(&self.arrow, [(x - left).clamp(24.0, SIZE[0] - 24.0) - ARROW / 2.0, 0.0]);
    }

    /// Puts the bubble above its row or below it.
    pub fn turn(&self, above: bool) {
        self.side.set([0.0, if above { -BUBBLE } else { ROW + 6.0 }]);
        self.edge.set([0.0, if above { SIZE[1] - ARROW / 2.0 - 1.0 } else { 1.0 - ARROW / 2.0 }]);
    }
}

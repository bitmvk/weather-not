use super::strip::ROW;
use crate::interpolation::lerp;
use crate::ui::palette::{WHITE, heat};
use crate::ui::tide::{Blend, Side};
use crate::units::Celsius;
use rune::{Color, Live, RetainedRegion, Spring, Tween};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const GAP_TO_THE_ROW: f32 = 6.0;
pub const SIZE: [f32; 2] = [222.0, 104.0];
pub const BUBBLE_AND_GAP: f32 = SIZE[1] + GAP_TO_THE_ROW;
pub const SQUARE_WHOSE_CORNER_IS_THE_ARROW: f32 = 15.0;
pub const DOT: f32 = 12.0;
pub const GLIDE: Spring = Spring::new(0.32, 0.0);
const TIME_TO_REACH_A_FINGER_ELSEWHERE_ON_THE_LINE: Duration = Duration::from_millis(140);

type Offset = [f32; 2];

#[derive(Clone, Copy)]
pub struct PointOnTheLine {
    pub y: f32,
    pub x: f32,
    pub temp: Celsius,
}

#[derive(Clone)]
pub struct Line {
    pub points: Rc<[PointOnTheLine]>,
    pub width: f32,
    pub start_of_the_hours: f32,
}

impl Line {
    pub fn at(&self, y: f32) -> PointOnTheLine {
        let next = self.points.partition_point(|p| p.y < y).clamp(1, self.points.len() - 1);
        let (from, to) = (self.points[next - 1], self.points[next]);
        let part = ((y - from.y) / (to.y - from.y)).clamp(0.0, 1.0);
        PointOnTheLine { y, x: lerp(from.x, to.x, part), temp: lerp(from.temp, to.temp, part) }
    }
}

pub struct Marks {
    pub glow: Live<Offset>,
    pub dot: Live<Offset>,
    pub rim_of_the_dot: Live<Color>,
    pub bubble_with_its_top_at_the_row: Live<Offset>,
    pub from_there_to_its_side_of_the_row: Live<Offset>,
    pub arrow_along_its_edge: Live<Offset>,
    pub edge_with_the_arrow: Live<Offset>,
    pub arrow_color: Live<Color>,
    pub blend: RefCell<Blend>,
    pub share: Live<f32>,
    pub way_left_to_the_finger: Tween<Offset>,
    pub details: RetainedRegion,
}

impl Marks {
    pub fn new() -> Self {
        let live = || Live::new([0.0; 2]);
        Self {
            glow: live(),
            dot: live(),
            rim_of_the_dot: Live::new(WHITE.into()),
            bubble_with_its_top_at_the_row: live(),
            from_there_to_its_side_of_the_row: live(),
            arrow_along_its_edge: live(),
            edge_with_the_arrow: live(),
            arrow_color: Live::new(WHITE.into()),
            blend: RefCell::default(),
            share: Live::new(1.0),
            way_left_to_the_finger: way_to_a_finger([0.0; 2]),
            details: RetainedRegion::new(),
        }
    }

    pub fn show_card(&self) {
        let (share, arrow) = self.blend.borrow().share_and_color_of_the_arrow();
        self.share.snap(share);
        self.arrow_color.set(arrow.into());
    }

    pub fn glide_or_appear_at(&self, line: &Line, y: f32) {
        self.put(line, y, Live::set);
    }

    pub fn follow(&self, line: &Line, y: f32) {
        self.put(line, y, Live::snap);
    }

    pub fn grab(&mut self, line: &Line, y: f32, are_shown: bool) {
        let behind = if are_shown { self.dot.get()[1] + DOT / 2.0 - y } else { 0.0 };
        self.way_left_to_the_finger = way_to_a_finger([0.0, behind]);
        self.follow(line, y);
    }

    fn put(&self, line: &Line, y: f32, move_to: fn(&Live<Offset>, Offset) -> bool) {
        const CLEAR_OF_THE_TIMES_AND_TEMPERATURES: f32 = 104.0;
        const LEAST_WAY_OF_THE_ARROW_FROM_A_CORNER: f32 = 24.0;
        let (PointOnTheLine { x, temp, .. }, top) = (line.at(y), y - ROW / 2.0);
        let most = line.width - SIZE[0] - 12.0;
        let least = most.min(CLEAR_OF_THE_TIMES_AND_TEMPERATURES);
        let left = (x - SIZE[0] / 2.0).clamp(least, most);
        let corner = LEAST_WAY_OF_THE_ARROW_FROM_A_CORNER;
        let arrow = (x - left).clamp(corner, SIZE[0] - corner) - SQUARE_WHOSE_CORNER_IS_THE_ARROW / 2.0;
        move_to(&self.glow, [10.0, top]);
        move_to(&self.dot, [x - DOT / 2.0, y - DOT / 2.0]);
        self.rim_of_the_dot.set(heat(temp).into());
        move_to(&self.bubble_with_its_top_at_the_row, [left, line.start_of_the_hours + top]);
        move_to(&self.arrow_along_its_edge, [arrow, 0.0]);
    }

    pub fn turn(&self, side_of_the_row: Side) {
        const INTO_THE_BUBBLE: f32 = 1.0;
        let middle_of_the_arrow = SQUARE_WHOSE_CORNER_IS_THE_ARROW / 2.0;
        let (from_the_row, edge) = match side_of_the_row {
            Side::Above => (-BUBBLE_AND_GAP, SIZE[1] - middle_of_the_arrow - INTO_THE_BUBBLE),
            Side::Below => (ROW + GAP_TO_THE_ROW, INTO_THE_BUBBLE - middle_of_the_arrow),
        };
        self.from_there_to_its_side_of_the_row.set([0.0, from_the_row]);
        self.edge_with_the_arrow.set([0.0, edge]);
    }
}

fn way_to_a_finger(from: Offset) -> Tween<Offset> {
    Tween::linear(from, [0.0; 2], TIME_TO_REACH_A_FINGER_ELSEWHERE_ON_THE_LINE)
}

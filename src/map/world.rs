use std::f64::consts::PI;
use std::ops::Range;

const MERCATOR_ENDS_AT_LATITUDE: f64 = 85.05;

pub const EVERY_COPY_IN_REACH: [f64; 3] = [-1.0, 0.0, 1.0];

pub type Point = [f64; 2];

pub fn world(lon: f64, lat: f64) -> Point {
    let lat = lat.clamp(-MERCATOR_ENDS_AT_LATITUDE, MERCATOR_ENDS_AT_LATITUDE).to_radians();
    [lon / 360.0 + 0.5, 0.5 - lat.tan().asinh() / (2.0 * PI)]
}

pub fn degrees([x, y]: Point) -> [f32; 2] {
    let lat = ((0.5 - y) * 2.0 * PI).sinh().atan().to_degrees();
    [((x - 0.5) * 360.0) as f32, lat as f32]
}

pub fn copy_nearest_to(middle: f64, x: f64) -> f64 {
    x + (middle - x).round()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub center: Point,
    pub zoom: f64,
}

impl View {
    pub fn on_the_first_turn(self) -> View {
        let [x, y] = self.center;
        View { center: [x.rem_euclid(1.0), y], ..self }
    }

    pub fn copy_nearest_to(self, x: f64) -> View {
        let [middle, down] = self.center;
        View { center: [copy_nearest_to(x, middle), down], ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Square {
    pub corner: Point,
    pub side: f64,
}

impl Square {
    pub fn distance_from(self, [x, y]: Point) -> f64 {
        const MIDDLE: [f32; 2] = [0.5; 2];
        let [across, down] = self.at(MIDDLE);
        (copy_nearest_to(x, across) - x).hypot(down - y)
    }

    pub fn at(self, part: [f32; 2]) -> Point {
        std::array::from_fn(|i| self.corner[i] + f64::from(part[i]) * self.side)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub view: View,
    pub size: [f32; 2],
    pub scale: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Edges {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Edges {
    pub fn turned_around_the_world(self, turns: f64) -> Edges {
        Edges { left: self.left + turns, right: self.right + turns, ..self }
    }

    pub fn overlaps(&self, other: &Edges) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }

    pub fn without(&self, hole: &Edges) -> impl Iterator<Item = Edges> {
        let (top, bottom) = (self.top.max(hole.top), self.bottom.min(hole.bottom));
        let parts = if self.overlaps(hole) {
            let above = Edges { bottom: top, ..*self };
            let below = Edges { top: bottom, ..*self };
            let to_the_left = Edges { right: hole.left, top, bottom, ..*self };
            let to_the_right = Edges { left: hole.right, top, bottom, ..*self };
            [Some(above), Some(below), Some(to_the_left), Some(to_the_right)]
        } else {
            [Some(*self), None, None, None]
        };
        parts.into_iter().flatten().filter(|part| part.left < part.right && part.top < part.bottom)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DegreesAround {
    pub west: f64,
    pub north: f64,
    pub east: f64,
    pub south: f64,
}

impl Canvas {
    pub fn pixels(&self) -> [u32; 2] {
        self.size.map(|v| (v * self.scale).round() as u32)
    }

    pub fn edges(&self) -> Edges {
        let [w, h] = self.size.map(|v| f64::from(v) / 2.0 / self.view.zoom);
        let [x, y] = self.view.center;
        Edges { left: x - w, top: y - h, right: x + w, bottom: y + h }
    }

    pub fn degrees_around(&self) -> DegreesAround {
        let Edges { left, top, right, bottom } = self.edges();
        let ([west, north], [east, south]) = (degrees([left, top]), degrees([right, bottom]));
        let [west, north, east, south] = [west, north, east, south].map(f64::from);
        DegreesAround { west, north, east, south }
    }

    pub fn around_all(canvases: impl Iterator<Item = Canvas> + Clone, points_of_room: f32) -> Canvas {
        let Canvas { view: View { zoom, .. }, scale, .. } =
            canvases.clone().next().expect("nothing lies around nothing");
        let least =
            |edge: fn(Edges) -> f64| canvases.clone().map(|canvas| edge(canvas.edges())).fold(f64::MAX, f64::min);
        let most =
            |edge: fn(Edges) -> f64| canvases.clone().map(|canvas| edge(canvas.edges())).fold(f64::MIN, f64::max);
        let across = [least(|edges| edges.left), most(|edges| edges.right)];
        let down = [least(|edges| edges.top), most(|edges| edges.bottom)];
        let whole_points = |[from, to]: [f64; 2]| ((to - from) * zoom).round() as f32;
        let center = [across, down].map(|[from, to]| f64::midpoint(from, to));
        let size = [across, down].map(|ends| whole_points(ends) + 2.0 * points_of_room);
        Canvas { view: View { center, zoom }, size, scale }
    }

    pub fn pixels_of(&self, part: &Canvas) -> [Range<usize>; 2] {
        let Edges { left, top, .. } = part.edges();
        let start = self.exact_pixel([left, top]).map(|v| v.round() as usize);
        let size = part.pixels();
        std::array::from_fn(|i| start[i]..start[i] + size[i] as usize)
    }

    pub fn copy_nearest_to(self, x: f64) -> Canvas {
        Canvas { view: self.view.copy_nearest_to(x), ..self }
    }

    pub fn at_zoom(self, zoom: f64) -> Canvas {
        let size = self.size.map(|v| (f64::from(v) * zoom / self.view.zoom) as f32);
        Canvas { view: View { zoom, ..self.view }, size, ..self }
    }

    pub fn pixel(&self, at: Point) -> [f32; 2] {
        self.exact_pixel(at).map(|v| v as f32)
    }

    pub fn exact_pixel(&self, at: Point) -> [f64; 2] {
        std::array::from_fn(|i| {
            let points = (at[i] - self.view.center[i]) * self.view.zoom + f64::from(self.size[i]) / 2.0;
            points * f64::from(self.scale)
        })
    }

    pub fn degrees_at_pixel(&self, x: f32, y: f32) -> [f32; 2] {
        let from_middle = |i: usize, v: f32| f64::from(v / self.scale - self.size[i] / 2.0) / self.view.zoom;
        degrees([self.view.center[0] + from_middle(0, x), self.view.center[1] + from_middle(1, y)])
    }

    pub fn is_row_past_a_pole(&self, y: usize) -> bool {
        let from_middle = y as f32 / self.scale - self.size[1] / 2.0;
        !(0.0..1.0).contains(&(self.view.center[1] + f64::from(from_middle) / self.view.zoom))
    }

    pub fn corner_pixels_of_copies(&self, square: Square) -> [[[f32; 2]; 2]; 3] {
        self.exact_corner_pixels_of_copies(square).map(|corners| corners.map(|corner| corner.map(|v| v as f32)))
    }

    pub fn exact_corner_pixels_of_copies(&self, square: Square) -> [[[f64; 2]; 2]; 3] {
        let Square { corner: [left, top], side } = square;
        EVERY_COPY_IN_REACH
            .map(|turn| [[left + turn, top], [left + turn + side, top + side]].map(|corner| self.exact_pixel(corner)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_and_degrees_agree() {
        let view = View { center: world(-4.25, 55.86), zoom: 9000.0 };
        let canvas = Canvas { view, size: [540.0, 1040.0], scale: 2.0 };
        for [lon, lat] in [[-4.25, 55.86], [-12.0, 48.0], [3.5, 63.0]] {
            let [x, y] = canvas.pixel(world(lon, lat));
            let [a, b] = canvas.degrees_at_pixel(x, y);
            assert!((f64::from(a) - lon).abs() < 0.001 && (f64::from(b) - lat).abs() < 0.001, "{lon} {lat}: {a} {b}");
        }
        assert_eq!(canvas.pixels(), [1080, 2080]);
    }

    #[test]
    fn what_is_left_around_a_hole_and_the_hole_make_the_whole() {
        let whole = Edges { left: 0.0, top: 0.0, right: 4.0, bottom: 4.0 };
        let area = |edges: &Edges| (edges.right - edges.left) * (edges.bottom - edges.top);
        let left_over = |hole: Edges| whole.without(&hole).map(|part| area(&part)).sum::<f64>();
        assert_eq!(left_over(Edges { left: 1.0, top: 1.0, right: 2.0, bottom: 3.0 }), 14.0);
        assert_eq!(left_over(Edges { left: -1.0, top: 2.0, right: 9.0, bottom: 9.0 }), 8.0);
        assert_eq!(left_over(Edges { left: 4.0, top: 0.0, right: 5.0, bottom: 4.0 }), 16.0);
        assert_eq!(left_over(whole), 0.0);
    }

    #[test]
    fn the_world_goes_on_past_its_edge() {
        assert_eq!(copy_nearest_to(1.02, 0.1), 1.1);
        assert_eq!(copy_nearest_to(0.4, 0.1), 0.1);
    }
}

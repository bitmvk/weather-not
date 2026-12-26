use super::theme::Surface;
use crate::interpolation::{lerp, smoothstep};
use crate::units::ZeroToOne;
use rune::shape::{DiagramPathSpec, PathBudget, PathCommand};
use rune::{Color, El, Shape, el};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    deepest_swell: f32,
    most_dry_hairs: usize,
}

impl Brush {
    pub const CALM: Brush = Brush { deepest_swell: 2.2, most_dry_hairs: 1 };

    pub fn most_it_reaches_in(self, surface: Surface) -> f32 {
        let [_, thickest] = THINNEST_AND_THICKEST_EDGE;
        let edge = surface.edge.map_or(0.0, |(wide, _)| thickest * wide);
        MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE * self.deepest_swell + edge
    }

    pub fn paint(self, el: El, name: &str, surface: Surface) -> El {
        let chance = Chance::of(name);
        let is_seen = |color: &Color| color.a > 0.0;
        let ground = surface.ground.filter(is_seen);
        let edge = surface.edge.filter(|(_, color)| is_seen(color));
        if ground.is_none() && edge.is_none() {
            return el;
        }
        el.shape_with(move |size, _| {
            let patch = Patch::new(self, chance, size);
            let ground = ground.into_iter().map(|color| (vec![patch.outline()], color));
            let edge = edge.into_iter().map(|(wide, color)| (patch.outlines_of_an_edge(wide).to_vec(), color));
            ground.chain(edge).fold(Shape::new(), |shape, (outlines, color)| filled(shape, &outlines, color))
        })
    }

    pub fn page_around_a_picture(self, name: &str, page: Color) -> El {
        let chance = Chance::of(name);
        el().absolute(0.0, 0.0).w_full().h_full().inert().shape_with(move |size, _| {
            let strips = Patch::new(self, chance, size).strips_around_it();
            strips.into_iter().fold(Shape::new(), |shape, strip| filled(shape, &[strip], page))
        })
    }

    pub fn line_through(self, points: &[[f32; 2]], thickness: f32, color: Color) -> Shape {
        let half_wide =
            |along: f32| 0.55 * thickness * (1.0 + 0.42 * (along * 0.045).sin() + 0.17 * (along * 0.21).sin());
        let side = |sign: f32| {
            points.iter().enumerate().map(move |(i, &[x, y])| {
                let [before, after] = [points[i.saturating_sub(1)], points[(i + 1).min(points.len() - 1)]];
                let way = [after[0] - before[0], after[1] - before[1]];
                let away = sign * half_wide(x) / way[0].hypot(way[1]).max(f32::EPSILON);
                [x - way[1] * away, y + way[0] * away]
            })
        };
        filled(Shape::new(), &[side(1.0).chain(side(-1.0).rev()).collect()], color)
    }
}

const THINNEST_AND_THICKEST_EDGE: [f32; 2] = [0.6, 1.5];
const MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE: f32 = 1.3;

const SHAPES_OF_ONE_SIZE_AS_THE_SCREEN_KEEPS_EVERY_OUTLINE: u32 = 32;

type Outline = Vec<[f32; 2]>;

fn filled(shape: Shape, outlines: &[Outline], color: Color) -> Shape {
    const ROOM_FOR_A_BOX_AS_LARGE_AS_THE_PAGE: PathBudget = PathBudget::DEFAULT
        .with_max_curves_per_band(400)
        .with_max_total_curves(6000)
        .with_max_record_texels(60_000)
        .with_max_projected_area_px(4096.0 * 4096.0);
    let commands: Vec<PathCommand> = outlines.iter().flat_map(smooth).collect();
    shape.fill_diagram_path_with_budget(DiagramPathSpec::new(commands), color, ROOM_FOR_A_BOX_AS_LARGE_AS_THE_PAGE)
}

fn smooth(outline: &Outline) -> Vec<PathCommand> {
    let after = |i: usize| outline[(i + 1) % outline.len()];
    let half_way_to_the_next = |i: usize| [0, 1].map(|axis| (outline[i][axis] + after(i)[axis]) / 2.0);
    let start = PathCommand::MoveTo(half_way_to_the_next(outline.len() - 1));
    let curves = (0..outline.len()).map(|i| PathCommand::QuadTo(outline[i], half_way_to_the_next(i)));
    std::iter::once(start).chain(curves).chain([PathCommand::Close]).collect()
}

#[derive(Clone, Copy)]
struct Chance(u32);

impl Chance {
    fn of(name: &str) -> Chance {
        const FNV_OFFSET: u32 = 2_166_136_261;
        const FNV_PRIME: u32 = 16_777_619;
        let hash = name.bytes().fold(FNV_OFFSET, |all, byte| (all ^ u32::from(byte)).wrapping_mul(FNV_PRIME));
        Chance(Chance(hash).another(0).0 % SHAPES_OF_ONE_SIZE_AS_THE_SCREEN_KEEPS_EVERY_OUTLINE)
    }

    fn another(self, number: u32) -> Chance {
        const FAR_FROM_THE_LAST: u32 = 0x9E37_79B9;
        let mut mixed = self.0 ^ number.wrapping_add(1).wrapping_mul(FAR_FROM_THE_LAST);
        mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x85EB_CA6B);
        mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xC2B2_AE35);
        Chance(mixed ^ (mixed >> 16))
    }

    fn share(self, number: u32) -> ZeroToOne {
        const STEPS: f32 = 16_777_216.0;
        (self.another(number).0 >> 8) as f32 / STEPS
    }

    fn wave(self, at: f32) -> ZeroToOne {
        let [from, to] = [0, 1].map(|i| self.share(at as u32 + i));
        lerp(from, to, smoothstep(at.fract()))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Top,
    Right,
    Foot,
    Left,
}

struct Patch {
    chance: Chance,
    size: [f32; 2],
    deepest: f32,
    ends_of_the_strokes: Vec<f32>,
    dry_hairs: Vec<DryHair>,
}

struct DryHair {
    side: Side,
    from_the_side: f32,
    long: f32,
    wide: f32,
}

impl Patch {
    fn new(brush: Brush, chance: Chance, size: [f32; 2]) -> Patch {
        const SWELL_OF_THE_SMALLEST: f32 = 0.3;
        const SWELL_PER_POINT: f32 = 0.09;
        const SMALLEST_WITH_DRY_HAIRS: [f32; 2] = [120.0, 52.0];
        let size = size.map(|long| if long > 1.0 { long.floor() } else { long });
        let [wide, tall] = size;
        let has_room_for_dry_hairs = wide >= SMALLEST_WITH_DRY_HAIRS[0] && tall >= SMALLEST_WITH_DRY_HAIRS[1];
        let most_dry_hairs = if has_room_for_dry_hairs { brush.most_dry_hairs } else { 0 };
        Patch {
            chance,
            size,
            deepest: brush.deepest_swell.min(SWELL_OF_THE_SMALLEST + SWELL_PER_POINT * wide.min(tall)),
            ends_of_the_strokes: ends_of_the_strokes(chance.another(10), tall),
            dry_hairs: dry_hairs(chance.another(11), wide, most_dry_hairs),
        }
    }

    fn long(&self, side: Side) -> f32 {
        self.size[usize::from(matches!(side, Side::Left | Side::Right))]
    }

    fn depth(&self, side: Side, along: f32) -> f32 {
        const SHORTEST_AND_LONGEST_SWELL: [f32; 2] = [64.0, 140.0];
        const RIPPLE: f32 = 37.0;
        const SHARE_OF_THE_RIPPLES: f32 = 0.18;
        let chance = self.chance.another(side as u32);
        let [shortest, longest] = SHORTEST_AND_LONGEST_SWELL;
        let swell = chance.another(1).wave(along / lerp(shortest, longest, chance.share(0)));
        let depth = lerp(swell, chance.another(2).wave(along / RIPPLE), SHARE_OF_THE_RIPPLES);
        self.deepest
            * match side {
                Side::Top | Side::Foot => depth,
                Side::Left => 0.7 * depth,
                Side::Right => {
                    0.4 * depth
                        + (MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE - 0.4)
                            * self.where_a_stroke_ends(chance.another(3), along)
                }
            }
    }

    fn where_a_stroke_ends(&self, chance: Chance, along: f32) -> ZeroToOne {
        const FROM_ONE_STROKE_INTO_THE_NEXT: f32 = 9.0;
        let ends = self.ends_of_the_strokes.iter().enumerate();
        ends.fold(chance.share(0), |before, (stroke, end)| {
            let part = ((along - end) / FROM_ONE_STROKE_INTO_THE_NEXT + 0.5).clamp(0.0, 1.0);
            lerp(before, chance.share(stroke as u32 + 1), smoothstep(part))
        })
    }

    fn side(&self, side: Side, deeper: &dyn Fn(Side, f32) -> f32) -> Outline {
        const STEP: f32 = 9.0;
        const BESIDE_A_CORNER: f32 = 1.4;
        let [wide, tall] = self.size;
        let long = self.long(side);
        let depth = |side: Side, along: f32| self.depth(side, along) + deeper(side, along);
        let [first, last] = match side {
            Side::Top | Side::Foot => [Side::Left, Side::Right],
            Side::Left | Side::Right => [Side::Top, Side::Foot],
        };
        let at_the_far_end = matches!(side, Side::Foot | Side::Right);
        let end_of = |other: Side| depth(other, if at_the_far_end { self.long(other) } else { 0.0 });
        let (from, to) = (end_of(first), long - end_of(last));
        let point = |along: f32| {
            let across = lerp(from, to, along / long);
            let deep = depth(side, along);
            match side {
                Side::Top => [across, deep],
                Side::Foot => [across, tall - deep],
                Side::Left => [deep, across],
                Side::Right => [wide - deep, across],
            }
        };
        let steps = (long / STEP).ceil();
        let beside_a_corner = BESIDE_A_CORNER.min(long / 4.0);
        let between = (1..steps as usize).map(|i| long * i as f32 / steps);
        [0.0, beside_a_corner].into_iter().chain(between).chain([long - beside_a_corner]).map(point).collect()
    }

    fn right_side_with_gaps_left_by_dry_hairs(&self) -> Outline {
        const BESIDE_A_HAIR: f32 = 0.5;
        let mut gaps: Vec<Outline> = self.dry_hairs.iter().map(|hair| self.gap_left_by(hair)).collect();
        gaps.sort_by(|one, other| one[0][1].total_cmp(&other[0][1]));
        let mut right = self.side(Side::Right, &|_, _| 0.0).into_iter().peekable();
        let mut points = Outline::new();
        for gap in gaps {
            let (above, below) = (gap[0][1] - BESIDE_A_HAIR, gap[gap.len() - 1][1] + BESIDE_A_HAIR);
            points.extend(std::iter::from_fn(|| right.next_if(|point| point[1] < above)));
            while right.next_if(|point| point[1] <= below).is_some() {}
            points.extend(gap);
        }
        points.extend(right);
        points
    }

    fn gap_left_by(&self, hair: &DryHair) -> Outline {
        const STEPS: usize = 4;
        let [wide, tall] = self.size;
        let middle = |x: f32| {
            let from_the_edge = self.depth(hair.side, x) + hair.from_the_side;
            if hair.side == Side::Top { from_the_edge } else { tall - from_the_edge }
        };
        let end = wide - self.depth(Side::Right, middle(wide));
        let tip = end - hair.long;
        let side = |sign: f32| {
            (0..STEPS).map(move |i| {
                let part = i as f32 / STEPS as f32;
                (end - hair.long * part, sign * hair.wide / 2.0 * (1.0 - part).sqrt())
            })
        };
        let points = side(-1.0).chain([(tip, 0.0)]).chain(side(1.0).rev());
        points.map(|(x, aside)| [x, middle(x) + aside]).collect()
    }

    fn joined(&self, right: Outline, deeper: &dyn Fn(Side, f32) -> f32) -> Outline {
        let side = |side: Side| self.side(side, deeper).into_iter();
        side(Side::Top).chain(right).chain(side(Side::Foot).rev()).chain(side(Side::Left).rev()).collect()
    }

    fn outline(&self) -> Outline {
        self.joined(self.right_side_with_gaps_left_by_dry_hairs(), &|_, _| 0.0)
    }

    fn outlines_of_an_edge(&self, wide: f32) -> [Outline; 2] {
        const PRESS: f32 = 46.0;
        let [thinnest, thickest] = THINNEST_AND_THICKEST_EDGE;
        let thickness = |side: Side, along: f32| {
            wide * lerp(thinnest, thickest, self.chance.another(20 + side as u32).wave(along / PRESS))
        };
        let around = |deeper: &dyn Fn(Side, f32) -> f32| self.joined(self.side(Side::Right, deeper), deeper);
        let mut inside = around(&thickness);
        inside.reverse();
        [around(&|_, _| 0.0), inside]
    }

    fn strips_around_it(&self) -> [Outline; 4] {
        const PAST_THE_PICTURE: f32 = 1.0;
        let [wide, tall] = self.size;
        let (before, right, below) = (-PAST_THE_PICTURE, wide + PAST_THE_PICTURE, tall + PAST_THE_PICTURE);
        let side = |side: Side| self.side(side, &|_, _| 0.0);
        let closed = |[one, other]: [[f32; 2]; 2], points: Outline, to_the_ends: &dyn Fn([f32; 2]) -> [[f32; 2]; 2]| {
            let [first, _] = to_the_ends(points[0]);
            let [_, last] = to_the_ends(points[points.len() - 1]);
            [one, one, first].into_iter().chain(points).chain([last, other, other]).collect()
        };
        let across = |outside: f32, points: Outline| {
            closed([[before, outside], [right, outside]], points, &|[_, y]| [[before, y], [right, y]])
        };
        let down = |outside: f32, points: Outline| {
            closed([[outside, before], [outside, below]], points, &|[x, _]| [[x, before], [x, below]])
        };
        [
            across(before, side(Side::Top)),
            down(right, self.right_side_with_gaps_left_by_dry_hairs()),
            across(below, side(Side::Foot)),
            down(before, side(Side::Left)),
        ]
    }
}

fn ends_of_the_strokes(chance: Chance, tall: f32) -> Vec<f32> {
    const LOWEST_AND_TALLEST_STROKE: [f32; 2] = [30.0, 84.0];
    const LEAST_FOR_THE_LAST: f32 = 18.0;
    let [lowest, tallest] = LOWEST_AND_TALLEST_STROKE;
    let ends = (0..).scan(0.0, |end, stroke| {
        *end += lerp(lowest, tallest, chance.share(stroke));
        Some(*end)
    });
    ends.take_while(|&end| end < tall - LEAST_FOR_THE_LAST).collect()
}

fn dry_hairs(chance: Chance, wide: f32, most: usize) -> Vec<DryHair> {
    const NEAREST_TO_THE_SIDE: f32 = 1.8;
    const BETWEEN_HAIRS: f32 = 1.6;
    const LONGEST: f32 = 110.0;
    const SHARE_OF_THE_LONGEST: ZeroToOne = 0.34;
    let at_a_side = |side: Side| {
        let chance = chance.another(side as u32);
        let count = (chance.share(0) * (most + 1) as f32) as u32;
        (0..count).map(move |i| {
            let own = chance.another(1 + i);
            DryHair {
                side,
                from_the_side: NEAREST_TO_THE_SIDE + BETWEEN_HAIRS * (i as f32 + 0.3 * own.share(0)),
                long: (wide * SHARE_OF_THE_LONGEST).min(LONGEST) * lerp(0.15, 1.0, own.share(1).powi(2)),
                wide: lerp(0.5, 1.0, own.share(2)),
            }
        })
    };
    at_a_side(Side::Top).chain(at_a_side(Side::Foot)).collect()
}

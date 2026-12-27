use super::design::kept::LastUsed;
use super::theme::Surface;
use crate::interpolation::{lerp, smoothstep};
use crate::units::ZeroToOne;
use rune::shape::{DiagramPathSpec, PathBudget, PathCommand};
use rune::{Color, El, Shape, el};
use std::cell::RefCell;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    deepest_swell: f32,
    shortest_and_longest_swell: [f32; 2],
    share_of_the_ripples: ZeroToOne,
    roundest_corner: f32,
    fewest_and_most_dry_hairs: [usize; 2],
    strokes_that_show: Option<StrokesThatShow>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct StrokesThatShow {
    most_lean: f32,
    deepest_notch: f32,
    share_with_a_dry_end: ZeroToOne,
    furthest_in_of_a_dry_end: f32,
}

impl Brush {
    pub const CALM: Brush = Brush {
        deepest_swell: 2.2,
        shortest_and_longest_swell: [64.0, 140.0],
        share_of_the_ripples: 0.18,
        roundest_corner: 1.1,
        fewest_and_most_dry_hairs: [0, 1],
        strokes_that_show: None,
    };
    pub const ROUGH: Brush = Brush {
        deepest_swell: 6.0,
        shortest_and_longest_swell: [42.0, 96.0],
        share_of_the_ripples: 0.3,
        roundest_corner: 5.5,
        fewest_and_most_dry_hairs: [2, 5],
        strokes_that_show: Some(StrokesThatShow {
            most_lean: 2.6,
            deepest_notch: 2.8,
            share_with_a_dry_end: 0.9,
            furthest_in_of_a_dry_end: 10.5,
        }),
    };
    pub const ROUGH_NEAR_WORDS: Brush = Brush {
        deepest_swell: 3.72,
        fewest_and_most_dry_hairs: [0; 2],
        strokes_that_show: Some(StrokesThatShow {
            most_lean: 1.61,
            deepest_notch: 1.74,
            share_with_a_dry_end: 0.9,
            furthest_in_of_a_dry_end: 6.8,
        }),
        ..Brush::ROUGH
    };

    pub const fn without_dry_hairs(self) -> Brush {
        let strokes_that_show = match self.strokes_that_show {
            Some(strokes) => Some(StrokesThatShow { share_with_a_dry_end: 0.0, ..strokes }),
            None => None,
        };
        Brush { fewest_and_most_dry_hairs: [0; 2], strokes_that_show, ..self }
    }

    pub fn most_it_reaches_in(self, surface: Surface) -> f32 {
        let [_, thickest] = THINNEST_AND_THICKEST_EDGE;
        let edge = surface.edge.map_or(0.0, |(wide, _)| thickest * wide);
        let lean_and_notch = self.strokes_that_show.map_or(0.0, |strokes| strokes.most_lean + strokes.deepest_notch);
        MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE * self.deepest_swell + lean_and_notch + edge
    }

    pub fn paint(self, el: El, name: &str, surface: Surface) -> El {
        let is_seen = |color: &Color| color.a > 0.0;
        let ground = surface.ground.filter(is_seen);
        let edge = surface.edge.filter(|(_, color)| is_seen(color));
        if ground.is_none() && edge.is_none() {
            return el;
        }
        let surface = Surface { ground, edge };
        Painting::Box { brush: self, chance: Chance::of(name), surface }.on(el)
    }

    pub fn page_around_a_picture(self, name: &str, page: Color) -> El {
        let around = el().absolute(0.0, 0.0).w_full().h_full().inert();
        Painting::PageAroundAPicture { brush: self, chance: Chance::of(name), page }.on(around)
    }

    pub fn rule(self, name: &str, color: Color) -> El {
        const ROOM: f32 = 1.5;
        Painting::Rule { chance: Chance::of(name), color }.on(el().w_full().h(ROOM))
    }

    pub fn ring(self, el: El, ground: Color, color: Color) -> El {
        Painting::Ring { ground, color }.on(el)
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

#[derive(Clone, Copy, PartialEq)]
enum Painting {
    Box { brush: Brush, chance: Chance, surface: Surface },
    PageAroundAPicture { brush: Brush, chance: Chance, page: Color },
    Rule { chance: Chance, color: Color },
    Ring { ground: Color, color: Color },
}

impl Painting {
    fn on(self, el: El) -> El {
        const MORE_THAN_ANY_PAGE_SHOWS: usize = 256;
        thread_local!(static DRAWN: RefCell<LastUsed<(Painting, [f32; 2]), Shape>> =
            const { RefCell::new(LastUsed::at_most(MORE_THAN_ANY_PAGE_SHOWS)) });
        el.shape_with(move |size, _| DRAWN.with_borrow_mut(|drawn| drawn.get(&(self, size), |_| self.drawn(size))))
            .cache()
    }

    fn drawn(self, size: [f32; 2]) -> Shape {
        match self {
            Painting::Box { brush, chance, surface } => a_box(&Patch::new(brush, chance, size), surface),
            Painting::PageAroundAPicture { brush, chance, page } => {
                let strips = Patch::new(brush, chance, size).strips_around_it();
                strips.into_iter().fold(Shape::new(), |shape, strip| filled(shape, &[strip], page))
            }
            Painting::Rule { chance, color } => a_rule(chance, size, color),
            Painting::Ring { ground, color } => a_ring(size[0], ground, color),
        }
    }
}

fn a_box(patch: &Patch, Surface { ground, edge }: Surface) -> Shape {
    let on_the_ground =
        |outline: Outline| ground.map_or(Shape::new(), |ground| filled(Shape::new(), &[outline], ground));
    let Some((wide, line)) = edge else { return on_the_ground(patch.outline()) };
    let to_the_middle_of_the_line = patch.outline_of_the_ground_under_an_edge(wide);
    filled(on_the_ground(to_the_middle_of_the_line), &patch.outlines_of_an_edge(wide), line)
}

fn a_rule(chance: Chance, [long, tall]: [f32; 2], color: Color) -> Shape {
    const WIDE: f32 = 3.4;
    const TILT: f32 = 1.2;
    const SHORTEST: ZeroToOne = 0.94;
    let tilt = TILT * (chance.share(0) - 0.5);
    let stroke = Stroke {
        from: [0.0, tall / 2.0 - tilt],
        to: [long * lerp(SHORTEST, 1.0, chance.share(1)), tall / 2.0 + tilt],
        wide: WIDE,
        chance: chance.another(1),
    };
    let outlines = stroke.with_its_dry_end().into_iter();
    outlines.fold(Shape::new(), |shape, outline| filled(shape, &[outline], color))
}

fn a_ring(wide: f32, ground: Color, color: Color) -> Shape {
    const STEPS: usize = 24;
    let radius = |turn: f32| wide / 2.0 - 0.6 + 0.5 * (2.0 * turn + 0.6).sin();
    let thickness = |turn: f32| 2.7 + 1.5 * (turn - 2.2).sin() + 0.3 * (3.0 * turn).sin();
    let round = |radius: &dyn Fn(f32) -> f32| -> Outline {
        let turns = (0..STEPS).map(|i| i as f32 / STEPS as f32 * TAU);
        turns.map(|turn| [turn.cos(), turn.sin()].map(|way| wide / 2.0 + radius(turn) * way)).collect()
    };
    let shape = filled(Shape::new(), &[round(&radius)], color);
    filled(shape, &[round(&|turn| radius(turn) - thickness(turn))], ground)
}

const THINNEST_AND_THICKEST_EDGE: [f32; 2] = [0.6, 1.5];
const MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE: f32 = 1.3;
const HALF_OF_A_NOTCH: f32 = 4.5;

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

#[derive(Clone, Copy, PartialEq)]
struct Chance(u32);

impl Chance {
    fn of(name: &str) -> Chance {
        const FNV_OFFSET: u32 = 2_166_136_261;
        const FNV_PRIME: u32 = 16_777_619;
        const MIX_THAT_GIVES_EVERY_DAY_OF_A_WEEK_ITS_OWN_SHAPE: u32 = 1;
        let hash = name.bytes().fold(FNV_OFFSET, |all, byte| (all ^ u32::from(byte)).wrapping_mul(FNV_PRIME));
        let mixed = Chance(hash).another(MIX_THAT_GIVES_EVERY_DAY_OF_A_WEEK_ITS_OWN_SHAPE).0;
        Chance(mixed % SHAPES_OF_ONE_SIZE_AS_THE_SCREEN_KEEPS_EVERY_OUTLINE)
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
    brush: Brush,
    strokes_that_show: Option<StrokesThatShow>,
    deepest: f32,
    ends_of_the_strokes: Vec<f32>,
    dry_hairs: Vec<DryHair>,
}

#[derive(Clone)]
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
        const SMALLEST_THAT_IS_AS_ROUGH_AS_CAN_BE: f32 = 90.0;
        let size = size.map(|long| if long > 1.0 { long.floor() } else { long });
        let [wide, tall] = size;
        let share_of_a_large_box = (wide.min(tall) / SMALLEST_THAT_IS_AS_ROUGH_AS_CAN_BE).min(1.0);
        let strokes_that_show = brush.strokes_that_show.map(|strokes| StrokesThatShow {
            most_lean: share_of_a_large_box * strokes.most_lean,
            deepest_notch: share_of_a_large_box * strokes.deepest_notch,
            ..strokes
        });
        let mut patch = Patch {
            chance,
            size,
            brush,
            strokes_that_show,
            deepest: brush.deepest_swell.min(SWELL_OF_THE_SMALLEST + SWELL_PER_POINT * wide.min(tall)),
            ends_of_the_strokes: ends_of_the_strokes(chance.another(10), tall),
            dry_hairs: Vec::new(),
        };
        if wide >= SMALLEST_WITH_DRY_HAIRS[0] && tall >= SMALLEST_WITH_DRY_HAIRS[1] {
            let at_the_ends = strokes_that_show.map_or(Vec::new(), |strokes| patch.dry_ends_of(&strokes));
            patch.dry_hairs = [patch.dry_hairs_at_the_top_and_foot(), at_the_ends].concat();
        }
        patch
    }

    fn long(&self, side: Side) -> f32 {
        self.size[usize::from(matches!(side, Side::Left | Side::Right))]
    }

    fn dry_hairs_at_the_top_and_foot(&self) -> Vec<DryHair> {
        const NEAREST_TO_THE_SIDE: f32 = 1.8;
        const BETWEEN_HAIRS: f32 = 1.6;
        const LONGEST: f32 = 110.0;
        const SHARE_OF_THE_LONGEST: ZeroToOne = 0.34;
        const FURTHEST_IN: f32 = 9.5;
        let [wide, tall] = self.size;
        let [fewest, most] = self.brush.fewest_and_most_dry_hairs;
        let hairs = [Side::Top, Side::Foot].into_iter().flat_map(|side| {
            let chance = self.chance.another(11).another(side as u32);
            let count = fewest as u32 + (chance.share(0) * (most + 1 - fewest) as f32) as u32;
            (0..count).map(move |i| {
                let own = chance.another(1 + i);
                DryHair {
                    side,
                    from_the_side: NEAREST_TO_THE_SIDE + BETWEEN_HAIRS * (i as f32 + 0.3 * own.share(0)),
                    long: (wide * SHARE_OF_THE_LONGEST).min(LONGEST) * lerp(0.15, 1.0, own.share(1).powi(2)),
                    wide: lerp(0.5, 1.0, own.share(2)),
                }
            })
        });
        let is_beside_the_words =
            |hair: &DryHair| self.gap_left_by(hair).iter().all(|[_, y]| y.min(tall - y) < FURTHEST_IN);
        hairs.filter(is_beside_the_words).collect()
    }

    fn dry_ends_of(&self, strokes: &StrokesThatShow) -> Vec<DryHair> {
        const SHORTEST: f32 = 2.5;
        const LONGEST_SHARE_OF_THE_WIDTH: ZeroToOne = 0.05;
        const FROM_THE_TOP_AND_FOOT: f32 = 14.0;
        const ABOVE_THE_NEXT_STROKE: f32 = 4.0;
        const LEAST_AND_MOST_BETWEEN_HAIRS: [f32; 2] = [2.0, 4.6];
        const HIGHEST_AND_LOWEST_START: [ZeroToOne; 2] = [0.15, 0.7];
        const MOST_IN_A_STROKE: f32 = 3.0;
        const THINNEST_AND_THICKEST: [f32; 2] = [0.6, 1.2];
        let between = |[from, to]: [f32; 2], share: ZeroToOne| lerp(from, to, share);
        let [wide, tall] = self.size;
        let furthest_in = strokes.furthest_in_of_a_dry_end.min(LONGEST_SHARE_OF_THE_WIDTH * wide);
        let tops = std::iter::once(0.0).chain(self.ends_of_the_strokes.iter().copied());
        let feet = self.ends_of_the_strokes.iter().copied().chain([tall]);
        let mut hairs = Vec::new();
        for ((top, foot), number) in tops.zip(feet).zip(60..) {
            let chance = self.chance.another(number);
            if chance.share(0) >= strokes.share_with_a_dry_end {
                continue;
            }
            let count = 1 + (MOST_IN_A_STROKE * chance.share(1)) as u32;
            let mut y = lerp(top, foot, between(HIGHEST_AND_LOWEST_START, chance.share(2)));
            for own in (0..count).map(|i| chance.another(3 + i)) {
                let longest = furthest_in - self.depth(Side::Right, y);
                let is_clear_of_the_corners = (FROM_THE_TOP_AND_FOOT..tall - FROM_THE_TOP_AND_FOOT).contains(&y);
                if y < foot - ABOVE_THE_NEXT_STROKE && is_clear_of_the_corners && longest > SHORTEST {
                    hairs.push(DryHair {
                        side: Side::Right,
                        from_the_side: y,
                        long: lerp(SHORTEST, longest, own.share(0).sqrt()),
                        wide: between(THINNEST_AND_THICKEST, own.share(1)),
                    });
                }
                y += between(LEAST_AND_MOST_BETWEEN_HAIRS, own.share(3));
            }
        }
        hairs
    }

    fn depth(&self, side: Side, along: f32) -> f32 {
        const RIPPLE: f32 = 37.0;
        const SHARE_OF_THE_SWELL_AT_THE_RIGHT: ZeroToOne = 0.4;
        let chance = self.chance.another(side as u32);
        let [shortest, longest] = self.brush.shortest_and_longest_swell;
        let swell = chance.another(1).wave(along / lerp(shortest, longest, chance.share(0)));
        let ripple = chance.another(2).wave(along / RIPPLE);
        let end_of_a_stroke = || self.where_a_stroke_ends(chance.another(3), along);
        let with_ripples = |swell: ZeroToOne| lerp(swell, ripple, self.brush.share_of_the_ripples);
        let at_the_right = |depth: ZeroToOne| {
            let most_of_an_end = MOST_OF_A_SWELL_AT_THE_END_OF_A_STROKE - SHARE_OF_THE_SWELL_AT_THE_RIGHT;
            SHARE_OF_THE_SWELL_AT_THE_RIGHT * depth + most_of_an_end * end_of_a_stroke()
        };
        let Some(strokes) = &self.strokes_that_show else {
            let depth = with_ripples(swell);
            return self.deepest
                * match side {
                    Side::Top | Side::Foot => depth,
                    Side::Left => 0.7 * depth,
                    Side::Right => at_the_right(depth),
                };
        };
        let depth = with_ripples(smoothstep(swell));
        let lean = strokes.most_lean * lean(chance, along / self.long(side).max(1.0));
        match side {
            Side::Top | Side::Foot => self.deepest * depth + lean,
            Side::Left => {
                self.deepest * (0.25 * depth + 0.6 * end_of_a_stroke()) + lean + self.notch(strokes, chance, along)
            }
            Side::Right => self.deepest * at_the_right(depth) + lean + self.notch(strokes, chance, along),
        }
    }

    fn notch(&self, strokes: &StrokesThatShow, chance: Chance, along: f32) -> f32 {
        const LEAST_AND_MOST_WHERE_BELOW_ZERO_IS_NO_NOTCH: [f32; 2] = [-0.7, 1.0];
        let [least, most] = LEAST_AND_MOST_WHERE_BELOW_ZERO_IS_NO_NOTCH;
        let notches = self.ends_of_the_strokes.iter().zip(100..).map(|(end, number)| {
            let near = (1.0 - (along - end).abs() / HALF_OF_A_NOTCH).max(0.0);
            strokes.deepest_notch * lerp(least, most, chance.share(number)).max(0.0) * near.powi(2)
        });
        notches.fold(0.0, f32::max)
    }

    fn where_a_stroke_ends(&self, chance: Chance, along: f32) -> ZeroToOne {
        const FROM_ONE_STROKE_INTO_THE_NEXT: f32 = 9.0;
        const FROM_ONE_STROKE_THAT_SHOWS_INTO_THE_NEXT: f32 = 4.0;
        let from_one_into_the_next = if self.strokes_that_show.is_some() {
            FROM_ONE_STROKE_THAT_SHOWS_INTO_THE_NEXT
        } else {
            FROM_ONE_STROKE_INTO_THE_NEXT
        };
        let ends = self.ends_of_the_strokes.iter().enumerate();
        ends.fold(chance.share(0), |before, (stroke, end)| {
            let part = ((along - end) / from_one_into_the_next + 0.5).clamp(0.0, 1.0);
            lerp(before, chance.share(stroke as u32 + 1), smoothstep(part))
        })
    }

    fn side(&self, side: Side, deeper: &dyn Fn(Side, f32) -> f32) -> Outline {
        const STEP: f32 = 9.0;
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
        let round = [first, last].map(|other| self.roundness_of_the_corner(other, side));
        let [start, end] = [round[0], long - round[1]];
        let [bend_is_over, next_bend] = [2.0 * round[0], long - 2.0 * round[1]];
        let mut between: Vec<f32> = (1..steps as usize).map(|i| long * i as f32 / steps).collect();
        if self.strokes_that_show.is_some() && matches!(side, Side::Left | Side::Right) {
            self.follow_every_notch(&mut between);
        }
        let between = between.into_iter().filter(|along| (bend_is_over..next_bend).contains(along));
        [start, bend_is_over].into_iter().chain(between).chain([next_bend, end]).map(point).collect()
    }

    fn follow_every_notch(&self, places: &mut Vec<f32>) {
        const FROM_A_NOTCH_TO_THE_NEXT_PLACE: f32 = 1.0;
        const AROUND_A_NOTCH: [f32; 5] = [-HALF_OF_A_NOTCH, -1.8, 0.0, 1.8, HALF_OF_A_NOTCH];
        let ends = &self.ends_of_the_strokes;
        let is_clear =
            |place: &f32| ends.iter().all(|end| (place - end).abs() > HALF_OF_A_NOTCH + FROM_A_NOTCH_TO_THE_NEXT_PLACE);
        places.retain(is_clear);
        places.extend(ends.iter().flat_map(|end| AROUND_A_NOTCH.map(|away| end + away)));
        places.sort_by(f32::total_cmp);
    }

    fn roundness_of_the_corner(&self, one: Side, other: Side) -> f32 {
        const SHARPEST: f32 = 0.2;
        const MOST_OF_A_SIDE: ZeroToOne = 0.16;
        let corner = self.chance.another(30 + (1 << one as u32) + (1 << other as u32));
        lerp(SHARPEST, self.brush.roundest_corner, corner.share(0)).min(MOST_OF_A_SIDE * self.size[0].min(self.size[1]))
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
            if hair.side == Side::Right {
                return hair.from_the_side;
            }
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

    fn across_an_edge(&self, wide: f32, part: ZeroToOne) -> Outline {
        const PRESS: f32 = 46.0;
        let [thinnest, thickest] = THINNEST_AND_THICKEST_EDGE;
        let deeper = |side: Side, along: f32| {
            let press = self.chance.another(20 + side as u32).wave(along / PRESS);
            part * wide * lerp(thinnest, thickest, press)
        };
        self.joined(self.side(Side::Right, &deeper), &deeper)
    }

    fn outlines_of_an_edge(&self, wide: f32) -> [Outline; 2] {
        let mut inside = self.across_an_edge(wide, 1.0);
        inside.reverse();
        [self.across_an_edge(wide, 0.0), inside]
    }

    fn outline_of_the_ground_under_an_edge(&self, wide: f32) -> Outline {
        self.across_an_edge(wide, 0.5)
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

fn lean(chance: Chance, part: ZeroToOne) -> ZeroToOne {
    let slope = 2.0 * chance.share(4) - 1.0;
    slope.abs().sqrt() * if slope > 0.0 { part } else { 1.0 - part }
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

struct Stroke {
    from: [f32; 2],
    to: [f32; 2],
    wide: f32,
    chance: Chance,
}

impl Stroke {
    fn long(&self) -> f32 {
        (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1]).max(1.0)
    }

    fn beside(&self, along: f32, aside: f32) -> [f32; 2] {
        let long = self.long();
        let way = [0, 1].map(|axis| (self.to[axis] - self.from[axis]) / long);
        [self.from[0] + way[0] * along - way[1] * aside, self.from[1] + way[1] * along + way[0] * aside]
    }

    fn outline(&self, half_wide: impl Fn(f32) -> f32) -> Outline {
        const STEP: f32 = 7.0;
        const START: f32 = 1.2;
        const SWAY: f32 = 1.6;
        const LONG_SWAY: f32 = 80.0;
        let long = self.long();
        let steps = (long / STEP).ceil();
        let alongs = [0.0, START].into_iter().chain((1..=steps as usize).map(|i| long * i as f32 / steps));
        let side = |sign: f32| {
            let point = |along: f32| {
                let sway = SWAY * (self.chance.another(2).wave(along / LONG_SWAY) - 0.5);
                self.beside(along, sway + sign * half_wide(along))
            };
            alongs.clone().map(point).collect::<Outline>()
        };
        side(-1.0).into_iter().chain(side(1.0).into_iter().rev()).collect()
    }

    fn body(&self) -> Outline {
        const LONG_SWELL: f32 = 58.0;
        const THINNEST_AND_THICKEST: [f32; 2] = [0.27, 0.74];
        let [thinnest, thickest] = THINNEST_AND_THICKEST;
        self.outline(|along| {
            let start = (along / (0.9 * self.wide)).clamp(0.0, 1.0);
            let start = (1.0 - (1.0 - start).powi(2)).sqrt().max(0.16);
            let end = ((self.long() - along) / (0.3 * self.long()).min(70.0)).clamp(0.02, 1.0).powf(0.6);
            self.wide * lerp(thinnest, thickest, self.chance.wave(along / LONG_SWELL)) * start * end
        })
    }

    fn with_its_dry_end(&self) -> Vec<Outline> {
        const SHORTEST_THAT_RUNS_DRY: f32 = 60.0;
        const ABOVE_AND_BELOW: [f32; 2] = [-0.4, 0.42];
        let long = self.long();
        let hairs = ABOVE_AND_BELOW.into_iter().zip(5..).filter(|_| long > SHORTEST_THAT_RUNS_DRY);
        let hairs = hairs.map(|(aside, number)| {
            let own = self.chance.another(number);
            let hair = Stroke {
                from: self.beside(long * lerp(0.60, 0.76, own.share(0)), aside * self.wide),
                to: self.beside(long * lerp(0.90, 1.0, own.share(1)), 1.15 * aside * self.wide),
                wide: 0.2 * self.wide,
                chance: own,
            };
            hair.outline(|along| hair.wide * (along.min(hair.long() - along) / 6.0).clamp(0.1, 0.6))
        });
        std::iter::once(self.body()).chain(hairs).collect()
    }
}

#[cfg(test)]
impl Brush {
    pub fn furthest_in_from_the_left_and_right_of_a_picture(self, name: &str, size: [f32; 2]) -> f32 {
        let patch = Patch::new(self, Chance::of(name), size);
        let left = patch.side(Side::Left, &|_, _| 0.0).into_iter().map(|[x, _]| x);
        let right = patch.right_side_with_gaps_left_by_dry_hairs().into_iter().map(|[x, _]| patch.size[0] - x);
        left.chain(right).fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 8] = ["Rain", "Temp", "Wind", "Humidity", "street", "hours", "The week", "Rain easing slowly"];
    const SIZES: [[f32; 2]; 6] =
        [[3.0, 8.0], [22.0, 22.0], [64.0, 28.0], [120.0, 52.0], [344.0, 130.0], [344.0, 4000.0]];

    fn patches(brush: Brush) -> impl Iterator<Item = Patch> {
        NAMES.into_iter().flat_map(move |name| SIZES.map(|size| Patch::new(brush, Chance::of(name), size)))
    }

    fn outline(name: &str) -> Outline {
        Patch::new(Brush::ROUGH, Chance::of(name), [344.0, 130.0]).outline()
    }

    #[test]
    fn a_name_has_the_same_shape_every_time_and_every_day_of_a_week_has_its_own() {
        const DAYS: [&str; 8] = ["Today", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        for (i, day) in DAYS.iter().enumerate() {
            assert!(outline(day) == outline(day), "{day}");
            for earlier in &DAYS[..i] {
                assert!(outline(day) != outline(earlier), "{day} and {earlier}");
            }
        }
    }

    #[test]
    fn a_long_list_has_only_so_many_shapes() {
        let mut shapes: Vec<Outline> = Vec::new();
        for shape in (0..500).map(|number| outline(&number.to_string())) {
            if !shapes.contains(&shape) {
                shapes.push(shape);
            }
        }
        assert_eq!(shapes.len(), SHAPES_OF_ONE_SIZE_AS_THE_SCREEN_KEEPS_EVERY_OUTLINE as usize);
    }

    #[test]
    fn a_shape_stays_in_its_box_and_reaches_in_no_further_than_the_brush_says() {
        for brush in [Brush::ROUGH, Brush::ROUGH_NEAR_WORDS, Brush::CALM] {
            let edge = Surface::default().with_an_edge(1.5, Color::srgb(0));
            for patch in patches(brush.without_dry_hairs()) {
                let [wide, tall] = patch.size;
                let outlines = [patch.outline()].into_iter().chain(patch.outlines_of_an_edge(1.5));
                for [x, y] in outlines.flatten() {
                    let from_the_nearest_side = x.min(wide - x).min(y).min(tall - y);
                    assert!(from_the_nearest_side >= 0.0, "{x} {y} is outside {wide} by {tall}");
                    assert!(from_the_nearest_side <= brush.most_it_reaches_in(edge), "{x} {y} in {wide} by {tall}");
                }
            }
        }
    }

    #[test]
    fn dry_hairs_stay_out_of_the_words() {
        const ABOVE_AND_BELOW_WORDS: f32 = 10.0;
        const BESIDE_WORDS: f32 = 11.0;
        const SIZES_WITH_DRY_HAIRS: [[f32; 2]; 4] = [[120.0, 52.0], [240.0, 60.0], [344.0, 130.0], [344.0, 1400.0]];
        for (brush, [wide, tall]) in
            [Brush::CALM, Brush::ROUGH].into_iter().flat_map(|brush| SIZES_WITH_DRY_HAIRS.map(|size| (brush, size)))
        {
            let names = (0..200).map(|number| number.to_string());
            let patches = names.map(|name| Patch::new(brush, Chance::of(&name), [wide, tall]));
            let gaps = patches
                .flat_map(|patch| patch.dry_hairs.iter().map(|hair| patch.gap_left_by(hair)).collect::<Vec<_>>());
            let gaps: Outline = gaps.flatten().collect();
            assert!(!gaps.is_empty());
            for [x, y] in gaps {
                assert!(
                    y.min(tall - y) < ABOVE_AND_BELOW_WORDS || wide - x < BESIDE_WORDS,
                    "a dry hair at {x} {y} runs through the words"
                );
            }
        }
    }

    #[test]
    fn the_ground_of_a_framed_box_ends_everywhere_under_its_line() {
        for patch in patches(Brush::ROUGH_NEAR_WORDS) {
            let [outside, mut inside] = patch.outlines_of_an_edge(1.5);
            inside.reverse();
            let ground = patch.outline_of_the_ground_under_an_edge(1.5);
            assert_eq!([ground.len(), ground.len()], [outside.len(), inside.len()]);
            for (point, sides) in ground.iter().zip(outside.iter().zip(&inside)) {
                for axis in 0..2 {
                    let middle = (sides.0[axis] + sides.1[axis]) / 2.0;
                    assert!((point[axis] - middle).abs() < 0.05, "{point:?} is not between {sides:?}");
                }
            }
        }
    }

    #[test]
    fn the_four_corners_of_a_box_are_not_all_alike() {
        let patch = Patch::new(Brush::CALM, Chance::of("Rain"), [22.0, 22.0]);
        let corners = [Side::Top, Side::Foot].map(|end| [Side::Left, Side::Right].map(|side| (end, side)));
        let round = corners.as_flattened().iter().map(|&(end, side)| patch.roundness_of_the_corner(end, side));
        let round: Vec<f32> = round.collect();
        assert!((1..4).all(|i| round[..i].iter().all(|other| (other - round[i]).abs() > 0.01)), "{round:?}");
    }

    #[test]
    fn small_things_have_no_dry_hairs() {
        let small = NAMES.map(|name| Patch::new(Brush::ROUGH, Chance::of(name), [344.0, 48.0]));
        assert!(small.iter().all(|patch| patch.dry_hairs.is_empty()));
    }
}

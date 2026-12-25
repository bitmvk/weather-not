use super::parts::{family, style};
use crate::barry::SplitMix64;
use rune::text::measure;
use rune::tok::TextStyle;
use rune::{Color, Curve, Easing, Edge, El, LineCap, Shape, Transition, canvas, col, el, row, text};

#[derive(Clone, Copy, PartialEq)]
enum Flourish {
    None,
    Line,
    Scratch,
}

type TimesTheSize = f32;
type Seconds = f32;

pub struct Hand {
    pub name: &'static str,
    font: &'static str,
    weight: f32,
    largest_headline: f32,
    leading: TimesTheSize,
    size_of_a_remark: f32,
    leading_of_a_remark: TimesTheSize,
    slope_in_degrees: f32,
    wobble: f32,
    flourish: Flourish,
    crosses_out_a_wrong_guess: bool,
    grows_with_every_line: bool,
}

const PLAIN: Hand = Hand {
    name: "Print",
    font: family::PRINT,
    weight: 400.0,
    largest_headline: 78.0,
    leading: 1.0,
    size_of_a_remark: 20.0,
    leading_of_a_remark: 1.28,
    slope_in_degrees: 0.0,
    wobble: 0.0,
    flourish: Flourish::None,
    crosses_out_a_wrong_guess: false,
    grows_with_every_line: false,
};

pub static PRINT: Hand = Hand { weight: 700.0, ..PLAIN };

pub static HANDS: [Hand; 5] = [
    Hand {
        name: "Signing autographs",
        font: "Yellowtail",
        largest_headline: 104.0,
        leading: 0.98,
        size_of_a_remark: 25.0,
        leading_of_a_remark: 1.15,
        slope_in_degrees: -6.0,
        flourish: Flourish::Line,
        ..PLAIN
    },
    Hand {
        name: "Hungover",
        font: "Nothing You Could Do",
        largest_headline: 80.0,
        leading: 1.2,
        size_of_a_remark: 21.5,
        leading_of_a_remark: 1.3,
        slope_in_degrees: -1.5,
        ..PLAIN
    },
    Hand {
        name: "Wrong hand",
        font: "Just Me Again Down Here",
        largest_headline: 118.0,
        leading: 0.92,
        size_of_a_remark: 29.0,
        leading_of_a_remark: 1.0,
        slope_in_degrees: 1.0,
        wobble: 0.45,
        crosses_out_a_wrong_guess: true,
        ..PLAIN
    },
    Hand {
        name: "Several pints in",
        font: "Gloria Hallelujah",
        largest_headline: 76.0,
        leading: 1.3,
        size_of_a_remark: 19.0,
        leading_of_a_remark: 1.35,
        slope_in_degrees: 4.0,
        wobble: 1.0,
        grows_with_every_line: true,
        ..PLAIN
    },
    Hand {
        name: "Furious",
        font: "Protest Revolution",
        largest_headline: 94.0,
        leading: 1.0,
        size_of_a_remark: 22.0,
        leading_of_a_remark: 1.15,
        slope_in_degrees: -3.0,
        wobble: 0.2,
        flourish: Flourish::Scratch,
        ..PLAIN
    },
];

const AN_EASY_ONE_TO_READ: usize = 3;
pub static INTRODUCTION: &Hand = &HANDS[AN_EASY_ONE_TO_READ];

const TRIAL_SIZE: f32 = 50.0;
const ROOM_FOR_TAILS_AND_FLOURISHES: f32 = 24.0;
const SECONDS_PER_LINE: Seconds = 0.42;
const SECONDS_FOR_THE_GUESS: Seconds = 0.5;

fn appears_as_if_being_written(element: El, delay: Seconds) -> El {
    element
        .transition(Transition::asymmetric(Transition::reveal(Edge::Leading), Transition::none()))
        .transition_motion(Curve::tween(0.55, Easing::cubic(0.45, 0.1, 0.5, 1.0)), Curve::Instant)
        .enter_delay(delay)
}

struct Fitted {
    size: f32,
    width: f32,
}

impl Hand {
    pub fn is_steep(&self) -> bool {
        self.slope_in_degrees < -4.0
    }

    fn font(&self, size: f32, leading: TimesTheSize) -> TextStyle {
        TextStyle { line_height: size * leading, ..style(self.font, size, self.weight) }
    }

    fn width_of(&self, line: &str, size: f32) -> f32 {
        measure(line, &[], self.font(size, self.leading), None).0
    }

    pub fn headline(&self, lines: &[String], guess: &str, [width, height]: [f32; 2], ink: Color, writing: u64) -> El {
        let has_guess = self.crosses_out_a_wrong_guess && height >= 200.0;
        let flourish = if height >= 100.0 { self.flourish } else { Flourish::None };
        let beside_the_lines = match (has_guess, flourish) {
            (true, _) => 56.0,
            (false, Flourish::None) => 0.0,
            (false, Flourish::Line | Flourish::Scratch) => 34.0,
        };
        let left = if self.flourish == Flourish::Line { 40.0 } else { 24.0 };
        let room = width - left - 28.0;
        let fitted = self.fit(lines, [room, height - beside_the_lines - 14.0]);
        let tall = fitted.iter().map(|line| line.size * self.leading).sum::<f32>() + beside_the_lines;
        let mut top = (height - tall) / 2.0;
        let mut start = 0.0;
        let mut page = el().size(width, height);
        if has_guess {
            page = page.child(self.crossed_out(guess, ink, writing).absolute(left, top));
            top += beside_the_lines;
            start = SECONDS_FOR_THE_GUESS;
        }
        let mut random = SplitMix64(writing.wrapping_mul(977) + 5);
        for (i, (words, line)) in lines.iter().zip(&fitted).enumerate() {
            let step = ((room - line.width) * self.drift() * i as f32).clamp(0.0, 46.0);
            let slope = self.slope_in_degrees + self.wobble * random.between_minus_half_and_half() * 4.0;
            let letters = self.letters(words, line.size, ink, &mut random);
            let bleed = ROOM_FOR_TAILS_AND_FLOURISHES;
            let letters = el().px(bleed).py(bleed).child(letters).key(format!("line{writing}.{i}"));
            let line_on_its_slope = el()
                .absolute(left + step - bleed, top - bleed)
                .origin(0.0, 0.6)
                .rotate(slope.to_radians())
                .child(appears_as_if_being_written(letters, start + i as f32 * SECONDS_PER_LINE));
            page = page.child(line_on_its_slope);
            top += line.size * self.leading;
        }
        let end = start + lines.len() as f32 * SECONDS_PER_LINE;
        let mark = self.mark(flourish, room * 0.86, ink).map(|mark| {
            let mark = appears_as_if_being_written(mark.key(format!("mark{writing}")), end);
            let tilt = if flourish == Flourish::Line { self.slope_in_degrees * 0.5 } else { 0.0 };
            el().absolute(left + room * 0.02, top + 6.0).rotate(tilt.to_radians()).child(mark)
        });
        page.children(mark)
    }

    fn fit(&self, lines: &[String], [width, height]: [f32; 2]) -> Vec<Fitted> {
        let on_trial: Vec<f32> = lines.iter().map(|line| self.width_of(line, TRIAL_SIZE).max(1.0)).collect();
        let largest_for = |on_trial: f32| TRIAL_SIZE * width / on_trial;
        let growth: [f32; 3] = if self.grows_with_every_line { [0.88, 1.0, 1.08] } else { [1.0; 3] };
        let widest = on_trial.iter().copied().fold(1.0, f32::max);
        let tallest = height / (lines.len() as f32 * self.leading * growth[2]);
        let size = self.largest_headline.min(largest_for(widest)).min(tallest);
        let fitted = |(i, &on_trial): (usize, &f32)| {
            let size = (size * growth[i.min(2)]).min(largest_for(on_trial));
            Fitted { size, width: on_trial * size / TRIAL_SIZE }
        };
        on_trial.iter().enumerate().map(fitted).collect()
    }

    fn drift(&self) -> f32 {
        match self.slope_in_degrees {
            climbs if climbs < 0.0 => 0.35,
            falls if falls > 0.0 => 0.15,
            _ => 0.0,
        }
    }

    fn crossed_out(&self, guess: &str, ink: Color, writing: u64) -> El {
        const SIZE: f32 = 46.0;
        let width = self.width_of(guess, SIZE);
        let strokes = "M-5 24L104 15L-3 30L103 23";
        let strokes = Shape::new().stroke_svg(strokes, 3.0, LineCap::Round, ink).view_box(100.0, 40.0);
        let guess = el()
            .key(format!("slip{writing}"))
            .size(width + 12.0, 50.0)
            .opacity(0.72)
            .child(text(guess).font(self.font(SIZE, 1.0)).color(ink))
            .child(canvas(strokes).absolute(0.0, 4.0).size(width, 40.0));
        appears_as_if_being_written(guess, 0.0)
    }

    fn mark(&self, flourish: Flourish, width: f32, ink: Color) -> Option<El> {
        const HEIGHT: f32 = 28.0;
        let (path, pen) = match flourish {
            Flourish::None => return None,
            Flourish::Line => ("M2 20C80 8 170 4 262 3", 3.4),
            Flourish::Scratch => ("M4 8L250 3L18 17L240 13L60 26", 5.0),
        };
        let stroke = Shape::new().stroke_svg(path, pen, LineCap::Round, ink).view_box(266.0, HEIGHT);
        Some(canvas(stroke).size(width, HEIGHT))
    }

    fn letters(&self, line: &str, size: f32, ink: Color, random: &mut SplitMix64) -> El {
        let font = self.font(size, self.leading);
        if self.wobble == 0.0 {
            return text(line).font(font).color(ink);
        }
        let mut shaky = |letter: char| {
            text(letter.to_string())
                .font(font)
                .color(ink)
                .offset(0.0, random.between_minus_half_and_half() * 0.13 * self.wobble * size)
                .rotate((random.between_minus_half_and_half() * 17.0 * self.wobble).to_radians())
        };
        let space = self.width_of("n n", size) - self.width_of("nn", size);
        row().gap(space).children(line.split(' ').map(|word| row().children(word.chars().map(&mut shaky))))
    }

    pub fn remark(&self, words: &str, [width, height]: [f32; 2], scale: f32, ink: Color) -> El {
        const LEAST_SIZE: f32 = 11.0;
        let font = |size: f32| self.font(size, self.leading_of_a_remark);
        let is_too_tall = |size: f32| measure(words, &[], font(size), Some(width)).1 > height;
        let mut size = self.size_of_a_remark * scale;
        while size > LEAST_SIZE && is_too_tall(size) {
            size *= 0.94;
        }
        col().w(width).child(text(words).font(font(size)).color(ink).wrap().w(width))
    }
}

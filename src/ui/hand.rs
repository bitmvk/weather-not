//! Barry's handwriting. He has six hands, from sober to furious, and any of them can turn up at
//! any rudeness level.

use super::parts::{family, style};
use crate::barry::Random;
use rune::text::measure;
use rune::{Color, Curve, Easing, Edge, El, LineCap, Shape, Transition, canvas, col, el, row, text};

/// The mark a hand leaves under its headline.
#[derive(Clone, Copy, PartialEq)]
enum Flourish {
    None,
    Swash,
    Line,
    Scratch,
}

/// One way of writing.
pub struct Hand {
    pub name: &'static str,
    font: &'static str,
    weight: f32,
    /// The biggest a headline gets, in points.
    largest: f32,
    /// Line heights here are multiples of the size.
    leading: f32,
    small: f32,
    small_leading: f32,
    /// Slope in degrees.
    slope: f32,
    /// How badly the letters wobble, 0 to 1.
    wobble: f32,
    /// Extra room between words, in ems.
    spread: f32,
    flourish: Flourish,
    /// Starts with a wrong guess and crosses it out.
    slips: bool,
    /// Each line comes out bigger than the last.
    grows: bool,
    /// The figures can be read. When they cannot, remarks with a time or a temperature are
    /// written in the neater hand.
    clear_figures: bool,
}

const PLAIN: Hand = Hand {
    name: "Print",
    font: family::PRINT,
    weight: 400.0,
    largest: 78.0,
    leading: 1.0,
    small: 20.0,
    small_leading: 1.28,
    slope: 0.0,
    wobble: 0.0,
    spread: 0.0,
    flourish: Flourish::None,
    slips: false,
    grows: false,
    clear_figures: true,
};

/// Print, for people who turned the handwriting off and for official warnings.
pub static PRINT: Hand = Hand { weight: 700.0, ..PLAIN };

pub static HANDS: [Hand; 6] = [
    Hand {
        name: "Best behaviour",
        font: "Pinyon Script",
        largest: 112.0,
        leading: 0.92,
        small: 29.0,
        small_leading: 1.02,
        slope: -3.0,
        flourish: Flourish::Swash,
        ..PLAIN
    },
    Hand {
        name: "Signing autographs",
        font: "Mr Dafoe",
        largest: 104.0,
        leading: 0.95,
        small: 27.0,
        small_leading: 1.08,
        slope: -6.0,
        spread: 0.16,
        flourish: Flourish::Line,
        clear_figures: false,
        ..PLAIN
    },
    Hand {
        name: "Hungover",
        font: "Homemade Apple",
        largest: 62.0,
        leading: 1.42,
        small: 16.5,
        small_leading: 1.6,
        slope: -1.5,
        ..PLAIN
    },
    Hand {
        name: "Wrong hand",
        font: "Mansalva",
        largest: 88.0,
        leading: 1.02,
        small: 21.0,
        small_leading: 1.2,
        slope: 1.0,
        wobble: 0.45,
        slips: true,
        ..PLAIN
    },
    Hand {
        name: "Several pints in",
        font: "Covered By Your Grace",
        largest: 112.0,
        leading: 0.88,
        small: 25.0,
        small_leading: 1.05,
        slope: 4.0,
        wobble: 1.0,
        grows: true,
        ..PLAIN
    },
    Hand {
        name: "Furious",
        font: "Permanent Marker",
        largest: 86.0,
        leading: 1.02,
        small: 19.0,
        small_leading: 1.22,
        slope: -3.0,
        wobble: 0.2,
        flourish: Flourish::Scratch,
        ..PLAIN
    },
];

/// The size a line is measured at before it is scaled to fit.
const TRIAL: f32 = 50.0;
/// Room around a line for tails and flourishes that reach past their letters.
const BLEED: f32 = 24.0;

/// Appears from left to right, as if being written.
fn written(element: El, delay: f32) -> El {
    element
        .transition(Transition::asymmetric(Transition::reveal(Edge::Leading), Transition::none()))
        .transition_motion(Curve::tween(0.55, Easing::cubic(0.45, 0.1, 0.5, 1.0)), Curve::Instant)
        .enter_delay(delay)
}

impl Hand {
    fn at(&self, size: f32, leading: f32) -> rune::tok::TextStyle {
        rune::tok::TextStyle { line_height: size * leading, ..style(self.font, size, self.weight) }
    }

    fn width(&self, line: &str, size: f32) -> f32 {
        let spaces = line.matches(' ').count() as f32;
        measure(line, &[], self.at(size, self.leading), None).0 + spaces * self.spread * size
    }

    /// The headline, filling a box of `width` by `height`. `writing` changes each time Barry
    /// writes, which starts the pen again. `slip` is the wrong guess some hands cross out.
    pub fn headline(&self, lines: &[String], slip: &str, [width, height]: [f32; 2], ink: Color, writing: u64) -> El {
        let mut random = Random(writing.wrapping_mul(977) + 5);
        let left = if matches!(self.flourish, Flourish::Swash | Flourish::Line) { 40.0 } else { 24.0 };
        let room = width - left - 28.0;
        let widths: Vec<f32> = lines.iter().map(|line| self.width(line, TRIAL).max(1.0)).collect();
        let extras = if self.slips {
            56.0
        } else if self.flourish != Flourish::None {
            34.0
        } else {
            0.0
        };
        let stretch = if self.grows { 1.08 } else { 1.0 };
        let widest = widths.iter().copied().fold(1.0, f32::max);
        let size = self
            .largest
            .min(TRIAL * room / widest)
            .min((height - extras - 14.0) / (lines.len() as f32 * self.leading * stretch));

        let sizes: Vec<f32> = (widths.iter().enumerate())
            .map(|(i, w)| {
                let growth = if self.grows { [0.88, 1.0, 1.08][i.min(2)] } else { 1.0 };
                (size * growth).min(TRIAL * room / w)
            })
            .collect();
        let tall: f32 = sizes.iter().map(|s| s * self.leading).sum::<f32>() + extras;
        let mut top = (height - tall) / 2.0;
        let mut page = el().size(width, height);

        if self.slips {
            let word = text(slip).font(self.at(46.0, 1.0)).color(ink);
            let wide = self.width(slip, 46.0);
            let strike =
                Shape::new().stroke_svg("M-5 24L104 15L-3 30L103 23", 3.0, LineCap::Round, ink).view_box(100.0, 40.0);
            let slip = el()
                .size(wide + 12.0, 50.0)
                .opacity(0.72)
                .child(word)
                .child(canvas(strike).absolute(0.0, 4.0).size(wide, 40.0));
            page = page.child(written(slip.key(format!("slip{writing}")), 0.0).absolute(left, top));
            top += extras;
        }
        let start = if self.slips { 0.5 } else { 0.0 };
        for (i, line) in lines.iter().enumerate() {
            let size = sizes[i];
            let wide = widths[i] * size / TRIAL;
            let drift = if self.slope < 0.0 {
                0.35
            } else if self.slope > 0.0 {
                0.15
            } else {
                0.0
            };
            let step = (room - wide) * drift * i as f32;
            let slope = self.slope + self.wobble * random.wobble() * 4.0;
            let letters = self.letters(line, size, ink, &mut random);
            let boxed = el().pl(BLEED).pr(BLEED).pt(BLEED).pb(BLEED).child(letters).key(format!("line{writing}.{i}"));
            let place = el()
                .absolute(left + step.clamp(0.0, 46.0) - BLEED, top - BLEED)
                .origin(0.0, 0.6)
                .rotate(slope.to_radians())
                .child(written(boxed, start + i as f32 * 0.42));
            page = page.child(place);
            top += size * self.leading;
        }
        if let Some((path, pen, indent, tilt)) = match self.flourish {
            Flourish::None => None,
            Flourish::Swash => {
                Some(("M2 16C60 2 120 2 176 9C214 14 232 22 214 25C194 28 196 10 262 6", 1.6, 0.12, 0.0))
            }
            Flourish::Line => Some(("M2 20C80 8 170 4 262 3", 3.4, 0.02, self.slope * 0.5)),
            Flourish::Scratch => Some(("M4 8L250 3L18 17L240 13L60 26", 5.0, 0.02, 0.0)),
        } {
            let mark = canvas(Shape::new().stroke_svg(path, pen, LineCap::Round, ink).view_box(266.0, 28.0))
                .size(room * 0.86, 28.0)
                .key(format!("mark{writing}"));
            page = page.child(
                el().absolute(left + room * indent, top + 6.0)
                    .rotate(f32::to_radians(tilt))
                    .child(written(mark, start + lines.len() as f32 * 0.42)),
            );
        }
        page
    }

    /// One line of a headline: whole for a steady hand, letter by letter for a shaky one.
    fn letters(&self, line: &str, size: f32, ink: Color, random: &mut Random) -> El {
        let font = self.at(size, self.leading);
        if self.wobble == 0.0 && self.spread == 0.0 {
            return text(line).font(font).color(ink);
        }
        let space = measure("n n", &[], font, None).0 - measure("nn", &[], font, None).0 + self.spread * size;
        let word = |word: &str, random: &mut Random| {
            if self.wobble == 0.0 {
                return text(word).font(font).color(ink);
            }
            row().children(word.chars().map(|letter| {
                text(letter.to_string())
                    .font(font)
                    .color(ink)
                    .offset(0.0, random.wobble() * 0.13 * self.wobble * size)
                    .rotate((random.wobble() * 17.0 * self.wobble).to_radians())
            }))
        };
        row().gap(space).children(line.split(' ').map(|w| word(w, random)))
    }

    /// A remark in this hand, shrunk until it fits `width` by `height`. `scale` is for places
    /// that want it bigger or smaller than usual.
    pub fn remark(&self, words: &str, [width, height]: [f32; 2], scale: f32, ink: Color) -> El {
        if !self.clear_figures && words.contains(|c: char| c.is_ascii_digit()) {
            return HANDS[0].remark(words, [width, height], scale, ink);
        }
        let mut size = self.small * scale;
        let mut tall = measure(words, &[], self.at(size, self.small_leading), Some(width)).1;
        while tall > height && size > 11.0 {
            size *= 0.94;
            tall = measure(words, &[], self.at(size, self.small_leading), Some(width)).1;
        }
        col().w(width).child(text(words).font(self.at(size, self.small_leading)).color(ink).wrap().w(width))
    }
}

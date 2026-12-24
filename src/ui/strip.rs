//! The hours, running down the page. The light of each time of day falls on them from the left; the
//! temperature is a line between the columns and rain is water rising from the right edge.

use super::app::State;
use super::forecast::wind_arrow;
use super::marks::{ARROW, GLIDE, Line, RADIUS, SIZE};
use super::palette::{Mood, Rgb, WATER, WHITE, heat, rgb};
use super::parts::{Press, print};
use super::sheet::{LIP, Sheet};
use super::sky::{self, Card, Tide};
use crate::place::{Place, Zone};
use crate::units::Units;
use crate::weather::{Forecast, HOUR, Hour, Sky, sun};
use rune::{Cx, Drag, El, Haptic, ImpactStrength, LineCap, Phase, Shape, Transition, Tx, canvas, col, el, row};
use std::ops::Range;
use std::rc::Rc;

pub const ROW: f32 = 25.0;
/// Height of a sunrise or sunset row.
const SUN_ROW: f32 = 20.0;
const TAIL: f32 = 48.0;
/// How far beside the temperature line a finger still lands on it.
const AROUND: f32 = 36.0;

/// Where things sit down the page. Positions are in hours from the first row and may fall
/// between rows, so the curve and the water stretch with the rows.
struct Rows {
    /// Where the first hour starts, below the title and the column names.
    top: f32,
    count: usize,
    /// Sunrise and sunset: position, time, and whether it is a sunset.
    suns: Vec<(f32, i64, bool)>,
}

impl Rows {
    fn y(&self, at: f32) -> f32 {
        let part = |start: f32| (at - start).clamp(0.0, 1.0);
        let suns: f32 = self.suns.iter().map(|&(pos, ..)| SUN_ROW * part(pos.floor())).sum();
        self.top + at * ROW + suns
    }

    fn height(&self) -> f32 {
        self.y(self.count as f32) + TAIL
    }

    /// The part of a row that holds its numbers is at the row's top; the curve passes through
    /// the middle of that part.
    fn middle(&self, at: f32) -> f32 {
        let row = at.floor();
        let here = self.y(row) + ROW / 2.0;
        here + (at - row) * (self.y(row + 1.0) + ROW / 2.0 - here)
    }
}

/// Takes the bubble along the temperature line with a finger that landed on one of the rows.
struct Grip {
    /// When each hour starts, and the top of its row.
    tops: Rc<[(i64, f32)]>,
    line: Line,
    row: usize,
    sheet: Sheet,
}

impl Grip {
    /// The height down the strip of a finger `y` points down the row, with the hour there and how
    /// far down the page's content that begins.
    fn find(&self, y: f32) -> (f32, i64, f32) {
        let tops = &self.tops;
        let y = (tops[self.row].1 + y).clamp(tops[0].1 + ROW / 2.0, tops[tops.len() - 1].1 + ROW / 2.0);
        let &(time, top) = tops.iter().rfind(|(_, top)| *top <= y).unwrap_or(&tops[0]);
        (y, time, self.sheet.start + top)
    }

    fn grab(&self, s: &mut State, y: f32, feel: ImpactStrength, tx: &mut Tx) {
        let (y, time, down) = self.find(y);
        tx.haptic(Haptic::Impact(feel));
        s.marks.grab(&self.line, y, s.hour.is_some());
        s.show_hour(time, down, true, self.sheet, tx);
    }

    fn follow(&self, s: &mut State, y: f32, tx: &mut Tx) {
        let (y, time, down) = self.find(y);
        s.marks.follow(&self.line, y);
        s.slide_hour(time, down, self.sheet, tx);
    }
}

/// The ground's colours at one height, averaged over the hours around it so that nothing changes in
/// a hurry, even in the tropics, where the sun drops like a stone. An hour is `row` high, and `sun`
/// is where it stands at a height.
pub fn calm(y: f32, row: f32, mood: Mood, sun: impl Fn(f32) -> (f32, bool)) -> [Rgb; 2] {
    // How far up and down the page the average reaches, in points.
    let spread = 2.0 * row;
    let (mut sums, mut total) = ([[0.0; 3]; 2], 0.0);
    for step in -8..=8 {
        let far = step as f32 / 4.0;
        let weight = (-0.5 * far * far).exp();
        for (sum, color) in sums.iter_mut().zip(mood.ground(sun(y + far * spread))) {
            *sum = std::array::from_fn(|i| sum[i] + color.0[i] * weight);
        }
        total += weight;
    }
    sums.map(|sum| Rgb(sum.map(|v| v / total)))
}

/// The hours of a page.
pub struct Strip {
    pub view: El,
    /// How far down the page's content the row with the open bubble is.
    pub picked: Option<f32>,
    /// Holds the bubble. It goes on top of everything else in the content, since it can reach past
    /// the hours.
    pub bubble: El,
}

/// Draws one `day`'s part of the forecast's hours, or the next 24.
pub fn view(
    s: &State,
    place: &Place,
    forecast: &Rc<Forecast>,
    zone: &Zone,
    day: Option<Range<usize>>,
    mood: Mood,
    sheet: Sheet,
) -> Strip {
    let units = s.units();
    let width = sheet.width;
    let is_day = day.is_some();
    let range = day.unwrap_or_else(|| forecast.next_day(s.now));
    let mut hours = forecast.hours[range].to_vec();
    if !is_day {
        // The same temperature as in the large number above.
        let now = forecast.at(s.now);
        (hours[0].temp, hours[0].feels) = (now.temp, now.feels);
    }
    let hours = &hours[..];
    let count = hours.len();
    let start = hours[0].time;
    let end = start + count as i64 * HOUR;

    let mut suns = Vec::new();
    for midnight in [zone.midnight(start), zone.midnight(start) + 24 * HOUR] {
        if let sun::Sun::Rises { rise, set } = sun::day(place.lat, place.lon, midnight) {
            for (time, sets) in [(rise, false), (set, true)] {
                if (start..end).contains(&time) {
                    suns.push(((time - start) as f32 / HOUR as f32, time, sets));
                }
            }
        }
    }
    if s.hour.is_none() {
        s.marks.blend.borrow_mut().clear();
    }
    let open =
        s.hour.filter(|_| !sheet.covered).and_then(|h| Some((hours.iter().position(|hour| hour.time == h.time)?, h)));
    // Barry can need three lines; a printed title only one.
    let top = if is_day || s.is_serious() { 72.0 } else { 124.0 };
    let rows = Rows { top, count, suns };
    let height = rows.height();

    // The ground, which is also the rounded top over the sky. It runs on under what follows so its
    // own bottom corners stay out of sight.
    let sun_at = |y: f32| {
        let y = y.clamp(rows.y(0.0), rows.y(count as f32));
        let row = (0..count).rfind(|&i| rows.y(i as f32) <= y).unwrap_or(0) as f32;
        let part = (y - rows.y(row)) / (rows.y(row + 1.0) - rows.y(row));
        sun::height(place.lat, place.lon, start + ((row + part) * HOUR as f32) as i64)
    };
    let tall = LIP + height + LIP;
    let foot = mood.foot();
    let ground = sky::ground(
        std::array::from_fn(|i| {
            let y = i as f32 / (sky::GROUND - 1) as f32 * tall - LIP;
            // The week below sits on the plain foot.
            let left = ((height - y) / 90.0).clamp(0.0, 1.0);
            calm(y, ROW, mood, sun_at).map(|color| foot.mix(color, left * left * (3.0 - 2.0 * left)))
        }),
        false,
    );
    let ground = ground.absolute(0.0, -LIP).size(width, tall);

    // Water: comes in from the right with the chance and amount of rain. Drawn as triangles, since
    // Rune's fill leaves square notches in a curved shape this tall.
    let wet: Vec<f32> = hours.iter().map(Hour::wetness).collect();
    let dry = width + 2.0;
    let mut bends = vec![[dry, rows.y(0.0)]];
    bends.extend(wet.iter().enumerate().map(|(i, w)| [dry - w * 120.0, rows.middle(i as f32)]));
    bends.push([dry, rows.y(count as f32)]);
    let mut edge = vec![bends[0]];
    for bend in bends.windows(2) {
        let ([x0, y0], [x1, y1]) = (bend[0], bend[1]);
        edge.extend((1..=10).map(|k| {
            let t = k as f32 / 10.0;
            [x0 + (x1 - x0) * t * t * (3.0 - 2.0 * t), y0 + (y1 - y0) * t]
        }));
    }
    let mut shape = Shape::new();
    let mut mesh = Vec::new();
    for pair in edge.windows(2).filter(|pair| pair[0][0] < dry || pair[1][0] < dry) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        mesh.extend([[x0, y0], [dry, y0], [dry, y1], [x0, y0], [dry, y1], [x1, y1]]);
    }
    if !mesh.is_empty() {
        let colors = vec![WATER.alpha(0.16); mesh.len()];
        shape = shape.triangles(mesh, colors).stroke(edge, 1.2, WATER.alpha(0.22));
    }

    // Temperature: a line coloured by how warm it is, a pale band for where it is likely to end
    // up, and dots for what it feels like.
    let is_wet = wet.iter().any(|&w| w > 0.0);
    let margin = |h: &Hour| h.margin.unwrap_or(0.0);
    let coldest = hours.iter().map(|h| (h.temp - margin(h)).min(h.feels)).fold(f32::MAX, f32::min);
    let warmest = hours.iter().map(|h| (h.temp + margin(h)).max(h.feels)).fold(f32::MIN, f32::max);
    let (left, right) = (146.0, width - if is_wet { 126.0 } else { 88.0 });
    let x = |t: f32| left + (t - coldest) / (warmest - coldest).max(1.0) * (right - left);
    let curve = |value: fn(&Hour) -> f32| {
        flow(&hours.iter().enumerate().map(|(i, h)| [rows.middle(i as f32), value(h)]).collect::<Vec<_>>(), ROW)
    };
    let (temps, feels, margins) = (curve(|h| h.temp), curve(|h| h.feels), curve(margin));
    let has_margin = hours.iter().any(|h| h.margin.is_some());
    if has_margin {
        let mut band = Vec::new();
        for (pair, m) in temps.windows(2).zip(margins.windows(2)) {
            let [(a, b), (c, d)] = [0, 1].map(|k| {
                let ([y, temp], [_, margin]) = (pair[k], m[k]);
                ([x(temp - margin), y], [x(temp + margin), y])
            });
            band.extend([a, b, d, a, d, c]);
        }
        let colors = vec![WHITE.alpha(0.15); band.len() / 3];
        shape = shape.triangles(band, colors);
    }
    for &[y, feels] in feels.iter().step_by(2) {
        shape = shape.line([x(feels), y], [x(feels), y + 0.01], 1.7, LineCap::Round, WHITE.alpha(0.5));
    }
    for pair in temps.windows(2) {
        let [[y0, a], [y1, b]] = [pair[0], pair[1]];
        shape = shape.line([x(a), y0], [x(b), y1], 3.2, LineCap::Round, heat((a + b) / 2.0).into());
    }

    let has_chance = hours.iter().any(|h| h.chance.is_some());
    let snowy = hours.iter().any(|h| h.snow >= 0.1);
    let mut page = el()
        .key("strip")
        .size(width, height)
        .child(ground)
        .child(canvas(shape).absolute(0.0, 0.0).size(width, height))
        .child(title(s, is_day, [width - 46.0, top - 46.0]));
    let head = |words: &str| print(words, 12.5, 400.0, WHITE.alpha(0.72));
    page = page.child(ends(head("Temp"), 100.0, top - 22.0)).child(ends(head("Feels"), 138.0, top - 22.0)).child(ends(
        head(units.wind_unit()),
        width - 22.0,
        top - 22.0,
    ));
    if is_wet {
        let what = if snowy { "Snow" } else { "Rain" };
        page = page.child(ends(head(what), width - 72.0, top - 22.0));
    }

    if has_margin && right - left > 80.0 {
        page =
            page.child(row().absolute(left, top - 22.0).w(right - left).justify_center().child(head("Likely range")));
    }

    // The marks have a place of their own, always there, so what follows keeps its own when they come
    // and go.
    let mut marks = el().key("marks").absolute(0.0, 0.0).live_offset(&s.marks.lead);
    let mut bubble = el().key("marks").absolute(0.0, 0.0).live_offset(&s.marks.lead);
    let points = temps.iter().map(|&[y, temp]| [y, x(temp), temp]).collect();
    let line = Line { points, width, start: sheet.start };
    if let Some((i, open)) = open {
        if open.held.is_none() {
            s.marks.rest(&line, rows.middle(i as f32));
        }
        s.marks.turn(open.above);
        marks = marks
            .child(
                el().key("picked")
                    .absolute(0.0, 0.0)
                    .size(width - 20.0, ROW)
                    .radius(ROW / 2.0)
                    .fill(WHITE.alpha(0.13))
                    .live_offset(s.marks.band.smooth(GLIDE))
                    .transition(Transition::opacity()),
            )
            .child(
                el().key("dot")
                    .absolute(0.0, 0.0)
                    .size(12.0, 12.0)
                    .radius(6.0)
                    .fill(WHITE.into())
                    .border(2.6, WHITE.into())
                    .live_border(&s.marks.rim)
                    .live_offset(s.marks.dot.smooth(GLIDE))
                    .transition(Transition::scale(0.3).combined(Transition::opacity())),
            );
        bubble = bubble.child(self::bubble(s, place, forecast));
    }
    page = page.child(marks);

    let tops: Rc<[(i64, f32)]> = hours.iter().enumerate().map(|(i, h)| (h.time, rows.y(i as f32))).collect();
    let grip = |row: usize| Grip { tops: tops.clone(), line: line.clone(), row, sheet };
    // Holding the temperature line and then dragging takes the bubble through the hours. The page
    // scrolls under any other drag.
    let handle = |i: usize, key: &'static str, from: f32, to: f32| {
        let (grip, (time, top)) = (grip(i), tops[i]);
        el().key(key)
            .absolute(from, 0.0)
            .size(to - from, ROW)
            // It covers its row, so it has to take the row's taps too.
            .pick(move |s, tx| s.pick_hour(time, sheet.start + top, sheet, tx))
            .on_long_press_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                Phase::Down => grip.grab(s, drag.y, ImpactStrength::Heavy, tx),
                Phase::Move => grip.follow(s, drag.y, tx),
                Phase::Up => s.release_hour(),
            })
    };
    // With the bubble open, a finger on the line itself takes it along without holding first.
    let thread = |i: usize| {
        let across = [0.0, 0.5, 1.0].map(|part| line.at(tops[i].1 + part * ROW)[0]);
        let (from, to) = across.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        let thread = handle(i, "thread", from - AROUND, to + AROUND);
        if open.is_none() {
            return thread;
        }
        let grip = grip(i);
        thread.on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| match drag.phase {
            Phase::Move if drag.data == 0.0 => {
                drag.data = 1.0;
                grip.grab(s, drag.y, ImpactStrength::Light, tx);
            }
            Phase::Move => grip.follow(s, drag.y, tx),
            Phase::Up if drag.data != 0.0 => s.release_hour(),
            // It may still be a tap, or was one.
            Phase::Down | Phase::Up => tx.live_only(),
        })
    };
    for (i, hour) in hours.iter().enumerate() {
        let top = rows.y(i as f32);
        let name = if (hour.time..hour.time + HOUR).contains(&s.now) {
            "Now".to_owned()
        } else {
            units.clock(zone.hour(hour.time))
        };
        let rain = match hour.chance {
            Some(chance) if chance >= 0.05 && hour.wetness() > 0.0 => format!("{:.0}%", chance * 100.0),
            // Without percentages the amount has to do.
            None if !has_chance && hour.water >= 0.05 => units.rain(hour.water).replace(" mm", "").replace(" in", ""),
            _ => String::new(),
        };
        // Too little to show in these units.
        let rain = if rain.contains(|c: char| matches!(c, '1'..='9')) { rain } else { String::new() };
        let label = format!("{name}, {}, feels like {}", units.temp(hour.temp), units.temp(hour.feels));
        let (time, down) = (hour.time, sheet.start + top);
        let line = el()
            .key(format!("hour{time}"))
            .absolute(10.0, top)
            .size(width - 20.0, ROW)
            .role("button")
            .label(label)
            .pick(move |s, tx| s.pick_hour(time, down, sheet, tx))
            .child(print(name, 14.0, 400.0, WHITE.alpha(0.8)).absolute(12.0, 3.0))
            .child(ends(print(units.temp(hour.temp), 16.0, 700.0, WHITE), 90.0, 2.0))
            .child(ends(print(units.temp(hour.feels), 14.0, 400.0, WHITE.alpha(0.72)), 124.0, 3.0))
            .child(ends(print(rain, 14.0, 600.0, WHITE), width - 82.0, 3.0))
            .child(wind_arrow(hour.wind_from, WHITE).absolute(width - 69.0, 6.0))
            .child(ends(print(units.wind(hour.wind), 14.0, 400.0, WHITE), width - 32.0, 3.0))
            .child(handle(i, "handle", left - 10.0, right - 10.0))
            .child(thread(i));
        page = page.child(line);
    }
    for &(at, time, sets) in &rows.suns {
        let top = rows.y(at.floor()) + ROW;
        let words = format!("{} {}", if sets { "Sunset" } else { "Sunrise" }, units.clock(zone.hour(time)));
        page = page.child(
            // Without a key it would be taken for a new row, and fade in, whenever the bubble's
            // highlight comes or goes.
            row()
                .key(format!("sun{time}"))
                .absolute(22.0, top)
                .h(SUN_ROW)
                .gap(7.0)
                .items_center()
                .child(sun_icon(mood.bar()))
                .child(print(words, 13.0, 600.0, WHITE.alpha(0.8))),
        );
    }
    Strip { view: page, picked: open.map(|(i, _)| sheet.start + rows.y(i as f32)), bubble }
}

/// A dark bubble that points at the picked hour's dot. It grows out of its row, which is at the top
/// of this.
fn bubble(s: &State, place: &Place, forecast: &Rc<Forecast>) -> El {
    let (place, forecast) = (place.clone(), forecast.clone());
    let details = s.marks.details.view("details", move |s: &State, cx: &mut Cx<State>| {
        let moving = !cx.is_reduced_motion();
        let hour = s.hour.and_then(|picked| forecast.hours.iter().find(|hour| hour.time == picked.time));
        hour.map_or_else(el, |hour| details(s, &place, hour, moving))
    });
    let arrow = el()
        .size(ARROW, ARROW)
        .radius(3.0)
        .rotate(std::f32::consts::FRAC_PI_4)
        .live_fill(&s.marks.tail)
        .live_offset(s.marks.arrow.smooth(GLIDE));
    let bubble = el()
        .key("bubble")
        .size(SIZE[0], SIZE[1])
        .radius(RADIUS)
        // The card behind the details covers this; it casts the shadow.
        .fill(rgb(0x142B3D).into())
        .shadow(6.0, 22.0, rgb(0).alpha(0.3))
        .role("button")
        .label("Close the details")
        .tap(|s, _| s.hour = None)
        .live_offset(s.marks.side.smooth(GLIDE))
        .child(el().absolute(0.0, 0.0).live_offset(s.marks.edge.smooth(GLIDE)).child(arrow))
        .child(details.absolute(0.0, 0.0).size(SIZE[0], SIZE[1]));
    el().key("place")
        .absolute(0.0, 0.0)
        .size(SIZE[0], SIZE[1])
        .origin(0.5, 0.0)
        .live_offset(s.marks.bubble.smooth(GLIDE))
        .transition(Transition::scale(0.85).combined(Transition::opacity()))
        .child(bubble)
}

/// What a row has no room for. The row under the bubble already has the time and temperature.
fn details(s: &State, place: &Place, hour: &Hour, moving: bool) -> El {
    let units = s.units();
    let quiet = |words: String, size: f32| print(words, size, 400.0, WHITE.alpha(0.75));

    let snowy = hour.snow >= 0.05 || hour.sky == Sky::Snow;
    let amount = if snowy && hour.snow >= 0.05 {
        units.snow(hour.snow)
    } else if !snowy && hour.water >= 0.05 {
        units.rain(hour.water)
    } else {
        let unit = match (units == Units::American, snowy) {
            (true, _) => "in",
            (false, true) => "cm",
            (false, false) => "mm",
        };
        format!("0 {unit}")
    };
    let what = if snowy { "snow" } else { "rain" };
    // Not every source gives a chance. Then the amount takes its place.
    let (big, small) = match hour.chance {
        Some(chance) => (
            format!("{:.0}%", chance * 100.0),
            col().child(quiet(what.to_owned(), 11.0)).child(print(amount, 11.0, 600.0, WHITE)),
        ),
        None => (amount, col().child(quiet(what.to_owned(), 11.0))),
    };
    let head =
        row().w_full().items_center().gap(6.0).child(print(big, 30.0, 700.0, WHITE)).child(small.grow(1.0)).child(
            col()
                .items_end()
                .child(quiet(hour.sky.name().to_owned(), 11.0))
                .children(hour.margin.map(|m| quiet(units.margin(m), 11.0))),
        );

    // Sources differ in what they publish, so the first five that are known are shown.
    let facts = [
        hour.gust.map(|g| ("gusts", units.wind(g))),
        Some(("humid", format!("{:.0}%", hour.humidity))),
        hour.uv.map(|uv| ("UV", format!("{uv:.0}"))),
        hour.cloud.map(|c| ("cloud", format!("{:.0}%", c * 100.0))),
        hour.dew.map(|dew| ("dew", units.temp(dew))),
        hour.pressure.map(|p| ("hPa", format!("{p:.0}"))),
        hour.visibility.map(|v| ("sight", units.distance(v))),
    ];
    let facts = row().w_full().children(facts.into_iter().flatten().take(5).map(|(name, value)| {
        col()
            .w((SIZE[0] - 24.0) / 5.0)
            .items_center()
            .child(print(value, 12.5, 700.0, WHITE))
            .child(quiet(name.to_owned(), 9.5))
    }));

    let dark = sun::height(place.lat, place.lon, hour.time + HOUR / 2).0 < 0.0;
    let chance = hour.chance.unwrap_or(0.0).clamp(0.0, 1.0);
    let depth = if snowy { hour.snow } else { hour.water };
    {
        let mut blend = s.marks.blend.borrow_mut();
        blend.above = s.hour.is_some_and(|picked| picked.above);
        blend.aim(Card::new(Tide::of(hour, dark), chance, depth), moving);
    }
    s.marks.show_card();
    let card = s.marks.blend.borrow().draw(&s.marks.share, SIZE, moving);

    el().size(SIZE[0], SIZE[1])
        .child(card.absolute(0.0, 0.0))
        .child(col().size(SIZE[0], SIZE[1]).px(12.0).pt(8.0).gap(12.0).child(head).child(facts))
}

/// Barry's line about the next 24 hours, or a printed title for the page of a day.
fn title(s: &State, is_day: bool, room: [f32; 2]) -> El {
    let words = match (is_day, s.is_serious()) {
        (true, _) => print("Hour by hour", 19.0, 600.0, WHITE),
        (false, true) => print("The next 24 hours", 19.0, 600.0, WHITE),
        (false, false) => s.hand().remark(&s.desk.script.hours, room, 1.0, WHITE.into()),
    };
    el().absolute(24.0, 10.0).size(room[0], room[1]).items_end().child(words)
}

/// Places an element so its right edge is at `right`.
fn ends(child: El, right: f32, top: f32) -> El {
    row().absolute(right - 80.0, top).w(80.0).justify_end().child(child)
}

fn sun_icon(ink: Rgb) -> El {
    let ink = ink.into();
    let shape = Shape::new()
        .fill_svg("M4 10A4 4 0 0 1 12 10Z", ink)
        .stroke_svg("M0.5 10.5H15.5M8 0.5V3M1.5 3.500L3 5M14.5 3.500L13 5", 1.5, LineCap::Round, ink)
        .view_box(16.0, 12.0);
    canvas(shape).size(16.0, 12.0)
}

/// A flowing curve along hourly values, given and returned as `[y, value]`, with `row` from one hour
/// to the next. It rounds off the small steps between hours, so it can pass a fraction of a degree
/// beside one.
pub fn flow(points: &[[f32; 2]], row: f32) -> Vec<[f32; 2]> {
    // How far down the page an hour has its say, in points.
    let reach = 1.5 * row;
    const STEP: f32 = 4.0;
    let (first, last) = (points[0][0], points[points.len() - 1][0]);
    let steps = ((last - first) / STEP).ceil();
    (0..=steps as usize)
        .map(|k| {
            let y = first + (last - first) * k as f32 / steps;
            // A straight line fitted to the hours nearby, the nearest counting most.
            let [mut w, mut wd, mut wdd, mut wv, mut wdv] = [0.0_f32; 5];
            for &[at, value] in points {
                let d = at - y;
                let weight = (-0.5 * (d / reach).powi(2)).exp();
                w += weight;
                wd += weight * d;
                wdd += weight * d * d;
                wv += weight * value;
                wdv += weight * d * value;
            }
            [y, (wdd * wv - wd * wdv) / (wdd * w - wd * wd)]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_make_room_for_the_sun() {
        let rows = Rows { top: 100.0, count: 24, suns: vec![(5.4, 0, false)] };
        assert_eq!(rows.y(3.0), 100.0 + 3.0 * ROW);
        assert_eq!(rows.y(6.0), 100.0 + 6.0 * ROW + SUN_ROW);
        assert!((0..240).all(|k| rows.y(k as f32 / 10.0) < rows.y((k + 1) as f32 / 10.0)));
    }

    #[test]
    fn curve_stays_close_to_the_hours() {
        let hours: Vec<[f32; 2]> =
            (0..24).map(|i| [i as f32 * ROW, 24.0 + 6.0 * (i as f32 / 24.0 * std::f32::consts::TAU).cos()]).collect();
        let curve = flow(&hours, ROW);
        for [y, value] in hours {
            let near = curve.iter().min_by(|a, b| (a[0] - y).abs().total_cmp(&(b[0] - y).abs())).unwrap();
            assert!((near[1] - value).abs() < 0.7, "{} for {value}", near[1]);
        }
    }
}

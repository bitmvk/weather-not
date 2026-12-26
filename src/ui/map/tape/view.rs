use super::{POINTS_FOR_AN_HOUR, points_down_the_tape};
use crate::map::{METRES_PER_SECOND_OF_A_HURRICANE_IN_EVERY_OCEAN, Storm};
use crate::place::Zone;
use crate::ui::app::State;
use crate::ui::map::day_in_short;
use crate::ui::palette::rgb;
use crate::ui::parts::{FeltPress, Icon};
use crate::ui::theme::{AS_DESIGNED, Surface, Theme};
use crate::units::UnixSeconds;
use crate::weather::{HOUR, MINUTE};
use rune::{Drag, El, LineCap, Shape, Tx, canvas, el, row};

pub const WIDTH: f32 = 50.0;
pub const WIDTH_OF_STORM_WINDS: f32 = 54.0;
pub const HEIGHT_OF_PLAY: f32 = 48.0;
const ROUNDNESS: f32 = 18.0;
const FROM_THE_NEEDLE_TO_THE_LABEL: f32 = 13.0;

struct Face<'a> {
    s: &'a State,
    t: Theme,
    zone: Option<Zone>,
    height: f32,
    first: UnixSeconds,
    last: UnixSeconds,
    from: UnixSeconds,
    to: UnixSeconds,
    latest: UnixSeconds,
}

pub fn view(s: &State, t: &Theme, height: f32) -> El {
    let map = &s.map;
    map.roll_tape_to_its_time(s.now);
    let times = map.times();
    let [first, last] = times.first_and_last(s.now);
    let head = map.head(s.now);
    let hours_that_may_roll_in_before_the_page_is_built_again = 8;
    let hours = (height * 0.5 / POINTS_FOR_AN_HOUR) as i64 + hours_that_may_roll_in_before_the_page_is_built_again;
    let face = Face {
        s,
        t: t.with_letters_up_to(AS_DESIGNED),
        zone: s.place().map(|place| place.zone()),
        height,
        first,
        last,
        from: (head - hours * HOUR).max(first),
        to: (head + hours * HOUR).min(last),
        latest: times.closest_to_now(s.now),
    };
    let t = &face.t;
    let Surface { ground, .. } = t.surface_over_the_map();
    let foot = el().absolute(0.0, height).size(WIDTH, HEIGHT_OF_PLAY);
    let foot = t.painted(foot, "foot of the clock", Surface::filled(t.tint(0.16)));
    let paper = face.all().clip_rounded(t.corner(ROUNDNESS));
    let paper = t.painted(paper, "clock", Surface { ground, edge: None }).child(foot);
    el().key("clock").size(WIDTH, height + HEIGHT_OF_PLAY).child(paper).child(face.times()).child(face.play_button())
}

impl Face<'_> {
    fn y(&self, time: UnixSeconds) -> f32 {
        points_down_the_tape(self.first, time)
    }

    fn clock(&self, time: UnixSeconds) -> String {
        self.zone.as_ref().map_or(String::new(), |zone| self.s.units().clock(zone.hour(time)))
    }

    fn rolling(&self, width: f32) -> El {
        let length = self.y(self.last).max(1.0);
        el().absolute(0.0, self.height / 2.0).size(width, length).live_offset(&self.s.map.tape.shift)
    }

    fn drawing(&self, shape: Shape, width: f32) -> El {
        canvas(shape).absolute(0.0, 0.0).size(width, self.y(self.last).max(1.0))
    }

    fn all(&self) -> El {
        el().absolute(0.0, 0.0).size(WIDTH, self.height + HEIGHT_OF_PLAY)
    }

    fn edge_over_the_tape_as_what_is_ahead_would_shine_through_its_corners(&self) -> El {
        let t = &self.t;
        let Surface { edge, .. } = t.surface_over_the_map();
        t.painted(self.all().radius(t.corner(ROUNDNESS)), "clock", Surface { ground: None, edge })
    }

    fn times(&self) -> El {
        let says = self.time_in_words();
        let beside = self.t.most_it_reaches_in(Surface { edge: None, ..self.t.surface_over_the_map() });
        let tape = el().absolute(-beside, 0.0).size(WIDTH, self.height).child(self.tape());
        let window = el().absolute(beside, 0.0).size(WIDTH - 2.0 * beside, self.height).clip_rounded(0.0).child(tape);
        let needle = el().pin(None, Some(self.height / 2.0 - 1.5), Some(0.0), None).size(16.0, 3.0);
        el().key("times")
            .absolute(0.0, 0.0)
            .size(WIDTH, self.height)
            .role("slider")
            .label(format!("Time: {says}"))
            .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.slide_time(drag, tx))
            .child(window)
            .children(self.s.map.storm_on_card().map(|storm| self.winds(storm)))
            .child(needle.fill(self.paper_of_the_label()))
            .child(self.edge_over_the_tape_as_what_is_ahead_would_shine_through_its_corners())
            .child(self.label(&says))
    }

    fn tape(&self) -> El {
        let (marks, names) = self.hours();
        let (dawn, end) = (self.y(self.latest.max(self.from)), self.y(self.to));
        let ahead = el().absolute(0.0, dawn).size(WIDTH, end - dawn).fill(self.t.tint(0.09));
        self.rolling(WIDTH)
            .key("tape")
            .children((end > dawn).then_some(ahead))
            .child(self.drawing(marks, WIDTH))
            .children(names)
    }

    fn hours(&self) -> (Shape, Vec<El>) {
        let (mut marks, mut names) = (Shape::new(), Vec::new());
        let t = &self.t;
        let hour_of_the_day = |time| self.zone.as_ref().map_or(0, |zone| zone.hour(time).round() as i64 % 24);
        let midnight = self.zone.as_ref().map_or(self.from, |zone| zone.midnight(self.from));
        let hours = (midnight..=self.to).step_by(HOUR as usize).filter(|&time| time >= self.from);
        for time in hours {
            let y = self.y(time);
            let (length, strength, name) = match hour_of_the_day(time) {
                0 => (WIDTH, 0.45, self.name_of_the_day(time)),
                hour if hour % 3 == 0 => {
                    let name = t.print(self.clock(time), 10.0, 500.0, t.soft_ink(0.75));
                    (9.0, 0.7, Some(name.absolute(6.0, y - 6.5)))
                }
                _ => (5.0, 0.4, None),
            };
            marks = marks.line([WIDTH - length, y], [WIDTH, y], 1.2, LineCap::Butt, t.soft_ink(strength));
            let would_run_into_the_word_for_now = (-13.0..22.0).contains(&(y - self.y(self.latest)));
            names.extend(name.filter(|_| !would_run_into_the_word_for_now));
        }
        if (self.from..=self.to).contains(&self.latest) {
            let y = self.y(self.latest);
            marks = marks.line([0.0, y], [WIDTH, y], 2.0, LineCap::Butt, t.ink.into());
            let would_show_below_the_label = (y - self.y(self.s.map.head(self.s.now))).abs() <= 24.0;
            let now = || t.title("Now", 11.0, 800.0, t.ink).absolute(6.0, y + 2.0);
            names.extend((!would_show_below_the_label).then(now));
        }
        (marks, names)
    }

    fn name_of_the_day(&self, midnight: UnixSeconds) -> Option<El> {
        let zone = self.zone.as_ref()?;
        let name = format!("{} {}", day_in_short(zone, midnight), zone.day_of_the_month(midnight));
        Some(self.t.title(name, 11.0, 800.0, self.t.ink).absolute(6.0, self.y(midnight) + 2.0))
    }

    fn time_on_the_label(&self) -> UnixSeconds {
        let map = &self.s.map;
        let time = map.time_shown(self.s.now);
        if !map.tape.is_playing() {
            return time;
        }
        let step = if time > self.latest { 30 * MINUTE } else { 10 * MINUTE };
        time.div_euclid(step) * step
    }

    fn time_in_words(&self) -> String {
        let (map, now) = (&self.s.map, self.s.now);
        let is_known_to_the_minute = map.times().last_seen.is_some();
        if map.time_shown(now) == self.latest && !is_known_to_the_minute {
            return "Now".into();
        }
        let time = self.time_on_the_label();
        match &self.zone {
            Some(zone) if zone.midnight(time) != zone.midnight(now) => {
                format!("{} {}", day_in_short(zone, time), self.clock(time))
            }
            _ => self.clock(time),
        }
    }

    fn paper_of_the_label(&self) -> rune::Color {
        let (map, t) = (&self.s.map, &self.t);
        let is_ready = map.tape.is_playing() || map.is_picture_of_the_time_shown(self.s.map_choice());
        if is_ready { t.picked.into() } else { t.panel_over_the_map.mix(t.picked, 0.55).into() }
    }

    fn label(&self, says: &str) -> El {
        let t = &self.t;
        let storm = self.s.map.storm_on_card();
        let wind = storm
            .and_then(|storm| storm.at(self.time_on_the_label()))
            .map(|fix| t.title(self.s.units().wind(fix.kmh()), 13.0, 850.0, t.ink_on_picked_over_the_map()));
        let label = row()
            .key("time")
            .pin(None, Some(self.height / 2.0 - 12.0), Some(FROM_THE_NEEDLE_TO_THE_LABEL), None)
            .h(24.0)
            .px(9.0)
            .items_center()
            .radius(t.corner(12.0))
            .shadow(2.0, 8.0, rgb(0).alpha(0.3));
        let label = t
            .painted(label, "time", Surface::filled(self.paper_of_the_label()))
            .child(t.print(says, 13.0, 750.0, t.ink_on_picked_over_the_map()))
            .children(wind);
        let reaches_over_the_winds = storm.is_some();
        if !reaches_over_the_winds {
            return label;
        }
        label.w(WIDTH_OF_STORM_WINDS + WIDTH - FROM_THE_NEEDLE_TO_THE_LABEL).justify_between()
    }

    fn winds(&self, storm: &Storm) -> El {
        let t = &self.t;
        let (mut bars, mut numbers) = (Shape::new(), Vec::new());
        let strongest = storm
            .fixes()
            .map(|fix| fix.metres_per_second)
            .fold(METRES_PER_SECOND_OF_A_HURRICANE_IN_EVERY_OCEAN, f32::max);
        let seen = storm.seen.iter().map(|fix| (fix, 0.95));
        let expected = storm.expected.iter().map(|fix| (fix, 0.45));
        for (fix, strength) in seen.chain(expected).filter(|(fix, _)| (self.from..=self.to).contains(&fix.time)) {
            let (y, length) = (self.y(fix.time), 24.0 * fix.metres_per_second / strongest);
            bars = bars.rounded_rect([7.0, y - 3.0, length, 6.0], 2.0, t.soft_ink(strength));
            let number = t.print(self.s.units().wind(fix.kmh()), 10.5, 650.0, t.ink);
            numbers.push(number.absolute(10.0 + length, y - 7.0));
        }
        let drawing = self.drawing(bars, WIDTH_OF_STORM_WINDS);
        let winds = el()
            .key("winds")
            .absolute(-WIDTH_OF_STORM_WINDS - 3.0, 0.0)
            .size(WIDTH_OF_STORM_WINDS, self.height)
            .clip_rounded(t.corner_of_a_panel);
        t.painted(winds, "winds", t.surface_over_the_map())
            .child(self.rolling(WIDTH_OF_STORM_WINDS).child(drawing).children(numbers))
    }

    fn play_button(&self) -> El {
        let is_playing = self.s.map.tape.is_playing();
        let (icon, name) = if is_playing { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
        el().key("play")
            .absolute(0.0, self.height)
            .size(WIDTH, HEIGHT_OF_PLAY)
            .center()
            .role("button")
            .label(name)
            .press_scale(0.9)
            .tap(|s, tx| s.toggle_play(tx))
            .child(icon.draw(20.0, self.t.ink))
    }
}

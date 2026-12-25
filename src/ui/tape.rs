//! The time on the map: a tape with every hour from a week ago to the end of the forecast, which
//! runs up and down under a head that stays where it is. At its foot is the button that runs it.

use super::app::State;
use super::map::Map;
use super::palette::rgb;
use super::parts::{FeltPress, Icon};
use crate::weather::HOUR;
use rune::{Drag, El, Haptic, LineCap, Live, Phase, Shape, Tx, canvas, el, row};

pub const WIDE: f32 = 50.0;
/// The winds of a storm, which stand beside it.
pub const WINDS: f32 = 54.0;
/// The button to play, at its foot.
pub const FOOT: f32 = 48.0;
/// Points for an hour.
pub const LONG: f32 = 12.0;
/// How fast the tape comes to rest after a flick, and on the way to a time someone chose.
const DRAG: f64 = 4.2;
const PULL: f64 = 10.0;

/// On the way to a time by itself.
struct Glide {
    to: i64,
    /// Seconds of weather still to go.
    left: f64,
    rate: f64,
    clock: f64,
}

pub struct Tape {
    shift: Live<[f32; 2]>,
    /// The time that was under the head when a finger took the tape.
    held: Option<i64>,
    glide: Option<Glide>,
}

impl Default for Tape {
    fn default() -> Tape {
        Tape { shift: Live::new([0.0; 2]), held: None, glide: None }
    }
}

impl Tape {
    pub fn is_moving(&self) -> bool {
        self.glide.is_some()
    }

    /// Where it will come to rest, if it is not there yet.
    pub fn goal(&self) -> Option<i64> {
        self.glide.as_ref().map(|glide| glide.to)
    }

    pub fn stop(&mut self) {
        (self.held, self.glide) = (None, None);
    }
}

impl Map {
    /// The time under the head.
    pub fn head(&self, now: i64) -> i64 {
        let [first, last] = self.index.reach(self.kind, now);
        self.time.map_or_else(|| self.index.latest(self.kind, now), |time| time.clamp(first, last))
    }

    /// How far down the tape a time is.
    fn depth(&self, now: i64, time: i64) -> f32 {
        (time - self.index.reach(self.kind, now)[0]) as f32 / HOUR as f32 * LONG
    }

    /// Puts the tape where the time says.
    fn roll(&self, now: i64) {
        self.tape.shift.snap([0.0, -self.depth(now, self.head(now))]);
    }

    /// Lets the tape run on to the stop nearest to a time.
    pub fn glide(&mut self, time: i64, rate: f64, now: i64, clock: f64) {
        let to = self.index.stop(self.kind, time);
        self.tape = Tape {
            glide: Some(Glide { to, left: (to - self.head(now)) as f64, rate, clock }),
            held: None,
            shift: self.tape.shift.clone(),
        };
    }

    /// Moves the tape on for a frame, if it is moving.
    pub fn run_tape(&mut self, now: i64, clock: f64) {
        let Some(glide) = &mut self.tape.glide else { return };
        glide.left *= (-glide.rate * (clock - glide.clock).clamp(0.0, 0.05)).exp();
        glide.clock = clock;
        self.time = Some(glide.to - glide.left as i64);
        // A tenth of a point.
        if glide.left.abs() < 30.0 {
            self.time = Some(glide.to).filter(|&time| time != self.index.latest(self.kind, now));
            self.tape.glide = None;
        }
        self.roll(now);
    }
}

impl State {
    /// A finger on the tape.
    fn slide_time(&mut self, drag: &Drag, tx: &mut Tx) {
        let (map, now) = (&mut self.map, self.now);
        let was = map.key(now);
        let seconds = |points: f32| (points / LONG * HOUR as f32) as i64;
        match drag.phase {
            Phase::Down => {
                let is_playing = map.playing.take().is_some();
                map.tape.stop();
                map.tape.held = Some(map.head(now));
                if !is_playing {
                    return tx.live_only();
                }
            }
            Phase::Move => {
                let Some(held) = map.tape.held else { return tx.live_only() };
                let [first, last] = map.index.reach(map.kind, now);
                map.time = Some((held - seconds(drag.dy)).clamp(first, last));
                map.roll(now);
            }
            Phase::Up => {
                let head = map.head(now);
                let is_tap = drag.dy.abs() < 8.0 && !drag.cancelled();
                let speed = drag.velocity()[1];
                if is_tap {
                    map.glide(head + seconds(drag.y - drag.h / 2.0), PULL, now, tx.clock());
                } else if speed.abs() > 60.0 {
                    map.glide(head - seconds(speed / DRAG as f32), DRAG, now, tx.clock());
                } else {
                    map.glide(head, PULL, now, tx.clock());
                }
                map.failed = None;
                tx.wake_at(tx.clock());
            }
        }
        self.turned(was.1, tx);
        let is_new = self.map.key(now) != was || drag.phase != Phase::Move;
        self.tend_map();
        if is_new {
            tx.retained_only(self.map.region.token());
        } else {
            tx.live_only();
        }
    }

    /// Lets every hour that passes under the head be felt, unless a flick rushes through days.
    pub fn turned(&self, was: i64, tx: &mut Tx) {
        let is_rushing = self.map.tape.glide.as_ref().is_some_and(|glide| glide.left.abs() > 6.0 * HOUR as f64);
        if !is_rushing && self.map.key(self.now).1.div_euclid(HOUR) != was.div_euclid(HOUR) {
            tx.haptic(Haptic::Selection);
        }
    }
}

/// The part of the tape around the head, and the head, with the button to play below.
pub fn view(s: &State, height: f32) -> El {
    let t = s.theme();
    let map = &s.map;
    let zone = s.place().map(|place| place.zone());
    let clock = |time: i64| zone.as_ref().map_or(String::new(), |zone| s.units().clock(zone.hour(time)));
    let day = |time: i64| zone.as_ref().map_or("", |zone| &zone.weekday(time)[..3]);
    let y = |time: i64| map.depth(s.now, time);
    let [first, last] = map.index.reach(map.kind, s.now);
    let latest = map.index.latest(map.kind, s.now);
    let head = map.head(s.now);
    map.roll(s.now);

    // What comes on screen before the page is built again has to be there too.
    let room = (height * 0.5 / LONG) as i64 * HOUR + 8 * HOUR;
    let [from, to] = [(head - room).max(first), (head + room).min(last)];
    let mut marks = Shape::new();
    let mut names = Vec::new();
    let mut time = zone.as_ref().map_or(from, |zone| zone.midnight(from));
    while time <= to {
        let hour = zone.as_ref().map_or(0, |zone| zone.hour(time).round() as i64 % 24);
        if time >= from {
            let at = y(time);
            // The word for now is right under its line.
            let is_near_now = (-13.0..22.0).contains(&(at - y(latest)));
            let (long, strength) = match hour {
                0 => (WIDE, 0.45),
                h if h % 3 == 0 => (9.0, 0.7),
                _ => (5.0, 0.4),
            };
            marks = marks.line([WIDE - long, at], [WIDE, at], 1.2, LineCap::Butt, t.soft_ink(strength));
            let name = match hour {
                0 => zone.as_ref().map(|zone| {
                    let date = zone.date(time);
                    let number = date.split(' ').next().unwrap_or_default();
                    t.print(format!("{} {number}", day(time)), 11.0, 800.0, t.ink).absolute(6.0, at + 2.0)
                }),
                h if h % 3 == 0 => Some(t.print(clock(time), 10.0, 500.0, t.soft_ink(0.75)).absolute(6.0, at - 6.5)),
                _ => None,
            };
            names.extend(name.filter(|_| !is_near_now));
        }
        time += HOUR;
    }
    if (from..=to).contains(&latest) {
        let at = y(latest);
        marks = marks.line([0.0, at], [WIDE, at], 2.0, LineCap::Butt, t.ink.into());
        // Unless it is right under the head, and would show below it.
        let name = (at - y(head)).abs() > 24.0;
        names.extend(name.then(|| t.print("Now", 11.0, 800.0, t.ink).absolute(6.0, at + 2.0)));
    }
    // What is still to come lies on lighter ground.
    let (dawn, end) = (y(latest.max(from)), y(to));
    let ahead = (end > dawn).then(|| el().absolute(0.0, dawn).size(WIDE, end - dawn).fill(t.tint(0.09)));
    let tape = el()
        .key("tape")
        .absolute(0.0, height / 2.0)
        .size(WIDE, y(last).max(1.0))
        .live_offset(&map.tape.shift)
        .children(ahead)
        .child(canvas(marks).absolute(0.0, 0.0).size(WIDE, y(last).max(1.0)))
        .children(names);

    let (_, picked) = map.key(s.now);
    let storm = map.picked();
    let is_playing = map.playing.is_some();
    // While it plays, the time goes in whole steps, as a clock does.
    let round = if picked > latest { HOUR / 2 } else { 600 };
    let shown = if is_playing { picked.div_euclid(round) * round } else { picked };
    let says = match zone.as_ref() {
        _ if picked == latest && map.index.last_seen(map.kind).is_none() => "Now".into(),
        Some(zone) if zone.midnight(shown) != zone.midnight(s.now) => format!("{} {}", day(shown), clock(shown)),
        _ => clock(shown),
    };
    // Not white yet while the picture is still of another time.
    let paper = if is_playing || map.is_current(s.now) { t.picked } else { t.panel_over_the_map.mix(t.picked, 0.55) };
    let label = row()
        .key("time")
        .pin(None, Some(height / 2.0 - 12.0), Some(13.0), None)
        .h(24.0)
        .px(9.0)
        .items_center()
        .radius(t.corner(12.0))
        .fill(paper.into())
        .shadow(2.0, 8.0, rgb(0).alpha(0.3))
        .child(t.print(&says, 13.0, 750.0, t.panel_over_the_map))
        .children(
            storm
                .and_then(|storm| storm.at(shown))
                .map(|fix| t.print(s.units().wind(fix.wind * 3.6), 13.0, 850.0, t.panel_over_the_map)),
        );
    let label = if storm.is_some() { label.w(WINDS + WIDE - 13.0).justify_between() } else { label };
    let needle = el().pin(None, Some(height / 2.0 - 1.5), Some(0.0), None).size(16.0, 3.0).fill(paper.into());
    let winds = storm.map(|storm| {
        // Six hours of the tape for each, solid where it was measured.
        let strongest = storm.fixes().map(|fix| fix.wind).fold(33.0, f32::max);
        let mut bars = Shape::new();
        let mut names = Vec::new();
        for fix in storm.fixes().filter(|fix| (from..=to).contains(&fix.time)) {
            let (at, long) = (y(fix.time), 24.0 * fix.wind / strongest);
            let is_seen = storm.seen.last().is_some_and(|last| fix.time <= last.time);
            bars = bars.rounded_rect([7.0, at - 3.0, long, 6.0], 2.0, t.soft_ink(if is_seen { 0.95 } else { 0.45 }));
            names.push(t.print(s.units().wind(fix.wind * 3.6), 10.5, 650.0, t.ink).absolute(10.0 + long, at - 7.0));
        }
        let winds = el()
            .absolute(0.0, height / 2.0)
            .size(WINDS, y(last).max(1.0))
            .live_offset(&map.tape.shift)
            .child(canvas(bars).absolute(0.0, 0.0).size(WINDS, y(last).max(1.0)))
            .children(names);
        el().key("winds")
            .absolute(-WINDS - 3.0, 0.0)
            .size(WINDS, height)
            .clip_rounded(t.corner(14.0))
            .fill(t.panel_over_the_map.into())
            .border(1.0, t.panel_edge())
            .child(winds)
    });
    let times = el()
        .key("times")
        .absolute(0.0, 0.0)
        .size(WIDE, height)
        .role("slider")
        .label(format!("Time: {says}"))
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| s.slide_time(drag, tx))
        .child(el().absolute(0.0, 0.0).size(WIDE, height).clip_rounded(0.0).child(tape))
        .children(winds)
        .child(needle)
        .child(label);
    let (icon, name) = if is_playing { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
    let play = el()
        .key("play")
        .absolute(0.0, height)
        .size(WIDE, FOOT)
        .center()
        .role("button")
        .label(name)
        .press_scale(0.9)
        .tap(|s, tx| s.toggle_play(tx))
        .child(icon.draw(20.0, t.ink));
    let all = || el().absolute(0.0, 0.0).size(WIDE, height + FOOT);
    let foot = el().absolute(0.0, height).size(WIDE, FOOT).fill(t.tint(0.16));
    // What comes and goes over it must not make it another one.
    el().key("clock")
        .size(WIDE, height + FOOT)
        // Two fills, as what is ahead would shine through at the corners.
        .child(all().clip_rounded(t.corner(18.0)).fill(t.panel_over_the_map.into()).child(foot))
        .child(times)
        .child(all().radius(t.corner(18.0)).border(1.0, t.panel_edge()))
        .child(play)
}

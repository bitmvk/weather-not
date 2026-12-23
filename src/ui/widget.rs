//! The forecast on the home screen: Barry's line, the temperature and the hours ahead.
//!
//! Android shows a picture there, not a running app. So this draws one, and lists the parts of it
//! that can be tapped. `crate::home_screen` hands both to Android.

use super::FONTS;
use super::desk::{self, Desk};
use super::forecast::{SIDE, in_rows};
use super::hand::{Hand, PRINT};
use super::offscreen::Painter;
use super::palette::Rgb;
use super::parts::{family, print, style};
use super::sky::Look;
use crate::barry::{Briefing, Level, Scene, lines};
use crate::place::Place;
use crate::store::{self, Settings};
use crate::weather::{Alert, Forecast, STALE};
use rune::tok::TextStyle;
use rune::{Cx, El, Env, Runtime, col, el, text};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// Remembers Barry's line from one drawing to the next.
const FILE: &str = "widget.json";
/// Hours between two columns.
const STEP: usize = 3;
/// The least room a column takes, in points.
const COLUMN: f32 = 46.0;
/// Space around the edges.
const EDGE: f32 = 16.0;
/// Room for the temperature and the name of the place.
const NOW: f32 = 104.0;
const ROUND: f32 = 26.0;
/// Room over Barry's line, as most of his hands climb to the right.
const CLIMB: f32 = 14.0;
/// What is lower than this has no room for the name of the place or the chance of rain.
const LOW: f32 = 155.0;

/// What a tap does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    /// Opens the app as it was.
    Open,
    /// Opens the app at the hour that starts then.
    Hour(i64),
    /// Opens the official warnings.
    Alerts,
    /// Has Barry write something else, right there.
    Rewrite,
}

impl Tap {
    /// As a link. The ones that open the app reach it as this.
    pub fn link(self) -> String {
        match self {
            Tap::Open => "weathernot://open".into(),
            Tap::Hour(time) => format!("weathernot://hour/{time}"),
            Tap::Alerts => "weathernot://alerts".into(),
            Tap::Rewrite => "weathernot://rewrite".into(),
        }
    }

    pub fn read(link: &str) -> Option<Tap> {
        match link.strip_prefix("weathernot://")? {
            "open" => Some(Tap::Open),
            "alerts" => Some(Tap::Alerts),
            "rewrite" => Some(Tap::Rewrite),
            other => other.strip_prefix("hour/")?.parse().ok().map(Tap::Hour),
        }
    }
}

/// A part that can be tapped.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Zone {
    /// How far it is from the left, top, right and bottom edge, in pixels.
    pub inset: [i32; 4],
    /// For screen readers.
    pub label: String,
    /// What to open in the app. Without it, Barry writes something else.
    pub link: Option<String>,
}

/// One drawing. The last zones are on top.
pub struct Picture {
    pub pixels: Vec<u8>,
    pub zones: Vec<Zone>,
}

/// What Barry wrote for the home screen, and how rude he was then.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    desk: Desk,
    level: Option<Level>,
}

/// Everything that is on the widget.
pub struct Widget {
    settings: Settings,
    now: i64,
    forecast: Option<Forecast>,
    desk: Desk,
}

impl Widget {
    /// Reads what the app saved. `rewrite` has Barry write something else; he also does when the
    /// weather or his level has changed.
    pub fn load(rewrite: bool) -> Widget {
        let settings = Settings::load();
        let now = jiff::Timestamp::now().as_second();
        let place = settings.place().filter(|_| settings.onboarded);
        let forecast = place.and_then(|place| store::load_forecast(place, settings.source, now));
        let Saved { desk, level: wrote_at } = store::read(FILE).unwrap_or_default();
        let mut widget = Widget { settings, now, forecast, desk };
        let level = widget.level();
        if widget.brief() || rewrite || wrote_at != Some(level) {
            widget.desk.write(level, None);
            store::write(FILE, &Saved { desk: widget.desk.clone(), level: Some(level) });
        }
        widget
    }

    /// Tells Barry about the forecast. True when that is news to him.
    fn brief(&mut self) -> bool {
        let known = self.place().zip(self.forecast.as_ref());
        let fresh = known.map(|(place, f)| Briefing::new(f, place, self.settings.units, self.now));
        let is_news = fresh != self.desk.briefing;
        self.desk.briefing = fresh;
        is_news
    }

    fn level(&self) -> Level {
        self.settings.widget_level.unwrap_or(self.settings.level)
    }

    /// Nothing before the first questions have been answered.
    fn place(&self) -> Option<&Place> {
        self.settings.place().filter(|_| self.settings.onboarded)
    }

    fn warning(&self) -> Option<&Alert> {
        self.forecast.as_ref()?.alerts.iter().find(|alert| alert.severe)
    }

    /// Whether there should be a newer forecast by now.
    pub fn is_due(&self) -> bool {
        self.place().is_some() && self.forecast.as_ref().is_none_or(|f| f.is_due(self.now, STALE))
    }

    /// Downloads the forecast if it is due. Blocks. When it fails, the old one stays.
    pub fn fetch(&self) {
        if let Some(place) = self.place().filter(|_| self.is_due())
            && let Ok(forecast) = self.settings.source.fetch(place, &self.settings.open_meteo_server)
        {
            store::save_forecast(place, &forecast);
        }
    }

    /// Draws it once for each size, given in pixels. A point is `scale` pixels.
    pub fn draw(self, sizes: &[[u32; 2]], scale: f32) -> Result<Vec<Picture>, String> {
        let mut painter = Painter::new()?;
        let widget = Rc::new(self);
        let draw = |&size: &[u32; 2]| {
            let mut runtime = widget.lay_out(size, scale, |runtime| painter.attach(runtime));
            Picture { zones: zones(&runtime, size, scale), pixels: painter.paint(&mut runtime, size) }
        };
        Ok(sizes.iter().map(draw).collect())
    }

    /// `prepare` gets the runtime before its first frame.
    fn lay_out(
        self: &Rc<Self>,
        size: [u32; 2],
        scale: f32,
        prepare: impl FnOnce(&mut Runtime<Rc<Widget>>),
    ) -> Runtime<Rc<Widget>> {
        let [width, height] = size.map(|pixels| pixels as f32 / scale);
        let mut runtime = Runtime::new(self.clone(), view, (width, height), Env::new(true, scale));
        for font in FONTS {
            runtime.add_static_font(font);
        }
        runtime.set_font_families(family::PRINT, "ui-monospace");
        // The home screen shows around the round corners.
        runtime.set_transparent(true);
        prepare(&mut runtime);
        // Until the pen has come to rest.
        for _ in 0..240 {
            runtime.frame(1.0 / 60.0);
        }
        runtime
    }
}

/// The parts that can be tapped, by the links that `on_tap` gave them.
fn zones(runtime: &Runtime<Rc<Widget>>, [width, height]: [u32; 2], scale: f32) -> Vec<Zone> {
    let zone = |e: rune::ElementInfo| {
        let tap = Tap::read(e.key.as_deref()?)?;
        let [left, top, w, h] = e.rect.map(|v| (v * scale).round() as i32);
        let inset = [left, top, width as i32 - left - w, height as i32 - top - h].map(|v| v.max(0));
        let link = (tap != Tap::Rewrite).then(|| tap.link());
        Some(Zone { inset, label: e.label.unwrap_or_default(), link })
    };
    runtime.elements().into_iter().filter_map(zone).collect()
}

/// Marks a part as one that can be tapped.
fn on_tap(part: El, tap: Tap, label: String) -> El {
    part.key(tap.link()).label(label)
}

fn view(widget: &Rc<Widget>, cx: &mut Cx<Rc<Widget>>) -> El {
    let (width, height) = cx.window_size();
    let page = |look: &Look| el().size(width, height).clip_rounded(ROUND).child(look.draw(false));
    let desk = &widget.desk;
    let units = widget.settings.units;
    let (Some(place), Some(forecast)) = (widget.place(), &widget.forecast) else {
        let look = Look::sample(Scene::Night);
        let ink = look.ink().into();
        let room = [width, height - 2.0 * CLIMB];
        let words = if widget.place().is_some() {
            hand_of(widget).headline(&desk.script.head, "", room, ink, desk.writing)
        } else {
            PRINT.headline(&["Tap to pick".into(), "a place".into()], "", room, ink, 0)
        };
        return on_tap(page(&look), Tap::Open, "weather not".into()).child(words.absolute(0.0, CLIMB));
    };

    let (now, look) = Look::over(place, forecast, widget.now);
    let ink: Rgb = look.ink();
    let temp = units.temp(now.temp);
    let page = on_tap(page(&look), Tap::Open, format!("weather not. {}, {temp}", place.name));

    let ahead = &forecast.hours[forecast.next_day(widget.now)];
    let count = (((width - 2.0 * EDGE) / COLUMN) as usize).clamp(1, ahead.len().div_ceil(STEP));
    let shown: Vec<_> = ahead.iter().step_by(STEP).take(count).collect();
    let chance = |chance: Option<f32>| chance.filter(|&c| c >= 0.05).map(|c| format!("{:.0}%", c * 100.0));
    let is_low = height < LOW;
    let foot = if is_low { 10.0 } else { EDGE };
    // The lowest ones have small letters, which climb less.
    let climb = ((height - 98.0) / 3.0).clamp(4.0, CLIMB);
    // Only where it may rain at all does the chance get a line of its own.
    let is_wet = !is_low && shown.iter().any(|hour| chance(hour.chance).is_some());
    let tall = if is_wet { 56.0 } else { 41.0 };
    let zone = place.zone();
    let wide = (width - 2.0 * EDGE) / count as f32;
    let hours = shown.iter().enumerate().map(|(i, hour)| {
        let name = if i == 0 { "Now".to_owned() } else { units.clock(zone.hour(hour.time)) };
        let temp = units.temp(if i == 0 { now.temp } else { hour.temp });
        let rain = chance(hour.chance);
        let label = match &rain {
            Some(rain) => format!("{name}, {temp}, {rain} chance of rain"),
            None => format!("{name}, {temp}"),
        };
        let mut column = col()
            .items_center()
            .absolute(wide * i as f32, 0.0)
            .size(wide, tall + foot)
            .child(print(name, 12.0, 400.0, ink.alpha(0.85)))
            .child(print(temp, 17.0, 700.0, ink));
        if is_wet {
            column = column.child(print(rain.unwrap_or_default(), 11.5, 600.0, ink.alpha(0.85)));
        }
        on_tap(column, Tap::Hour(hour.time), label)
    });
    let hours = el().absolute(EDGE, height - foot - tall).size(width - 2.0 * EDGE, tall + foot).children(hours);

    let size = if is_low { 34.0 } else { 44.0 };
    // A hyphen here: the minus sign leaves a hole at this size.
    let temp = text(temp.replace('−', "-")).font(TextStyle { line_height: size, ..style(family::PRINT, size, 600.0) });
    let name = print(&place.name, 13.0, 400.0, ink.alpha(0.85)).max_w(NOW).truncate();
    let reading = col()
        .absolute(width - EDGE - NOW, EDGE)
        .w(NOW)
        .items_end()
        .gap(3.0)
        .child(temp.color(ink.into()))
        .children((!is_low).then_some(name));

    // Barry gets the rest: his line, and his remark if there is room under it.
    let room = [width - EDGE - NOW, height - foot - tall - climb / 2.0];
    let remark = if room[1] >= 150.0 { 48.0 } else { 0.0 };
    let (hand, head, tail, tap) = match widget.warning() {
        // Print, not handwriting: this one matters.
        Some(alert) => (&PRINT, &in_rows(&alert.title), lines::SERIOUS, Tap::Alerts),
        None => (hand_of(widget), &desk.script.head, &*desk.script.tail, Tap::Rewrite),
    };
    let label = format!("{} {tail}", head.join(" "));
    let label = if tap == Tap::Rewrite { format!("{label} Tap for another line.") } else { label };
    let mut words = el().absolute(0.0, 0.0).size(room[0], room[1]).child(
        hand.headline(head, "", [room[0], room[1] - remark - climb], ink.into(), desk.writing).absolute(0.0, climb),
    );
    if remark > 0.0 {
        words =
            words.child(hand.remark(tail, [room[0] - SIDE, remark], 0.8, ink.into()).absolute(SIDE, room[1] - remark));
    }
    page.child(reading).child(on_tap(words, tap, label)).child(hours)
}

fn hand_of(widget: &Widget) -> &'static Hand {
    desk::hand(widget.desk.hand, widget.settings.always_print)
}

/// Made-up weather for looking at the widget without a phone. Debug builds only.
#[cfg(debug_assertions)]
pub fn sample(scene: &str) -> Option<Widget> {
    let mut state = super::app::State::new(None, Settings::default());
    let (_, set) = super::demo::SCENES.iter().find(|(name, _)| *name == scene)?;
    set(&mut state);
    let settings = Settings { onboarded: true, ..state.settings.clone() };
    Some(Widget { now: state.now, forecast: state.forecast().map(|f| (**f).clone()), desk: state.desk, settings })
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    /// Everything that can be tapped, at a scale of one.
    fn tapped(scene: &str, size: [u32; 2]) -> Vec<Zone> {
        zones(&Rc::new(sample(scene).unwrap()).lay_out(size, 1.0, |_| ()), size, 1.0)
    }

    #[test]
    fn links_say_what_they_do() {
        for tap in [Tap::Open, Tap::Hour(1_790_000_000), Tap::Alerts, Tap::Rewrite] {
            assert_eq!(Tap::read(&tap.link()), Some(tap));
        }
        for link in ["", "weathernot://", "weathernot://hour/", "weathernot://hour/soon", "https://hour/1"] {
            assert_eq!(Tap::read(link), None, "{link}");
        }
    }

    #[test]
    fn every_size_has_its_zones_side_by_side() {
        for (size, count) in [([250, 110], 4), ([360, 180], 7), ([411, 300], 8), ([800, 150], 8)] {
            let zones = tapped("rain", size);
            assert_eq!(zones[0].inset, [0; 4], "the app opens from anywhere else");
            assert_eq!(zones[0].link, Some(Tap::Open.link()));
            assert_eq!(zones[1].link, None, "his line is under the hours");
            let hours = &zones[2..];
            assert_eq!(hours.len(), count, "{size:?}");
            assert!(hours[0].label.starts_with("Now, 10°"), "{}", hours[0].label);
            for pair in hours.windows(2) {
                let end = size[0] as i32 - pair[0].inset[2];
                assert!((end - pair[1].inset[0]).abs() <= 1, "a gap or an overlap: {pair:?}");
                assert_eq!(pair[0].inset[3], 0, "reaches the bottom");
            }
            assert!(size[1] as i32 - zones[1].inset[3] <= hours[0].inset[1], "his line covers the hours");
        }
    }

    #[test]
    fn a_warning_is_not_rewritten() {
        let zones = tapped("warning", [360, 180]);
        assert_eq!(zones[1].link, Some(Tap::Alerts.link()));
        assert!(zones[1].label.starts_with("Winter Storm Warning"));
        assert_eq!(tapped("loading", [360, 180]).len(), 1);
    }

    #[test]
    fn barry_only_writes_again_when_there_is_news() {
        let mut widget = sample("rain").unwrap();
        assert!(!widget.brief(), "nothing has changed");
        widget.now += 6 * crate::weather::HOUR;
        assert!(widget.brief());
        assert!(!widget.brief());
        let desk: Desk = serde_json::from_str(&serde_json::to_string(&widget.desk).unwrap()).unwrap();
        assert_eq!((desk.briefing, desk.script), (widget.desk.briefing, widget.desk.script), "lost in the file");
    }
}

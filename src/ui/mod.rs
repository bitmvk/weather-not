//! Everything on screen.

pub mod app;
mod bar;
mod breeze;
mod camera;
#[cfg(debug_assertions)]
mod demo;
mod design;
mod desk;
mod face;
mod hand;
mod map;
mod map_foot;
mod map_key;
mod map_page;
mod night;
mod offscreen;
mod onboarding;
pub mod palette;
mod parts;
mod settings;
mod sky;
mod tape;
mod theme;
pub mod widget;
mod widget_page;

use crate::store::Settings;
use app::{Page, State};
use rune::{App, AppSpec, Cx, El, el};

const FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/Archivo.ttf"),
    include_bytes!("../../assets/fonts/Yellowtail.ttf"),
    include_bytes!("../../assets/fonts/NothingYouCouldDo.ttf"),
    include_bytes!("../../assets/fonts/JustMeAgainDownHere.ttf"),
    include_bytes!("../../assets/fonts/GloriaHallelujah.ttf"),
    include_bytes!("../../assets/fonts/ProtestRevolution.ttf"),
    include_bytes!("../../assets/fonts/Bedstead.otf"),
    include_bytes!("../../assets/fonts/BedsteadCondensed.otf"),
    include_bytes!("../../assets/fonts/BedsteadUltraCondensed.otf"),
];

pub fn start() {
    let mut spec = AppSpec::without_init("weather not", (360.0, 800.0), view);
    spec.fonts = FONTS;
    spec.families = (parts::family::PRINT, "ui-monospace");
    spec.setup = Some(|s: &mut State, _| s.refresh(false));
    spec.poll = Some(State::poll);
    spec.on_key = Some(State::on_key);
    #[cfg(debug_assertions)]
    {
        spec.scenes = demo::SCENES;
    }
    let app = App::new(spec);
    let handle = app.handle();
    app.init(move || State::new(Some(handle), Settings::load()))
        .on_visibility(State::on_visible)
        .on_network_change(State::on_network)
        .on_open_url(State::on_link)
        // The sky drifts; it does not need every frame a fast screen can show.
        .ambient_fps(40.0)
        .run();
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let root = el().w_full().h_full();
    if let Some(step) = s.step {
        return root.child(onboarding::view(s, cx, step));
    }
    // Only what is on top may be touched. A page's empty parts do not stop a finger, and scrolling
    // a page does not call off a press on something outside it, so without this a swipe presses
    // whatever is hidden underneath.
    let under = |layer: El, covered: bool| if covered || s.cities_open { layer.inert() } else { layer };
    // Nothing of it shows under the map, which moves too much to draw both.
    let home = (s.design().home)(s, cx, &s.home(), !s.pages.is_empty()).hidden(s.pages.last() == Some(&Page::Map));
    let mut root = root.child(under(home, !s.pages.is_empty()));
    for (i, page) in s.pages.iter().enumerate() {
        let layer = match page {
            Page::Map => map_page::view(s),
            Page::Day(start) => day(s, cx, *start),
            Page::Settings => settings::view(s, cx),
            Page::Lines => settings::all_lines(s, cx),
            Page::Preview(scene, index) => settings::preview(s, cx, *scene, *index),
            Page::Alerts => settings::alerts(s, cx),
            Page::About => settings::about(s, cx),
            Page::Widget(id) => widget_page::view(s, cx, *id),
        };
        root = root.child(under(layer, i + 1 < s.pages.len()));
    }
    if s.pages.is_empty() {
        root = root.child(under((s.design().bar)(s, cx), false));
    }
    root.children(bar::cities(s, cx))
}

/// The page of the day that begins at `start`.
fn day(s: &State, cx: &Cx<State>, start: i64) -> El {
    let Some(report) = s.report().filter(|report| !report.days.is_empty()) else { return el() };
    // Midnight may have passed since the page was opened.
    let index = report.days.iter().position(|day| day.start == start).unwrap_or(0);
    (s.design().day)(s, cx, &report, index)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::design::DESIGNS;
    use super::map::Panel;
    use super::*;
    use crate::map::{Kind, Layer, Lines, Style};
    use crate::place::Place;
    use rune::{Env, Haptic, ImpactStrength, Runtime, TouchPhase};

    const FRAME: f64 = 1.0 / 60.0;

    fn open(scene: &str) -> Runtime<State> {
        open_in("classic", scene)
    }

    fn open_in(design: &str, scene: &str) -> Runtime<State> {
        let mut state = State::new(None, Settings { design: design.into(), ..Settings::default() });
        let (_, set) = demo::SCENES.iter().find(|(name, _)| *name == scene).unwrap();
        set(&mut state);
        let mut rt = Runtime::new(state, view, (360.0, 800.0), Env::new(true, 1.0));
        // As in a real window: only what a touch causes is animated without asking.
        rt.core_mut().enable_motion_needs_cause();
        wait(&mut rt, 90);
        rt
    }

    fn wait(rt: &mut Runtime<State>, frames: usize) {
        for _ in 0..frames {
            rt.frame(FRAME);
        }
    }

    /// Moves a finger from one height to another and lifts it.
    fn swipe(rt: &mut Runtime<State>, x: f32, from: f32, to: f32) {
        rt.touch(1, TouchPhase::Started, x, from, 0.0);
        rt.frame(FRAME);
        for k in 1..=12 {
            let t = k as f32 / 12.0;
            rt.touch(1, TouchPhase::Moved, x, from + (to - from) * t, k as f64 * FRAME);
            rt.frame(FRAME);
        }
        rt.touch(1, TouchPhase::Ended, x, to, 13.0 * FRAME);
        rt.frame(FRAME);
    }

    /// Puts a finger down and lifts it.
    fn tap(rt: &mut Runtime<State>, x: f32, y: f32) {
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        rt.frame(FRAME);
        rt.touch(1, TouchPhase::Ended, x, y, 0.05);
        rt.frame(FRAME);
    }

    /// Where the elements with this key are, down the screen.
    fn tops(rt: &Runtime<State>, key: &str) -> Vec<f32> {
        rt.elements().iter().filter(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[1]).collect()
    }

    /// Opens a link, as a tap on the home screen does.
    fn follow(rt: &mut Runtime<State>, tap: widget::Tap) {
        rt.poll = Some(State::poll);
        rt.update(move |s, tx| s.on_link(&tap.link(), tx));
        wait(rt, 60);
    }

    #[test]
    fn every_design_draws_every_scene() {
        for design in DESIGNS {
            assert!(DESIGNS.iter().filter(|other| other.id == design.id).count() == 1);
            for (scene, _) in demo::SCENES.iter().filter(|(name, _)| !name.starts_with("map-")) {
                let mut rt = open_in(design.id, scene);
                // What Barry says is on screen, in all of its rows, unless he keeps quiet.
                let words = rt.state.desk.script.head.join(" ");
                let is_home = rt.state.pages.is_empty() && rt.state.step.is_none() && rt.state.ad.is_none();
                let labels = |rt: &Runtime<State>| rt.elements().into_iter().filter_map(|e| e.label);
                if is_home && !rt.state.is_serious() {
                    assert!(labels(&rt).any(|label| label.contains(&words)), "{} {scene}: {words}", design.id);
                }
                // All the way down and back.
                swipe(&mut rt, 180.0, 700.0, 100.0);
                wait(&mut rt, 30);
                assert!(rt.elements().len() > 10, "{} {scene}", design.id);
            }
        }
    }

    #[test]
    fn every_design_opens_an_hour_and_a_day() {
        for design in DESIGNS {
            for scene in ["rain", "settings", "rain-day"] {
                let mut rt = open_in(design.id, scene);
                let time = rt.state.now / 3600 * 3600 + 12 * 3600;
                follow(&mut rt, widget::Tap::Hour(time));
                assert_eq!((rt.state.hour, rt.state.pages.len()), (Some(time), 0), "{} {scene}", design.id);
                let row = tops(&rt, &format!("hour{time}"))[0];
                assert!((0.0..700.0).contains(&row), "{} {scene}: the hour is out of sight, at {row}", design.id);
                // Back closes the hour first.
                rt.update(|s, _| assert!(s.back() && s.hour.is_none()));
            }
        }
    }

    #[test]
    fn a_design_is_picked_and_an_unknown_one_costs_nothing() {
        let mut rt = open("rain");
        rt.update(|s, _| s.settings.design = "teletext".into());
        wait(&mut rt, 10);
        assert_eq!((rt.state.design().id, rt.state.theme().round), ("teletext", 0.0));
        let old: Settings = serde_json::from_str(r#"{"design":"from the future","always_print":true}"#).unwrap();
        assert!(old.always_print);
        assert_eq!(design::find(&old.design).id, "classic");
        assert_eq!(design::find("").id, "classic");
    }

    #[test]
    fn an_hour_on_the_home_screen_opens_in_the_app() {
        for scene in ["rain", "settings", "map", "rain-day", "cities"] {
            let mut rt = open(scene);
            for ahead in [0, 3, 12, 21] {
                let state = &rt.state;
                let forecast = state.forecast().unwrap();
                let time = forecast.hours[forecast.next_day(state.now)][ahead].time;
                follow(&mut rt, widget::Tap::Hour(time));
                assert!(rt.state.pages.is_empty() && !rt.state.cities_open, "{scene}");
                assert_eq!(rt.state.hour, Some(time), "{scene}, {ahead} hours ahead");
                let (row, bubble) = (tops(&rt, &format!("hour{time}"))[0], tops(&rt, "bubble")[0]);
                assert!((0.0..700.0).contains(&row), "{scene}: the hour is out of sight, at {row}");
                assert!((0.0..700.0).contains(&bubble), "{scene}: the bubble is out of sight, at {bubble}");
            }
        }
    }

    #[test]
    fn an_hour_waits_for_the_ad_break_and_a_past_one_does_nothing() {
        let mut rt = open("rain");
        let time = rt.state.now / 3600 * 3600 + 6 * 3600;
        follow(&mut rt, widget::Tap::Hour(time - 12 * 3600));
        assert!(rt.state.hour.is_none());

        // The app comes back with a forecast that is out of date.
        rt.state.now += 2 * 3600;
        rt.update(|s, tx| s.on_visible(true, tx));
        assert!(rt.state.ad.is_some());
        follow(&mut rt, widget::Tap::Hour(time));
        assert!(rt.state.hour.is_none(), "opened under the ad break");
        wait(&mut rt, 120);
        assert_eq!(rt.state.hour, Some(time));
        assert!((0.0..700.0).contains(&tops(&rt, &format!("hour{time}"))[0]));
    }

    #[test]
    fn a_warning_on_the_home_screen_opens_the_warnings() {
        let mut rt = open("warning");
        follow(&mut rt, widget::Tap::Alerts);
        assert_eq!(rt.state.pages, [Page::Alerts]);
        let mut rt = open("rain");
        follow(&mut rt, widget::Tap::Alerts);
        assert!(rt.state.pages.is_empty(), "there are none");
    }

    #[test]
    fn a_day_and_a_widgets_settings_open_from_the_home_screen() {
        for scene in ["week", "settings", "map", "cities"] {
            let mut rt = open(scene);
            let (s, zone) = (&rt.state, rt.state.place().unwrap().zone());
            let start = s.forecast().unwrap().days(&zone, s.now)[2].start;
            follow(&mut rt, widget::Tap::Day(start));
            assert_eq!(rt.state.pages, [Page::Day(start)], "{scene}");
            assert!(!rt.state.cities_open, "{scene}");
            follow(&mut rt, widget::Tap::Setup(7));
            assert_eq!(rt.state.pages, [Page::Widget(7)], "{scene}");
        }
    }

    #[test]
    fn a_widget_of_another_city_opens_that_city() {
        let mut rt = open("cities");
        let there = Place { lat: 51.51, lon: -0.13, ..rt.state.place().unwrap().clone() };
        let (link, other) =
            (format!("{}?at={}", widget::Tap::Open.link(), there.key()), rt.state.settings.places.len());
        rt.update(|s, _| s.settings.places.push(there));
        rt.update(move |s, tx| s.on_link(&link, tx));
        wait(&mut rt, 60);
        assert_eq!(rt.state.settings.current, other);
        assert!(!rt.state.cities_open);

        // One that only a widget is about joins the others.
        let far = Place { name: "Far".into(), lat: 10.0, ..rt.state.place().unwrap().clone() };
        let (link, spot) = (format!("weathernot://open?at={}", far.key()), widget::Spot::of(&far));
        rt.update(move |s, tx| {
            s.set_widget_spot(7, spot);
            s.on_link(&link, tx);
        });
        assert_eq!(rt.state.place().unwrap().name, "Far");
        let other = rt.state.settings.current;

        // A city that nothing is about.
        rt.update(|s, tx| s.on_link("weathernot://open?at=1.00_2.00", tx));
        assert_eq!(rt.state.settings.current, other);
    }

    #[test]
    fn a_city_that_is_searched_for_stays_on_the_widget() {
        let mut rt = open("widget");
        let Some(&Page::Widget(id)) = rt.state.pages.last() else { panic!("not the widget's page") };
        let far = Place { name: "Far".into(), lat: 10.0, ..rt.state.place().unwrap().clone() };
        let (found, places) = (far.clone(), rt.state.settings.places.clone());
        rt.poll = Some(State::poll);
        rt.core_mut().set_keyboard_inset(300.0);
        rt.update(move |s, _| {
            s.search.text = rune::TextEdit::new("Far");
            s.search.results = vec![found];
        });
        wait(&mut rt, 120);
        // The settings page underneath has a field too.
        let (field, y) = (*tops(&rt, "field").last().unwrap(), tops(&rt, "found0")[0]);
        assert!(field > 60.0 && y + 56.0 < 500.0, "at {field}, with the result at {y} under the keyboard");
        tap(&mut rt, 180.0, y + 20.0);
        wait(&mut rt, 30);
        assert_eq!(rt.state.settings.chosen(id).spot, widget::Spot::City(far));
        assert!(rt.state.search.text.text.is_empty() && tops(&rt, "found0").is_empty());
        assert_eq!(rt.state.settings.places, places, "the app's own cities changed");
    }

    /// Everything a stray press on the forecast could change.
    fn traces(rt: &Runtime<State>) -> (Option<i64>, u64, bool, Vec<f32>) {
        let s = &rt.state;
        (s.hour, s.desk.writing, s.cities_open, tops(rt, "strip"))
    }

    #[test]
    fn pages_keep_touches_from_the_forecast() {
        for scene in ["settings", "lines", "about"] {
            let mut rt = open(scene);
            let (before, pages) = (traces(&rt), rt.state.pages.clone());
            // From the left edge, beside every button, all the way down.
            for y in (70..790).step_by(24) {
                tap(&mut rt, 8.0, y as f32);
                swipe(&mut rt, 8.0, y as f32, y as f32 - 150.0);
                wait(&mut rt, 20);
                assert_eq!(traces(&rt), before, "{scene} at {y}");
                assert_eq!(rt.state.pages, pages, "{scene} at {y}");
            }
        }
    }

    #[test]
    fn swiping_the_lines_scrolls_and_opens_nothing() {
        let mut rt = open("lines");
        let before = traces(&rt);
        for y in (120..780).step_by(33) {
            let list = tops(&rt, "group Rain")[0];
            swipe(&mut rt, 180.0, y as f32, y as f32 - 90.0);
            wait(&mut rt, 60);
            assert!(tops(&rt, "group Rain")[0] < list - 50.0, "did not scroll from {y}");
            assert_eq!(rt.state.pages, [Page::Settings, Page::Lines][1..], "opened something from {y}");
            assert_eq!(rt.state.lines_scene, None, "picked a filter from {y}");
            assert_eq!(traces(&rt), before, "touched the forecast from {y}");
        }
    }

    /// The hours on screen, clear of the bottom bar: when each starts, and its middle.
    fn hours(rt: &Runtime<State>) -> Vec<(i64, f32)> {
        let first = rt.state.now / 3600 * 3600;
        let times = (0..24).map(|ahead| first + ahead * 3600);
        let middle = |time| Some(tops(rt, &format!("hour{time}")).first()? + 12.5);
        times.filter_map(|time| Some((time, middle(time)?))).filter(|(_, y)| (20.0..710.0).contains(y)).collect()
    }

    #[test]
    fn the_bubble_turns_from_one_hour_to_the_next() {
        let mut rt = open("rain");
        rt.poll = Some(State::poll);
        rt.check_live_only(false);
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        let (_, y) = hours(&rt)[0];
        rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
        wait(&mut rt, 45);
        assert_eq!(rt.state.classic.marks.share.get(), 1.0, "the first card has nothing to turn from");
        // Down to another hour's card.
        rt.touch(1, TouchPhase::Moved, 190.0, y + 100.0, 46.0 * FRAME);
        wait(&mut rt, 6);
        let share = rt.state.classic.marks.share.get();
        assert!(share > 0.0 && share < 1.0, "jumped: {share}");
        wait(&mut rt, 30);
        assert_eq!(rt.state.classic.marks.share.get(), 1.0, "never arrived");
    }

    #[test]
    fn a_bubble_follows_its_hour_and_leaves_with_it() {
        let mut rt = open("rain");
        for _ in 0..3 {
            swipe(&mut rt, 180.0, 600.0, 480.0);
            wait(&mut rt, 120);
        }
        let on_screen = hours(&rt);
        let &(time, y) = on_screen.last().expect("an hour on screen");
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        assert_eq!(hours(&rt), on_screen, "the page moved");
        // Drag the hour up the screen until it is gone. Until then its bubble is all there.
        let (mut sides, mut frames) = (Vec::new(), 0);
        while let Some(picked) = rt.state.hour {
            swipe(&mut rt, 20.0, 400.0, 380.0);
            wait(&mut rt, 40);
            if rt.state.hour == Some(picked) {
                let bubble = tops(&rt, "bubble")[0];
                assert!((0.0..=600.0).contains(&bubble), "above: {}, at {bubble}", rt.state.classic.above);
                sides.push(rt.state.classic.above);
            }
            frames += 1;
            assert!(frames < 100, "never closed");
        }
        sides.dedup();
        assert_eq!(sides, [true, false]);
        assert!(tops(&rt, &format!("hour{time}"))[0] < 0.0, "closed while its hour was on screen");
    }

    #[test]
    fn a_bubble_glides_to_the_other_side() {
        let mut rt = open("rain");
        for _ in 0..3 {
            swipe(&mut rt, 180.0, 600.0, 480.0);
            wait(&mut rt, 120);
        }
        let &(time, y) = hours(&rt).last().expect("an hour on screen");
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        // The page moves on by itself, as it does when it coasts after a flick, until the bubble has
        // no room left above its hour.
        let start = tops(&open("rain"), "strip")[0];
        let to = start - tops(&rt, "strip")[0] + tops(&rt, "bubble")[0] + 20.0;
        rt.update(move |_, tx| tx.scroll_to("forecast", 0.0, to));
        // How far the bubble is below its row, frame by frame.
        let offset = |rt: &Runtime<State>| tops(rt, "bubble")[0] - tops(rt, &format!("hour{time}"))[0];
        let mut path = vec![offset(&rt)];
        for _ in 0..60 {
            rt.frame(FRAME);
            path.push(offset(&rt));
        }
        assert!(path[0] < -100.0 && path[path.len() - 1] > design::classic::strip::ROW, "never moved over: {path:?}");
        let steps: Vec<f32> = path.windows(2).map(|p| (p[1] - p[0]).abs()).collect();
        assert!(steps.iter().all(|&step| step < 40.0), "jumped: {steps:?}");
    }

    #[test]
    fn a_bubble_replaces_nothing_in_the_hours() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        // An element that gets another path is a new one, and fades in.
        let paths = |rt: &Runtime<State>| {
            let elements = rt.elements().into_iter().map(|e| e.path);
            elements.filter(|path| path.contains("strip/")).collect::<Vec<_>>()
        };
        let before = paths(&rt);
        assert!(!before.is_empty());
        let (_, y) = hours(&rt)[1];
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        assert!(rt.state.hour.is_some());
        let mut during = paths(&rt);
        during.retain(|path| !path.contains("/marks/"));
        assert_eq!(during, before);
    }

    /// How far across the temperature line is in the row at a height.
    fn line_at(rt: &Runtime<State>, y: f32) -> f32 {
        let elements = rt.elements();
        let threads = elements.iter().filter(|e| e.key.as_deref() == Some("thread"));
        let mut rects = threads.map(|e| e.rect).filter(|rect| (rect[1]..rect[1] + rect[3]).contains(&y));
        rects.next().map(|rect| rect[0] + rect[2] / 2.0).expect("a line in the row")
    }

    /// Opens an hour's bubble, then drags the temperature line at that hour 200 points up after
    /// the finger has rested there for some frames. Returns how far the page scrolled and how many
    /// hours the bubble moved.
    fn drag_line(rt: &mut Runtime<State>, open: bool, rest: usize) -> (f32, Option<i64>) {
        for _ in 0..3 {
            swipe(rt, 180.0, 600.0, 480.0);
            wait(rt, 120);
        }
        let &(time, y) = hours(rt).iter().rfind(|(_, y)| *y < 600.0).expect("an hour on screen");
        let x = line_at(rt, y);
        if open {
            tap(rt, 60.0, y);
            wait(rt, 60);
        }
        let page = tops(rt, "strip")[0];
        rt.touch(1, TouchPhase::Started, x, y, 0.0);
        wait(rt, rest);
        let mut row = tops(rt, "picked").first().copied();
        let mut bubble = tops(rt, "bubble").first().copied();
        let mut steps = Vec::new();
        for k in 0..40 {
            // A phone reports a finger more often than it draws.
            for part in 1..=4 {
                let moves = k as f64 + part as f64 / 4.0;
                rt.touch(1, TouchPhase::Moved, x, y - 5.0 * moves as f32, (rest as f64 + moves) * FRAME);
            }
            rt.frame(FRAME);
            let side = tops(rt, "bubble").first().copied();
            if let (Some(was), Some(now)) = (bubble, side) {
                // Also while it changes sides.
                assert!((now - was).abs() < 40.0, "jumped from {was} to {now}");
            }
            bubble = side;
            let now = tops(rt, "picked").first().copied();
            steps.extend(row.zip(now).map(|(was, now)| was - now));
            row = now;
        }
        // Held, the mark never stops or leaps while the finger keeps its pace.
        if rest > 30 {
            assert!(steps.len() == 40 && steps.iter().all(|step| (step - 5.0).abs() < 0.1), "{steps:?}");
        }
        // Held still at the end, so nothing coasts.
        wait(rt, 30);
        rt.touch(1, TouchPhase::Ended, x, y - 200.0, (rest + 71) as f64 * FRAME);
        wait(rt, 60);
        assert!(rt.state.classic.held.is_none());
        (page - tops(rt, "strip")[0], rt.state.hour.map(|picked| (picked - time) / 3600))
    }

    #[test]
    fn holding_the_line_moves_the_bubble_and_not_the_page() {
        // Whether or not a bubble is open yet.
        for is_open in [true, false] {
            let (scrolled, moved) = drag_line(&mut open("rain"), is_open, 45);
            assert_eq!(scrolled, 0.0);
            assert!(moved.is_some_and(|hours| (-8..=-7).contains(&hours)), "moved {moved:?} hours");
        }
    }

    #[test]
    fn a_held_finger_builds_only_the_bubble_again() {
        let mut rt = open("rain");
        // It builds the page to look for mistakes.
        rt.check_live_only(false);
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        let (time, y) = hours(&rt)[0];
        rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
        wait(&mut rt, 45);
        let commits = rt.stats.commits;
        // Within the hour, then across the next ones.
        for k in 1..=10 {
            rt.touch(1, TouchPhase::Moved, 190.0, y + k as f32, (45 + k) as f64 * FRAME);
            rt.frame(FRAME);
        }
        assert_eq!(rt.stats.commits, commits);
        for k in 1..=4 {
            rt.touch(1, TouchPhase::Moved, 190.0, y + 25.0 * k as f32, (55 + k) as f64 * FRAME);
            rt.frame(FRAME);
            let picked = rt.state.hour.expect("an open bubble");
            assert!(picked > time);
            let hour = rt.state.forecast().unwrap().hours.iter().find(|hour| hour.time == picked).unwrap();
            let gust = rt.state.units().wind(hour.gust.unwrap());
            let says = |words: &str| {
                rt.elements().iter().any(|e| e.path.contains("/details/") && e.text.as_deref() == Some(words))
            };
            assert!(says(&gust), "the bubble does not say {gust}");
        }
        let regions = rt.retained_stats();
        assert_eq!((regions.fallbacks, regions.splices > 0), (0, true), "{regions:?}");
    }

    #[test]
    fn letting_go_at_once_settles_on_the_hour() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        let (_, y) = hours(&rt)[1];
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        rt.take_haptics();
        rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
        wait(&mut rt, 45);
        // The last move and the release come in one frame.
        rt.touch(1, TouchPhase::Moved, 190.0, y + 60.0, 45.5 * FRAME);
        rt.touch(1, TouchPhase::Ended, 190.0, y + 60.0, 46.0 * FRAME);
        wait(&mut rt, 60);
        let picked = rt.state.hour.expect("an open bubble");
        assert_eq!(rt.state.classic.held, None);
        assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{picked}")));
        assert_eq!(rt.take_haptics(), [Haptic::Impact(ImpactStrength::Heavy), Haptic::Selection]);
    }

    #[test]
    fn presses_can_be_felt() {
        let mut rt = open("rain");
        for [x, y] in [[180.0, 757.0], [180.0, 100.0], [42.0, 757.0], [30.0, 40.0]] {
            rt.take_haptics();
            tap(&mut rt, x, y);
            wait(&mut rt, 60);
            assert_eq!(rt.take_haptics(), [Haptic::Impact(ImpactStrength::Light)], "at {x}, {y}");
        }
    }

    #[test]
    fn holding_the_line_still_closes_nothing() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        let (time, y) = hours(&rt)[1];
        tap(&mut rt, 60.0, y);
        wait(&mut rt, 60);
        rt.touch(1, TouchPhase::Started, 190.0, y, 0.0);
        wait(&mut rt, 45);
        rt.touch(1, TouchPhase::Ended, 190.0, y, 45.0 * FRAME);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(time));
        // A tap there still does.
        wait(&mut rt, 60);
        tap(&mut rt, 190.0, y);
        wait(&mut rt, 2);
        assert_eq!(rt.state.hour, None);
    }

    #[test]
    fn an_open_bubble_goes_with_a_finger_on_the_line_at_once() {
        let mut rt = open("rain");
        let (scrolled, moved) = drag_line(&mut rt, true, 1);
        assert_eq!(scrolled, 0.0);
        assert!(moved.is_some_and(|hours| (-8..=-7).contains(&hours)), "moved {moved:?} hours");
        assert_eq!(tops(&rt, "picked"), tops(&rt, &format!("hour{}", rt.state.hour.unwrap())));
        // Beside the line the page scrolls as ever.
        for x in [60.0, 330.0] {
            let mut rt = open("rain");
            swipe(&mut rt, 180.0, 600.0, 300.0);
            wait(&mut rt, 120);
            let y = hours(&rt)[2].1;
            tap(&mut rt, 60.0, y);
            wait(&mut rt, 60);
            let (page, picked) = (tops(&rt, "strip")[0], rt.state.hour.unwrap());
            swipe(&mut rt, x, 500.0, 440.0);
            wait(&mut rt, 60);
            assert!(tops(&rt, "strip")[0] < page - 30.0, "did not scroll at {x}");
            assert!(rt.state.hour.is_none_or(|hour| hour == picked));
        }
    }

    #[test]
    fn other_drags_on_the_line_scroll() {
        let (scrolled, moved) = drag_line(&mut open("rain"), false, 1);
        assert!(scrolled > 150.0, "scrolled {scrolled}");
        assert_eq!(moved, None);
    }

    #[test]
    fn a_bubble_closes_from_the_hour_itself_and_back() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 600.0, 400.0);
        wait(&mut rt, 120);
        let (time, y) = hours(&rt)[0];
        tap(&mut rt, 60.0, y);
        assert_eq!(rt.state.hour, Some(time));
        tap(&mut rt, 60.0, y);
        assert_eq!(rt.state.hour, None);
        tap(&mut rt, 60.0, y);
        assert!(rt.state.back());
        assert_eq!(rt.state.hour, None);
        assert!(!rt.state.back());
    }

    #[test]
    fn pulling_past_the_top_shows_more_sky() {
        for scene in ["mild", "mild-day"] {
            let mut rt = open(scene);
            // The page on top is drawn last.
            let top = |rt: &Runtime<State>, key: &str| *tops(rt, key).last().unwrap();
            let (sky, strip) = (top(&rt, "sky"), top(&rt, "strip"));
            rt.touch(1, TouchPhase::Started, 180.0, 300.0, 0.0);
            for k in 1..=12 {
                rt.touch(1, TouchPhase::Moved, 180.0, 300.0 + 20.0 * k as f32, k as f64 * FRAME);
                rt.frame(FRAME);
            }
            assert!(top(&rt, "strip") > strip + 30.0, "{scene} did not stretch");
            assert_eq!(top(&rt, "sky"), sky, "{scene}");
        }
    }

    #[test]
    fn a_day_opens_its_own_page_and_steps_to_others() {
        let mut rt = open("rain-day");
        let Some(Page::Day(thursday)) = rt.state.pages.last().cloned() else { panic!("no day page") };
        // The forecast underneath hears nothing.
        let before = traces(&rt).1;
        swipe(&mut rt, 180.0, 600.0, 300.0);
        wait(&mut rt, 120);
        assert_eq!(traces(&rt).1, before);
        assert!(rt.state.classic.sky_hidden);
        // The last day in the calendar.
        tap(&mut rt, 330.0, 34.0);
        wait(&mut rt, 60);
        assert_eq!(rt.state.pages, [Page::Day(thursday + 4 * 24 * 3600)]);
        // The arrow.
        tap(&mut rt, 26.0, 34.0);
        wait(&mut rt, 60);
        assert!(rt.state.pages.is_empty());
        assert!(tops(&rt, "day page").is_empty());
    }

    #[test]
    fn swiping_the_forecast_presses_nothing() {
        for (x, from) in [(180.0, 200.0), (180.0, 420.0), (180.0, 757.0), (42.0, 757.0), (318.0, 757.0)] {
            let mut rt = open("rain");
            swipe(&mut rt, x, from, from - 200.0);
            wait(&mut rt, 60);
            let s = &rt.state;
            assert!(s.pages.is_empty() && !s.cities_open && s.desk.writing == 3, "pressed something at {x}, {from}");
        }
    }

    /// The middle of the city's mark on the map.
    fn city(rt: &Runtime<State>) -> [f32; 2] {
        let mark = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("city")).expect("a city on the map");
        [mark.rect[0], mark.rect[1]]
    }

    /// Frames in which the map may move on by itself, as `State::poll` has it do in a window.
    fn drift(rt: &mut Runtime<State>, frames: usize) {
        for _ in 0..frames {
            rt.update(|s, tx| {
                s.move_map(tx.clock(), tx);
            });
            rt.frame(FRAME);
        }
        assert!(!rt.state.map.camera.is_moving());
    }

    #[test]
    fn the_map_follows_a_finger_and_then_coasts() {
        let mut rt = open("map");
        let before = traces(&rt);
        let start = city(&rt);
        assert!((start[0] - 180.0).abs() < 1.0 && (start[1] - 400.0).abs() < 1.0, "{start:?}");
        rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
        for k in 1..=10 {
            rt.touch(1, TouchPhase::Moved, 100.0 + 6.0 * k as f32, 500.0 - 4.0 * k as f32, k as f64 * FRAME);
            rt.frame(FRAME);
        }
        let held = city(&rt);
        assert!((held[0] - start[0] - 60.0).abs() < 1.0 && (held[1] - start[1] + 40.0).abs() < 1.0, "{held:?}");
        rt.touch(1, TouchPhase::Ended, 160.0, 460.0, 10.5 * FRAME);
        drift(&mut rt, 120);
        let end = city(&rt);
        assert!(end[0] > held[0] + 30.0 && end[1] < held[1] - 20.0, "did not coast: {held:?} to {end:?}");
        assert_eq!(traces(&rt), before);
    }

    #[test]
    fn two_fingers_zoom_the_map_around_themselves() {
        let mut rt = open("map");
        let ([x, y], zoom) = (city(&rt), rt.state.map.camera.view.zoom);
        // One finger lands first, as fingers do, and the city is right between them.
        rt.touch(1, TouchPhase::Started, x - 40.0, y, 0.0);
        rt.frame(FRAME);
        rt.touch(2, TouchPhase::Started, x + 40.0, y, FRAME);
        for k in 1..=30 {
            let apart = 40.0 + 2.0 * k as f32;
            rt.touch(1, TouchPhase::Moved, x - apart, y, (1 + k) as f64 * FRAME);
            rt.touch(2, TouchPhase::Moved, x + apart, y, (1 + k) as f64 * FRAME);
            rt.frame(FRAME);
        }
        rt.touch(2, TouchPhase::Ended, x + 100.0, y, 32.0 * FRAME);
        rt.touch(1, TouchPhase::Ended, x - 100.0, y, 33.0 * FRAME);
        wait(&mut rt, 60);
        let now = city(&rt);
        let grown = rt.state.map.camera.view.zoom / zoom;
        assert!((2.0..2.6).contains(&grown), "grew {grown}");
        assert!((now[0] - x).abs() < 6.0 && (now[1] - y).abs() < 6.0, "from {x}, {y} to {now:?}");
        // It is sharp again: painted for this very zoom.
        assert_eq!(rt.state.map.camera.scale.get(), 1.0);
    }

    /// Taps the map twice, as unsteadily as a thumb does. The second tap goes on to `drag` points
    /// down before the finger lifts. Returns how much larger the map is after that.
    fn double_tap(rt: &mut Runtime<State>, start: f64, drag: f32) -> f64 {
        let zoom = rt.state.map.camera.view.zoom;
        rt.touch(1, TouchPhase::Started, 120.0, 500.0, start);
        rt.touch(1, TouchPhase::Moved, 122.0, 503.0, start + 0.03);
        rt.touch(1, TouchPhase::Ended, 122.0, 503.0, start + 0.05);
        wait(rt, 9);
        let mut time = start + 0.15;
        rt.touch(1, TouchPhase::Started, 131.0, 492.0, time);
        wait(rt, 3);
        for k in 1..=20 {
            time += FRAME;
            rt.touch(1, TouchPhase::Moved, 131.0, 492.0 + drag * k as f32 / 20.0, time);
            rt.frame(FRAME);
        }
        rt.touch(1, TouchPhase::Ended, 131.0, 492.0 + drag, time + 0.01);
        drift(rt, 90);
        rt.state.map.camera.view.zoom / zoom
    }

    #[test]
    fn a_double_tap_goes_closer_and_the_next_one_back() {
        let mut rt = open("map");
        assert!((double_tap(&mut rt, 0.0, 0.0) - 3.0).abs() < 0.01);
        assert!((double_tap(&mut rt, 3.0, 0.0) * 3.0 - 1.0).abs() < 0.01);
        assert!((double_tap(&mut rt, 6.0, 0.0) - 3.0).abs() < 0.01);
    }

    #[test]
    fn a_double_tap_that_stays_down_zooms() {
        let mut rt = open("map");
        let mark = city(&rt);
        let grown = double_tap(&mut rt, 0.0, 100.0);
        assert!((1.9..2.2).contains(&grown), "grew {grown}");
        // Around the place it was on.
        let now = city(&rt);
        assert!((now[0] - 131.0 - (mark[0] - 131.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
        assert!((now[1] - 492.0 - (mark[1] - 492.0) * grown as f32).abs() < 2.0, "{mark:?} {now:?}");
        assert_eq!(rt.state.map.camera.scale.get(), 1.0);
        let shrunk = double_tap(&mut rt, 3.0, -100.0);
        assert!((shrunk * grown - 1.0).abs() < 0.02, "{shrunk}");
    }

    #[test]
    fn moving_the_map_builds_nothing() {
        let mut rt = open("map");
        rt.check_live_only(false);
        rt.touch(1, TouchPhase::Started, 100.0, 500.0, 0.0);
        rt.frame(FRAME);
        let commits = rt.stats.commits;
        for k in 1..=12 {
            rt.touch(1, TouchPhase::Moved, 100.0 + 3.0 * k as f32, 500.0, k as f64 * FRAME);
            rt.frame(FRAME);
        }
        assert_eq!(rt.stats.commits, commits);
    }

    #[test]
    fn the_tape_runs_under_its_head() {
        let mut rt = open("map");
        rt.take_haptics();
        let scale = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("times")).unwrap().rect;
        let (x, middle) = (scale[0] + 30.0, scale[1] + scale[3] / 2.0);
        let (tape, head) = (|rt: &Runtime<State>| tops(rt, "tape")[0], |rt: &Runtime<State>| tops(rt, "time")[0]);
        let (from, still, latest) = (tape(&rt), head(&rt), rt.state.map.key(rt.state.now).1);
        assert!(rt.state.map.time.is_none());
        // Down, and into the past.
        rt.touch(1, TouchPhase::Started, x, middle, 0.0);
        for k in 1..=30 {
            rt.touch(1, TouchPhase::Moved, x, middle + 4.0 * k as f32, k as f64 * FRAME);
            rt.frame(FRAME);
            assert!(k < 4 || (tape(&rt) - from - 4.0 * k as f32).abs() < 0.5, "{} at {k}", tape(&rt) - from);
            assert_eq!(head(&rt), still);
        }
        // A finger that rests first does not flick.
        for k in 31..=45 {
            rt.touch(1, TouchPhase::Moved, x, middle + 120.0, k as f64 * FRAME);
            rt.frame(FRAME);
        }
        rt.touch(1, TouchPhase::Ended, x, middle + 120.0, 46.0 * FRAME);
        drift(&mut rt, 60);
        let steps = rt.take_haptics();
        assert!((8..=12).contains(&steps.len()), "{steps:?}");
        assert!(steps.iter().all(|haptic| *haptic == Haptic::Selection));
        // Ten hours, to the nearest picture.
        let time = rt.state.map.time.expect("an earlier time");
        assert!((time - latest + 10 * 3600).abs() <= 1800 && time % 3600 == 0, "{}", time - latest);
        // A tap goes to the hour under the finger.
        tap(&mut rt, x, middle + 48.0);
        drift(&mut rt, 90);
        assert_eq!(rt.state.map.time, Some(time + 4 * 3600));
        // Another map keeps the time. The ground has not moved.
        rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
        drift(&mut rt, 60);
        assert_eq!((rt.state.map.kind, rt.state.map.time), (Kind::Temperature, Some(time + 4 * 3600)));
        assert!((city(&rt)[0] - 180.0).abs() < 1.0);
        press(&mut rt, "Now");
        drift(&mut rt, 90);
        assert!(rt.state.map.time.is_none() && tops(&rt, "Now").is_empty());
        assert!(rt.state.back() && rt.state.pages.is_empty());
    }

    #[test]
    fn a_flick_takes_the_tape_to_the_end() {
        let mut rt = open("map-wind");
        let scale = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("times")).unwrap().rect;
        for _ in 0..12 {
            swipe(&mut rt, scale[0] + 30.0, scale[1] + 40.0, scale[1] + scale[3] - 20.0);
            drift(&mut rt, 120);
        }
        let now = rt.state.now;
        let [first, _] = rt.state.map.index.reach(rt.state.map.kind, now);
        assert_eq!(rt.state.map.time, Some(first));
        assert!(now - first >= 7 * 86_400);
    }

    #[test]
    fn the_wind_blows() {
        let mut rt = open("map-wind");
        let drops = |rt: &Runtime<State>| rt.state.map.drops();
        drift(&mut rt, 1);
        rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx), "it builds the page again"));
        rt.frame(FRAME);
        let before = drops(&rt);
        rt.update(|s, tx| assert!(!s.move_map(tx.clock(), tx)));
        assert!(!before.is_empty() && drops(&rt) != before);
        // It can stand still, and goes with its map.
        rt.update(|s, _| (0..2).for_each(|_| s.switch_layer(Layer::Wind)));
        assert_eq!(rt.state.map.layers.over_wind.lines, Lines::Still);
        drift(&mut rt, 30);
        let still = drops(&rt);
        drift(&mut rt, 30);
        assert!(!still.is_empty() && drops(&rt) == still);
        rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
        drift(&mut rt, 30);
        assert!(drops(&rt).is_empty());
        // On its own map, the picture is the same with it and without it.
        rt.update(|s, tx| s.pick_map(Kind::Wind, tx));
        for lines in [Lines::Moving, Lines::Off, Lines::Still] {
            rt.update(|s, _| s.switch_layer(Layer::Wind));
            drift(&mut rt, 30);
            assert_eq!(rt.state.settings.map_layers.over_wind.lines, lines);
            assert_eq!(drops(&rt).is_empty(), lines == Lines::Off, "{lines:?}");
        }
    }

    #[test]
    fn night_moves_with_every_frame() {
        let mut rt = open("map");
        rt.update(|s, tx| {
            s.switch_layer(Layer::Night);
            s.toggle_play(tx);
        });
        let mut heads = Vec::new();
        let mut shapes = Vec::new();
        for _ in 0..40 {
            rt.update(|s, tx| {
                s.move_map(tx.clock(), tx);
            });
            rt.frame(FRAME);
            heads.push(rt.state.map.head(rt.state.now));
            shapes.push(rt.state.map.night.shape.get());
        }
        // It neither waits for the next picture nor holds at it.
        let steps: Vec<i64> = heads.windows(2).skip(2).map(|pair| pair[1] - pair[0]).collect();
        let (least, most) = (steps.iter().min().unwrap(), steps.iter().max().unwrap());
        assert!(*least > 0 && most - least < most / 3, "{steps:?}");
        assert!(shapes.windows(2).skip(2).all(|pair| pair[0] != pair[1]));
        rt.update(|s, _| s.switch_layer(Layer::Night));
        assert!(rt.state.map.night.shape.get().is_empty());
    }

    #[test]
    fn the_forecast_waits_under_the_map() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 700.0, 300.0);
        wait(&mut rt, 120);
        let before = tops(&rt, "strip");
        assert!(!before.is_empty());
        rt.update(|s, _| s.show_map(Kind::Wind));
        wait(&mut rt, 30);
        assert!(tops(&rt, "tape").len() == 1);
        rt.update(|s, _| assert!(s.back()));
        wait(&mut rt, 30);
        assert_eq!(tops(&rt, "strip"), before);
    }

    #[test]
    fn the_way_back_to_the_city() {
        let mut rt = open("map-wind");
        let button = |rt: &Runtime<State>| tops(rt, "Back to your city").first().copied();
        assert_eq!(button(&rt), None);
        for _ in 0..3 {
            swipe(&mut rt, 120.0, 620.0, 320.0);
            drift(&mut rt, 90);
        }
        assert!(city(&rt)[1] < 100.0);
        let y = button(&rt).expect("a way back");
        tap(&mut rt, 325.0, y + 19.0);
        drift(&mut rt, 120);
        assert!((city(&rt)[1] - 400.0).abs() < 1.0);
        assert_eq!(button(&rt), None);
    }

    #[test]
    fn the_map_plays_through_its_times() {
        let mut rt = open("map");
        let play = tops(&rt, "play")[0];
        let is_playing = |rt: &Runtime<State>| rt.state.map.playing.is_some();
        tap(&mut rt, 330.0, play + 19.0);
        assert!(is_playing(&rt));
        let step = |rt: &mut Runtime<State>, frames: usize| {
            for _ in 0..frames {
                rt.update(|s, tx| {
                    if s.move_map(tx.clock(), tx) {
                        tx.retained_only(s.map.region.token());
                    }
                });
                rt.frame(FRAME);
            }
            rt.state.map.time.expect("a time")
        };
        let first = step(&mut rt, 30);
        let second = step(&mut rt, 60);
        assert!(second > first && first > rt.state.now - 3600, "{first} {second}");
        // Close to the end, after which it starts over from where it was.
        tap(&mut rt, 330.0, play + 19.0);
        assert!(!is_playing(&rt));
        let now = rt.state.now;
        let start = now + 117 * 3600;
        rt.update(|s, _| s.map.time = Some(start));
        tap(&mut rt, 330.0, play + 19.0);
        let times: Vec<i64> = (0..12).map(|_| step(&mut rt, 20)).collect();
        assert!(times.windows(2).any(|pair| pair[1] < pair[0]) && times.iter().all(|&time| time >= start - 5400));
        tap(&mut rt, 330.0, play + 19.0);
        drift(&mut rt, 90);
        assert!(!is_playing(&rt));
        // It stops on a time that the scale has.
        assert_eq!(rt.state.map.time.unwrap_or(0) % 600, 0);
    }

    /// Presses the middle of the element with this key.
    fn press(rt: &mut Runtime<State>, key: &str) {
        let found = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
        let [x, y, width, height] = found.unwrap_or_else(|| panic!("no {key}")).rect;
        tap(rt, x + width / 2.0, y + height / 2.0);
        wait(rt, 30);
    }

    #[test]
    fn every_map_has_its_own_choices() {
        let mut rt = open("map");
        assert!(tops(&rt, "sheet").is_empty());
        press(&mut rt, "Maps and layers");
        assert_eq!(rt.state.map.open, Some(Panel::Sheet));
        // The time makes room for it, and comes back.
        assert!(tops(&rt, "clock").is_empty());
        press(&mut rt, "Maps and layers");
        assert_eq!((tops(&rt, "sheet").len(), tops(&rt, "clock").len()), (0, 1));
        press(&mut rt, "Maps and layers");
        press(&mut rt, "switch Grid");
        press(&mut rt, "switch Labels");
        press(&mut rt, "switch Clouds");
        assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 0));
        rt.update(|s, tx| s.pick_map(Kind::Temperature, tx));
        rt.update(|s, tx| s.pick_type(Kind::FeelsLike, tx));
        wait(&mut rt, 30);
        // Every map has its own clouds and wind. The grid is for all.
        assert_eq!((tops(&rt, "grid").len(), tops(&rt, "Type").len()), (1, 1));
        let extras = |rt: &Runtime<State>| rt.state.map.extras((Kind::FeelsLike, rt.state.now)).len();
        assert_eq!(extras(&rt), 0);
        press(&mut rt, "switch Clouds");
        press(&mut rt, "switch Wind");
        assert_eq!(extras(&rt), 2);
        // It comes back as it was left.
        for map in [Kind::Rain, Kind::Temperature] {
            rt.update(|s, tx| s.pick_map(map, tx));
            wait(&mut rt, 30);
        }
        assert_eq!(rt.state.map.kind, Kind::FeelsLike);
        let kept = rt.state.settings.map_layers;
        assert!(kept.grid && !kept.labels && kept.temp == Kind::FeelsLike);
        assert!(kept.over_rain.clouds && kept.over_rain.lines == Lines::Off && kept.over_temp.lines == Lines::Still);
        // Back closes what is open, and then the map. So does a tap on the map, and it slides away.
        press(&mut rt, "Back");
        assert!(rt.state.map.open.is_none() && rt.state.pages.len() == 1);
        press(&mut rt, "Maps and layers");
        tap(&mut rt, 180.0, 200.0);
        assert!(rt.state.map.open.is_none() && tops(&rt, "sheet").len() == 1);
        wait(&mut rt, 30);
        assert!(tops(&rt, "sheet").is_empty());
        press(&mut rt, "Back");
        assert!(rt.state.pages.is_empty());
    }

    #[test]
    fn old_settings_still_open() {
        let old = r#"{"map_layers": {"clouds": true, "labels": false, "flow": true, "flow_style": "Arrows"}}"#;
        let kept = serde_json::from_str::<Settings>(old).unwrap().map_layers;
        assert!(!kept.labels && kept.temps && kept.over_wind.lines == Lines::Moving);
    }

    #[test]
    fn a_storm_shows_its_card() {
        let mut rt = open("map-storms");
        let middle = |rt: &Runtime<State>, id: &str| {
            let key = format!("storm {id}");
            let mark = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(&key)).expect("a storm on the map");
            [mark.rect[0], mark.rect[1]]
        };
        let id = rt.state.map.index.storms[0].id.clone();
        press(&mut rt, &format!("row {id}"));
        drift(&mut rt, 200);
        assert_eq!(rt.state.map.picked().map(|storm| &storm.id), Some(&id));
        assert_eq!((tops(&rt, "storm card").len(), tops(&rt, "track").len()), (1, 1));
        // Closed from its cross, and open again from the list, which has a button while the layer is on.
        press(&mut rt, "Close");
        assert!(rt.state.map.open.is_none());
        press(&mut rt, "Tropical systems");
        assert_eq!((&rt.state.map.open, tops(&rt, "storm list").len()), (&Some(Panel::Storms(None)), 1));
        press(&mut rt, "Close");
        rt.update(|s, _| s.switch_layer(Layer::Tropical));
        wait(&mut rt, 30);
        assert!(tops(&rt, "Tropical systems").is_empty());
        rt.update(|s, _| s.switch_layer(Layer::Tropical));
        wait(&mut rt, 30);
        // Or from its mark.
        let [x, y] = middle(&rt, &id);
        tap(&mut rt, x, y);
        wait(&mut rt, 30);
        assert_eq!(rt.state.map.picked().map(|storm| &storm.id), Some(&id));
        // A tap on nothing closes it.
        tap(&mut rt, x - 110.0, y - 150.0);
        wait(&mut rt, 30);
        assert!(rt.state.map.open.is_none() && tops(&rt, "track").is_empty());
    }

    #[test]
    fn the_map_changes_its_style() {
        let mut rt = open("map");
        rt.state.map.camera.zoom(1e6, [180.0, 400.0]);
        assert_eq!(rt.state.map.camera.view.zoom, Style::Night.deepest());
        for (style, zoom) in [(Style::Street, 1.5e6), (Style::Night, Style::Night.deepest())] {
            rt.update(|s, _| s.pick_style(style));
            rt.state.map.camera.zoom(15.0, [180.0, 400.0]);
            wait(&mut rt, 5);
            assert!((rt.state.map.camera.view.zoom / zoom - 1.0).abs() < 0.01, "{style:?}");
        }
    }

    /// `cargo test time_map -- --ignored --nocapture`
    #[test]
    #[ignore = "prints how long things take"]
    fn time_map() {
        for scene in ["map", "map-wind", "rain"] {
            let mut rt = open(scene);
            let started = std::time::Instant::now();
            for _ in 0..50 {
                rt.update(|_, tx| tx.instant());
                rt.frame(FRAME);
            }
            println!("{scene}: {:?} to build", started.elapsed() / 50);
            if scene == "rain" {
                continue;
            }
            let started = std::time::Instant::now();
            for _ in 0..50 {
                rt.update(|s, tx| {
                    tx.instant();
                    tx.retained_only(s.map.region.token());
                });
                rt.frame(FRAME);
            }
            println!("{scene}: {:?} for the map alone, {:?}", started.elapsed() / 50, rt.retained_stats());
            let step = |rt: &mut Runtime<State>, pan: f32| {
                let mut taken = [std::time::Duration::ZERO; 2];
                for _ in 0..50 {
                    let started = std::time::Instant::now();
                    rt.frame(FRAME);
                    taken[1] += started.elapsed();
                    rt.update(|s, tx| {
                        let started = std::time::Instant::now();
                        if pan != 0.0 {
                            s.map.camera.pan([pan, 0.0]);
                            s.tend_map();
                        }
                        s.move_map(tx.clock(), tx);
                        taken[0] += started.elapsed();
                        tx.live_only();
                    });
                }
                taken.map(|taken| taken / 50)
            };
            println!(
                "{scene}: a frame takes {:?} at rest, and {:?} under a finger",
                step(&mut rt, 0.0),
                step(&mut rt, 0.2)
            );
        }
    }
}

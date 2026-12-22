//! Everything on screen.

pub mod app;
mod bar;
#[cfg(debug_assertions)]
mod demo;
mod forecast;
mod hand;
mod map;
mod onboarding;
mod palette;
mod parts;
mod settings;
mod sky;
mod strip;

use crate::store::Settings;
use app::{Page, State};
use palette::Mood;
use rune::{App, AppSpec, Cx, El, el};

const FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/Archivo.ttf"),
    include_bytes!("../../assets/fonts/Yellowtail.ttf"),
    include_bytes!("../../assets/fonts/NothingYouCouldDo.ttf"),
    include_bytes!("../../assets/fonts/JustMeAgainDownHere.ttf"),
    include_bytes!("../../assets/fonts/GloriaHallelujah.ttf"),
    include_bytes!("../../assets/fonts/ProtestRevolution.ttf"),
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
        // The sky drifts; it does not need every frame a fast screen can show.
        .ambient_fps(40.0)
        .run();
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let root = el().w_full().h_full();
    if let Some(step) = s.step {
        return root.child(onboarding::view(s, cx, step));
    }
    let foot = s.place().and_then(|p| s.conditions(p)).map_or(Mood::Clear, |(_, look)| look.mood).foot();
    // Only what is on top may be touched. A page's empty parts do not stop a finger, and scrolling
    // a page does not call off a press on something outside it, so without this a swipe presses
    // whatever is hidden underneath.
    let under = |layer: El, covered: bool| if covered || s.cities_open { layer.inert() } else { layer };
    let mut root = root.child(under(forecast::view(s, cx), !s.pages.is_empty()));
    for (i, page) in s.pages.iter().enumerate() {
        let layer = match page {
            Page::Map => map::view(s, cx),
            Page::Settings => settings::view(s, cx),
            Page::Lines => settings::all_lines(s, cx),
            Page::Preview(scene, index) => settings::preview(s, cx, *scene, *index),
            Page::Alerts => settings::alerts(s, cx),
            Page::About => settings::about(cx),
        };
        root = root.child(under(layer, i + 1 < s.pages.len()));
    }
    if s.pages.iter().all(|page| *page == Page::Map) {
        root = root.child(under(bar::bar(s, cx, foot), false));
    }
    root.children(bar::cities(s, cx, foot))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use rune::{Env, Runtime, TouchPhase};

    const FRAME: f64 = 1.0 / 60.0;

    fn open(scene: &str) -> Runtime<State> {
        let mut state = State::new(None, Settings::default());
        let (_, set) = demo::SCENES.iter().find(|(name, _)| *name == scene).unwrap();
        set(&mut state);
        let mut rt = Runtime::new(state, view, (360.0, 800.0), Env::new(true, 1.0));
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

    /// Everything a stray press on the forecast could change.
    fn traces(rt: &Runtime<State>) -> (Option<usize>, Option<usize>, u64, bool, Vec<f32>) {
        let s = &rt.state;
        (s.hour, s.day, s.writing, s.cities_open, tops(rt, "strip"))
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

    #[test]
    fn an_hour_opens_in_the_bar_and_closes_again() {
        let mut rt = open("rain");
        swipe(&mut rt, 180.0, 700.0, 500.0);
        wait(&mut rt, 120);
        let bar = tops(&rt, "bar")[0];
        let middle = |rt: &Runtime<State>, hour: usize| tops(rt, &format!("hour{hour}"))[0] + 12.0;
        // The lowest hour on screen, so the page has to move to keep it in sight.
        let picked = (14..38).rfind(|&hour| middle(&rt, hour) < bar - 10.0).expect("an hour on screen");
        let at = middle(&rt, picked);
        tap(&mut rt, 150.0, at);
        wait(&mut rt, 90);
        assert_eq!(rt.state.hour, Some(picked));
        let grown = tops(&rt, "bar")[0];
        assert!((bar - grown - bar::DETAILS).abs() < 1.0, "the bar went from {bar} to {grown}");
        assert!(middle(&rt, picked) < grown - 10.0, "the bar covers the hour");
        // Swiping up on the details does nothing, swiping down puts them away.
        swipe(&mut rt, 180.0, grown + 100.0, grown + 20.0);
        wait(&mut rt, 60);
        assert_eq!(rt.state.hour, Some(picked));
        swipe(&mut rt, 180.0, grown + 20.0, grown + 100.0);
        assert_eq!(rt.state.hour, None);
        rt.state.hour = Some(picked);
        assert!(rt.state.back());
        assert_eq!(rt.state.hour, None);
        assert!(!rt.state.back());
    }

    #[test]
    fn swiping_the_forecast_presses_nothing() {
        for (x, from) in [(180.0, 200.0), (180.0, 420.0), (180.0, 757.0), (42.0, 757.0), (318.0, 757.0)] {
            let mut rt = open("rain");
            swipe(&mut rt, x, from, from - 200.0);
            wait(&mut rt, 60);
            let s = &rt.state;
            assert!(s.pages.is_empty() && !s.cities_open && s.writing == 3, "pressed something at {x}, {from}");
        }
    }
}

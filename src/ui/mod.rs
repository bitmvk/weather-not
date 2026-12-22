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
    include_bytes!("../../assets/fonts/BricolageGrotesque.ttf"),
    include_bytes!("../../assets/fonts/PinyonScript.ttf"),
    include_bytes!("../../assets/fonts/MrDafoe.ttf"),
    include_bytes!("../../assets/fonts/HomemadeApple.ttf"),
    include_bytes!("../../assets/fonts/Mansalva.ttf"),
    include_bytes!("../../assets/fonts/CoveredByYourGrace.ttf"),
    include_bytes!("../../assets/fonts/PermanentMarker.ttf"),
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
    let mut root = root.child(forecast::view(s, cx));
    for page in &s.pages {
        root = root.child(match page {
            Page::Map => map::view(s, cx),
            Page::Settings => settings::view(s, cx),
            Page::Lines => settings::all_lines(s, cx),
            Page::Preview(scene, index) => settings::preview(s, cx, *scene, *index),
            Page::Alerts => settings::alerts(s, cx),
            Page::About => settings::about(cx),
        });
    }
    if s.pages.iter().all(|page| *page == Page::Map) {
        root = root.child(bar::bar(s, cx, foot));
    }
    root.children(bar::cities(s, cx, foot))
}

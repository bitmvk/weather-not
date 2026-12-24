//! Draws home screen widgets with made-up weather, to look at without a phone:
//! `cargo run --example widget -- <folder> [kind scene width height sky|clear|light place design]`.
//! `previews <folder>` draws the pictures in Android's list of widgets, for `tools/previews.py`.
//! `place` is the name of one that was chosen for the widget, or `here` for where the phone is.
//! `design` is the id of one. Any of these can be `all` for the usual.

use std::time::Instant;
use weather_not::barry::Level;
use weather_not::widget::{Choice, Kind, Painter, Picture, Spot, sample};

const SCALE: f32 = 2.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().map_or(".", String::as_str);
    let wanted = |i: usize| args.get(i).map(String::as_str).filter(|&word| word != "all");
    let number = |i: usize, other: f32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(other);
    let background = args.get(5).map_or("", String::as_str);
    let place = wanted(6);
    let spot = match place {
        None => Spot::App,
        Some("here") => Spot::Here,
        Some(name) => Spot::At(name.into()),
    };
    let mut painter = Painter::new().expect("a GPU");
    if folder == "previews" {
        return previews(&mut painter, wanted(1).expect("a folder"));
    }
    for kind in Kind::ALL.into_iter().filter(|kind| wanted(1).is_none_or(|name| format!("{kind:?}") == name)) {
        let width = if kind == Kind::Small { 170.0 } else { 360.0 };
        let size = [number(3, width), number(4, 180.0)].map(|v| (v * SCALE) as u32);
        for scene in ["rain", "rain-fired", "hot", "mild", "snow", "week", "print", "warning", "loading"] {
            if wanted(2).is_some_and(|name| name != scene) {
                continue;
            }
            let started = Instant::now();
            let choice = Choice {
                kind: Some(kind),
                see_through: matches!(background, "clear" | "light"),
                spot: spot.clone(),
                ..Choice::default()
            };
            let mut widget = sample(scene, choice).expect("a scene that exists");
            widget.on_light = background == "light";
            widget.settings.design = wanted(7).unwrap_or_default().into();
            if let (Some(name), Some(shown)) = (place, &mut widget.place) {
                match name {
                    "here" => shown.here = true,
                    name => shown.name = name.into(),
                }
            }
            let picture = widget.draw(&mut painter, size, SCALE);
            println!("{kind:?} {scene}: {:?}, {} zones", started.elapsed(), picture.zones.len());
            save(&format!("{folder}/{kind:?}-{scene}.png"), size, &picture);
        }
    }
}

/// Clean ones, for anyone to see.
fn previews(painter: &mut Painter, folder: &str) {
    let scenes = ["hot", "rain", "week", "week", "week", "mild"];
    for (kind, scene) in Kind::ALL.into_iter().zip(scenes) {
        let size = if kind == Kind::Small { [340, 360] } else { [720, 360] };
        let choice = Choice { kind: Some(kind), level: Some(Level::OnAir), ..Choice::default() };
        let picture = sample(scene, choice).expect("a scene that exists").draw(painter, size, SCALE);
        let name = format!("{kind:?}").to_lowercase();
        save(&format!("{folder}/widget_{name}.png"), size, &picture);
    }
}

fn save(path: &str, [width, height]: [u32; 2], picture: &Picture) {
    rune::render::write_png(path.as_ref(), width, height, &picture.pixels).expect("a folder to write to");
}

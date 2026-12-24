//! Draws home screen widgets with made-up weather, to look at without a phone:
//! `cargo run --example widget -- <folder> [kind scene width height clear|light]`.

use std::time::Instant;
use weather_not::widget::{Choice, Kind, Painter, sample};

const SCALE: f32 = 2.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().map_or(".", String::as_str);
    let wanted = |i: usize| args.get(i).map(String::as_str).filter(|&word| word != "all");
    let number = |i: usize, other: f32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(other);
    let background = args.get(5).map_or("", String::as_str);
    let mut painter = Painter::new().expect("a GPU");
    for kind in Kind::ALL.into_iter().filter(|kind| wanted(1).is_none_or(|name| format!("{kind:?}") == name)) {
        let width = if kind == Kind::Small { 170.0 } else { 360.0 };
        let size = [number(3, width), number(4, 180.0)].map(|v| (v * SCALE) as u32);
        for scene in ["rain", "rain-fired", "hot", "mild", "snow", "week", "print", "warning", "loading"] {
            if wanted(2).is_some_and(|name| name != scene) {
                continue;
            }
            let started = Instant::now();
            let choice = Choice { kind, see_through: !background.is_empty(), ..Choice::default() };
            let mut widget = sample(scene, choice).expect("a scene that exists");
            widget.on_light = background == "light";
            let picture = widget.draw(&mut painter, size, SCALE);
            println!("{kind:?} {scene}: {:?}, {} zones", started.elapsed(), picture.zones.len());
            let path = format!("{folder}/{kind:?}-{scene}.png");
            rune::render::write_png(path.as_ref(), size[0], size[1], &picture.pixels).expect("a folder to write to");
        }
    }
}

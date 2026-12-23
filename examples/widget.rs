//! Draws the home screen widget with made-up weather, to look at without a phone:
//! `cargo run --example widget -- <folder> [scene width height]`.

use std::time::Instant;
use weather_not::widget::sample;

const SCALE: f32 = 2.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().map_or(".", String::as_str);
    let number = |i: usize, other: f32| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(other);
    let size = [number(2, 360.0), number(3, 180.0)].map(|v| (v * SCALE) as u32);
    let scenes = match args.get(1) {
        Some(scene) => vec![scene.as_str()],
        None => vec!["rain", "rain-fired", "hot", "mild", "snow", "print", "warning", "loading"],
    };
    for scene in scenes {
        let started = Instant::now();
        let widget = sample(scene).expect("a scene that exists");
        let picture = widget.draw(&[size], SCALE).expect("a GPU").remove(0);
        println!("{scene}: {:?}, {} zones", started.elapsed(), picture.zones.len());
        let path = format!("{folder}/widget-{scene}.png");
        rune::render::write_png(path.as_ref(), size[0], size[1], &picture.pixels).expect("a folder to write to");
    }
}

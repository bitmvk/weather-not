//! Downloads the map's layers and paints them, to look at without a phone:
//! `cargo run --example map -- <folder> [longitude latitude zoom]`.

use std::time::Instant;
use weather_not::map::Layer;
use weather_not::map::paint::{Canvas, Ground, View, world};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, other: f64| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(other);
    let folder = args.first().map_or(".", String::as_str);
    let view = View { center: world(number(1, -4.25), number(2, 55.86)), zoom: number(3, 9000.0) };
    let now = jiff::Timestamp::now().as_second();
    let started = Instant::now();
    let ground = Ground::new(Canvas { view, size: [360.0, 800.0], scale: 2.0 });
    println!("land {:?}", started.elapsed());
    let ground = &ground;
    std::thread::scope(|scope| {
        for layer in Layer::ALL {
            for step in [0, 9] {
                scope.spawn(move || {
                    let time = layer.times(now)[step];
                    let started = Instant::now();
                    match layer.fetch(time, now) {
                        Ok(field) => {
                            let fetched = started.elapsed();
                            let picture = ground.paint(Some((layer, &field)));
                            println!(
                                "{layer:?} {step}: fetched {fetched:?}, painted {:?}",
                                started.elapsed() - fetched
                            );
                            write_ppm(&format!("{folder}/{layer:?}{step}.ppm"), ground.canvas.pixels(), &picture);
                        }
                        Err(error) => println!("{layer:?} {step}: {error:?}"),
                    }
                });
            }
        }
    });
}

/// The simplest picture format there is.
fn write_ppm(path: &str, [width, height]: [u32; 2], picture: &[u8]) {
    let mut file = format!("P6 {width} {height} 255\n").into_bytes();
    file.extend(picture.as_chunks::<4>().0.iter().flat_map(|pixel| &pixel[..3]));
    std::fs::write(path, file).expect("a folder to write to");
}

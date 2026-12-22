//! Downloads the weather and paints every map on every kind of map, to look at without a phone:
//! `cargo run --example map -- <folder> [longitude latitude zoom]`.

use std::time::Instant;
use weather_not::map::paint::{Canvas, Ground, Over, View, world};
use weather_not::map::{Fields, Index, Kind, Pieces, Style, TileId, Tiles, fetch_pieces};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, other: f64| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(other);
    let folder = args.first().map_or(".", String::as_str);
    let view = View { center: world(number(1, -4.25), number(2, 55.86)), zoom: number(3, 9000.0) };
    let canvas = Canvas { view, size: [360.0, 800.0], scale: 2.0 };
    let now = jiff::Timestamp::now().as_second();
    let index = Index::fetch().expect("a network");
    for style in Style::ALL {
        let started = Instant::now();
        let (wanted, mut tiles) = (TileId::covering(style, &canvas), Tiles::default());
        for &id in &wanted {
            match id.fetch() {
                Ok(tile) => tiles.insert(id, tile, &wanted),
                Err(error) => println!("{id:?}: {error:?}"),
            }
        }
        let fetched = started.elapsed();
        let ground = Ground::new(canvas, style, &tiles.best(&wanted));
        println!("{style:?}: {} tiles in {fetched:?}, drawn in {:?}", wanted.len(), started.elapsed() - fetched);
        for kind in Kind::SENT {
            // Now, and between two times of tomorrow.
            for time in [index.latest(kind, now), now + 86_400] {
                let (frames, mut pieces) = (index.around(kind, time), Pieces::default());
                let started = Instant::now();
                let missing: Vec<_> =
                    frames.iter().flat_map(|(frame, _)| pieces.missing(frame, &canvas, false)).collect();
                let (count, (found, failed)) = (missing.len(), fetch_pieces(missing));
                let size: usize = found.iter().map(|(_, piece)| piece.len()).sum();
                found.into_iter().for_each(|(id, piece)| pieces.insert(id, piece));
                let fetched = started.elapsed();
                let Some(parts) = pieces.gather(&frames, &canvas) else {
                    println!("{kind:?}: {failed:?}");
                    continue;
                };
                let moment = Fields::default().unpack(&parts).expect("weather that can be read");
                let unpacked = started.elapsed();
                let picture = ground.paint(Some((kind, &[&moment])), &Over::default());
                println!(
                    "  {kind:?}: {count} pieces, {} KB in {fetched:?}, unpacked in {:?}, painted in {:?}",
                    size / 1000,
                    unpacked - fetched,
                    started.elapsed() - unpacked
                );
                let when = if time > now { "later" } else { "now" };
                write_ppm(&format!("{folder}/{style:?}-{kind:?}-{when}.ppm"), canvas.pixels(), &picture);
            }
        }
    }
}

/// The simplest picture format there is.
fn write_ppm(path: &str, [width, height]: [u32; 2], picture: &[u8]) {
    let mut file = format!("P6 {width} {height} 255\n").into_bytes();
    file.extend(picture.as_chunks::<4>().0.iter().flat_map(|pixel| &pixel[..3]));
    std::fs::write(path, file).expect("a folder to write to");
}

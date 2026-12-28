use std::time::Instant;
use weather_not::map::world::{Canvas, View, world};
use weather_not::map::{
    Fetched, Fields, Finish, Ground, Index, Kind, Pieces, STREETS_BY_DAY, STREETS_BY_NIGHT, Site, Style, TileId, Tiles,
    fetch_pieces, paint_weather,
};
use weather_not::small_map;
use weather_not::weather::DAY;

const GLASGOW: [f64; 2] = [-4.25, 55.86];
const SMALL_PICTURES: &str = "--small-pictures";
const USAGE: &str = "cargo run --example map -- [folder] [longitude latitude zoom]\n\
                     cargo run --example map -- --small-pictures [folder]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|first| first == SMALL_PICTURES) {
        draw_small_pictures(args.get(1).map_or(".", String::as_str));
        return;
    }
    let folder = args.first().map_or(".", String::as_str);
    let number = |i: usize, default: f64| args.get(i).map_or(default, |v| v.parse().expect(USAGE));
    let center = world(number(1, GLASGOW[0]), number(2, GLASGOW[1]));
    let canvas = Canvas { view: View { center, zoom: number(3, 9000.0) }, size: [360.0, 800.0], scale: 2.0 };
    let index = Index::fetch().expect("a network");
    for style in [Style::Night, Style::Street(&STREETS_BY_DAY), Style::Street(&STREETS_BY_NIGHT), Style::Satellite] {
        let ground = download_ground(canvas, style);
        for kind in
            [Kind::Rain, Kind::Temperature, Kind::FeelsLike, Kind::Wind, Kind::Gusts, Kind::Humidity, Kind::DewPoint]
        {
            paint_now_and_tomorrow(folder, &index, &ground, kind);
        }
    }
}

fn draw_small_pictures(folder: &str) {
    for (name, style) in [
        ("streets", Style::Street(&STREETS_BY_DAY)),
        ("streets-dark", Style::Street(&STREETS_BY_NIGHT)),
        ("satellite", Style::Satellite),
    ] {
        let picture = small_map::draw(&download_ground(small_map::canvas(), style));
        let size = [picture.width as u32, picture.height as u32];
        write_ppm(&format!("{folder}/{name}.ppm"), size, &picture.into_rgba());
    }
}

fn download_ground(canvas: Canvas, style: Style) -> Ground {
    let started = Instant::now();
    let (wanted, mut tiles) = (TileId::covering(style, &canvas), Tiles::default());
    for &id in &wanted {
        match id.fetch() {
            Ok(tile) => tiles.insert(id, tile, &wanted),
            Err(error) => println!("{id:?}: {error:?}"),
        }
    }
    let fetched = started.elapsed();
    let tiles = tiles.best_from_the_coarsest(&wanted);
    let site =
        Site { canvas, style, tiles: tiles.iter().map(|(id, _)| *id).collect(), finish: Finish::PictureWithOutlines };
    let ground = Ground::new(site, &tiles);
    println!("{style:?}: {} tiles in {fetched:?}, drawn in {:?}", wanted.len(), started.elapsed() - fetched);
    ground
}

fn paint_now_and_tomorrow(folder: &str, index: &Index, ground: &Ground, kind: Kind) {
    let now = jiff::Timestamp::now().as_second();
    let canvas = &ground.site.canvas;
    let latest = index.times(kind.timed_by()).closest_to_now(now);
    for (name, time) in [("now", latest), ("tomorrow", now + DAY)] {
        let started = Instant::now();
        let mut pieces = Pieces::default();
        let frames: Vec<_> = kind.made_of().iter().flat_map(|&element| index.times(element).around(time)).collect();
        let missing: Vec<_> = frames.iter().flat_map(|(frame, _)| pieces.missing_on_screen(frame, canvas)).collect();
        let (count, Fetched { pieces: found, failed }) = (missing.len(), fetch_pieces(&missing));
        let kilobytes = found.iter().map(|(_, piece)| piece.len()).sum::<usize>() / 1000;
        found.into_iter().for_each(|(id, piece)| pieces.insert(id, piece));
        let fetched = started.elapsed();
        let gather = |&element| pieces.gather(&index.times(element).around(time), canvas);
        let Some(packed) = kind.made_of().iter().map(gather).collect::<Option<Vec<_>>>() else {
            println!("  {kind:?} {name}: {failed:?}");
            continue;
        };
        let fields = Fields::default();
        let unpack = |packed| fields.unpack(packed).map_err(|error| error.why).expect("weather that can be read");
        let moments: Vec<_> = packed.iter().map(unpack).collect();
        let unpacked = started.elapsed();
        let moments: Vec<_> = moments.iter().collect();
        let weather = paint_weather(canvas, ground.site.style, Some((kind, &moments)), None);
        let picture = ground.as_one_picture(Some(&weather));
        let (unpacking, painting) = (unpacked - fetched, started.elapsed() - unpacked);
        println!(
            "  {kind:?} {name}: {count} pieces of {kilobytes} KB in {fetched:?}, unpacked in {unpacking:?}, painted in {painting:?}"
        );
        write_ppm(&format!("{folder}/{:?}-{kind:?}-{name}.ppm", ground.site.style), canvas.pixels(), picture.rgba());
    }
}

fn write_ppm(path: &str, [width, height]: [u32; 2], picture: &[u8]) {
    let mut file = format!("P6 {width} {height} 255\n").into_bytes();
    file.extend(picture.as_chunks::<4>().0.iter().flat_map(|pixel| &pixel[..3]));
    std::fs::write(path, file).expect("a folder to write to");
}

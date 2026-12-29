<img src="assets/icon.svg" width="64" height="64" alt="">

# weather not

A weather app for Android, presented by Barry Metric, a television weatherman who was fired live on air over his ratings.

He writes the headline by hand, in a different hand every time, and he is as rude as you let him be. Under the jokes is a dense, proper forecast.

![The headline in Barry's handwriting, the hours with one open, a hot day, and the page of a single day](assets/screens.png)

> **This is an early test version.** Expect rough edges.

## What it does

- **Barry, at four levels.** On air is clean. Off air swears at the weather. Drunk is filthy and aims it at you. Fired has nothing left to lose: conspiracy, dread and savage attacks on you. You choose on first launch and can change it any time.
- **The next 24 hours at a glance**, running down the page. The light of each time of day falls in from the left, and rain rises from the right edge. A band around the temperature line shows where it will land eight times in ten, where the source says so: everywhere with Open-Meteo, in the Nordics with MET Norway. Tap an hour and a bubble beside it tells you more. While it is open, move a finger along the temperature line and the bubble goes with it; hold the line to open it right there.
- **The week.** Tap a day to open its own page, with that day's sky, hours and details.
- **The map.** Rain, temperature, wind or humidity for the whole world, one at a time. Temperature is the actual one or how it feels, wind the average or the gusts, humidity relative or the dew point. It goes from a week ago to five days ahead: rain as satellites saw it, then the forecast. The tape on the right runs under a fixed marker. Drag it, flick it, tap an hour, or press play. Everything you choose is behind one button at the bottom, where your thumb is. The map is drawn like the design you use: a chart for Ink, a page of letters for ASCII, small flaps for Split-flap. Each has a light and a dark version, and so does the street map. In the settings you can also keep it in one design, or pick the dark map, the street map or satellite photos. Double-tap to go closer and again to go back out, or keep the second tap down and drag to zoom with one thumb.
- **Layers over it.** Town names, their temperatures when you are close enough, the night side of the world, longitudes and latitudes, and every tropical storm there is. Each map also has its own choice of clouds and of the wind as lines, still or moving. Tap a storm for its winds, where it was and where it is expected.
- **Widgets for the home screen.** Six kinds: the forecast with a few of the next hours, only Barry's words, the week, the next hours one by one, a graph of the next 24 hours, and a small one that fits two by two. Android's list has all six. Each follows the city in the app, or stays on one you search for, which it then names. Each has its own Barry, who can be tamer than there, and the sky or your wallpaper behind it. Tap an hour or a day to open it in the app. Change a widget in the app's settings, or hold it and tap the edit button on Android 12 or newer. It is drawn again about once an hour and when you leave the app. It shares its forecast with the app, and whichever of the two finds it over two hours old updates it, as soon as Android lets it.
- **Light or dark.** The app goes with your phone, or stays light or dark if you say so in the settings or on the map. Widgets always go with the phone.
- **More than one design.** Classic is Barry's handwriting on a living sky. Teletext is page 100 of an old television. Pixel is a loch made of dots, four colours at a time. Material is Google's Material 3 Expressive, in the colours of your wallpaper on Android 12 and later. One UI is laid out like Samsung's phones: look at the top, touch below it. ASCII is a page off a line printer, with the weather drawn in letters. Split-flap is a departures board: the weather is a wall of small flaps, and words and numbers turn when they change. Every design has a light and a dark look, and its widgets change with the phone, at once on Android 12 and later, and at the next drawing before that. The forecast and day pages of Material, One UI, ASCII and Split-flap follow the phone's font size. Pick one in the settings, and the widgets change with it.
- **Your choice of source:** Open-Meteo, MET Norway or the US National Weather Service. One is used at a time. You can also point it at your own Open-Meteo server.
- **No jokes when it matters.** A severe official warning is shown in plain print, with what to do. Warnings come from the US National Weather Service only for now.

There are no ads, accounts, analytics or Google services.

## Privacy

- Location is optional and approximate only. The town's name is looked up on the phone.
- The forecast source you picked receives your coordinates, rounded to about a kilometre.
- With a widget on your home screen, the forecast is also downloaded in the background, about every two hours, or more often after a failure. Not while Battery Saver is on. Your location is only looked up while the app is open.
- City searches go to Open-Meteo.
- The map's weather comes from this project's own GitHub Pages, cut into pieces about 1,000 to 5,000 km wide, so GitHub can tell roughly which part of the world you look at. The street map asks OpenFreeMap and the satellite map asks VersaTiles for the places on screen. A map drawn like a design is built in too, and asks nobody until you zoom in towards streets: once a phone's screen shows less than about 450 km from side to side, or a larger screen somewhat more, it asks OpenFreeMap for the places on screen. The dark map is all built in and asks nobody, at any zoom.
- Your cities and settings stay on the phone, and are left out of Android's cloud backup.

## Install

Download the APK from [Releases](https://github.com/bitmvk/weather-not/releases), open it on your phone, and allow installing from that app when Android asks. It needs Android 8 or newer and a 64-bit ARM phone, which is nearly every phone since about 2017.

## Build

The app is written in Rust with [Rune](https://github.com/anomalyco/rune), a GPU user interface framework. You need Rust (`rust-toolchain.toml` picks the version), the Android SDK with an NDK, and the Kotlin command-line compiler.

`.cargo/config.toml` builds through `sccache` and links on the computer with `clang` and `mold`, so all three must be on the PATH.

```sh
rustup target add aarch64-linux-android
cargo install --git https://github.com/anomalyco/rune --rev 68dca8696627c4f45630ce996de2223a16281294 rune-cli
python3 tools/release.py dist
```

`tools/release.py` runs `rune android build` with the folders of your computer taken out of the paths that Rust writes into the app, and fails if the APK still holds your user name or one of those folders. Without a signing key the APK gets a debug signature, which is fine for your own phone.

The release settings in `Cargo.toml` make the app small. Linking is `thin`, because `fat` needs over 5 GB of memory. Dependencies are built for size (`z`), except what runs in every frame: Rune at `s`, as a frame of the map takes twice as long at `z`, and what paints the map at `3`.

It also runs on a computer, which is the quickest way to work on it:

```sh
cargo run                                  # in a window
cargo run -- --list-scenes                 # made-up weather to try
cargo run -- --scene rain --snap rain.png --size 360x800 --settle
cargo run --example fetch                  # ask every source for a real forecast
cargo run --example map -- some-folder     # download the map's weather and paint it
cargo run --example widget -- some-folder  # draw the widgets with made-up weather
python3 tools/previews.py                  # draw their pictures for Android's list
python3 tools/design_pictures.py           # draw the small pictures of the designs and their maps for Settings
python3 tools/design_pictures.py --maps    # those of the street and satellite maps, from the network
cargo test
```

### Where things are

| Path | What is in it |
| --- | --- |
| `src/weather/` | The sources, and one shared shape for their forecasts |
| `src/map/` | The map's weather, what lies under it, and painting both |
| `tools/weather.py` | The job that prepares the map's weather, see below |
| `src/barry/` | Deciding what the weather is about, and every line Barry has, in `script/` |
| `src/report.rs` | What there is to say about a forecast, in numbers and words, for every design |
| `src/ui/design/` | The designs, a folder for each. Material and One UI share `grouped/` |
| `src/appearance.rs` | Light or dark, and the colours of the wallpaper, as the phone reports them, and the choice that goes before the phone |
| `src/ui/app/` | What the app remembers, and what every press, link and finished download does to it |
| `src/ui/` | The other screens and the widgets |
| `lint/` | The check that fails the build on a comment |
| `tools/fonts.py`, `tools/cities.py`, `tools/map.py` | Make the small fonts, town list and coastlines that are built into the app |
| `android/` | The manifest, the icon and the small Kotlin part that finds the phone and puts the widgets on the home screen |

### Adding a design

A design draws the whole forecast its own way. Make a folder in `src/ui/design/` with a `Design` in it, and add it to `DESIGNS` in `src/ui/design/mod.rs`. Settings then offers it, and the tests run it through every kind of weather. It gets a `Report`, which has everything worked out already, so it is only about looks. Only `home`, the forecast's page, has to be new. Its scrolling part has the key `forecast`, and each of the next 24 hours has `hour` and its start as its key, so that a widget can open the app at an hour; the hour in `State::hour` shows its details. An `id` is what settings are saved with, so it never changes:

```rust
pub const DESIGN: Design = Design {
    id: "poster",
    name: "Poster",
    about: "One big number.",
    home,
    ..classic::DESIGN
};
```

What is left out looks like Classic. `small_picture_by_day_and_by_night` is what people choose the design by, one for its light look and one for its dark one: name the scenes `poster-small-picture` and `poster-small-picture-dark` in `src/ui/demo.rs`, start with copies of another design's two files in `assets/designs/`, and `tools/design_pictures.py` draws yours over them. `tools/release.py` stops if a design no longer looks like its picture. `map_by_day_and_by_night` is how the map draws land, sea and names: a `Look` for the light and one for the dark. Its `lens` is a shader that colours every frame of the map from what lies under it, with the functions of `src/ui/map/lens.wgsl`: `colors_from_afar` and `colors_among_streets`. Its own `small_picture` lies in `assets/maps/`, from the scene `poster-small-map`. `is_dark_behind_the_clock` says whether the top of the page is dark, so that the phone's clock and battery stay readable: `as_dark_as_the_page` will do unless a sky of your own lies there. A `theme` changes the colours, letters and corners of the settings, the city list and the map's buttons, a `step` runs before every frame for what moves by itself, and a `widget` draws the ones on the home screen: `cargo run --example widget -- some-folder all all all all all all poster` shows them.

### The map's weather

[A scheduled job](.github/workflows/weather.yml) runs [`tools/weather.py`](tools/weather.py) about three times an hour and keeps a week of what is over. It takes the forecasts of ECMWF and ICON, NOAA's satellite data and the list of tropical storms for the whole world, cuts them into small pictures, and puts them on GitHub Pages, where the app gets the few it needs. So that the map does not jump where the forecast begins, the wind carries the last satellite picture into its first six hours, and the forecast is made to have as much rain and cloud as satellites see. Outside the tropics that wears off for rain, because satellites miss drizzle and snow. Every run starts the next one 20 minutes later, because GitHub's own schedule is not reliable; cancel the waiting run to stop it. A fork needs its own: switch on Pages with "GitHub Actions" as the source, add an environment called `pause` with a wait timer of 20 minutes, and change `SERVER` in `src/map/weather.rs`. GitHub pauses scheduled jobs in a repository without any activity for 60 days.

## Credits

- Forecasts from [Open-Meteo](https://open-meteo.com/) (CC BY 4.0; its free server is for non-commercial use), [MET Norway](https://api.met.no/) (CC BY 4.0) and the [US National Weather Service](https://www.weather.gov/) (public domain).
- The map's forecast is based on data and products of the [European Centre for Medium-Range Weather Forecasts (ECMWF)](https://www.ecmwf.int/), © 2026 ECMWF, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), cut, rounded, blended in time and matched to what satellites see. It also fills in the past clouds near the poles, where the satellites do not see. ECMWF does not accept any liability for errors or omissions in it.
- The map's rain and clouds for the next three days are based on ICON, a forecast of the [Deutscher Wetterdienst](https://www.dwd.de/) (German weather service), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), cut, rounded, laid out on another grid and matched to what satellites see.
- Tropical storms from the US National Hurricane Center and the Joint Typhoon Warning Center, as listed by [NOAA](https://registry.opendata.aws/noaa-gfs-bdp-pds/). Where they are heading is from ECMWF.
- Rain and clouds seen by satellites from NOAA: the [Enterprise Rain Rate](https://registry.opendata.aws/noaa-ghe/) and the [Global Mosaic of Geostationary Satellite Imagery](https://registry.opendata.aws/noaa-gmgsi/). NOAA does not endorse this app.
- The street map, and the streets on a map drawn like a design, from [OpenFreeMap](https://openfreemap.org/), © [OpenMapTiles](https://openmaptiles.org/), data from [OpenStreetMap](https://www.openstreetmap.org/copyright). The satellite map from [VersaTiles](https://versatiles.org/sources/): Copernicus Sentinel-2, NASA Blue Marble and European mapping agencies.
- Coasts, borders, lakes and the towns on the map from [Natural Earth](https://www.naturalearthdata.com/) (public domain), thinned out by [`tools/map.py`](tools/map.py).
- Town names from [GeoNames](https://www.geonames.org/) (CC BY 4.0), cut down to name, country, position and time zone.
- Fonts: Archivo, Google Sans Flex, Inter, Cousine, Newsreader, Libre Franklin, Nothing You Could Do, Just Me Again Down Here, Gloria Hallelujah, Protest Revolution, Jersey 10, League Gothic and Spectral (SIL Open Font License), Yellowtail (Apache License 2.0), and [Bedstead](https://bjh21.me.uk/bedstead/) (public domain). Their licences are in [`assets/fonts/licences`](assets/fonts/licences).

## Licence

[GNU General Public License, version 3](LICENSE).

Created in [T3 Code](https://t3.codes).

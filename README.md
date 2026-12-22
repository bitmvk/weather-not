<img src="assets/icon.svg" width="64" height="64" alt="">

# weather not

A weather app for Android, presented by Barry, a television weatherman who was fired live on air over his ratings.

He writes the headline by hand, in a different hand every time, and he is as rude as you let him be. Under the jokes is a dense, proper forecast.

![The headline in Barry's handwriting, the hours with one open, a hot day, and the page of a single day](assets/screens.png)

> **This is an early test version.** Expect rough edges.

## What it does

- **Barry, at four levels.** On air is clean. Off air swears at the weather. Drunk is filthy and aims it at you. Fired is very dark: his breakdown, his suicide attempt and the hospital all come up. You choose on first launch and can change it any time.
- **The next 24 hours at a glance**, running down the page. The light of each time of day falls in from the left, and rain rises from the right edge. A band around the temperature line shows where it will land eight times in ten, where the source says so: everywhere with Open-Meteo, in the Nordics with MET Norway. Tap an hour and a bubble beside it tells you more; hold the temperature line and the bubble follows your finger.
- **The week.** Tap a day to open its own page, with that day's sky, hours and details.
- **The map.** Rain, clouds, temperature and wind for the whole world, from now to five days ahead. Clouds start with six hours of real satellite pictures; everything else is a forecast, not radar. Slide down the right edge to move through time.
- **Your choice of source:** Open-Meteo, MET Norway or the US National Weather Service. One is used at a time. You can also point it at your own Open-Meteo server.
- **No jokes when it matters.** A severe official warning is shown in plain print, with what to do. Warnings come from the US National Weather Service only for now.

There are no ads, accounts, analytics or Google services.

## Privacy

- Location is optional and approximate only. The town's name is looked up on the phone.
- The forecast source you picked receives your coordinates, rounded to about a kilometre.
- City searches go to Open-Meteo.
- The map downloads whole-world layers from NOAA, so nobody learns which part of it you look at. One step in time is about half a megabyte.
- Your cities and settings stay on the phone, and are left out of Android's cloud backup.

## Install

Download the APK from [Releases](https://github.com/bitmvk/weather-not/releases), open it on your phone, and allow installing from that app when Android asks. It needs Android 8 or newer and a 64-bit ARM phone, which is nearly every phone since about 2017.

## Build

The app is written in Rust with [Rune](https://github.com/anomalyco/rune), a GPU user interface framework. You need Rust (`rust-toolchain.toml` picks the version), the Android SDK with an NDK, and the Kotlin command-line compiler.

`.cargo/config.toml` builds through `sccache` and links on the computer with `clang` and `mold`, so all three must be on the PATH.

```sh
rustup target add aarch64-linux-android
cargo install --git https://github.com/anomalyco/rune --rev 0fcaae165aa0fbbc12f1259894cecd0ba3f49250 rune-cli
rune android build --release --compact --abi arm64-v8a -o dist
```

Without a signing key the APK gets a debug signature, which is fine for your own phone.

It also runs on a computer, which is the quickest way to work on it:

```sh
cargo run                                  # in a window
cargo run -- --list-scenes                 # made-up weather to try
cargo run -- --scene rain --snap rain.png --size 360x800 --settle
cargo run --example fetch                  # ask every source for a real forecast
cargo run --example map -- some-folder     # download the map's layers and paint them
cargo test
```

### Where things are

| Path | What is in it |
| --- | --- |
| `src/weather/` | The sources, and one shared shape for their forecasts |
| `src/map/` | The map's layers, and painting them over the land |
| `src/barry/` | Deciding what the weather is about, and every line Barry has |
| `src/ui/` | The screens |
| `android/` | The manifest, the icon and the small Kotlin part that finds the phone |

## Credits

- Forecasts from [Open-Meteo](https://open-meteo.com/) (CC BY 4.0), [MET Norway](https://api.met.no/) (CC BY 4.0) and the [US National Weather Service](https://www.weather.gov/) (public domain).
- The map's weather from [NOAA](https://registry.opendata.aws/noaa-gfs-bdp-pds/): the Global Forecast System, and the global satellite mosaic served by [nowCOAST](https://nowcoast.noaa.gov/). NOAA does not endorse this app.
- Coasts, borders, lakes and the towns on the map from [Natural Earth](https://www.naturalearthdata.com/) (public domain), thinned out by [`tools/map.py`](tools/map.py).
- Town names from [GeoNames](https://www.geonames.org/) (CC BY 4.0), cut down to name, country, position and time zone.
- Fonts: Archivo, Nothing You Could Do, Just Me Again Down Here, Gloria Hallelujah and Protest Revolution (SIL Open Font License), Yellowtail (Apache License 2.0). Their licences are in [`assets/fonts/licences`](assets/fonts/licences).

Barry is made up. If his worst days sound like yours, [Find A Helpline](https://findahelpline.com/) lists people to talk to in your country.

## Licence

[GNU General Public License, version 3](LICENSE).

Created in [T3 Code](https://t3.codes).

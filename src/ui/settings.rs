use super::app::{Page, State};
use super::design::DESIGNS;
use super::map::theme;
use super::onboarding::units;
use super::theme::Theme;
use super::widget_page;
use crate::appearance::LightOrDark;
use crate::barry::Level;
use crate::map_choice::{DrawnLike, Surface};
use crate::units::{
    Clock, SetOfUnits, UnitOfDistance, UnitOfPressure, UnitOfRain, UnitOfTemperature, UnitOfWind, Units,
};
use crate::weather::{Source, open_meteo};
use rune::{Cx, El, col, row};

const CODE: &str = "https://github.com/bitmvk/weather-not";

pub fn view(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let about = t.link("Licences and credits", |s, _| s.open(Page::About));
    let version = concat!("weather not ", env!("CARGO_PKG_VERSION"), ". Free software under the GNU GPL, version 3.");
    let content = col()
        .gap(30.0)
        .child(t.section("Look").children(t.options([row_of_the_design(s, &t), row_of_the_map_theme(s, &t)])))
        .child(light_or_dark(s, &t))
        .child(t.section("Forecast").children(t.options(rows_of_the_forecast(s, &t))))
        .child(widget_page::list(s, &t))
        .child(t.section("About").children(t.options([about])).child(t.note(version)));
    t.page(cx, "Settings", "settings", content)
}

fn rows_of_the_forecast(s: &State, t: &Theme) -> [El; 4] {
    let units = s.units();
    let set = SetOfUnits::ALL.into_iter().find(|set| set.units() == units).map_or("Your own", SetOfUnits::name);
    [
        t.link_and_about("Barry", &barry_in_a_few_words(s), |s, _| s.open(Page::Barry)),
        t.link_and_about("What is shown", "In the hours, the week and a day", |s, _| s.open(Page::PlacesForFacts)),
        t.link_and_about("Units", &format!("{set}: {}", units.about()), |s, _| s.open(Page::Units)),
        t.link_and_about("Forecast source", s.settings.source.name(), |s, _| s.open(Page::Source)),
    ]
}

fn barry_in_a_few_words(s: &State) -> String {
    let level = s.level().name();
    match (s.design().is_handwritten, s.settings.always_print) {
        (false, _) => level.to_owned(),
        (true, false) => format!("{level}, in handwriting"),
        (true, true) => format!("{level}, in print"),
    }
}

pub fn barry(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let levels = Level::ALL.map(|level| {
        let about = format!("{} \u{201c}{}\u{201d}", level.about(), level.line_about_ordinary_rain());
        t.choice(level.name(), &about, s.level() == level, move |s, _| {
            s.set_level(level);
        })
    });
    let print_on = s.settings.always_print;
    let writing = || {
        t.section("His writing").children(t.options([
            t.choice("Handwriting", "A different hand each time he writes.", !print_on, |s, _| s.set_print(false)),
            t.choice("Always print", "Easier to read.", print_on, |s, _| s.set_print(true)),
        ]))
    };
    let content = col()
        .gap(30.0)
        .child(t.section("How rude is he?").children(t.options(levels)))
        .children(s.design().is_handwritten.then(writing));
    t.page(cx, "Barry", "barry", content)
}

pub fn source(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let sources = Source::ALL.map(|source| {
        t.choice(source.name(), source.about(), s.settings.source == source, move |s, _| s.set_source(source))
    });
    let own_server = || {
        t.section("Your own server")
            .child(t.note("Running your own Open-Meteo server? Put its address here."))
            .child(t.field(&s.server, open_meteo::PUBLIC_SERVER, |s| &mut s.server))
    };
    let content = col()
        .gap(30.0)
        .child(col().w_full().gap(t.between_options()).children(t.options(sources)))
        .children((s.settings.source == Source::OpenMeteo).then(own_server));
    t.page(cx, "Forecast source", "source", content)
}

fn light_or_dark(s: &State, t: &Theme) -> El {
    let chips = LightOrDark::ALL
        .map(|one| t.chip(one.name(), s.settings.light_or_dark == one, move |s, _| s.set_light_or_dark(one)));
    t.section("Light or dark")
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips))
        .child(t.note("For the app and its map. Widgets always go with the phone."))
}

fn row_of_the_design(s: &State, t: &Theme) -> El {
    let design = s.design();
    let small_picture = s.small_pictures.of(design, s.appearance().is_dark);
    t.link_with_a_picture(
        &small_picture,
        ["Design", &format!("{}. {}", design.name, design.about)],
        &format!("Design, {}", design.name),
        |s, _| s.open(Page::Designs),
    )
}

pub fn designs(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let designs = DESIGNS.iter().map(|design| {
        let small_picture = s.small_pictures.of(design, s.appearance().is_dark);
        let is_picked = std::ptr::eq(design, s.design());
        t.choice_by_a_picture(&small_picture, design.name, is_picked, |s, _| s.set_design(design.id))
    });
    t.page(cx, "Design", "designs", t.options_in_two_columns(designs))
}

fn row_of_the_map_theme(s: &State, t: &Theme) -> El {
    let name = theme::name_of(s.settings.map_surface, s);
    let about =
        if s.is_map_drawn_like(&DrawnLike::TheDesign) { format!("{name}, like the design") } else { name.to_owned() };
    let small_picture = s.small_pictures.of_a_map(s.map_style());
    t.link_with_a_picture(&small_picture, ["Map theme", &about], &format!("Map theme, {about}"), |s, _| {
        s.open(Page::MapThemes)
    })
}

pub fn map_themes(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let about = format!("Now {}. Change the design and the map changes with it.", s.design().name);
    let follows = s.is_map_drawn_like(&DrawnLike::TheDesign);
    let follow = t.choice("Follow the design", &about, follows, |s, _| s.draw_the_map_like(DrawnLike::TheDesign));
    let drawn = |name: &str, like: DrawnLike| {
        let small_picture = s.small_pictures.of_a_map(s.style_of_a_map_drawn_like(&like));
        let is_picked = s.is_map_drawn_like(&like);
        t.choice_by_a_picture(&small_picture, name, is_picked, move |s, _| s.draw_the_map_like(like.clone()))
    };
    let designs = DESIGNS.iter().map(|design| drawn(design.name, DrawnLike::Always(design.id.to_owned())));
    let dark = drawn(theme::NAME_OF_THE_DARK_MAP, DrawnLike::Dark);
    let others = [Surface::Street, Surface::Satellite].map(|surface| {
        let small_picture = s.small_pictures.of_a_map(s.style_of_a_map_on(surface));
        let is_picked = s.settings.map_surface == surface;
        t.choice_by_a_picture(&small_picture, theme::name_of(surface, s), is_picked, move |s, _| {
            s.show_the_map_on(surface);
        })
    });
    let content = col()
        .gap(30.0)
        .child(col().w_full().children(t.options([follow])))
        .child(t.section("Always the same").child(t.options_in_two_columns(designs.chain([dark]))))
        .child(t.section("Streets and satellite").child(t.options_in_two_columns(others)));
    t.page(cx, "Map theme", "map themes", content)
}

pub fn all_units(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let now = s.units();
    let section =
        |title: &str, chips: Vec<El>| t.section(title).child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(chips));
    fn chips<T: Copy + PartialEq + 'static>(
        t: &Theme,
        all: impl IntoIterator<Item = T>,
        name: fn(T) -> &'static str,
        chosen: T,
        with: impl Fn(T) -> Units,
    ) -> Vec<El> {
        let chip = |one: T| {
            let units = with(one);
            t.chip(name(one), one == chosen, move |s, _| s.set_units(units))
        };
        all.into_iter().map(chip).collect()
    }
    let temperatures = chips(t, UnitOfTemperature::ALL, UnitOfTemperature::name, now.temperature, |temperature| {
        Units { temperature, ..now }
    });
    let winds = chips(t, UnitOfWind::ALL, UnitOfWind::name, now.wind, |wind| Units { wind, ..now });
    let rains = chips(t, UnitOfRain::ALL, UnitOfRain::name, now.rain, |rain| Units { rain, ..now });
    let pressures =
        chips(t, UnitOfPressure::ALL, UnitOfPressure::name, now.pressure, |pressure| Units { pressure, ..now });
    let distances =
        chips(t, UnitOfDistance::ALL, UnitOfDistance::name, now.distance, |distance| Units { distance, ..now });
    let clocks = chips(t, Clock::ALL, Clock::name, now.clock, |clock| Units { clock, ..now });
    let content = col()
        .gap(26.0)
        .child(t.section("All at once").child(units(s, t)))
        .child(section("Temperature", temperatures))
        .child(section("Wind", winds))
        .child(section("Rain and snow", rains))
        .child(section("Pressure", pressures))
        .child(section("Distance", distances))
        .child(section("Clock", clocks));
    t.page(cx, "Units", "units", content)
}

pub fn alerts(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let alerts = s.forecast().map(|f| f.alerts.clone()).unwrap_or_default();
    let body = |words: &str| {
        t.print(rejoin_lines_broken_for_a_teleprinter(words), 15.5, 400.0, t.soft_ink(0.92)).wrap().w_full()
    };
    let items = alerts.iter().map(|alert| {
        let title_in_print_as_it_is_serious = t.print(&alert.title, 22.0, 800.0, t.ink).wrap().w_full();
        let mut item = col().w_full().gap(8.0).child(title_in_print_as_it_is_serious).child(t.note(&alert.sender));
        if !alert.advice.is_empty() {
            item = item.child(t.print("What to do", 16.0, 700.0, t.ink)).child(body(&alert.advice));
        }
        item.child(t.print("Details", 16.0, 700.0, t.ink)).child(body(&alert.text))
    });
    t.page(cx, "Warnings", "alerts", col().gap(30.0).children(items))
}

fn rejoin_lines_broken_for_a_teleprinter(text: &str) -> String {
    text.split("\n\n").map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n\n")
}

pub fn about(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let web = |words: &str, url: &'static str| {
        t.link(words, move |_, tx| {
            let _ = tx.open_url(url);
        })
    };
    let sources = Source::ALL.map(|source| web(source.name(), source.licence_page()));
    let content = col()
        .gap(26.0)
        .child(
            t.section("The app")
                .child(t.note("weather not is free software: you can use, change and share it under the GNU General Public License, version 3."))
                .child(web("Source code", CODE)),
        )
        .child(
            t.section("Forecasts")
                .child(t.note(
                    "Open-Meteo and MET Norway share their data under the Creative Commons Attribution 4.0 licence. \
                     Data from the US National Weather Service is in the public domain. The app averages and rounds it.",
                ))
                .children(sources),
        )
        .child(
            t.section("The map")
                .child(t.note(
                    "The forecast on the map is based on data and products of the European Centre for Medium-Range Weather \
                     Forecasts (ECMWF), \u{a9} 2026 ECMWF, published under the Creative Commons Attribution 4.0 licence. \
                     ECMWF does not accept any liability for errors or omissions in it. Rain and clouds for the next \
                     three days come from the ICON model of Deutscher Wetterdienst (DWD), under the same licence. Rain and \
                     clouds that were seen come from NOAA, the US weather agency, which works them out from the world's \
                     weather satellites. This project cuts all of it into small pictures, rounds them and blends them in \
                     time. Humidity is worked out from ECMWF's temperature and dew point, and how it feels from \
                     its temperature, humidity and wind.",
                ))
                .child(t.note(
                    "Tropical systems are listed by NOAA, with positions from the US National Hurricane Center and the \
                     Joint Typhoon Warning Center. Where they are expected comes from ECMWF's forecast. It is no official \
                     warning. None of these agencies endorses this app.",
                ))
                .child(web("ECMWF", "https://www.ecmwf.int/"))
                .child(web("DWD's open data", "https://www.dwd.de/EN/ourservices/opendata/opendata.html"))
                .child(web("NOAA's satellite rain", "https://registry.opendata.aws/noaa-ghe/"))
                .child(web("NOAA's satellite pictures", "https://registry.opendata.aws/noaa-gmgsi/"))
                .child(t.note(
                    "The street map is OpenFreeMap's, \u{a9} OpenMapTiles, with data from OpenStreetMap's contributors. \
                     The satellite map is VersaTiles', from Copernicus Sentinel-2 and NASA's Blue Marble, and from national \
                     mapping agencies in Europe. Seen from afar, the coasts, borders and towns of every other map are \
                     Natural Earth's, in the public domain. Seen up close, their streets are those of the street map.",
                ))
                .child(web("OpenStreetMap", "https://www.openstreetmap.org/copyright"))
                .child(web("OpenFreeMap", "https://openfreemap.org/"))
                .child(web("VersaTiles", "https://versatiles.org/sources/"))
                .child(web("Natural Earth", "https://www.naturalearthdata.com/")),
        )
        .child(
            t.section("Town names")
                .child(t.note("The list used to name your location comes from GeoNames, under Creative Commons Attribution 4.0."))
                .child(web("GeoNames", "https://www.geonames.org/")),
        )
        .child(
            t.section("Type")
                .child(t.note(
                    "Archivo, Google Sans Flex, Inter, Cousine, Newsreader, Libre Franklin, Nothing You Could Do, Just Me Again Down Here, \
                     Gloria Hallelujah, Protest Revolution, Jersey 10, League Gothic and Spectral are used under the SIL Open Font License. Yellowtail is used under \
                     the Apache License 2.0. Bedstead, the letters of teletext, is by Ben Harris, in the public domain.",
                ))
                .child(web("Licences in full", "https://github.com/bitmvk/weather-not/tree/main/assets/fonts/licences")),
        )
        .child(
            t.section("Barry").child(t.note("Barry Metric is made up. Any resemblance to a real weatherman is the weatherman's fault.")),
        );
    t.page(cx, "Licences and credits", "about", content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_survive_when_lines_are_rejoined() {
        assert_eq!(
            rejoin_lines_broken_for_a_teleprinter("* WHAT...Snow\nexpected.\n\n* WHERE...Here."),
            "* WHAT...Snow expected.\n\n* WHERE...Here."
        );
    }
}

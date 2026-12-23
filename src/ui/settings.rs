//! Settings and the plain pages behind it.

use super::app::{Page, State};
use super::bar::field;
use super::forecast::{headline, taste};
use super::onboarding::units;
use super::palette::WHITE;
use super::parts::{Icon, Press, chip, choice, heading, note, page, print};
use super::sky::Look;
use crate::barry::{DayTale, Facts, Level, Scene, WeekTale, fill_say, lines};
use crate::weather::Source;
use rune::{Cx, El, Tx, col, el, row};

const CODE: &str = "https://github.com/bitmvk/weather-not";

pub fn view(s: &State, cx: &Cx<State>) -> El {
    let levels = Level::ALL.map(|level| {
        choice(
            level.name(),
            &format!("{} \u{201c}{}\u{201d}", level.about(), taste(level)),
            s.level() == level,
            move |s, _| {
                s.set_level(level);
            },
        )
    });
    let same = chip("As in the app", s.settings.widget_level.is_none(), |s, _| s.set_widget_level(None));
    let widget_levels = Level::ALL.map(|level| {
        chip(level.name(), s.settings.widget_level == Some(level), move |s, _| s.set_widget_level(Some(level)))
    });
    let print_on = s.settings.always_print;
    let writing = [
        choice("Handwriting", "A different hand each time he writes.", !print_on, |s, _| s.set_print(false)),
        choice("Always print", "Easier to read.", print_on, |s, _| s.set_print(true)),
    ];
    let sources = Source::ALL.map(|source| {
        choice(source.name(), source.about(), s.settings.source == source, move |s, _| s.set_source(source))
    });
    let mut source = section("Forecast source").children(sources);
    if s.settings.source == Source::OpenMeteo {
        source = source.child(note("Running your own Open-Meteo server? Put its address here.")).child(field(
            &s.server,
            "https://api.open-meteo.com",
            |s| &mut s.server,
        ));
    }
    let content =
        col()
            .gap(30.0)
            .child(section("How rude is Barry?").children(levels))
            .child(
                section("On the home screen")
                    .child(note("How rude he is on the widget, where other people can see him."))
                    .child(row().w_full().flex_wrap().gaps(8.0, 8.0).child(same).children(widget_levels)),
            )
            .child(section("His writing").children(writing))
            .child(section("Units").child(units(s)))
            .child(source)
            .child(
                section("Developer options")
                    .child(link("All of Barry's lines", |s, _| s.open(Page::Lines)))
                    .child(note("Every line at every level. Tap one to see it on a sky.")),
            )
            .child(section("About").child(link("Licences and credits", |s, _| s.open(Page::About))).child(note(
                concat!("weather not ", env!("CARGO_PKG_VERSION"), ". Free software under the GNU GPL, version 3."),
            )));
    page(cx, "Settings", "settings", content)
}

fn section(title: &str) -> El {
    col().w_full().gap(8.0).child(heading(title))
}

/// A row that opens something.
fn link(words: &str, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .w_full()
        .min_h(54.0)
        .px(16.0)
        .items_center()
        .justify_between()
        .radius(18.0)
        .fill(WHITE.alpha(0.07))
        .role("button")
        .press_scale(0.98)
        .tap(press)
        .child(print(words, 17.0, 600.0, WHITE).shrink())
        .child(Icon::Right.draw(18.0, WHITE))
}

/// Every line Barry has at one level, filled in with made-up weather.
pub fn all_lines(s: &State, cx: &Cx<State>) -> El {
    let level = s.lines_level;
    let facts = Facts::sample(s.units());
    let levels = Level::ALL.map(|l| chip(l.name(), level == l, move |s, _| s.lines_level = l));
    let scenes = Scene::ALL.map(|scene| {
        chip(scene.name(), s.lines_scene == Some(scene), move |s, _| {
            s.lines_scene = if s.lines_scene == Some(scene) { None } else { Some(scene) };
        })
    });
    let mut groups: Vec<El> = Vec::new();
    for scene in Scene::ALL.into_iter().filter(|&scene| s.lines_scene.is_none_or(|only| only == scene)) {
        let says = lines::hero(scene)[level as usize];
        let rows = says.iter().enumerate().filter_map(|(i, say)| {
            let (head, tail) = fill_say(say, &facts)?;
            let row = said()
                .key(format!("{} {i}", level.name()))
                .role("button")
                .press_scale(0.98)
                .tap(move |s, _| s.open(Page::Preview(scene, i)));
            Some(row.child(line(&head.join(" "), true)).child(line(&tail, false)))
        });
        groups.push(group(scene.name(), says.len()).children(rows));
    }
    // The smaller lines belong to a day or a week, not to one of the scenes above.
    if s.lines_scene.is_none() {
        let plain = |name: &str, table: &[&str]| {
            let rows =
                table.iter().filter_map(|words| facts.fill(words)).map(|words| said().child(line(&words, false)));
            group(name, table.len()).children(rows.collect::<Vec<_>>())
        };
        let l = level as usize;
        groups.extend(
            DayTale::ALL
                .map(|tale| plain(&format!("Next 24 hours: {}", tale.name().to_lowercase()), lines::hours(tale)[l])),
        );
        groups.extend(
            WeekTale::ALL.map(|tale| plain(&format!("Week: {}", tale.name().to_lowercase()), lines::week(tale)[l])),
        );
        for (name, table) in [
            ("Loading", &lines::LOADING),
            ("No connection", &lines::OFFLINE),
            ("Place not covered", &lines::NOT_COVERED),
        ] {
            let rows = table[l].iter().filter_map(|say| fill_say(say, &facts));
            let rows = rows.map(|(head, tail)| said().child(line(&head.join(" "), true)).child(line(&tail, false)));
            groups.push(group(name, table[l].len()).children(rows.collect::<Vec<_>>()));
        }
        groups.push(group("During a severe warning", 1).child(said().child(line(lines::SERIOUS, false))));
    }
    let content = col()
        .gap(14.0)
        .child(note("Times, temperatures and days are made up. Tap a headline to see it on a sky."))
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(levels))
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(scenes))
        .children(groups);
    page(cx, "All of Barry's lines", "lines", content)
}

fn group(name: &str, count: usize) -> El {
    col().key(format!("group {name}")).w_full().pt(10.0).gap(6.0).child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(print(name, 18.0, 800.0, WHITE).wrap().shrink())
            .child(print(count.to_string(), 14.0, 400.0, WHITE.alpha(0.7))),
    )
}

fn said() -> El {
    col().w_full().px(14.0).py(11.0).gap(2.0).radius(14.0).fill(WHITE.alpha(0.07))
}

fn line(words: &str, strong: bool) -> El {
    let (size, weight, alpha) = if strong { (16.5, 700.0, 1.0) } else { (15.0, 400.0, 0.85) };
    print(words, size, weight, WHITE.alpha(alpha)).wrap().w_full()
}

/// One line on its sky, exactly as the forecast would show it.
pub fn preview(s: &State, cx: &Cx<State>, scene: Scene, index: usize) -> El {
    let [top, _, bottom, _] = cx.safe_area();
    let look = Look::sample(scene);
    let facts = Facts::sample(s.units());
    let say = &lines::hero(scene)[s.lines_level as usize][index];
    let (head, tail) = fill_say(say, &facts).unwrap_or_default();
    let ink = look.ink();
    el().key("preview")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(look.sky.into())
        .child(look.draw(!cx.is_reduced_motion()))
        .child(
            headline(s, &head, &tail, &look, [cx.window_size().0, top + 60.0])
                .absolute(0.0, 0.0)
                .tap(|s, _| s.rewrite_hand()),
        )
        .child(row().pin(Some(24.0), None, Some(24.0), Some(bottom + 26.0)).justify_center().child(print(
            if s.settings.always_print {
                String::new()
            } else {
                format!("{}. Tap the words for another hand.", s.hand().name)
            },
            14.5,
            400.0,
            ink,
        )))
        .child(
            el().absolute(10.0, top + 6.0)
                .size(48.0, 48.0)
                .center()
                .role("button")
                .label("Close")
                .tap(|s, _| {
                    s.back();
                })
                .child(Icon::Close.draw(24.0, ink)),
        )
}

/// Official warnings in full.
pub fn alerts(s: &State, cx: &Cx<State>) -> El {
    let alerts = s.forecast().map(|f| f.alerts.clone()).unwrap_or_default();
    let body = |words: &str| print(unwrap(words), 15.5, 400.0, WHITE.alpha(0.92)).wrap().w_full();
    let items = alerts.iter().map(|alert| {
        let mut item = section(&alert.title).child(note(&alert.sender));
        if !alert.advice.is_empty() {
            item = item.child(print("What to do", 16.0, 700.0, WHITE)).child(body(&alert.advice));
        }
        item.child(print("Details", 16.0, 700.0, WHITE)).child(body(&alert.text))
    });
    page(cx, "Warnings", "alerts", col().gap(30.0).children(items))
}

/// Joins lines that were broken for a teleprinter, keeping real paragraphs.
fn unwrap(text: &str) -> String {
    text.split("\n\n").map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n\n")
}

pub fn about(cx: &Cx<State>) -> El {
    let web = |words: &str, url: &'static str| {
        link(words, move |_, tx| {
            let _ = tx.open_url(url);
        })
    };
    let sources = Source::ALL.map(|source| web(source.name(), source.link()));
    let content = col()
        .gap(26.0)
        .child(
            section("The app")
                .child(note("weather not is free software: you can use, change and share it under the GNU General Public License, version 3."))
                .child(web("Source code", CODE)),
        )
        .child(
            section("Forecasts")
                .child(note(
                    "Open-Meteo and MET Norway share their data under the Creative Commons Attribution 4.0 licence. \
                     Data from the US National Weather Service is in the public domain. The app averages and rounds it.",
                ))
                .children(sources),
        )
        .child(
            section("The map")
                .child(note(
                    "The forecast on the map is based on data and products of the European Centre for Medium-Range Weather \
                     Forecasts (ECMWF), \u{a9} 2026 ECMWF, published under the Creative Commons Attribution 4.0 licence. \
                     ECMWF does not accept any liability for errors or omissions in it. Rain and clouds for the next \
                     three days come from the ICON model of Deutscher Wetterdienst (DWD), under the same licence. Rain and \
                     clouds that were seen come from NOAA, the US weather agency, which works them out from the world's \
                     weather satellites. This project cuts all of it into small pictures, rounds them and blends them in \
                     time. Humidity is worked out from ECMWF's temperature and dew point, and how it feels from \
                     its temperature, humidity and wind.",
                ))
                .child(note(
                    "Tropical systems are listed by NOAA, with positions from the US National Hurricane Center and the \
                     Joint Typhoon Warning Center. Where they are expected comes from ECMWF's forecast. It is no official \
                     warning. None of these agencies endorses this app.",
                ))
                .child(web("ECMWF", "https://www.ecmwf.int/"))
                .child(web("DWD's open data", "https://www.dwd.de/EN/ourservices/opendata/opendata.html"))
                .child(web("NOAA's satellite rain", "https://registry.opendata.aws/noaa-ghe/"))
                .child(web("NOAA's satellite pictures", "https://registry.opendata.aws/noaa-gmgsi/"))
                .child(note(
                    "The street map is OpenFreeMap's, \u{a9} OpenMapTiles, with data from OpenStreetMap's contributors. \
                     The satellite map is VersaTiles', from Copernicus Sentinel-2 and NASA's Blue Marble, and from national \
                     mapping agencies in Europe. On the dark map, coasts, borders and towns are Natural Earth's, in the \
                     public domain.",
                ))
                .child(web("OpenStreetMap", "https://www.openstreetmap.org/copyright"))
                .child(web("OpenFreeMap", "https://openfreemap.org/"))
                .child(web("VersaTiles", "https://versatiles.org/sources/"))
                .child(web("Natural Earth", "https://www.naturalearthdata.com/")),
        )
        .child(
            section("Town names")
                .child(note("The list used to name your location comes from GeoNames, under Creative Commons Attribution 4.0."))
                .child(web("GeoNames", "https://www.geonames.org/")),
        )
        .child(
            section("Type")
                .child(note(
                    "Archivo, Nothing You Could Do, Just Me Again Down Here, Gloria Hallelujah and Protest Revolution are \
                     used under the SIL Open Font License. Yellowtail is used under the Apache License 2.0.",
                ))
                .child(web("Licences in full", "https://github.com/bitmvk/weather-not/tree/main/assets/fonts/licences")),
        )
        .child(
            section("Barry").child(note("Barry Metric is made up. Any resemblance to a real weatherman is the weatherman's fault.")),
        );
    page(cx, "Licences and credits", "about", content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejoins_teleprinter_text() {
        assert_eq!(unwrap("* WHAT...Snow\nexpected.\n\n* WHERE...Here."), "* WHAT...Snow expected.\n\n* WHERE...Here.");
    }
}

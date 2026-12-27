use super::app::{Page, State};
use super::design::DESIGNS;
use super::map::theme;
use super::onboarding::units;
use super::palette::{WHITE, rgb};
use super::parts::{FeltPress, Icon};
use super::theme::{Surface as Ground, Theme};
use super::{what_is_shown, widget_page};
use crate::barry::lines::{self, LevelBlocks, Sayings};
use crate::barry::{DayTale, Facts, Level, Scene, Spoken, WeekTale};
use crate::map_choice::{DrawnLike, Surface};
use crate::units::{Clock, UnitOfDistance, UnitOfPressure, UnitOfRain, UnitOfTemperature, UnitOfWind, Units};
use crate::weather::{Source, open_meteo};
use rune::{Cx, El, col, el, row};

const CODE: &str = "https://github.com/bitmvk/weather-not";

pub fn view(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let design = s.design();
    let small_picture = s.small_pictures.of(design, s.appearance.is_dark);
    let levels = Level::ALL.map(|level| {
        t.choice(
            level.name(),
            &format!("{} \u{201c}{}\u{201d}", level.about(), level.line_about_ordinary_rain()),
            s.level() == level,
            move |s, _| {
                s.set_level(level);
            },
        )
    });
    let print_on = s.settings.always_print;
    let writing = [
        t.choice("Handwriting", "A different hand each time he writes.", !print_on, |s, _| s.set_print(false)),
        t.choice("Always print", "Easier to read.", print_on, |s, _| s.set_print(true)),
    ];
    let sources = Source::ALL.map(|source| {
        t.choice(source.name(), source.about(), s.settings.source == source, move |s, _| s.set_source(source))
    });
    let mut source = t.section("Forecast source").children(t.options(sources));
    if s.settings.source == Source::OpenMeteo {
        source = source.child(t.note("Running your own Open-Meteo server? Put its address here.")).child(t.field(
            &s.server,
            open_meteo::PUBLIC_SERVER,
            |s| &mut s.server,
        ));
    }
    let content = col()
        .gap(30.0)
        .child(t.section("Design").child(t.link_with_a_picture(
            &small_picture,
            [design.name, design.about],
            &format!("Design, {}", design.name),
            |s, _| s.open(Page::Designs),
        )))
        .child(t.section("Map theme").child(row_of_the_map_theme(s, &t)))
        .child(what_is_shown::rows(s, &t))
        .child(t.section("How rude is Barry?").children(t.options(levels)))
        .child(widget_page::list(s, &t))
        .children(s.design().is_handwritten.then(|| t.section("His writing").children(t.options(writing))))
        .child(t.section("Units").child(units(s, &t)).child(t.link("Each unit on its own", |s, _| s.open(Page::Units))))
        .child(source)
        .child(
            t.section("Developer options")
                .child(t.link("All of Barry's lines", |s, _| s.open(Page::Lines)))
                .child(t.note("Every line at every level. Tap one to see it big.")),
        )
        .child(t.section("About").child(t.link("Licences and credits", |s, _| s.open(Page::About))).child(t.note(
            concat!("weather not ", env!("CARGO_PKG_VERSION"), ". Free software under the GNU GPL, version 3."),
        )));
    t.page(cx, "Settings", "settings", content)
}

pub fn designs(s: &State, cx: &Cx<State>) -> El {
    let t = s.theme(cx);
    let designs = DESIGNS.iter().map(|design| {
        let small_picture = s.small_pictures.of(design, s.appearance.is_dark);
        let is_picked = std::ptr::eq(design, s.design());
        t.choice_by_a_picture(&small_picture, design.name, is_picked, |s, _| s.set_design(design.id))
    });
    t.page(cx, "Design", "designs", t.options_in_two_columns(designs))
}

fn row_of_the_map_theme(s: &State, t: &Theme) -> El {
    const FOLLOWS: &str = "Follow the design";
    let name = theme::name_of(s.settings.map_surface, s);
    let follows = s.is_map_drawn_like(&DrawnLike::TheDesign);
    let about = match s.settings.map_surface {
        Surface::Street => "Streets, wherever you are.".to_owned(),
        Surface::Satellite => "Photographs from space.".to_owned(),
        Surface::Drawing if follows => format!("Your map is drawn in {name}."),
        Surface::Drawing => "Your map always looks like this.".to_owned(),
    };
    let title = if follows { FOLLOWS } else { name };
    let small_picture = s.small_pictures.of_a_map(s.map_style());
    t.link_with_a_picture(&small_picture, [title, &about], &format!("Map theme, {title}"), |s, _| {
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

pub fn each_unit(s: &State, cx: &Cx<State>) -> El {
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
        .child(section("Temperature", temperatures))
        .child(section("Wind", winds))
        .child(section("Rain and snow", rains))
        .child(section("Pressure", pressures))
        .child(section("Distance", distances))
        .child(section("Clock", clocks));
    t.page(cx, "Units", "each unit", content)
}

pub fn all_lines(s: &State, cx: &Cx<State>) -> El {
    let t = &s.theme(cx);
    let page =
        LinesPage { theme: t, level: s.level_of_all_lines(), facts: Facts::made_up_to_show_every_line(s.units()) };
    let levels = Level::ALL
        .map(|level| t.chip(level.name(), page.level == level, move |s, _| s.level_of_all_lines = Some(level)));
    let scenes = Scene::ALL.map(|scene| {
        t.chip(scene.name(), s.scene_of_all_lines == Some(scene), move |s, _| {
            s.scene_of_all_lines = if s.scene_of_all_lines == Some(scene) { None } else { Some(scene) };
        })
    });
    let groups = match s.scene_of_all_lines {
        Some(only) => vec![page.about_a_scene(only)],
        None => Scene::ALL.into_iter().map(|scene| page.about_a_scene(scene)).chain(page.about_no_scene()).collect(),
    };
    let content = col()
        .gap(14.0)
        .child(t.note("Times, temperatures and days are made up. Tap a headline to see it big."))
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(levels))
        .child(row().w_full().flex_wrap().gaps(8.0, 8.0).children(scenes))
        .children(groups);
    t.page(cx, "All of Barry's lines", "lines", content)
}

struct LinesPage<'a> {
    theme: &'a Theme,
    level: Level,
    facts: Facts,
}

impl LinesPage<'_> {
    fn about_a_scene(&self, scene: Scene) -> El {
        let row = |(index, saying): (usize, El)| {
            saying
                .key(format!("{} {index}", self.level.name()))
                .role("button")
                .press_scale(0.98)
                .tap(move |s: &mut State, _| s.open(Page::Preview(scene, index)))
        };
        let sayings = self.sayings(lines::about_now(scene));
        group(self.theme, scene.name(), sayings.len()).children(sayings.into_iter().enumerate().map(row))
    }

    fn about_no_scene(&self) -> Vec<El> {
        let days = DayTale::ALL.map(|tale| {
            self.comments(&format!("Next 24 hours: {}", tale.name().to_lowercase()), lines::about_next_day(tale))
        });
        let weeks = WeekTale::ALL
            .map(|tale| self.comments(&format!("Week: {}", tale.name().to_lowercase()), lines::about_week(tale)));
        let waiting =
            [("Loading", lines::LOADING), ("No connection", lines::OFFLINE), ("Place not covered", lines::NOT_COVERED)]
                .map(|(name, sayings)| {
                    let sayings = self.sayings(sayings);
                    group(self.theme, name, sayings.len()).children(sayings)
                });
        let severe = group(self.theme, "During a severe warning", 1).child(self.comment(lines::SEVERE_WARNING));
        days.into_iter().chain(weeks).chain(waiting).chain([severe]).collect()
    }

    fn sayings(&self, sayings: Sayings) -> Vec<El> {
        let spoken = |saying: lines::Saying| saying.fill(&self.facts).expect("every fact has a made-up value");
        let row = |Spoken { head, tail }: Spoken| {
            let head = head.join(" ");
            said(self.theme, &head).child(line(self.theme, &head, true)).child(line(self.theme, &tail, false))
        };
        sayings.at(self.level).map(spoken).map(row).collect()
    }

    fn comments(&self, name: &str, comments: LevelBlocks) -> El {
        let filled = |line: &str| self.facts.fill(line).expect("every fact has a made-up value");
        let rows: Vec<El> = comments.at(self.level).map(|line| self.comment(&filled(line))).collect();
        group(self.theme, name, rows.len()).children(rows)
    }

    fn comment(&self, words: &str) -> El {
        said(self.theme, words).child(line(self.theme, words, false))
    }
}

fn group(t: &Theme, name: &str, count: usize) -> El {
    col().key(format!("group {name}")).w_full().pt(10.0).gap(6.0).child(
        row()
            .w_full()
            .items_center()
            .justify_between()
            .child(t.title(name, 18.0, 800.0, t.ink).wrap().shrink())
            .child(t.print(count.to_string(), 14.0, 400.0, t.soft_ink(0.7))),
    )
}

fn said(t: &Theme, words: &str) -> El {
    let ground = col().w_full().px(14.0).py(11.0).gap(2.0).radius(t.corner(14.0));
    t.painted(ground, words, Ground::filled(t.tint(0.07)))
}

fn line(t: &Theme, words: &str, strong: bool) -> El {
    let (size, weight) = if strong { (16.5, 700.0) } else { (15.0, 400.0) };
    t.print(words, size, weight, if strong { t.ink.into() } else { t.soft_ink(0.85) }).wrap().w_full()
}

pub fn preview(s: &State, cx: &Cx<State>, scene: Scene, index: usize) -> El {
    let facts = Facts::made_up_to_show_every_line(s.units());
    let saying = lines::about_now(scene).at(s.level_of_all_lines()).nth(index);
    let spoken = saying.and_then(|saying| saying.fill(&facts)).unwrap_or_default();
    let shade_that_shows_on_any_sky = rgb(0x000000).alpha(0.25);
    let close = el()
        .absolute(10.0, cx.safe_area()[0] + 6.0)
        .size(48.0, 48.0)
        .radius(24.0)
        .center()
        .role("button")
        .label("Close")
        .tap(|s, _| {
            s.back();
        })
        .fill(shade_that_shows_on_any_sky)
        .child(Icon::Close.draw(24.0, WHITE));
    el().key("preview")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child((s.design().line)(s, cx, scene, &spoken))
        .child(close)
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

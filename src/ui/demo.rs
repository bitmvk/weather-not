use super::app::{Page, State, Step};
use super::map::Panel;
use super::widget::{self, Placed};
use crate::appearance::{LightOrDark, Palettes};
use crate::barry::Level;
use crate::map::{Kind, Layers, Lines};
use crate::map_choice::{DrawnLike, Surface};
use crate::place::Place;
use crate::shown::{Fact, FactsToShow, PlaceForFacts, Shown};
use crate::store::Settings;
use crate::ui::palette::rgb;
use crate::units::{Clock, SetOfUnits, UnitOfPressure, UnitOfWind, UnitsChosenOneByOne};
use crate::weather::{
    Air, Alert, DAY, FORECAST_GETS_STALE_AFTER, Forecast, HOUR, Hour, RainByQuarterHour, Sky, Source,
};
use std::f32::consts::PI;
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    #[cfg(test)]
    pub design: Designs,
    #[cfg(test)]
    pub shows: Shows,
    pub set_up: fn(&mut State),
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq)]
pub enum Designs {
    Every,
    One(&'static str),
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq)]
pub enum Shows {
    AScreenOfTheApp,
    AnotherChoiceOnTheMap,
}

impl Scene {
    pub fn state(&self, settings: Settings) -> State {
        let mut state = State::new(None, settings);
        (self.set_up)(&mut state);
        state
    }

    #[cfg(test)]
    pub fn is_drawn_in(&self, design_id: &str) -> bool {
        match self.design {
            Designs::Every => true,
            Designs::One(id) => id == design_id,
        }
    }
}

pub fn scene(name: &str) -> Option<&'static Scene> {
    SCENES.iter().find(|scene| scene.name == name)
}

macro_rules! of_every_design {
    ($($scene:literal $(as $shows:ident)? => $set:expr,)+) => {
        &[$(Scene {
            name: $scene,
            #[cfg(test)]
            design: Designs::Every,
            #[cfg(test)]
            shows: shows!($($shows)?),
            set_up: $set,
        },)+]
    };
}

#[cfg(test)]
macro_rules! shows {
    () => {
        Shows::AScreenOfTheApp
    };
    ($shows:ident) => {
        Shows::$shows
    };
}

macro_rules! in_one_design {
    ($design:literal $is_dark:literal $name:expr, $set:expr) => {
        Scene {
            name: $name,
            #[cfg(test)]
            design: Designs::One($design),
            #[cfg(test)]
            shows: Shows::AScreenOfTheApp,
            set_up: |s| in_a_design(s, $design, $is_dark, $set),
        }
    };
}

macro_rules! in_light_and_dark {
    ($design:literal: $($scene:literal => $set:expr,)+) => {
        &[$(
            in_one_design!($design false concat!($design, $scene), $set),
            in_one_design!($design true concat!($design, $scene, "-dark"), $set),
        )+]
    };
}

macro_rules! scenes_of_a_design {
    ($design:literal $looks:ident) => {
        $looks! { $design:
            "" => |s| {
                rain(s, 2);
                follow_two_more_cities(s);
            },
            "-opening" => |s| open_on_a_clear_day_with_rain_in_the_next_city(s),
            "-clear" => |s| one_sky_all_day(s, (Sky::Clear, 13), 18.0),
            "-partly" => |s| one_sky_all_day(s, (Sky::Partly, 13), 18.0),
            "-cloudy" => |s| one_sky_all_day(s, (Sky::Cloudy, 13), 18.0),
            "-drizzle" => |s| one_sky_all_day(s, (Sky::Drizzle, 13), 12.0),
            "-rainy" => |s| one_sky_all_day(s, (Sky::Rain, 13), 12.0),
            "-storm" => |s| one_sky_all_day(s, (Sky::Thunder, 13), 18.0),
            "-snow" => |s| one_sky_all_day(s, (Sky::Snow, 13), -2.0),
            "-ice" => |s| one_sky_all_day(s, (Sky::Ice, 13), 0.0),
            "-fog" => |s| one_sky_all_day(s, (Sky::Fog, 13), 9.0),
            "-windy" => |s| one_sky_and_wind_all_day(s, (Sky::Cloudy, 13), 12.0, 62.0),
            "-hot" => |s| one_sky_all_day(s, (Sky::Clear, 14), 32.0),
            "-cold" => |s| one_sky_all_day(s, (Sky::Clear, 13), -12.0),
            "-dusk" => |s| one_sky_all_day(s, (Sky::Clear, 20), 18.0),
            "-night" => |s| one_sky_all_day(s, (Sky::Clear, 23), 18.0),
            "-partly-night" => |s| one_sky_all_day(s, (Sky::Partly, 23), 18.0),
            "-cloudy-night" => |s| one_sky_all_day(s, (Sky::Cloudy, 23), 18.0),
            "-rainy-night" => |s| one_sky_all_day(s, (Sky::Rain, 23), 18.0),
            "-stormy-night" => |s| one_sky_all_day(s, (Sky::Thunder, 23), 18.0),
            "-snowy-night" => |s| one_sky_all_day(s, (Sky::Snow, 23), -2.0),
            "-foggy-night" => |s| one_sky_all_day(s, (Sky::Fog, 23), 9.0),
            "-drizzle-night" => |s| one_sky_all_day(s, (Sky::Drizzle, 23), 12.0),
            "-icy-night" => |s| one_sky_all_day(s, (Sky::Ice, 23), 0.0),
            "-windy-night" => |s| one_sky_and_wind_all_day(s, (Sky::Cloudy, 23), 12.0, 62.0),
            "-hot-night" => |s| one_sky_all_day(s, (Sky::Clear, 23), 32.0),
            "-cold-night" => |s| one_sky_all_day(s, (Sky::Clear, 23), -12.0),
            "-warning" => |s| {
                snow(s, 4);
                warn(s, true);
            },
            "-advisory" => |s| {
                snow(s, 2);
                warn(s, false);
            },
            "-hour" => |s| {
                rain(s, 2);
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-day" => |s| {
                spring_week_with_some_of_everything(s, 3);
                open_day(s, 3);
            },
            "-settings" => |s| {
                rain(s, 2);
                s.open(Page::Settings);
            },
            "-cities" => |s| {
                rain(s, 2);
                follow_two_more_cities(s);
                s.open_cities();
            },
            "-welcome" => |s| s.step = Some(Step::Level),
            "-where" => |s| s.step = Some(Step::Place),
            "-week" => |s| spring_week_with_some_of_everything(s, 2),
            "-break" => |s| {
                an_ad_break_over_old_rain(s);
            },
            "-map" => |s| {
                rain(s, 2);
                s.show_map(Kind::FeelsLike);
                s.map.open = Some(Panel::Sheet);
            },
        }
    };
}

macro_rules! small_pictures {
    ($design:literal $looks:ident) => {
        $looks! { $design:
            "-small-picture" => rain_in_clean_words,
            "-small-map" => only_land_and_sea_and_names,
        }
    };
}

macro_rules! live_maps {
    ($design:literal $looks:ident) => {
        $looks! { $design:
            "-map-live" => |s| live_map(s, Surface::Drawing),
            "-map-live-continent" => |s| {
                const A_CONTINENT_FILLS_THE_SCREEN: f64 = 2_600.0;
                live_map(s, Surface::Drawing);
                s.look_at_the_map_from(A_CONTINENT_FILLS_THE_SCREEN);
            },
            "-map-live-city" => |s| {
                const A_CITY_FILLS_THE_SCREEN: f64 = 900_000.0;
                live_map(s, Surface::Drawing);
                s.look_at_the_map_from(A_CITY_FILLS_THE_SCREEN);
            },
        }
    };
}

macro_rules! few_and_many_facts {
    ($design:literal $looks:ident) => {
        $looks! { $design:
            "-few" => |s| rain_with(s, few_facts()),
            "-many" => |s| rain_with(s, many_facts()),
            "-few-hour" => |s| {
                rain_with(s, few_facts());
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-many-hour" => |s| {
                rain_with(s, many_facts());
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-widest" => |s| widest_facts(s),
            "-widest-hour" => |s| {
                widest_facts(s);
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-bare" => |s| many_facts_of_a_source_that_gives_little(s),
            "-bare-hour" => |s| {
                many_facts_of_a_source_that_gives_little(s);
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-many-hour-at-night" => |s| {
                one_sky_all_day(s, (Sky::Clear, 23), 18.0);
                s.settings.shown = many_facts();
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-last-hour" => |s| last_hour_of_today_from_a_source_without_earlier_ones(s),
            "-few-day" => |s| {
                rain_with(s, few_facts());
                open_day(s, 2);
            },
            "-many-day" => |s| {
                rain_with(s, many_facts());
                open_day(s, 2);
            },
            "-own-units" => |s| rain_with_units_of_no_set(s),
            "-own-units-hour" => |s| {
                rain_with_units_of_no_set(s);
                s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
            },
            "-bare-choose-hours" => |s| {
                many_facts_of_a_source_that_gives_little(s);
                s.settings.shown = Shown::default();
                s.open(Page::Settings);
                s.open(Page::PlacesForFacts);
                s.open(Page::WhatIsShown(PlaceForFacts::TheHours));
            },
            "-choose-units" => |s| {
                rain_with_units_of_no_set(s);
                s.open(Page::Settings);
                s.open(Page::Units);
            },
            "-choose-hours" => |s| choose(s, PlaceForFacts::TheHours, Shown::default()),
            "-choose-hours-when-full" => |s| choose(s, PlaceForFacts::TheHours, many_facts()),
            "-choose-cards" => |s| choose(s, PlaceForFacts::BelowTheWeek, few_facts()),
        }
    };
}

const SCENES_OF_EVERY_DESIGN: &[Scene] = of_every_design! {
    "welcome" => |s| s.step = Some(Step::Level),
    "where" => |s| s.step = Some(Step::Place),
    "source" => |s| {
        rain(s, 0);
        s.step = Some(Step::Source);
    },
    "rain" => |s| rain(s, 2),
    "rain-fired" => |s| {
        s.settings.level = Level::Fired;
        rain(s, 0);
    },
    "rain-day" => |s| {
        rain(s, 3);
        open_day(s, 2);
    },
    "mild-day" => |s| {
        mild_with_uneven_steps(s, 1);
        open_day(s, 3);
    },
    "snow-day" => |s| {
        snow(s, 4);
        open_day(s, 1);
    },
    "hot" => |s| {
        s.settings.level = Level::Fired;
        hot(s, 0);
    },
    "hot-clean" => |s| {
        s.settings.level = Level::OnAir;
        hot(s, 0);
    },
    "mild" => |s| mild_with_uneven_steps(s, 1),
    "snow" => |s| {
        s.settings.level = Level::Drunk;
        snow(s, 4);
    },
    "print" => |s| {
        s.settings.always_print = true;
        rain(s, 0);
    },
    "american" => |s| {
        s.settings.use_the_set(SetOfUnits::American);
        hot(s, 1);
    },
    "warning" => |s| {
        snow(s, 4);
        warn(s, true);
    },
    "advisory" => |s| {
        snow(s, 2);
        warn(s, false);
    },
    "alerts" => |s| {
        snow(s, 4);
        warn(s, true);
        s.open(Page::Alerts);
    },
    "cities" => |s| {
        rain(s, 2);
        s.open_cities();
    },
    "map" => |s| {
        rain(s, 2);
        s.show_map(Kind::Rain);
    },
    "map-layers" as AnotherChoiceOnTheMap => |s| {
        rain(s, 2);
        let over_rain = crate::map::Over { clouds: true, lines: Lines::Still };
        s.settings.map_layers = Layers { over_rain, night: true, grid: true, ..Layers::default() };
        s.show_map(Kind::Rain);
        s.map.open = Some(Panel::Sheet);
    },
    "map-feels" as AnotherChoiceOnTheMap => |s| {
        rain(s, 2);
        s.show_map(Kind::FeelsLike);
        s.map.open = Some(Panel::Sheet);
    },
    "map-storms" as AnotherChoiceOnTheMap => |s| {
        rain(s, 2);
        s.show_map(Kind::Humidity);
        s.map.open = Some(Panel::AllStorms);
    },
    "map-wind" as AnotherChoiceOnTheMap => |s| {
        s.settings.level = Level::Fired;
        mild_with_uneven_steps(s, 0);
        s.show_map(Kind::Wind);
    },
    "map-live" as AnotherChoiceOnTheMap => |s| live_map(s, Surface::Drawing),
    "map-dark" as AnotherChoiceOnTheMap => |s| {
        s.settings.map_drawn_like = DrawnLike::Dark;
        live_map(s, Surface::Drawing);
    },
    "map-street" as AnotherChoiceOnTheMap => |s| live_map(s, Surface::Street),
    "map-street-dark" as AnotherChoiceOnTheMap => |s| {
        s.settings.light_or_dark = LightOrDark::Dark;
        live_map(s, Surface::Street);
    },
    "map-satellite" as AnotherChoiceOnTheMap => |s| live_map(s, Surface::Satellite),
    "map-themes" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::MapThemes);
    },
    "settings" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
    },
    "settings-barry" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::Barry);
    },
    "settings-source" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::Source);
    },
    "settings-shown" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::PlacesForFacts);
    },
    "settings-units" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::Units);
    },
    "widget" => |s| {
        spring_week_with_some_of_everything(s, 2);
        let placed = |id, kind: widget::Kind| Placed { id, kind, size_in_points: kind.usual_size_in_points() };
        s.widgets = vec![placed(4, widget::Kind::Week), placed(7, widget::Kind::Small)];
        s.open(Page::Settings);
        s.open_widget(4);
    },
    "designs" => |s| {
        rain(s, 2);
        s.open(Page::Settings);
        s.open(Page::Designs);
    },
    "about" => |s| {
        rain(s, 2);
        s.open(Page::About);
    },
    "week" => |s| spring_week_with_some_of_everything(s, 2),
    "loading" => |s| {
        rain(s, 2);
        s.forget();
    },
    "break" => |s| {
        an_ad_break_over_old_rain(s);
    },
};

const SCENES_OF_ONE_DESIGN: &[&[Scene]] = &[
    small_pictures!("classic" in_light_and_dark),
    small_pictures!("teletext" in_light_and_dark),
    small_pictures!("pixel" in_light_and_dark),
    small_pictures!("material" in_light_and_dark),
    small_pictures!("one-ui" in_light_and_dark),
    small_pictures!("ascii" in_light_and_dark),
    small_pictures!("split-flap" in_light_and_dark),
    small_pictures!("ink" in_light_and_dark),
    small_pictures!("shadow-box" in_light_and_dark),
    few_and_many_facts!("classic" in_light_and_dark),
    few_and_many_facts!("teletext" in_light_and_dark),
    few_and_many_facts!("pixel" in_light_and_dark),
    few_and_many_facts!("material" in_light_and_dark),
    few_and_many_facts!("one-ui" in_light_and_dark),
    few_and_many_facts!("ascii" in_light_and_dark),
    few_and_many_facts!("split-flap" in_light_and_dark),
    few_and_many_facts!("ink" in_light_and_dark),
    few_and_many_facts!("shadow-box" in_light_and_dark),
    live_maps!("classic" in_light_and_dark),
    live_maps!("teletext" in_light_and_dark),
    live_maps!("pixel" in_light_and_dark),
    live_maps!("material" in_light_and_dark),
    live_maps!("one-ui" in_light_and_dark),
    live_maps!("ascii" in_light_and_dark),
    live_maps!("split-flap" in_light_and_dark),
    live_maps!("ink" in_light_and_dark),
    live_maps!("shadow-box" in_light_and_dark),
    scenes_of_a_design!("classic" in_light_and_dark),
    scenes_of_a_design!("material" in_light_and_dark),
    in_light_and_dark! { "material":
        "-green" => |s| clear_with_colors_from(s, 0x3E7D32),
        "-orange" => |s| clear_with_colors_from(s, 0xB85C00),
        "-red" => |s| clear_with_colors_from(s, 0xB3261E),
        "-grey" => |s| clear_with_colors_from(s, 0x757575),
    },
    scenes_of_a_design!("one-ui" in_light_and_dark),
    scenes_of_a_design!("ascii" in_light_and_dark),
    scenes_of_a_design!("split-flap" in_light_and_dark),
    scenes_of_a_design!("ink" in_light_and_dark),
    scenes_of_a_design!("shadow-box" in_light_and_dark),
    in_light_and_dark! { "teletext":
        "" => |s| rain(s, 2),
        "-hour" => |s| {
            rain(s, 2);
            s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
        },
        "-week" => |s| spring_week_with_some_of_everything(s, 2),
        "-warning" => |s| {
            snow(s, 4);
            warn(s, true);
        },
        "-day" => |s| {
            spring_week_with_some_of_everything(s, 3);
            open_day(s, 3);
        },
        "-settings" => |s| {
            rain(s, 2);
            s.open(Page::Settings);
        },
    },
    in_light_and_dark! { "pixel":
        "" => |s| spring_week_with_some_of_everything(s, 2),
        "-rain" => |s| rain(s, 2),
        "-hour" => |s| {
            rain(s, 2);
            s.hour = Some(s.now / HOUR * HOUR + 3 * HOUR);
        },
        "-warning" => |s| {
            snow(s, 4);
            warn(s, true);
        },
        "-advisory" => |s| {
            rain(s, 2);
            warn(s, false);
        },
        "-alerts" => |s| {
            snow(s, 4);
            warn(s, true);
            s.open(Page::Alerts);
        },
        "-day" => |s| {
            spring_week_with_some_of_everything(s, 3);
            open_day(s, 3);
        },
        "-settings" => |s| {
            rain(s, 2);
            s.open(Page::Settings);
        },
    },
];

pub static SCENES: LazyLock<Vec<Scene>> =
    LazyLock::new(|| [&[SCENES_OF_EVERY_DESIGN], SCENES_OF_ONE_DESIGN].concat().concat());

type NameAndSetUp = (&'static str, fn(&mut State));

pub static NAMES_AND_SET_UPS: LazyLock<Vec<NameAndSetUp>> =
    LazyLock::new(|| SCENES.iter().map(|scene| (scene.name, scene.set_up)).collect());

fn in_a_design(s: &mut State, design_id: &str, is_dark: bool, set: fn(&mut State)) {
    s.settings.design_id = design_id.into();
    s.appearance_of_the_phone.is_dark = is_dark;
    set(s);
}

fn clear_with_colors_from(s: &mut State, wallpaper: u32) {
    s.appearance_of_the_phone.palettes = Palettes::sample(rgb(wallpaper));
    one_sky_all_day(s, (Sky::Clear, 13), 18.0);
}

fn an_ad_break_over_old_rain(s: &mut State) {
    rain(s, 2);
    s.now += FORECAST_GETS_STALE_AFTER;
    s.hide_a_stale_forecast_behind_an_ad_break();
    assert!(s.ad.is_some() && s.forecast().is_some(), "the old rain waits behind the ad");
}

fn rain_in_clean_words(s: &mut State) {
    s.settings.level = Level::OnAir;
    rain(s, 2);
}

fn rain_with(s: &mut State, shown: Shown) {
    s.settings.shown = shown;
    rain(s, 2);
}

fn rain_with_units_of_no_set(s: &mut State) {
    s.settings.units_chosen_one_by_one = UnitsChosenOneByOne {
        wind: Some(UnitOfWind::Knots),
        pressure: Some(UnitOfPressure::InchesOfMercury),
        clock: Some(Clock::OfTwelveHours),
        ..UnitsChosenOneByOne::default()
    };
    rain_with(s, many_facts());
}

fn choose(s: &mut State, place: PlaceForFacts, shown: Shown) {
    rain_with(s, shown);
    s.open(Page::Settings);
    s.open(Page::PlacesForFacts);
    s.open(Page::WhatIsShown(place));
}

fn few_facts() -> Shown {
    let only = |fact| FactsToShow::Chosen(vec![fact]);
    Shown {
        in_the_hours: only(Fact::Wind),
        in_an_open_hour: only(Fact::Uv),
        below_the_week: only(Fact::Humidity),
        on_a_days_page: only(Fact::Daylight),
    }
}

fn many_facts() -> Shown {
    use Fact::*;
    let every_fact = |place: PlaceForFacts| FactsToShow::Chosen(place.facts_from_the_most_usual_on().to_vec());
    Shown {
        in_the_hours: FactsToShow::Chosen(vec![FeelsLike, ChanceOfRain, Gusts, Humidity]),
        in_an_open_hour: FactsToShow::Chosen(vec![Wind, Gusts, Humidity, Pressure, DewPoint, Visibility]),
        below_the_week: every_fact(PlaceForFacts::BelowTheWeek),
        on_a_days_page: every_fact(PlaceForFacts::ADaysPage),
    }
}

fn widest_facts(s: &mut State) {
    use Fact::*;
    s.settings.use_the_set(SetOfUnits::American);
    s.settings.units_chosen_one_by_one.pressure = Some(UnitOfPressure::InchesOfMercury);
    s.settings.shown =
        Shown { in_the_hours: FactsToShow::Chosen(vec![FeelsLike, AmountOfRain, Wind, Gusts]), ..many_facts() };
    let (arctic_cold, faster_than_a_hundred_miles_an_hour) = (-45.0, 180.0);
    one_sky_and_wind_all_day(s, (Sky::Rain, 13), arctic_cold, faster_than_a_hundred_miles_an_hour);
}

fn many_facts_of_a_source_that_gives_little(s: &mut State) {
    rain_with(s, many_facts());
    change_the_forecast(s, 2, |forecast| {
        forecast.air = None;
        for hour in &mut forecast.hours {
            *hour = Hour {
                margin: None,
                chance: None,
                gust: None,
                dew: None,
                uv: None,
                cloud: None,
                pressure: None,
                visibility: None,
                ..hour.clone()
            };
        }
    });
}

fn follow_two_more_cities(s: &mut State) {
    let more = ["Bristol", "Edinburgh"].map(|name| Place { name: name.into(), ..s.settings.places[0].clone() });
    s.settings.places[0].follows_the_phone = true;
    s.settings.places.extend(more);
}

fn one_sky_all_day(s: &mut State, sky_and_hour: (Sky, i64), temp: f32) {
    const A_BREEZE: f32 = 12.0;
    one_sky_and_wind_all_day(s, sky_and_hour, temp, A_BREEZE);
}

fn one_sky_and_wind_all_day(s: &mut State, (sky, hour): (Sky, i64), temp: f32, wind: f32) {
    let (now, forecast) = forecast_of_one_sky_and_wind((sky, hour), temp, wind);
    s.show_sample(place("Bristol", 51.45, -2.59, "GB", "Europe/London"), forecast, now, 2);
}

fn open_on_a_clear_day_with_rain_in_the_next_city(s: &mut State) {
    one_sky_all_day(s, (Sky::Clear, 13), 18.0);
    let (_, rain) = forecast_of_one_sky_and_wind((Sky::Rain, 13), 7.0, 28.0);
    s.add_sample(place("Glasgow", 55.86, -4.25, "GB", "Europe/London"), rain);
    s.plays_the_opening = true;
}

fn forecast_of_one_sky_and_wind((sky, hour): (Sky, i64), temp: f32, wind: f32) -> (i64, Forecast) {
    let start = time("2026-04-14T00:00:00+01:00");
    let now = start + hour * HOUR + 600;
    let water = if sky.is_wet() { 2.0 } else { 0.0 };
    let forecast = eight_days(start, now, |i| Hour {
        temp: temp + 4.0 * ((i - 15.0) / 12.0 * PI).cos(),
        feels: temp,
        sky,
        chance: Some(if sky.is_wet() { 0.9 } else { 0.0 }),
        water,
        wind,
        gust: Some(wind + 8.0),
        wind_from: 250.0,
        humidity: 60.0,
        cloud: Some(if sky == Sky::Clear { 0.1 } else { 0.95 }),
        pressure: Some(1012.0),
        visibility: Some(20.0),
        ..Hour::default()
    });
    (now, forecast)
}

fn last_hour_of_today_from_a_source_without_earlier_ones(s: &mut State) {
    rain(s, 2);
    let mut forecast = Forecast::clone(s.forecast().expect("a sample forecast"));
    let place = s.settings.places.pop().expect("a sample place");
    let last_hour = place.zone().midnight(s.now + DAY) - HOUR;
    forecast.hours.retain(|hour| hour.time >= last_hour);
    s.now = last_hour + HOUR / 2;
    s.add_sample(place, forecast);
    open_day(s, 0);
    s.hour = Some(last_hour);
}

fn open_day(s: &mut State, days_ahead: i64) {
    let zone = s.place().expect("a sample place").zone();
    s.open_day(zone.midnight(s.now + days_ahead * DAY));
}

fn live_map(s: &mut State, surface: Surface) {
    rain(s, 2);
    s.now = jiff::Timestamp::now().as_second();
    s.frozen = false;
    s.settings.map_surface = surface;
    s.open_map();
}

fn only_land_and_sea_and_names(s: &mut State) {
    const SO_FAR_AWAY_THAT_ITS_MARK_IS_NOT_SEEN: [f64; 2] = [-36.85, 174.76];
    rain(s, 2);
    [s.settings.places[0].lat, s.settings.places[0].lon] = SO_FAR_AWAY_THAT_ITS_MARK_IS_NOT_SEEN;
    (s.settings.map_layers.temps, s.settings.map_layers.tropical) = (false, false);
    s.show_the_map_of_a_small_picture();
}

fn time(text: &str) -> i64 {
    text.parse::<jiff::Timestamp>().expect("a time").as_second()
}

fn place(name: &str, lat: f64, lon: f64, country: &str, zone: &str) -> Place {
    Place {
        name: name.into(),
        area: String::new(),
        country_code: country.into(),
        lat,
        lon,
        zone_name: zone.into(),
        follows_the_phone: false,
    }
}

fn eight_days(start: i64, now: i64, hour_by_number: impl Fn(f32) -> Hour) -> Forecast {
    Forecast {
        source: Source::OpenMeteo,
        fetched: now - 300,
        expires: None,
        hours: (0..8 * 24)
            .map(|i| Hour { time: start + i * HOUR, margin: Some(0.6 + 0.02 * i as f32), ..hour_by_number(i as f32) })
            .collect(),
        current: None,
        soon: None,
        air: Some(Air::European(18.0)),
        alerts: Vec::new(),
    }
}

fn rain(s: &mut State, hand: usize) {
    let start = time("2026-10-13T00:00:00+01:00");
    let now = start + 14 * HOUR + 600;
    let mut forecast = eight_days(start, now, |i| {
        let ahead = i - 14.0;
        let wet = match ahead {
            a if a < 0.0 => 0.6,
            a if a < 4.0 => 0.9 - 0.12 * a,
            a if (14.0..19.0).contains(&a) => 0.45,
            _ if (i / 24.0) as i32 == 2 => 0.0,
            _ => (0.7 * ((i - 6.0) / 17.0).sin()).max(0.0),
        };
        let temp = 7.6 + 1.8 * ((i - 15.0) / 12.0 * PI).cos() + (i / 40.0).sin() * 2.0;
        let wind = 24.0 * (1.0 + 0.3 * (i * 0.4).sin());
        Hour {
            temp,
            feels: temp - 4.0,
            sky: if wet > 0.3 {
                Sky::Rain
            } else if i > 40.0 && i < 70.0 {
                Sky::Partly
            } else {
                Sky::Cloudy
            },
            chance: Some(wet),
            water: (wet * 2.4 - 0.5).max(0.0),
            wind,
            gust: Some(wind * 1.6),
            wind_from: 250.0 + 18.0 * (i * 0.4).sin(),
            humidity: 85.0,
            dew: Some(temp - 2.0),
            uv: Some((2.0 * ((i % 24.0 - 6.0) / 12.0 * PI).sin()).max(0.0)),
            cloud: Some(0.95),
            pressure: Some(998.0 - i * 0.4),
            visibility: Some(6.0),
            ..Hour::default()
        }
    });
    forecast.soon = Some(RainByQuarterHour {
        start: start + 14 * HOUR,
        amounts: vec![1.9, 2.0, 1.8, 1.4, 0.9, 0.5, 0.4, 0.3, 0.2],
    });
    s.show_sample(place("Glasgow", 55.86, -4.25, "GB", "Europe/London"), forecast, now, hand);
}

fn hot(s: &mut State, hand: usize) {
    let start = time("2026-07-14T00:00:00+02:00");
    let now = start + 15 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let temp = 29.0 + 8.0 * ((i - 16.5) / 12.0 * PI).cos();
        Hour {
            temp,
            feels: temp + 2.0,
            chance: Some(0.0),
            wind: 9.0 + 3.0 * (i * 0.5).sin(),
            gust: Some(16.0),
            wind_from: 180.0,
            humidity: 26.0,
            dew: Some(11.0),
            uv: Some((9.0 * ((i % 24.0 - 7.0) / 13.0 * PI).sin()).max(0.0)),
            cloud: Some(0.05),
            pressure: Some(1014.0),
            visibility: Some(30.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Seville", 37.39, -5.99, "ES", "Europe/Madrid"), forecast, now, hand);
}

fn spring_week_with_some_of_everything(s: &mut State, hand: usize) {
    const HIGH_LOW_SKY_AND_CHANCE: [(f32, f32, Sky, f32); 8] = [
        (14.0, 7.0, Sky::Partly, 0.1),
        (18.0, 8.0, Sky::Clear, 0.0),
        (23.0, 12.0, Sky::Clear, 0.0),
        (21.0, 14.0, Sky::Thunder, 0.8),
        (13.0, 8.0, Sky::Rain, 0.95),
        (10.0, 3.0, Sky::Drizzle, 0.45),
        (12.0, 1.0, Sky::Partly, 0.05),
        (15.0, 5.0, Sky::Clear, 0.0),
    ];
    let start = time("2026-04-14T00:00:00+02:00");
    let now = start + 10 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let (high, low, sky, chance) = HIGH_LOW_SKY_AND_CHANCE[i as usize / 24];
        let bump = (((i % 24.0) - 9.0) / 12.0 * PI).sin();
        let temp = (high + low) / 2.0 + (high - low) / 2.0 * bump;
        let wet = chance * (0.55 + 0.45 * ((i % 24.0 - 8.0) / 12.0 * PI).sin());
        Hour {
            temp,
            feels: temp - 1.0,
            sky: if sky.is_wet() && wet < 0.25 { Sky::Cloudy } else { sky },
            chance: Some(wet),
            water: (wet * 2.4 - 0.5).max(0.0),
            wind: 14.0,
            wind_from: 220.0,
            humidity: 60.0,
            cloud: Some(if sky.is_wet() { 0.9 } else { 0.3 }),
            dew: Some(temp - 7.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Paris", 48.85, 2.35, "FR", "Europe/Paris"), forecast, now, hand);
}

fn mild_with_uneven_steps(s: &mut State, hand: usize) {
    const TEMPS: [f32; 24] = [
        20.6, 20.4, 20.2, 19.9, 19.6, 19.2, 19.1, 20.1, 22.0, 24.1, 25.4, 26.3, 27.1, 27.3, 26.8, 26.1, 25.1, 24.2,
        23.9, 23.4, 23.1, 22.8, 21.9, 21.2,
    ];
    let start = time("2026-12-22T00:00:00+05:30");
    let now = start + 13 * HOUR + 1500;
    let forecast = eight_days(start, now, |i| {
        let hour = i as usize % 24;
        Hour {
            temp: TEMPS[hour],
            feels: TEMPS[hour] + [2.0, 1.4, 1.1, 2.6][hour / 2 % 4],
            sky: if i < 40.0 { Sky::Clear } else { Sky::Partly },
            chance: Some(0.0),
            wind: 7.0 + 3.0 * (i * 0.4).cos(),
            wind_from: 60.0 - 50.0 * (i * 0.26).cos(),
            humidity: 62.0,
            dew: Some(17.0),
            uv: Some((6.0 * ((i % 24.0 - 6.0) / 12.0 * PI).sin()).max(0.0)),
            cloud: Some(0.1),
            pressure: Some(1013.0),
            visibility: Some(10.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Mumbai", 19.08, 72.88, "IN", "Asia/Kolkata"), forecast, now, hand);
}

fn snow(s: &mut State, hand: usize) {
    let start = time("2026-12-08T00:00:00+01:00");
    let now = start + 21 * HOUR + 600;
    let forecast = eight_days(start, now, |i| {
        let ahead = i - 21.0;
        let wet = if (0.0..12.0).contains(&ahead) { 0.6 + 0.3 * (ahead * 0.7).sin() } else { 0.0 };
        let temp = -9.8 + 2.4 * ((i - 13.0) / 12.0 * PI).cos();
        Hour {
            temp,
            feels: temp - 6.0,
            sky: if wet > 0.3 { Sky::Snow } else { Sky::Partly },
            chance: Some(wet),
            water: wet,
            snow: wet * 1.2,
            wind: 14.0,
            wind_from: 45.0,
            humidity: 79.0,
            dew: Some(-14.0),
            cloud: Some(if wet > 0.3 { 1.0 } else { 0.4 }),
            pressure: Some(1003.0 + i * 0.4),
            visibility: Some(2.0),
            ..Hour::default()
        }
    });
    s.show_sample(place("Tromsø", 69.65, 18.96, "NO", "Europe/Oslo"), forecast, now, hand);
}

fn change_the_forecast(s: &mut State, hand: usize, change: impl FnOnce(&mut Forecast)) {
    let place = s.place().expect("a sample place").clone();
    let mut forecast = (**s.forecast().expect("a sample forecast")).clone();
    change(&mut forecast);
    s.show_sample(place, forecast, s.now, hand);
}

pub fn warn(s: &mut State, severe: bool) {
    let alert = Alert {
        title: if severe { "Winter Storm Warning" } else { "Winter Weather Advisory" }.into(),
        text: "Heavy snow expected.".into(),
        advice: "Travel only in an emergency.".into(),
        sender: "National Weather Service".into(),
        severe,
    };
    change_the_forecast(s, 4, |forecast| forecast.alerts = vec![alert]);
}

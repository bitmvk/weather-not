use crate::appearance::LightOrDark;
use crate::barry::Level;
use crate::map::Layers;
use crate::map_choice::{DrawnLike, Surface};
use crate::net::Error;
use crate::place::Place;
use crate::shown::Shown;
use crate::units::{SetOfUnits, Units, UnitsChosenOneByOne, UnixSeconds};
use crate::weather::{DAY, Forecast, HOURS_IN_A_DAY, Source, open_meteo};
use crate::widget_choice::{Choice, Placed, Spot};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

const SETTINGS_FILE: &str = "settings.json";
const FOLDER_ON_A_COMPUTER: &str = if cfg!(test) { "weather-not-tests" } else { "weather-not" };
const FORECAST_FILE_PREFIX: &str = "forecast_";
const LEAST_TIME_LEFT_IN_A_SAVED_FORECAST: i64 = DAY;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub onboarded: bool,
    pub level: Level,
    #[serde(rename = "widget_level")]
    pub level_of_widgets_from_before_alpha_32: Option<Level>,
    pub widgets: BTreeMap<i32, Choice>,
    #[serde(rename = "design")]
    pub design_id: String,
    pub always_print: bool,
    pub light_or_dark: LightOrDark,
    #[serde(rename = "units")]
    pub set_of_units: SetOfUnits,
    pub units_chosen_one_by_one: UnitsChosenOneByOne,
    pub shown: Shown,
    pub source: Source,
    pub open_meteo_server: String,
    #[serde(rename = "map_style")]
    pub map_surface: Surface,
    pub map_drawn_like: DrawnLike,
    pub map_layers: Layers,
    pub places: Vec<Place>,
    pub current: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            onboarded: false,
            level: Level::default(),
            level_of_widgets_from_before_alpha_32: None,
            widgets: BTreeMap::new(),
            design_id: String::new(),
            always_print: false,
            light_or_dark: LightOrDark::default(),
            set_of_units: SetOfUnits::default(),
            units_chosen_one_by_one: UnitsChosenOneByOne::default(),
            shown: Shown::default(),
            source: Source::default(),
            open_meteo_server: open_meteo::PUBLIC_SERVER.into(),
            map_surface: Surface::default(),
            map_drawn_like: DrawnLike::default(),
            map_layers: Layers::default(),
            places: Vec::new(),
            current: 0,
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut settings: Settings = read(SETTINGS_FILE).unwrap_or_default();
        settings.current = settings.current.min(settings.places.len().saturating_sub(1));
        settings.onboarded &= !settings.places.is_empty();
        settings.give_widgets_with_only_a_key_their_own_city();
        settings
    }

    fn give_widgets_with_only_a_key_their_own_city(&mut self) {
        let is_only_a_key = |choice: &&mut Choice| matches!(choice.spot, Spot::KeyFromBeforeAlpha32(_));
        for choice in self.widgets.values_mut().filter(is_only_a_key) {
            choice.spot = self.places.iter().find(|place| choice.spot.is(place)).map_or(Spot::App, Spot::of);
        }
    }

    pub fn cities_of_widgets(&self) -> impl Iterator<Item = &Place> {
        self.widgets.values().filter_map(|choice| choice.spot.city())
    }

    pub fn save(&self) {
        write(SETTINGS_FILE, self);
    }

    pub fn units(&self) -> Units {
        self.units_chosen_one_by_one.over(self.set_of_units)
    }

    pub fn use_the_set(&mut self, set: SetOfUnits) {
        (self.set_of_units, self.units_chosen_one_by_one) = (set, UnitsChosenOneByOne::default());
    }

    pub fn place(&self) -> Option<&Place> {
        self.places.get(self.current)
    }

    pub fn place_of<'a>(&'a self, spot: &'a Spot) -> Option<&'a Place> {
        spot.find_or_app_place(&self.places, self.place())
    }

    pub fn chosen(&self, id: i32) -> Choice {
        let fresh = || Choice { level: self.level_of_widgets_from_before_alpha_32, ..Choice::default() };
        self.widgets.get(&id).cloned().unwrap_or_else(fresh)
    }

    pub fn widget(&self, widget: &Placed) -> Choice {
        let chosen = self.chosen(widget.id);
        Choice { kind: chosen.kind.or(Some(widget.kind)), ..chosen }
    }
}

fn forecast_files_of(place: &Place) -> String {
    format!("{FORECAST_FILE_PREFIX}{}_", place.key())
}

pub fn forecast_file(place: &Place, source: Source) -> String {
    format!("{}{source:?}.json", forecast_files_of(place))
}

pub fn load_forecast(place: &Place, source: Source, now: UnixSeconds) -> Option<Forecast> {
    let lasts_long_enough = |forecast: &Forecast| {
        let last = forecast.hours.last().map_or(UnixSeconds::MIN, |hour| hour.time);
        forecast.hours.len() >= HOURS_IN_A_DAY && last > now + LEAST_TIME_LEFT_IN_A_SAVED_FORECAST
    };
    read(&forecast_file(place, source)).filter(lasts_long_enough)
}

pub fn save_forecast(place: &Place, forecast: &Forecast) {
    write(&forecast_file(place, forecast.source), forecast);
}

pub fn update_forecast_blocking(
    place: &Place,
    source: Source,
    server: &str,
    seconds_to_keep: i64,
) -> Result<Forecast, Error> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let now = jiff::Timestamp::now().as_second();
    let what_someone_else_just_downloaded = load_forecast(place, source, now);
    if let Some(saved) = what_someone_else_just_downloaded.filter(|f| !f.is_due(now, seconds_to_keep)) {
        return Ok(saved);
    }
    let forecast = source.fetch_blocking(place, server)?;
    save_forecast(place, &forecast);
    Ok(forecast)
}

pub fn delete_forecasts_nobody_shows(settings: &Settings) {
    let Ok(files) = std::fs::read_dir(folder()) else { return };
    let shown: Vec<String> =
        settings.places.iter().chain(settings.cities_of_widgets()).map(forecast_files_of).collect();
    for file in files.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.starts_with(FORECAST_FILE_PREFIX) && !shown.iter().any(|prefix| name.starts_with(prefix)) {
            log_failure(&name, std::fs::remove_file(file.path()));
        }
    }
}

fn folder() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(folder) = rune::android::files_dir() {
        return folder;
    }
    std::env::temp_dir().join(FOLDER_ON_A_COMPUTER)
}

pub fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    let bytes = log_failure(name, none_if_there_is_no_file(std::fs::read(folder().join(name))))??;
    log_failure(name, serde_json::from_slice(&bytes))
}

pub fn remove(name: &str) {
    log_failure(name, none_if_there_is_no_file(std::fs::remove_file(folder().join(name))));
}

fn none_if_there_is_no_file<T>(result: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

pub fn write(name: &str, value: &impl Serialize) {
    log_failure(name, replace_at_once(name, value));
}

fn replace_at_once(name: &str, value: &impl Serialize) -> std::io::Result<()> {
    static DRAFTS: AtomicU64 = AtomicU64::new(0);
    let path = folder().join(name);
    let draft_of_this_thread_only = path.with_extension(format!("{}.tmp", DRAFTS.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(folder())?;
    std::fs::write(&draft_of_this_thread_only, serde_json::to_vec(value)?)?;
    std::fs::rename(&draft_of_this_thread_only, &path)
}

fn log_failure<T, E: std::fmt::Display>(name: &str, result: Result<T, E>) -> Option<T> {
    result.inspect_err(|error| eprintln!("{name}: {error}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place;
    use crate::shown::{Fact, FactsToShow};
    use crate::units::{Clock, UnitOfWind};
    use crate::weather::RainByQuarterHour;
    use crate::widget_choice::Kind;

    fn glasgow() -> Place {
        Place { follows_the_phone: false, ..place::nearest_built_in_town(55.86, -4.25).unwrap() }
    }

    #[test]
    fn tests_save_where_no_app_reads() {
        assert_eq!(folder().file_name().unwrap(), "weather-not-tests");
    }

    #[test]
    fn a_widget_finds_its_city() {
        let town = glasgow();
        let mut settings = Settings { places: vec![town.clone()], ..Settings::default() };
        let here = Place { name: "Here".into(), lat: 1.0, follows_the_phone: true, ..town.clone() };
        settings.places.push(here.clone());
        let name = |spot: Spot, settings: &Settings| settings.place_of(&spot).unwrap().name.clone();
        assert_eq!(name(Spot::App, &settings), town.name);
        assert_eq!(name(Spot::of(&here), &settings), "Here");
        settings.current = 1;
        assert_eq!(name(Spot::App, &settings), "Here");
        assert_eq!(name(Spot::of(&town), &settings), town.name);
        settings.places[1].lat = 2.0;
        assert_eq!(name(Spot::of(&here), &settings), "Here", "the phone moves, and the widget goes with it");
        settings.places.remove(0);
        settings.current = 0;
        assert_eq!(name(Spot::of(&town), &settings), town.name, "it stays when the app forgets the city");
        settings.places = vec![town.clone()];
        assert_eq!(name(Spot::Here, &settings), town.name, "the phone is not followed any more");
    }

    #[test]
    fn widgets_that_only_had_a_key_get_a_city_of_their_own() {
        let town = glasgow();
        let mut settings = Settings { places: vec![town.clone()], ..Settings::default() };
        let old = format!(r#"{{"1": {{"spot": {{"At": "{}"}}}}, "2": {{"spot": {{"At": "1.00_2.00"}}}}}}"#, town.key());
        settings.widgets = serde_json::from_str(&old).unwrap();
        settings.give_widgets_with_only_a_key_their_own_city();
        assert_eq!(settings.chosen(1).spot, Spot::City(town));
        assert_eq!(settings.chosen(2).spot, Spot::App, "a city that was removed");
    }

    #[test]
    fn settings_saved_by_alpha_34_still_open() {
        let saved = r#"{
            "onboarded": true, "level": "Drunk", "widget_level": "OnAir",
            "widgets": {"7": {"kind": "Week", "spot": "Here", "level": null, "see_through": true}},
            "design": "teletext", "always_print": true, "units": "British", "source": "MetNorway",
            "open_meteo_server": "https://weather.example", "current": 1,
            "places": [
                {"name": "Oslo", "area": "Norway", "country": "NO", "lat": 59.91, "lon": 10.75,
                 "zone": "Europe/Oslo", "here": true},
                {"name": "Leeds", "area": "England", "country": "GB", "lat": 53.8, "lon": -1.55, "zone": "Europe/London"}
            ]
        }"#;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        let [oslo, leeds] = &settings.places[..] else { panic!("lost a city") };
        assert!(oslo.follows_the_phone && !leeds.follows_the_phone);
        assert_eq!((&*leeds.country_code, &*leeds.zone_name), ("GB", "Europe/London"));
        assert_eq!(settings.design_id, "teletext");
        let widget = Choice { kind: Some(Kind::Week), spot: Spot::Here, level: None, see_through: true, fact: None };
        assert_eq!(settings.chosen(7), widget);
        assert_eq!(settings.chosen(8).level, Some(Level::OnAir), "one that nothing was chosen for");
        assert_eq!(settings.shown, Shown::default());
    }

    #[test]
    fn the_dark_map_of_an_older_version_becomes_the_one_of_the_design_and_the_others_stay() {
        for (saved, surface) in
            [("Night", Surface::Drawing), ("Street", Surface::Street), ("Satellite", Surface::Satellite)]
        {
            let settings: Settings = serde_json::from_str(&format!(r#"{{"map_style": "{saved}"}}"#)).unwrap();
            assert_eq!((settings.map_surface, &settings.map_drawn_like), (surface, &DrawnLike::TheDesign));
            assert_eq!(serde_json::to_value(&settings).unwrap()["map_style"], saved, "for an older version");
        }
    }

    #[test]
    fn a_chosen_map_theme_is_kept() {
        for map_drawn_like in [DrawnLike::TheDesign, DrawnLike::Dark, DrawnLike::Always("pixel".into())] {
            let settings = Settings { map_drawn_like, ..Settings::default() };
            let saved = serde_json::to_string(&settings).unwrap();
            assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), settings);
        }
    }

    #[test]
    fn facts_of_a_later_version_never_cost_the_cities() {
        let mut settings = Settings { places: vec![glasgow()], ..Settings::default() };
        settings.shown.in_the_hours = FactsToShow::Chosen(vec![Fact::Wind, Fact::Uv]);
        let choice = Choice { kind: Some(Kind::Week), spot: Spot::Here, fact: Some(Fact::Uv), ..Choice::default() };
        settings.widgets.insert(7, choice.clone());
        let saved = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap(), settings);
        let of_a_later_version = saved
            .replace(r#""fact":"Uv""#, r#""fact":"Pollen""#)
            .replace(r#""Uv""#, r#""Pollen""#)
            .replace("in_an_open_hour", "in_a_new_place");
        assert_ne!(of_a_later_version, saved);
        let settings: Settings = serde_json::from_str(&of_a_later_version).unwrap();
        assert_eq!(settings.places, [glasgow()]);
        assert_eq!(settings.shown.in_the_hours, FactsToShow::Chosen(vec![Fact::Wind]));
        assert_eq!(settings.chosen(7), Choice { fact: None, ..choice });
    }

    #[test]
    fn a_set_of_units_takes_back_what_was_chosen_one_by_one() {
        let mut settings = Settings::default();
        settings.use_the_set(SetOfUnits::British);
        let of_a_sailor = Units { wind: UnitOfWind::Knots, clock: Clock::OfTwelveHours, ..settings.units() };
        settings.units_chosen_one_by_one = UnitsChosenOneByOne::that_turn(settings.set_of_units, of_a_sailor);
        let reopened: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(reopened.units(), of_a_sailor);
        settings.use_the_set(SetOfUnits::British);
        assert_eq!(settings.units(), SetOfUnits::British.units());
    }

    #[test]
    fn an_older_version_finds_its_set_of_units_where_it_left_it() {
        let mut settings = Settings::default();
        settings.use_the_set(SetOfUnits::American);
        let of_a_sailor = Units { wind: UnitOfWind::Knots, ..settings.units() };
        settings.units_chosen_one_by_one = UnitsChosenOneByOne::that_turn(settings.set_of_units, of_a_sailor);
        assert_eq!(serde_json::to_value(&settings).unwrap()["units"], "American");
    }

    #[test]
    fn a_forecast_saved_by_alpha_34_still_opens() {
        let saved = r#"{
            "source": "OpenMeteo", "fetched": 1797965255, "expires": null,
            "hours": [{"time": 1797897600, "temp": 2.3, "margin": 0.64, "feels": 0.1, "sky": "Drizzle", "chance": 0.0,
                "water": 0.1, "snow": 0.0, "wind": 2.9, "gust": 5.8, "wind_from": 334.0, "humidity": 98.0, "dew": 2.0,
                "uv": 0.0, "cloud": 1.0, "pressure": 996.9, "visibility": 1.86}],
            "current": null, "soon": [1797965100, [0.0, 0.05]], "air": {"European": 37.0},
            "alerts": [{"title": "Gale Warning", "text": "", "advice": "Stay in.", "sender": "NWS", "severe": true}]
        }"#;
        let forecast: Forecast = serde_json::from_str(saved).unwrap();
        let soon = RainByQuarterHour { start: 1797965100, amounts: vec![0.0, 0.05] };
        assert_eq!((forecast.hours[0].temp, forecast.soon.as_ref()), (2.3, Some(&soon)));
        assert_eq!(forecast.severe_warning().map(|alert| &*alert.title), Some("Gale Warning"));
    }
}

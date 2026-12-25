//! What the app remembers: settings and the last forecast for each place, as JSON files in the
//! app's private folder.

use crate::barry::Level;
use crate::map::{Layers, Style};
use crate::net::Error;
use crate::place::Place;
use crate::ui::widget::{Choice, Placed, Spot};
use crate::units::Units;
use crate::weather::{Forecast, HOUR, Source, open_meteo};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether the first-run questions have been answered.
    pub onboarded: bool,
    pub level: Level,
    /// How rude he is on widgets that nothing was chosen for. From before each had its own settings.
    pub widget_level: Option<Level>,
    /// What was chosen for each widget, by the number Android gave it.
    pub widgets: BTreeMap<i32, Choice>,
    /// Which design the app has, by its id. Kept as text, so that a design this version does not know
    /// costs no one their other settings.
    pub design: String,
    /// Set Barry's words in print instead of handwriting.
    pub always_print: bool,
    pub units: Units,
    pub source: Source,
    /// Someone running their own Open-Meteo server can point the app at it.
    pub open_meteo_server: String,
    /// What the map's weather is painted on.
    pub map_style: Style,
    /// What is switched on over the map.
    pub map_layers: Layers,
    pub places: Vec<Place>,
    /// Index into `places`.
    pub current: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            onboarded: false,
            level: Level::default(),
            widget_level: None,
            widgets: BTreeMap::new(),
            design: String::new(),
            always_print: false,
            units: Units::default(),
            source: Source::default(),
            open_meteo_server: open_meteo::SERVER.into(),
            map_style: Style::default(),
            map_layers: Layers::default(),
            places: Vec::new(),
            current: 0,
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let mut settings: Settings = read("settings.json").unwrap_or_default();
        settings.current = settings.current.min(settings.places.len().saturating_sub(1));
        settings.onboarded &= !settings.places.is_empty();
        settings.pin_widgets();
        settings
    }

    /// Gives a city of its own to each widget that only knows the key of one.
    pub fn pin_widgets(&mut self) {
        for choice in self.widgets.values_mut().filter(|choice| matches!(choice.spot, Spot::At(_))) {
            choice.spot = self.places.iter().find(|place| choice.spot.is(place)).map_or(Spot::App, Spot::of);
        }
    }

    /// The cities that widgets have of their own.
    pub fn pinned(&self) -> impl Iterator<Item = &Place> {
        self.widgets.values().filter_map(|choice| choice.spot.city())
    }

    pub fn save(&self) {
        write("settings.json", self);
    }

    pub fn place(&self) -> Option<&Place> {
        self.places.get(self.current)
    }

    /// What was chosen for the widget with this number.
    pub fn chosen(&self, id: i32) -> Choice {
        let fresh = || Choice { level: self.widget_level, ..Choice::default() };
        self.widgets.get(&id).cloned().unwrap_or_else(fresh)
    }

    /// What a widget shows: what was chosen in its settings, or what it was in Android's list.
    pub fn widget(&self, widget: &Placed) -> Choice {
        let chosen = self.chosen(widget.id);
        Choice { kind: chosen.kind.or(Some(widget.kind)), ..chosen }
    }
}

fn forecast_file(place: &Place, source: Source) -> String {
    format!("forecast_{}_{source:?}.json", place.key())
}

/// The saved forecast, unless it is about to run out: one that ended long ago would only mislead.
pub fn load_forecast(place: &Place, source: Source, now: i64) -> Option<Forecast> {
    read(&forecast_file(place, source))
        .filter(|f: &Forecast| f.hours.len() >= 24 && f.hours[f.hours.len() - 1].time > now + 24 * HOUR)
}

pub fn save_forecast(place: &Place, forecast: &Forecast) {
    write(&forecast_file(place, forecast.source), forecast);
}

/// The only way to a newer forecast, for the app and the widgets alike: the saved one if that is not
/// `age` seconds old yet, or else a download, which is then saved. Blocks. One goes at a time, so
/// whoever comes second finds what the first one downloaded.
pub fn update_forecast(place: &Place, source: Source, server: &str, age: i64) -> Result<Forecast, Error> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let now = jiff::Timestamp::now().as_second();
    if let Some(saved) = load_forecast(place, source, now).filter(|f| !f.is_due(now, age)) {
        return Ok(saved);
    }
    let forecast = source.fetch(place, server)?;
    save_forecast(place, &forecast);
    Ok(forecast)
}

/// Deletes saved forecasts for places that neither the app nor a widget is about any more.
pub fn tidy(settings: &Settings) {
    let Ok(files) = std::fs::read_dir(folder()) else { return };
    for file in files.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        let wanted = settings
            .places
            .iter()
            .chain(settings.pinned())
            .any(|p| name.starts_with(&format!("forecast_{}_", p.key())));
        if name.starts_with("forecast_") && !wanted {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

fn folder() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(folder) = rune::android::files_dir() {
        return folder;
    }
    std::env::temp_dir().join("weather-not")
}

pub fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(folder().join(name)).ok()?).ok()
}

pub fn remove(name: &str) {
    let _ = std::fs::remove_file(folder().join(name));
}

/// Writes to a side file first, so a crash half-way never leaves a broken one. Each has its own, as
/// the app and the home screen can write at the same time. A full disk only costs the user their
/// last change, so failing is not worth interrupting them.
pub fn write(name: &str, value: &impl Serialize) {
    static DRAFTS: AtomicU64 = AtomicU64::new(0);
    let path = folder().join(name);
    let draft = path.with_extension(format!("{}.tmp", DRAFTS.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::create_dir_all(folder());
    if let Ok(json) = serde_json::to_vec(value)
        && std::fs::write(&draft, json).is_ok()
    {
        let _ = std::fs::rename(&draft, &path);
    }
}

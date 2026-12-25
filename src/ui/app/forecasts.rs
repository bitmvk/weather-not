use super::{State, Step};
use crate::net::Error;
use crate::place::Place;
use crate::store::{self, Settings};
use crate::weather::{FORECAST_GETS_STALE_AFTER, Forecast, MINUTE, Source};
use rune::{NetworkStatus, TextEdit, Tx};
use std::rc::Rc;

const FORECAST_IS_KEPT_WHEN_SOMEONE_ASKS_FOR: i64 = MINUTE;

impl State {
    fn is_on_screen(&self, place: &Place) -> bool {
        self.place().is_some_and(|shown| shown.key() == place.key())
    }

    fn places_shown_somewhere(&self) -> Vec<Place> {
        let shown_first = self.settings.current;
        let mut places = self.settings.places.clone();
        if shown_first < places.len() {
            places[..=shown_first].rotate_right(1);
        }
        places.extend(self.city_of_the_open_widget());
        places
    }

    pub(super) fn load_forecasts_that_a_widget_updated(&mut self) -> bool {
        let mut has_newer_one_on_screen = false;
        for place in self.places_shown_somewhere() {
            let known = self.forecast_for(&place);
            if known.is_some_and(|f| !f.is_due(self.now, FORECAST_GETS_STALE_AFTER)) {
                continue;
            }
            if let Some(saved) = store::load_forecast(&place, self.settings.source, self.now)
                && known.is_none_or(|f| f.fetched < saved.fetched)
            {
                has_newer_one_on_screen |= self.is_on_screen(&place);
                self.forecasts.insert(place.key(), Rc::new(saved));
            }
        }
        has_newer_one_on_screen
    }

    pub fn set_source(&mut self, source: Source) {
        self.settings.source = source;
        self.settings.save();
        self.load_forecasts_that_a_widget_updated();
        self.show_other_weather();
    }

    pub(super) fn show_other_weather(&mut self) {
        (self.hour, self.hour_to_open) = (None, None);
        self.forget_the_error();
        self.brief();
        self.refresh(false);
        self.ad = None;
        self.hide_a_stale_forecast_behind_an_ad_break();
    }

    pub(super) fn save_server(&mut self) {
        let typed = self.server.text.trim().trim_end_matches('/');
        let server = match typed {
            "" => Settings::default().open_meteo_server,
            url if url.starts_with("http://") || url.starts_with("https://") => url.to_owned(),
            name => format!("https://{name}"),
        };
        self.server = TextEdit::new(server.clone());
        if server != self.settings.open_meteo_server {
            self.settings.open_meteo_server = server;
            self.settings.save();
            self.refresh(true);
        }
    }

    pub fn refresh(&mut self, someone_asked: bool) {
        if self.step.is_some_and(|step| step != Step::Source) {
            return;
        }
        if !self.frozen && self.load_forecasts_that_a_widget_updated() {
            self.forget_the_error();
            self.rebrief();
        }
        let seconds_to_keep =
            if someone_asked { FORECAST_IS_KEPT_WHEN_SOMEONE_ASKS_FOR } else { FORECAST_GETS_STALE_AFTER };
        let mut due: Vec<Place> = Vec::new();
        for place in self.places_shown_somewhere() {
            let is_due = self.forecast_for(&place).is_none_or(|f| f.is_due(self.now, seconds_to_keep));
            let is_listed = due.iter().any(|other| other.key() == place.key());
            if is_due && !is_listed && !self.fetching.contains(&place.key()) {
                due.push(place);
            }
        }
        if !due.is_empty() {
            self.download(due, seconds_to_keep);
        }
    }

    fn download(&mut self, due: Vec<Place>, seconds_to_keep: i64) {
        let Some(handle) = self.handle() else { return };
        let (source, server) = (self.settings.source, self.settings.open_meteo_server.clone());
        let keys: Vec<String> = due.iter().map(Place::key).collect();
        let has_started = rune::task::spawn("forecast", move || {
            for place in due {
                let answer = store::update_forecast_blocking(&place, source, &server, seconds_to_keep);
                handle.update(move |s: &mut State, _| s.on_fetched(&place, source, answer));
            }
        });
        if has_started.is_ok() {
            self.fetching.extend(keys);
        }
    }

    pub(super) fn on_fetched(&mut self, place: &Place, source: Source, answer: Result<Forecast, Error>) {
        self.fetching.remove(&place.key());
        let was_changed_meanwhile = source != self.settings.source;
        if was_changed_meanwhile {
            self.refresh(false);
            return;
        }
        match answer {
            Ok(forecast) => {
                self.failures.forget(place, source);
                self.forecasts.insert(place.key(), Rc::new(forecast));
                let widgets_need_the_old_location_no_more = place.follows_the_phone;
                if widgets_need_the_old_location_no_more {
                    store::delete_forecasts_nobody_shows(&self.settings);
                }
                if self.is_on_screen(place) {
                    self.rebrief();
                }
            }
            Err(error) => {
                self.failures.note(place, source, error);
                if self.is_on_screen(place) && self.desk.briefing.is_none() {
                    self.write();
                }
            }
        }
        self.end_the_ad_break_if_nothing_is_on_its_way();
    }

    pub fn on_network(&mut self, status: NetworkStatus, _: &mut Tx) {
        if status.online && matches!(self.error(), Some(Error::Offline(_))) {
            self.refresh(true);
        }
        if status.online {
            self.retry_map();
        }
    }
}

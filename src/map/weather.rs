use super::{Element, Storm};
use crate::net::{self, Error};
use crate::units::UnixSeconds;
use crate::weather::HOUR;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

pub const SERVER: &str = "https://bitmvk.github.io/weather-not/v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Noaa,
    #[default]
    Ecmwf,
    Dwd,
    #[serde(rename = "both")]
    DwdIntoEcmwf,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Frame {
    pub time: UnixSeconds,
    pub path: Arc<str>,
    #[serde(rename = "level")]
    pub finest_level: u8,
    #[serde(rename = "seen")]
    pub is_seen: bool,
    #[serde(default)]
    pub by: By,
}

#[derive(Deserialize)]
struct Listed {
    layers: HashMap<String, Vec<Frame>>,
    #[serde(default, rename = "more")]
    layers_that_break_old_apps: HashMap<String, Vec<Frame>>,
    #[serde(default)]
    storms: Vec<Storm>,
}

#[derive(Default, Deserialize)]
#[serde(from = "Listed")]
pub struct Index {
    frames: HashMap<Element, Vec<Frame>>,
    pub storms: Vec<Storm>,
}

impl From<Listed> for Index {
    fn from(listed: Listed) -> Index {
        let (mut layers, mut more) = (listed.layers, listed.layers_that_break_old_apps);
        let mut take = |element: Element| {
            let name = element.name_on_server();
            Some((element, layers.remove(name).or_else(|| more.remove(name))?))
        };
        Index { frames: Element::ALL.into_iter().filter_map(&mut take).collect(), storms: listed.storms }
    }
}

impl Index {
    pub fn fetch() -> Result<Index, Error> {
        Ok(net::get::<Index>(&format!("{SERVER}/index.json"))?.body)
    }

    pub fn paths(&self, element: Element) -> impl Iterator<Item = Arc<str>> {
        self.times(element).frames.iter().map(|frame| frame.path.clone())
    }

    pub fn times(&self, element: Element) -> Times<'_> {
        let frames = self.frames.get(&element).map_or(&[][..], Vec::as_slice);
        let last_seen = frames.iter().rfind(|frame| frame.is_seen).map(|frame| frame.time);
        Times { element, frames, last_seen }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between<T> {
    pub first: T,
    pub next: T,
    pub part_of_the_next: f32,
}

impl<T: Copy> Between<T> {
    pub fn only(first: T) -> Between<T> {
        Between { first, next: first, part_of_the_next: 0.0 }
    }

    pub fn map<U>(self, of: impl Fn(T) -> Option<U>) -> Option<Between<U>> {
        let Between { first, next, part_of_the_next } = self;
        Some(Between { first: of(first)?, next: of(next)?, part_of_the_next })
    }

    pub fn around(
        in_order: impl DoubleEndedIterator<Item = T> + Clone,
        time_of: impl Fn(T) -> UnixSeconds,
        time: UnixSeconds,
    ) -> Option<Between<T>> {
        let nothing_comes_before = || in_order.clone().next();
        let first = in_order.clone().rfind(|&item| time_of(item) <= time).or_else(nothing_comes_before)?;
        let next = in_order.clone().find(|&item| time_of(item) > time);
        Some(match next {
            Some(next) if time > time_of(first) => {
                let part_of_the_next = (time - time_of(first)) as f32 / (time_of(next) - time_of(first)) as f32;
                Between { first, next, part_of_the_next }
            }
            _ => Between::only(first),
        })
    }
}

fn start_of_hour(time: UnixSeconds) -> UnixSeconds {
    time.div_euclid(HOUR) * HOUR
}

#[derive(Clone, Copy)]
pub struct Times<'a> {
    element: Element,
    frames: &'a [Frame],
    pub last_seen: Option<UnixSeconds>,
}

impl<'a> Times<'a> {
    fn without_forecasts_of_what_was_seen(self) -> impl DoubleEndedIterator<Item = &'a Frame> + Clone {
        let last_seen = self.last_seen.unwrap_or(i64::MIN);
        self.frames.iter().filter(move |frame| frame.is_seen || frame.time > last_seen)
    }

    pub fn is_empty(self) -> bool {
        self.frames.is_empty()
    }

    pub fn first_and_last(self, now: UnixSeconds) -> [UnixSeconds; 2] {
        let mut frames = self.without_forecasts_of_what_was_seen();
        let first = frames.next();
        let last = frames.next_back().or(first);
        [first, last].map(|end| end.map_or(start_of_hour(now), |frame| frame.time))
    }

    pub fn stop_near(self, time: UnixSeconds) -> UnixSeconds {
        let stop = if self.element.moves_on_between_frames() {
            let near = self.without_forecasts_of_what_was_seen().min_by_key(|frame| (frame.time - time).abs());
            near.map_or(time, |frame| frame.time)
        } else {
            start_of_hour(time + HOUR / 2)
        };
        let [first, last] = self.first_and_last(stop);
        stop.clamp(first, last)
    }

    pub fn after(self, time: UnixSeconds) -> impl Iterator<Item = UnixSeconds> + use<'a> {
        self.without_forecasts_of_what_was_seen().map(|frame| frame.time).filter(move |&next| next > time)
    }

    pub fn closest_to_now(self, now: UnixSeconds) -> UnixSeconds {
        self.last_seen.unwrap_or(start_of_hour(now))
    }

    pub fn by(self, time: UnixSeconds) -> Option<By> {
        let around = self.around(time);
        let mut by = around.iter().map(|(frame, _)| frame.by);
        let first = by.next()?;
        Some(match by.next() {
            Some(next) if next != first && first != By::Noaa => By::DwdIntoEcmwf,
            _ => first,
        })
    }

    fn between(self, time: UnixSeconds) -> Option<Between<&'a Frame>> {
        Between::around(self.without_forecasts_of_what_was_seen(), |frame| frame.time, time)
    }

    pub fn last_stop(self, time: UnixSeconds) -> UnixSeconds {
        self.between(time).map_or(time, |between| between.first.time)
    }

    pub fn around(self, time: UnixSeconds) -> Vec<(Frame, f32)> {
        match self.between(time) {
            Some(Between { first, next, part_of_the_next }) if part_of_the_next > 0.0 => {
                vec![(first.clone(), 1.0 - part_of_the_next), (next.clone(), part_of_the_next)]
            }
            Some(Between { first: only, .. }) => vec![(only.clone(), 1.0)],
            None => Vec::new(),
        }
    }
}

mod sample {
    use super::*;

    const FORECASTS: i64 = 41;

    impl Index {
        pub fn sample(now: UnixSeconds) -> Index {
            let hour = start_of_hour(now);
            let frames = Element::ALL.map(|element| {
                let frame = |time: UnixSeconds, is_seen: bool| Frame {
                    time,
                    path: format!("{}/{is_seen}-{time}", element.name_on_server()).into(),
                    finest_level: 0,
                    is_seen,
                    by: if is_seen { By::Noaa } else { By::Ecmwf },
                };
                let past = (-7 * 24..-3).map(|k| frame(hour + k * HOUR, element.moves_on_between_frames()));
                let every_ten_minutes = (0..18).map(|k| frame(hour - (17 - k) * 600, true));
                let recent = every_ten_minutes.filter(|_| element == Element::Rain);
                let first = now.div_euclid(3 * HOUR) * 3 * HOUR;
                let ahead = (0..FORECASTS).map(|k| frame(first + k * 3 * HOUR, false));
                (element, past.chain(recent).chain(ahead).collect())
            });
            Index { frames: frames.into(), storms: Storm::samples(hour) }
        }

        #[cfg(test)]
        pub fn with_every_frame_made_anew(mut self) -> Index {
            for frame in self.frames.values_mut().flatten() {
                frame.path = format!("{} made anew", frame.path).into();
            }
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: UnixSeconds = 1_797_939_240;
    const THIS_HOUR: UnixSeconds = NOW / HOUR * HOUR;

    #[test]
    fn times_go_from_a_week_ago_to_the_forecast() {
        let index = Index::sample(NOW);
        for element in Element::ALL {
            let [first, last] = index.times(element).first_and_last(NOW);
            assert_eq!(first, THIS_HOUR - 168 * HOUR);
            assert!(last > NOW + 117 * HOUR);
        }
        let [rain, wind] = [Element::Rain, Element::Wind].map(|element| index.times(element).closest_to_now(NOW));
        assert_eq!((rain, wind), (THIS_HOUR, THIS_HOUR));
        assert_eq!(Index::default().times(Element::Rain).first_and_last(NOW), [THIS_HOUR; 2]);
    }

    #[test]
    fn rain_stops_at_its_pictures_and_wind_at_every_hour() {
        let index = Index::sample(NOW);
        let (rain, wind) = (index.times(Element::Rain), index.times(Element::Wind));
        assert_eq!(rain.stop_near(THIS_HOUR - 1300), THIS_HOUR - 1200);
        assert_eq!(rain.stop_near(THIS_HOUR - 100 * HOUR + 1300), THIS_HOUR - 100 * HOUR);
        assert_eq!(wind.stop_near(THIS_HOUR + 7 * HOUR - 1300), THIS_HOUR + 7 * HOUR);
        assert_eq!(wind.stop_near(i64::MAX / 2), wind.first_and_last(NOW)[1]);
    }

    #[test]
    fn reads_what_it_knows() {
        let index: Index = serde_json::from_str(
            r#"{"made": 1, "layers": {"rain": [{"time": 0, "path": "a", "level": 2, "seen": true, "by": "noaa"}],
            "pollen": [{"time": 0, "path": "b", "level": 0, "seen": false}]},
            "more": {"humidity": [{"time": 0, "path": "c", "level": 1, "seen": false, "by": "ecmwf"}]},
            "storms": [{"id": "08P", "name": "Eight", "kind": "cyclone", "ahead": [],
            "seen": [{"time": 0, "lon": -147.0, "lat": -10.3, "wind": 18.0}]}]}"#,
        )
        .unwrap();
        let by = |element| index.times(element).by(0);
        assert_eq!((by(Element::Rain), by(Element::Humidity)), (Some(By::Noaa), Some(By::Ecmwf)));
        assert!(by(Element::Clouds).is_none() && index.storms.len() == 1);
        let from_before_there_were_storms: Index = serde_json::from_str(r#"{"layers": {}}"#).unwrap();
        assert!(from_before_there_were_storms.storms.is_empty());
    }

    #[test]
    fn reads_a_list_from_the_real_server() {
        let index: Index = serde_json::from_str(include_str!("../../tests/data/map.json")).unwrap();
        assert!(Element::ALL.into_iter().all(|element| index.frames.contains_key(&element)));
        let by = |by: By| index.frames.values().flatten().any(|frame| frame.by == by);
        assert!([By::Noaa, By::Ecmwf, By::Dwd, By::DwdIntoEcmwf].into_iter().all(by));
    }

    #[test]
    fn knows_everyone_the_job_says_a_frame_is_by() {
        let job = include_str!("../../tools/map_weather/pyramid.py");
        let names = job.lines().find_map(|line| line.strip_prefix("EVERYONE_A_FRAME_CAN_BE_BY = ")).unwrap();
        let names = names.replace(['(', ')', '"', ' '], "");
        for name in names.split(',') {
            serde_json::from_value::<By>(name.into()).unwrap();
        }
    }

    #[test]
    fn a_time_lies_between_two_frames() {
        let index = Index::sample(NOW);
        let wind = index.times(Element::Wind);
        let next = wind.after(NOW).next().unwrap();
        let around = wind.around(next + HOUR);
        assert_eq!((around[0].0.time, around[1].0.time), (next, next + 3 * HOUR));
        assert!((around[1].1 - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(wind.around(next).len(), 1);
        assert_eq!(index.times(Element::Rain).around(i64::MAX).len(), 1);
        assert!(Index::default().times(Element::Rain).around(NOW).is_empty());
    }

    #[test]
    fn a_time_lies_between_the_two_around_it() {
        let times = [100, 200, 400];
        let around = |time: UnixSeconds| {
            let Between { first, next, part_of_the_next } =
                Between::around(times.iter(), |&time| time, time).expect("a time");
            (*first, *next, part_of_the_next)
        };
        assert_eq!(around(150), (100, 200, 0.5));
        assert_eq!(around(250), (200, 400, 0.25));
        assert_eq!([around(200), around(400), around(900)], [(200, 200, 0.0), (400, 400, 0.0), (400, 400, 0.0)]);
        assert_eq!(around(50), (100, 100, 0.0), "nothing comes before the first");
        assert!(Between::around([].iter(), |&time: &UnixSeconds| time, 100).is_none());
    }

    #[test]
    fn a_forecast_for_before_the_last_picture_is_not_used() {
        let index = Index::sample(NOW);
        let rain = index.times(Element::Rain);
        assert!(rain.around(rain.last_seen.unwrap() - 300).iter().all(|(frame, _)| frame.is_seen));
    }

    #[test]
    fn one_service_hands_over_to_the_next() {
        let frame = |time: UnixSeconds, by: By| Frame { time, path: "x".into(), finest_level: 0, is_seen: false, by };
        let frames = vec![frame(0, By::Noaa), frame(10, By::Dwd), frame(20, By::Ecmwf)];
        let index = Index { frames: [(Element::Rain, frames)].into(), storms: Vec::new() };
        let by = [5, 10, 15, 20].map(|time| index.times(Element::Rain).by(time).unwrap());
        assert_eq!(by, [By::Noaa, By::Dwd, By::DwdIntoEcmwf, By::Ecmwf]);
    }
}

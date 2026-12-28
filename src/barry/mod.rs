mod facts;
pub mod lines;
mod random;
mod story;

pub use facts::Facts;
pub use lines::{Spoken, read_aloud};
pub use random::SplitMix64;
pub use story::{Conditions, Scene};

use crate::place::{Place, Zone};
use crate::units::{Units, UnixSeconds};
use crate::weather::Forecast;
use serde::{Deserialize, Serialize};
use story::RainSpells;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    OnAir,
    #[default]
    OffAir,
    Drunk,
    Fired,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::OnAir, Level::OffAir, Level::Drunk, Level::Fired];

    pub fn name(self) -> &'static str {
        match self {
            Level::OnAir => "On air",
            Level::OffAir => "Off air",
            Level::Drunk => "Drunk",
            Level::Fired => "Fired",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Level::OnAir => "Clean. He thinks the cameras are rolling.",
            Level::OffAir => "Swears at the weather.",
            Level::Drunk => "Filthy, and aims it at you.",
            Level::Fired => "Nothing left to lose.",
        }
    }

    pub fn line_about_ordinary_rain(self) -> &'static str {
        match self {
            Level::OnAir => "Chucking it down. Grab a brolly.",
            Level::OffAir => "Strewth, it's wet.",
            Level::Drunk => "Pissing down, wet wipe!",
            Level::Fired => "The rain knows your PIN.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Briefing {
    pub scene: Scene,
    now: Facts,
}

impl Briefing {
    pub fn new(forecast: &Forecast, place: &Place, units: Units, time: UnixSeconds) -> Briefing {
        let conditions = Conditions::over(place, forecast, time);
        let rain = RainSpells::read(conditions.now.has_rain_falling(), &conditions.ahead);
        Briefing { scene: conditions.scene, now: facts_of_the_next_day(&conditions, &rain, &place.zone(), units) }
    }

    pub fn headline(&self, level: Level, shown: &[String], random: &mut SplitMix64) -> Spoken {
        let sayings = lines::about_now(self.scene).at(level);
        pick_another(sayings.filter_map(|saying| saying.fill(&self.now)), |spoken| spoken.head == shown, random)
    }
}

fn facts_of_the_next_day(conditions: &Conditions, rain: &RainSpells, zone: &Zone, units: Units) -> Facts {
    const HOURS_TO_WATCH_FOR_GUSTS: usize = 6;
    let (now, hours) = (&conditions.now, &conditions.ahead);
    let clock = |time: UnixSeconds| units.clock(zone.hour(time));
    let clock_if_known = |time: Option<UnixSeconds>| time.map(clock).unwrap_or_default();
    let hottest = hours.iter().max_by(|a, b| a.temp.total_cmp(&b.temp)).expect("there is always a next day");
    let snowiest = hours.iter().max_by(|a, b| a.snow.total_cmp(&b.snow)).filter(|h| h.is_snowy());
    let gusts = hours.iter().take(HOURS_TO_WATCH_FOR_GUSTS).filter_map(|h| h.gust).chain(now.gust);
    Facts {
        temp: units.temp(now.temp),
        feels: units.temp(now.feels),
        high: units.temp(conditions.temperatures_ahead.most),
        low: units.temp(conditions.temperatures_ahead.least),
        end: clock_if_known(rain.stops),
        start: clock_if_known(rain.starts),
        peak: clock(hottest.time),
        heavy: clock_if_known(snowiest.map(|h| h.time)),
        gust: gusts.reduce(f32::max).map(|gust| units.wind_with_unit(gust)).unwrap_or_default(),
    }
}

fn pick_another<T: Default>(
    choices: impl Iterator<Item = T>,
    is_shown: impl Fn(&T) -> bool,
    random: &mut SplitMix64,
) -> T {
    let mut choices: Vec<T> = choices.collect();
    if choices.len() > 1 {
        choices.retain(|choice| !is_shown(choice));
    }
    if choices.is_empty() { T::default() } else { choices.swap_remove(random.below(choices.len())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::SetOfUnits;

    #[test]
    fn no_level_is_lost_for_words_when_only_temperatures_are_known() {
        let known = || "1°".to_owned();
        let bare = Facts { temp: known(), feels: known(), high: known(), low: known(), ..Facts::default() };
        for scene in Scene::ALL.into_iter().filter(|&scene| scene != Scene::RainLater) {
            for level in Level::ALL {
                let Spoken { head, tail } =
                    Briefing { scene, now: bare.clone() }.headline(level, &[], &mut SplitMix64(1));
                assert!(!head.is_empty() && !tail.is_empty(), "{scene:?} {level:?}");
            }
        }
    }

    #[test]
    fn barry_names_the_high_and_low_that_are_on_the_screen() {
        use crate::report::Report;
        use crate::shown::Shown;
        use crate::weather::{HOUR, Hour, Source};
        let forecast_says_it_is_hottest_now = |i: i64| if i == 0 { 30.0 } else { 12.0 + (i % 5) as f32 };
        let hours =
            (0..48).map(|i| Hour { time: i * HOUR, temp: forecast_says_it_is_hottest_now(i), ..Hour::default() });
        let measured = Hour { time: 0, temp: 9.0, ..Hour::default() };
        let forecast = Forecast {
            source: Source::OpenMeteo,
            fetched: 0,
            expires: None,
            hours: hours.collect(),
            current: Some(measured),
            soon: None,
            air: None,
            alerts: Vec::new(),
        };
        let glasgow = crate::place::nearest_built_in_town(55.86, -4.25).unwrap();
        let units = SetOfUnits::Metric.units();
        let (script, time) = (Spoken::default(), 600);
        let report = Report::new(&glasgow, &forecast, &script, units, Shown::THE_USUAL, time);
        let Briefing { now, .. } = Briefing::new(&forecast, &glasgow, units, time);
        assert_eq!([now.high, now.low], [report.high, report.low].map(|celsius| units.temp(celsius)));
        assert_eq!([report.high, report.low], [16.0, 9.0]);
    }

    #[test]
    fn rewriting_changes_the_line() {
        let now = Facts::made_up_to_show_every_line(SetOfUnits::Metric.units());
        let briefing = Briefing { scene: Scene::Rain, now };
        let mut random = SplitMix64(7);
        let mut shown = Vec::new();
        for _ in 0..50 {
            let head = briefing.headline(Level::Drunk, &shown, &mut random).head;
            assert_ne!(head, shown);
            shown = head;
        }
    }
}

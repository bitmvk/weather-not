mod facts;
pub mod lines;
mod random;
mod story;

pub use facts::Facts;
pub use lines::{Spoken, read_aloud};
pub use random::SplitMix64;
pub use story::{Conditions, DayTale, Scene, WeekTale};

use crate::place::{Place, Zone};
use crate::units::{Units, UnixSeconds};
use crate::weather::forecast::temperatures;
use crate::weather::{Day, Forecast, Hour};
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub head: Vec<String>,
    pub tail: String,
    pub hours: String,
    pub week: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Briefing {
    pub scene: Scene,
    pub day: DayTale,
    pub week: WeekTale,
    now: Facts,
    ahead: Facts,
}

impl Briefing {
    pub fn new(forecast: &Forecast, place: &Place, units: Units, time: UnixSeconds) -> Briefing {
        Briefing::under(&Conditions::over(place, forecast, time), forecast, place, units)
    }

    pub fn under(conditions: &Conditions, forecast: &Forecast, place: &Place, units: Units) -> Briefing {
        let zone = place.zone();
        let Conditions { time, ref now, next_24_hours: next_day, scene, .. } = *conditions;
        let rain = RainSpells::read(now.has_rain_falling(), next_day);
        let every_day = forecast.days(&zone, time);
        let after_today = every_day.get(1..).filter(|days| !days.is_empty()).unwrap_or(&every_day);
        Briefing {
            scene,
            day: DayTale::of(next_day, &rain),
            week: WeekTale::of(after_today),
            now: facts_of_the_next_day(now, next_day, &rain, &zone, units),
            ahead: facts_of_the_week(after_today, &zone, units),
        }
    }

    pub fn write(&self, level: Level, shown: &Script, random: &mut SplitMix64) -> Script {
        let Spoken { head, tail } = self.headline(level, &shown.head, random);
        Script {
            head,
            tail,
            hours: pick_comment(lines::about_next_day(self.day), level, &self.now, &shown.hours, random),
            week: pick_comment(lines::about_week(self.week), level, &self.ahead, &shown.week, random),
        }
    }

    pub fn headline(&self, level: Level, shown: &[String], random: &mut SplitMix64) -> Spoken {
        let sayings = lines::about_now(self.scene).at(level);
        pick_another(sayings.filter_map(|saying| saying.fill(&self.now)), |spoken| spoken.head == shown, random)
    }
}

fn facts_of_the_next_day(now: &Hour, hours: &[Hour], rain: &RainSpells, zone: &Zone, units: Units) -> Facts {
    const HOURS_TO_WATCH_FOR_GUSTS: usize = 6;
    let clock = |time: UnixSeconds| units.clock(zone.hour(time));
    let clock_if_known = |time: Option<UnixSeconds>| time.map(clock).unwrap_or_default();
    let hottest = hours.iter().max_by(|a, b| a.temp.total_cmp(&b.temp)).expect("there is always a next day");
    let snowiest = hours.iter().max_by(|a, b| a.snow.total_cmp(&b.snow)).filter(|h| h.is_snowy());
    let gusts = hours.iter().take(HOURS_TO_WATCH_FOR_GUSTS).filter_map(|h| h.gust).chain(now.gust);
    Facts {
        temp: units.temp(now.temp),
        feels: units.temp(now.feels),
        high: units.temp(hottest.temp),
        low: units.temp(temperatures(hours).least),
        end: clock_if_known(rain.stops),
        start: clock_if_known(rain.starts),
        back: clock_if_known(rain.returns),
        peak: clock(hottest.time),
        heavy: clock_if_known(snowiest.map(|h| h.time)),
        gust: gusts.reduce(f32::max).map(|gust| units.wind_with_unit(gust)).unwrap_or_default(),
        ..Facts::default()
    }
}

fn facts_of_the_week(days: &[Day], zone: &Zone, units: Units) -> Facts {
    let name = |day: Option<&Day>| day.map(|day| zone.weekday(day.noon()).to_owned()).unwrap_or_default();
    let snowiest = days.iter().max_by(|a, b| a.snow.total_cmp(&b.snow)).filter(|day| day.is_snowy());
    let wettest = days.iter().max_by(|a, b| a.water.total_cmp(&b.water));
    Facts {
        high: units.temp(days.iter().map(|day| day.high).fold(f32::MIN, f32::max)),
        low: units.temp(days.iter().map(|day| day.low).fold(f32::MAX, f32::min)),
        dry: name(days.iter().find(|day| !day.is_wet())),
        wet: name(snowiest.or(wettest)),
        ..Facts::default()
    }
}

fn pick_comment(
    lines: lines::LevelBlocks,
    level: Level,
    facts: &Facts,
    shown: &str,
    random: &mut SplitMix64,
) -> String {
    pick_another(lines.at(level).filter_map(|line| facts.fill(line)), |line| line == shown, random)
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

    fn briefing(scene: Scene, now: Facts) -> Briefing {
        Briefing { scene, day: DayTale::Dry, week: WeekTale::Dry, now, ahead: Facts::default() }
    }

    #[test]
    fn no_level_is_lost_for_words_when_only_temperatures_are_known() {
        let known = || "1°".to_owned();
        let bare = Facts { temp: known(), feels: known(), high: known(), low: known(), ..Facts::default() };
        for scene in Scene::ALL.into_iter().filter(|&scene| scene != Scene::RainLater) {
            for level in Level::ALL {
                let Spoken { head, tail } = briefing(scene, bare.clone()).headline(level, &[], &mut SplitMix64(1));
                assert!(!head.is_empty() && !tail.is_empty(), "{scene:?} {level:?}");
            }
        }
    }

    #[test]
    fn rewriting_changes_the_line() {
        let briefing = briefing(Scene::Rain, Facts::made_up_to_show_every_line(Units::Metric));
        let mut random = SplitMix64(7);
        let mut shown = Vec::new();
        for _ in 0..50 {
            let head = briefing.headline(Level::Drunk, &shown, &mut random).head;
            assert_ne!(head, shown);
            shown = head;
        }
    }
}

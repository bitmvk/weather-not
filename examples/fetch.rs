use weather_not::{
    barry::{Briefing, Level, Script, SplitMix64},
    place,
    units::SetOfUnits,
    weather::{Source, open_meteo},
};

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse().expect("a number"));
    let (lat, lon) = (args.next().unwrap_or(44.98), args.next().unwrap_or(-93.27));
    let here = place::nearest_built_in_town(lat, lon).expect("a town");
    let now = jiff::Timestamp::now().as_second();
    println!("{} ({})", here.name, here.zone_name);
    for source in Source::ALL {
        println!("\n{}", source.name());
        let forecast = match source.fetch_blocking(&here, open_meteo::PUBLIC_SERVER) {
            Ok(forecast) => forecast,
            Err(error) => {
                println!("  {error:?}");
                continue;
            }
        };
        println!("  now {:?}", forecast.at(now));
        println!("  {} hours, {} alerts, air {:?}", forecast.hours.len(), forecast.alerts.len(), forecast.air);
        for day in forecast.days(&here.zone(), now) {
            let zone = here.zone();
            println!(
                "  {:<9} {:>5.1} {:>5.1} {:?} {:.1} mm {:.1} cm {:?}",
                zone.weekday(day.start),
                day.low,
                day.high,
                day.chance,
                day.water,
                day.snow,
                day.sky
            );
        }
        let briefing = Briefing::new(&forecast, &here, SetOfUnits::expected_in(&here.country_code).units(), now);
        println!("  {:?} {:?} {:?}", briefing.scene, briefing.day, briefing.week);
        for level in Level::ALL {
            println!("  {:?}", briefing.write(level, &Script::default(), &mut SplitMix64::seeded_by_the_clock()));
        }
    }
}

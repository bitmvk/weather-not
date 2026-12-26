use super::*;
use crate::units::{Clock, SetOfUnits, UnitOfWind, Units};

#[test]
fn one_unit_changes_alone_and_a_set_brings_them_all_back() {
    let mut rt = open_in_a_window("classic", "rain", (360.0, 2600.0));
    let set = SetOfUnits::Metric.units();
    rt.update(|s, _| {
        s.use_the_set_of_units(SetOfUnits::Metric);
        s.open(Page::Units);
    });
    wait(&mut rt, 60);
    tap_the_one_called(&mut rt, "knots");
    tap_the_one_called(&mut rt, "12 hours");
    let of_a_sailor = Units { wind: UnitOfWind::Knots, clock: Clock::OfTwelveHours, ..set };
    assert_eq!(rt.state.units(), of_a_sailor);
    rt.update(|s, _| s.use_the_set_of_units(SetOfUnits::Metric));
    assert_eq!(rt.state.units(), set);
}
